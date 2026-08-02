//! The cache itself.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tn_mcp_security::SafeKey;
use tokio::sync::{Mutex, RwLock};

use crate::clock::{Clock, SystemClock};
use crate::entry::{Cached, StoredEntry};
use crate::error::CacheError;
use crate::policy::CachePolicy;

/// A cache of one value type, optionally persisted.
///
/// # Complete values only
///
/// [`insert_complete`](Self::insert_complete) is the only way to publish, and
/// its name is the contract. A producer that stopped early calls
/// [`record_incomplete`](Self::record_incomplete) instead, which logs and
/// counts but leaves whatever was already stored untouched.
///
/// This is `cache-refresh.md`'s rule — *"a stale but complete cache may be
/// served during refresh; a partial cache must never be presented as
/// complete"* — expressed as an API rather than a comment. There is no method
/// that stores a partial value, so no caller can accidentally serve one.
///
/// # Cloning
///
/// `Clone` is cheap and shares state: every clone is the same cache. That is
/// intentional — a second `Cache` over the same directory would be a second
/// owner, which the disk layer refuses.
pub struct Cache<T> {
    inner: Arc<Inner<T>>,
}

impl<T> Clone for Cache<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

struct Inner<T> {
    policy: CachePolicy,
    clock: Arc<dyn Clock>,
    memory: RwLock<HashMap<SafeKey, StoredEntry<T>>>,
    disk: Option<crate::disk::DiskStore>,
    /// One lock per key in flight, so concurrent misses collapse into one
    /// upstream call.
    refreshing: Mutex<HashMap<SafeKey, Arc<Mutex<()>>>>,
    incomplete: AtomicU64,
    stale_served: AtomicU64,
}

impl<T> fmt::Debug for Cache<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cache")
            .field("policy", &self.inner.policy)
            .field("persisted", &self.inner.disk.is_some())
            .field(
                "incomplete_records",
                &self.inner.incomplete.load(Ordering::Relaxed),
            )
            .finish()
    }
}

impl<T> Cache<T>
where
    T: Clone + Send + Sync + 'static,
{
    /// A cache that lives only as long as the process.
    #[must_use]
    pub fn in_memory(policy: CachePolicy) -> Self {
        Self::with_parts(policy, None, Arc::new(SystemClock))
    }

    /// An in-memory cache with an injected clock.
    ///
    /// Lets a test exercise a twelve-hour crawl TTL without either waiting or
    /// shortening the TTL until the test no longer covers the real policy.
    #[must_use]
    pub fn in_memory_with_clock(policy: CachePolicy, clock: Arc<dyn Clock>) -> Self {
        Self::with_parts(policy, None, clock)
    }

    fn with_parts(
        policy: CachePolicy,
        disk: Option<crate::disk::DiskStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                policy,
                clock,
                memory: RwLock::new(HashMap::new()),
                disk,
                refreshing: Mutex::new(HashMap::new()),
                incomplete: AtomicU64::new(0),
                stale_served: AtomicU64::new(0),
            }),
        }
    }

    /// The policy in force.
    #[must_use]
    pub fn policy(&self) -> CachePolicy {
        self.inner.policy
    }

    /// How many times a producer reported an incomplete result.
    ///
    /// A rising count is the drift signal `cache-refresh.md` asks for: it means
    /// refreshes are finishing short, so the cache is describing a world that
    /// no longer exists.
    #[must_use]
    pub fn incomplete_records(&self) -> u64 {
        self.inner.incomplete.load(Ordering::Relaxed)
    }

    /// How many times a stale value was served because a refresh failed.
    #[must_use]
    pub fn stale_served(&self) -> u64 {
        self.inner.stale_served.load(Ordering::Relaxed)
    }

    /// Record that a refresh produced a partial result.
    ///
    /// Deliberately does not take the value. There is nowhere to put it: a
    /// partial index is not a smaller correct answer, and the previous complete
    /// one is strictly better.
    pub fn record_incomplete(&self, key: &SafeKey, reason: &str) {
        self.inner.incomplete.fetch_add(1, Ordering::Relaxed);
        tracing::warn!(
            %key,
            reason,
            "refresh produced a partial result; keeping the previous complete value"
        );
    }

    /// Read a value, with its freshness.
    ///
    /// Returns `None` for a miss, for a value past
    /// [`CachePolicy::max_age`], and always when the policy is
    /// [`CachePolicy::never`].
    pub async fn get(&self, key: &SafeKey) -> Option<Cached<T>> {
        if !self.inner.policy.is_enabled() {
            return None;
        }
        let now = self.inner.clock.now_unix();
        let memory = self.inner.memory.read().await;
        let entry = memory.get(key)?;
        let freshness = entry.freshness(now, &self.inner.policy)?;
        Some(Cached {
            value: entry.value.clone(),
            freshness,
        })
    }

    /// Drop a key from the cache.
    ///
    /// # Errors
    ///
    /// [`CacheError::Io`] if the on-disk entry could not be removed.
    pub async fn invalidate(&self, key: &SafeKey) -> Result<(), CacheError> {
        self.inner.memory.write().await.remove(key);
        if let Some(disk) = &self.inner.disk {
            disk.remove(key).await?;
        }
        Ok(())
    }
}

impl<T> Cache<T>
where
    T: Clone + Send + Sync + Serialize + DeserializeOwned + 'static,
{
    /// Open a cache persisted under `dir`, taking sole ownership of it.
    ///
    /// Entries already present are loaded, skipping any that no longer decode
    /// or that are already past [`CachePolicy::max_age`].
    ///
    /// # Errors
    ///
    /// [`CacheError::AlreadyOwned`] if another process holds the directory, or
    /// [`CacheError::Io`] if it cannot be created or read.
    pub async fn open(policy: CachePolicy, dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        Self::open_with_clock(policy, dir, Arc::new(SystemClock)).await
    }

    /// [`open`](Self::open) with an injected clock.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open).
    pub async fn open_with_clock(
        policy: CachePolicy,
        dir: impl AsRef<Path>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, CacheError> {
        let disk = crate::disk::DiskStore::open(dir).await?;
        let loaded = disk.load_all::<T>().await?;
        let cache = Self::with_parts(policy, Some(disk), clock);

        let now = cache.inner.clock.now_unix();
        let mut memory = cache.inner.memory.write().await;
        let mut kept = 0_usize;
        let mut expired = 0_usize;
        for (key, entry) in loaded {
            if entry.freshness(now, &policy).is_some() {
                memory.insert(key, entry);
                kept += 1;
            } else {
                expired += 1;
            }
        }
        drop(memory);

        tracing::info!(kept, expired, "opened persisted cache");
        Ok(cache)
    }

    /// Publish a complete value.
    ///
    /// A disk write that fails is logged and swallowed: the value was fetched
    /// successfully, and turning a degraded cache into a failed request would
    /// be the wrong trade. The in-memory copy is still published.
    ///
    /// # Errors
    ///
    /// Never returns an error today; the signature is `Result` so that a future
    /// stricter durability mode does not become a breaking change.
    pub async fn insert_complete(&self, key: &SafeKey, value: T) -> Result<(), CacheError> {
        if !self.inner.policy.is_enabled() {
            return Ok(());
        }

        let entry = StoredEntry {
            cached_at_unix: self.inner.clock.now_unix(),
            value,
        };

        if let Some(disk) = &self.inner.disk
            && let Err(e) = disk.write(key, &entry).await
        {
            tracing::warn!(%key, error = %e, "cache entry not persisted; serving from memory");
        }

        self.inner.memory.write().await.insert(key.clone(), entry);
        Ok(())
    }

    /// Read a value, refreshing it if it is missing or past its TTL.
    ///
    /// Concurrent callers for the same key produce **one** upstream refresh:
    /// the rest wait and take its result. That matters against portals that
    /// answered 502 on ten consecutive attempts — a thundering herd is how a
    /// flaky portal becomes a down one.
    ///
    /// When the refresh fails:
    ///
    /// - a stale-but-complete value inside the grace period is returned, marked
    ///   [`Freshness::Stale`](crate::Freshness::Stale), and the failure logged;
    /// - otherwise the refresh error is returned unchanged, so portal downtime
    ///   surfaces as portal downtime.
    ///
    /// # Errors
    ///
    /// Whatever `refresh` returns, when there is no stale value to fall back
    /// on.
    pub async fn get_or_refresh<F, Fut, E>(&self, key: &SafeKey, refresh: F) -> Result<Cached<T>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>>,
        E: fmt::Display,
    {
        if let Some(hit) = self.get(key).await
            && !hit.freshness.is_stale()
        {
            return Ok(hit);
        }

        // Serialise refreshes per key. Held across the await deliberately —
        // that is the point.
        let gate = {
            let mut in_flight = self.inner.refreshing.lock().await;
            Arc::clone(
                in_flight
                    .entry(key.clone())
                    .or_insert_with(|| Arc::new(Mutex::new(()))),
            )
        };
        let _guard = gate.lock().await;

        // Whoever was ahead of us may have just filled it.
        if let Some(hit) = self.get(key).await
            && !hit.freshness.is_stale()
        {
            return Ok(hit);
        }

        match refresh().await {
            Ok(value) => {
                let _ = self.insert_complete(key, value.clone()).await;
                Ok(Cached {
                    value,
                    freshness: crate::Freshness::Fresh,
                })
            }
            Err(e) => match self.get(key).await {
                Some(stale) => {
                    self.inner.stale_served.fetch_add(1, Ordering::Relaxed);
                    tracing::warn!(
                        %key,
                        error = %e,
                        age_secs = stale.freshness.age().as_secs(),
                        "refresh failed; serving the last complete value"
                    );
                    Ok(stale)
                }
                None => Err(e),
            },
        }
    }
}

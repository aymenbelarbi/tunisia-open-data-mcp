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
    /// How many entries the in-memory map holds.
    ///
    /// Exposed because "does this grow without bound" is a question about a long-running
    /// process that no other accessor could answer, and the answer used to be yes.
    pub async fn entry_count(&self) -> usize {
        self.inner.memory.read().await.len()
    }

    /// How many per-key refresh gates are still held.
    ///
    /// Should be zero whenever no refresh is in flight. It was equal to the number of
    /// distinct keys ever refreshed, because nothing removed from that map at all.
    /// How many refreshes are in flight right now.
    ///
    /// For tests and diagnostics. The herd guard is what makes this interesting: a
    /// hundred callers asking for one cold key produce **one** upstream fetch, so this
    /// stays at one rather than rising with the callers.
    pub async fn in_flight_count(&self) -> usize {
        self.inner.refreshing.lock().await.len()
    }

    /// How many times a stale value has been served because a refresh failed.
    ///
    /// Every one of those answers carried a `Caveat::Stale`; this is the count behind
    /// that caveat, for an operator asking how often a portal is not answering.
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
        // A persisted cache can hold more files than the bound allows -- the bound is new,
        // the directories are not -- and without this the map would start over it and stay
        // there until the first insert. Sweeping here also deletes what the previous run
        // evicted from memory but could not prove it should delete.
        let evicted = cache.evict(&mut memory);
        let over_bound = evicted.len();
        drop(memory);
        cache.forget_on_disk(&evicted).await;

        tracing::info!(kept, expired, over_bound, "opened persisted cache");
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

        let evicted = {
            let mut memory = self.inner.memory.write().await;
            memory.insert(key.clone(), entry);
            self.evict(&mut memory)
        };
        self.forget_on_disk(&evicted).await;
        Ok(())
    }

    /// Drop what can no longer be served, then what is oldest if still over the bound.
    ///
    /// # Nothing used to be removed at all
    ///
    /// The only `remove` was in [`Self::invalidate`], which a runbook calls and nothing
    /// else. An entry past `ttl + max_stale` cannot be served — `freshness` returns `None`
    /// — and it stayed resident anyway, so memory grew with every **distinct** key the
    /// process had ever seen. For `read_tabular_resource` those keys are resource ids and
    /// the values are parsed tables, so a server left running against the national catalog
    /// accumulated megabytes per resource with no ceiling and no way to notice.
    ///
    /// Two passes, in this order, because they cost differently. Expired entries are
    /// garbage by the policy's own definition and go first, for free. Only if the map is
    /// *still* over its bound — a burst of distinct reads inside one TTL, all fresh, all
    /// servable — does anything a caller could still have used get dropped, and then the
    /// oldest goes, because it is the one closest to expiring anyway.
    ///
    /// Called under the write lock the insert already holds, so this adds no locking.
    ///
    /// Returns the keys it dropped, so the caller can delete their files once it has let
    /// the lock go. Deleting them inside would put disk I/O under the write lock on the
    /// insert path; leaving them is worse than untidy, because [`Self::open`] reads every
    /// file back and the map would start its next life over the bound.
    fn evict(&self, memory: &mut HashMap<SafeKey, StoredEntry<T>>) -> Vec<SafeKey> {
        let now = self.inner.clock.now_unix();
        let policy = &self.inner.policy;
        let mut dropped = Vec::new();
        memory.retain(|key, entry| {
            let servable = entry.freshness(now, policy).is_some();
            if !servable {
                dropped.push(key.clone());
            }
            servable
        });

        let max = policy.max_entries();
        if memory.len() <= max {
            return dropped;
        }

        // Oldest first. `sort_unstable_by_key` over the ages rather than a heap: this runs
        // only when the map is over its bound, and the bound is small.
        let mut by_age: Vec<(SafeKey, u64)> = memory
            .iter()
            .map(|(key, entry)| (key.clone(), entry.cached_at_unix))
            .collect();
        by_age.sort_unstable_by_key(|(_, cached_at)| *cached_at);

        let excess = memory.len().saturating_sub(max);
        for (key, _) in by_age.into_iter().take(excess) {
            memory.remove(&key);
            dropped.push(key);
        }
        tracing::debug!(
            evicted = excess,
            remaining = memory.len(),
            "cache over its entry bound; dropped the oldest"
        );
        dropped
    }

    /// Delete the files for keys that are no longer in memory.
    ///
    /// Best-effort and logged, on the same reasoning as the write in
    /// [`Self::insert_complete`]: the value was fetched successfully, and turning a cache
    /// that could not tidy up into a failed request would be the wrong trade.
    async fn forget_on_disk(&self, keys: &[SafeKey]) {
        let Some(disk) = &self.inner.disk else {
            return;
        };
        for key in keys {
            if let Err(e) = disk.remove(key).await {
                tracing::warn!(%key, error = %e, "evicted entry left on disk");
            }
        }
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
        //
        // This is a branch rather than an early return so that the gate release below runs
        // on every path that got past the lock. It was written as `return Ok(hit)`, which
        // leaked the map entry on exactly the path contention takes: of eight callers for
        // one key, one refreshes and seven arrive here, so the entry stayed behind whenever
        // there had ever been a herd -- which is the only situation this map exists for.
        let already_filled = self.get(key).await.filter(|hit| !hit.freshness.is_stale());

        let outcome = if let Some(hit) = already_filled {
            Ok(hit)
        } else {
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
        };

        // # The gate map never shrank
        //
        // `refreshing` exists to serialise refreshes per key, and every key ever refreshed
        // left an `Arc<Mutex<()>>` in it permanently — a second map growing without bound
        // beside the one this fix is mostly about, and this one was not even bounded by
        // what could be served: `invalidate` does not touch it, so nothing could remove an
        // entry once made.
        //
        // Released here, and only when this task is the last holder. The `Arc` count is
        // checked with both the guard and the local clone dropped, so a count of one means
        // the map's own copy: any concurrent refresher waiting on this key still holds a
        // clone, and its entry stays for it to find.
        drop(_guard);
        drop(gate);
        {
            let mut in_flight = self.inner.refreshing.lock().await;
            if in_flight
                .get(key)
                .is_some_and(|gate| Arc::strong_count(gate) == 1)
            {
                in_flight.remove(key);
            }
        }
        outcome
    }
}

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

use crate::budget::ByteBudget;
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
/// # Shared values
///
/// A value is stored once, in an `Arc`, and every hit hands out that `Arc`: reading a
/// cached table costs a reference count, not a copy of the table. Until 2026-12-08 every
/// hit cloned the whole value, so paging through a five-million-cell spreadsheet copied
/// all of it to return fifty rows, on every page (CODE-15).
///
/// # Bounded in bytes, where it matters
///
/// A cache built with a [`ByteBudget`] weighs each value as it is stored and drops the
/// oldest until the total is back under the budget, as well as keeping to the policy's
/// entry count. Every cache keyed on something a caller chooses and holding large
/// values has one.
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
    /// One gate per key in flight, so concurrent misses collapse into one
    /// upstream call. See [`GateHold`].
    refreshing: std::sync::Mutex<Gates>,
    incomplete: AtomicU64,
    stale_served: AtomicU64,
    /// The most the values may weigh together, when there is a ceiling.
    budget: Option<ByteBudget<T>>,
    /// The next entry's place in insertion order. See `StoredEntry::order`.
    order: AtomicU64,
    /// The process's counters, when a server has asked for them to be fed. See
    /// [`Cache::counted_in`].
    metrics: std::sync::OnceLock<Arc<tn_observability::Metrics>>,
    /// Register ids stored with every entry that does not name its own. See
    /// [`Cache::with_terms_refs`].
    terms_refs: std::sync::OnceLock<Vec<String>>,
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
    T: Send + Sync + 'static,
{
    /// Feed this cache's hits, misses, stale answers and discarded partial
    /// refreshes into `metrics`, the process's counters.
    ///
    /// Until 2026-12-08 nothing did: `cache_hits` and `cache_misses` were published
    /// at shutdown and on `/readyz` and were always zero, so the hit ratio an
    /// operator read was empty however well the cache was working (CODE-09). Every
    /// server calls this on every cache it builds; a guard in the conformance suite
    /// fails if one does not.
    ///
    /// Set once: a second call, on this cache or a clone of it, is ignored.
    #[must_use]
    pub fn counted_in(self, metrics: Arc<tn_observability::Metrics>) -> Self {
        let _ = self.inner.metrics.set(metrics);
        self
    }

    /// Store these reuse-conditions register ids with every entry, and hand them back with
    /// every read (#179).
    ///
    /// For a cache that holds one source's values. A cache that mixes sources names the ids
    /// per entry with [`insert_complete_with_terms`](Self::insert_complete_with_terms)
    /// instead. The ids are references to register entries, nothing more.
    ///
    /// Set once: a second call, on this cache or a clone of it, is ignored.
    #[must_use]
    pub fn with_terms_refs(self, refs: Vec<String>) -> Self {
        let _ = self.inner.terms_refs.set(refs);
        self
    }

    /// The counters this cache feeds, if any.
    fn metrics(&self) -> Option<&tn_observability::Metrics> {
        self.inner.metrics.get().map(Arc::as_ref)
    }

    /// A cache that lives only as long as the process.
    #[must_use]
    pub fn in_memory(policy: CachePolicy) -> Self {
        Self::with_parts(policy, None, Arc::new(SystemClock), None)
    }

    /// An in-memory cache whose values may weigh at most `budget` together.
    #[must_use]
    pub fn in_memory_within(policy: CachePolicy, budget: ByteBudget<T>) -> Self {
        Self::with_parts(policy, None, Arc::new(SystemClock), Some(budget))
    }

    /// [`in_memory_within`](Self::in_memory_within) with an injected clock.
    #[must_use]
    pub fn in_memory_within_with_clock(
        policy: CachePolicy,
        budget: ByteBudget<T>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::with_parts(policy, None, clock, Some(budget))
    }

    /// An in-memory cache with an injected clock.
    ///
    /// Lets a test exercise a twelve-hour crawl TTL without either waiting or
    /// shortening the TTL until the test no longer covers the real policy.
    #[must_use]
    pub fn in_memory_with_clock(policy: CachePolicy, clock: Arc<dyn Clock>) -> Self {
        Self::with_parts(policy, None, clock, None)
    }

    fn with_parts(
        policy: CachePolicy,
        disk: Option<crate::disk::DiskStore>,
        clock: Arc<dyn Clock>,
        budget: Option<ByteBudget<T>>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                policy,
                clock,
                memory: RwLock::new(HashMap::new()),
                disk,
                refreshing: std::sync::Mutex::new(HashMap::new()),
                incomplete: AtomicU64::new(0),
                stale_served: AtomicU64::new(0),
                budget,
                order: AtomicU64::new(0),
                metrics: std::sync::OnceLock::new(),
                terms_refs: std::sync::OnceLock::new(),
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

    /// How many entries the in-memory map holds.
    ///
    /// Exposed because "does this grow without bound" is a question about a long-running
    /// process that no other accessor could answer, and the answer used to be yes.
    pub async fn entry_count(&self) -> usize {
        self.inner.memory.read().await.len()
    }

    /// What the values held weigh together against the cache's [`ByteBudget`]; zero for a
    /// cache without one.
    pub async fn held_bytes(&self) -> usize {
        self.inner
            .memory
            .read()
            .await
            .values()
            .fold(0, |total, entry| total.saturating_add(entry.weight))
    }

    /// How many per-key refresh gates are held: how many refreshes are in flight now.
    ///
    /// Should be zero whenever no refresh is in flight. It was equal to the number of
    /// distinct keys ever refreshed, because nothing removed from that map at all.
    ///
    /// For tests and diagnostics. The herd guard is what makes this interesting: a
    /// hundred callers asking for one cold key produce **one** upstream fetch, so this
    /// stays at one rather than rising with the callers.
    pub async fn in_flight_count(&self) -> usize {
        lock_gates(&self.inner.refreshing).len()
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
        if let Some(metrics) = self.metrics() {
            metrics.record_cache_incomplete_refresh();
        }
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
    pub async fn get(&self, key: &SafeKey) -> Option<Cached<Arc<T>>> {
        if !self.inner.policy.is_enabled() {
            return None;
        }
        let now = self.inner.clock.now_unix();
        let memory = self.inner.memory.read().await;
        let entry = memory.get(key)?;
        let freshness = entry.freshness(now, &self.inner.policy)?;
        Some(Cached {
            value: Arc::clone(&entry.value),
            freshness,
            terms_refs: entry.terms_refs.clone(),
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
    T: Send + Sync + Serialize + DeserializeOwned + 'static,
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
        let cache = Self::with_parts(policy, Some(disk), clock, None);

        let now = cache.inner.clock.now_unix();
        let mut memory = cache.inner.memory.write().await;
        let mut kept = 0_usize;
        let mut expired = 0_usize;
        // Numbered oldest first, so the order entries were written in survives the
        // restart: files come back in whatever order the directory lists them.
        let mut loaded = loaded;
        loaded.sort_by_key(|(_, entry)| entry.cached_at_unix);
        for (key, mut entry) in loaded {
            if entry.freshness(now, &policy).is_some() {
                entry.order = cache.next_order();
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
    pub async fn insert_complete(
        &self,
        key: &SafeKey,
        value: impl Into<Arc<T>>,
    ) -> Result<(), CacheError> {
        let refs = self.inner.terms_refs.get().cloned().unwrap_or_default();
        self.insert_complete_with_terms(key, value, refs).await
    }

    /// [`insert_complete`](Self::insert_complete), storing `terms_refs` with this entry
    /// instead of the cache's own (#179).
    ///
    /// # Errors
    ///
    /// As [`insert_complete`](Self::insert_complete): never today.
    pub async fn insert_complete_with_terms(
        &self,
        key: &SafeKey,
        value: impl Into<Arc<T>>,
        terms_refs: Vec<String>,
    ) -> Result<(), CacheError> {
        if !self.inner.policy.is_enabled() {
            return Ok(());
        }
        let value = value.into();
        // Weighed before anything else is read: weighing a large table takes long enough
        // for another insert to start and finish meanwhile.
        let weight = self.weigh(&value).await;

        let mut entry = StoredEntry {
            cached_at_unix: self.inner.clock.now_unix(),
            weight,
            value,
            terms_refs,
            order: 0,
        };

        if let Some(disk) = &self.inner.disk
            && let Err(e) = disk.write(key, &entry).await
        {
            tracing::warn!(%key, error = %e, "cache entry not persisted; serving from memory");
        }

        let evicted = {
            let mut memory = self.inner.memory.write().await;
            // Numbered under the lock, so the order is the order entries reached the map:
            // the entry inserted here is the newest when eviction runs, whatever other
            // inserts did while this one was weighing or writing to disk.
            entry.order = self.next_order();
            memory.insert(key.clone(), entry);
            self.evict(&mut memory)
        };
        self.forget_on_disk(&evicted).await;
        Ok(())
    }

    /// What `value` weighs against the budget, or zero without one.
    ///
    /// On the blocking pool: weighing a parsed table walks every cell, up to five
    /// million of them, which is not work for an async worker.
    async fn weigh(&self, value: &Arc<T>) -> usize {
        let Some(budget) = self.inner.budget else {
            return 0;
        };
        let value = Arc::clone(value);
        match tokio::task::spawn_blocking(move || budget.weigh(&value)).await {
            Ok(weight) => weight,
            Err(join) => std::panic::resume_unwind(if join.is_panic() {
                join.into_panic()
            } else {
                Box::new("weighing a cache value was cancelled: the runtime is shutting down")
            }),
        }
    }

    /// The next place in insertion order.
    fn next_order(&self) -> u64 {
        self.inner.order.fetch_add(1, Ordering::Relaxed)
    }

    /// Drop what can no longer be served, then what is oldest while still over the entry
    /// bound or the byte budget.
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
        let budget = self.inner.budget.map(|budget| budget.max_bytes());
        let mut weight = memory
            .values()
            .fold(0_usize, |total, entry| total.saturating_add(entry.weight));
        let over = |len: usize, weight: usize| {
            len > max || budget.is_some_and(|budget| weight > budget && len > 1)
        };
        if !over(memory.len(), weight) {
            return dropped;
        }

        // Oldest first, in the order entries reached the map: numbered under the write
        // lock, so the entry just inserted is always the newest. Write time is not used:
        // it is whole seconds, and it is read before a value is weighed, so a large table
        // stored after a small one could carry the earlier time (a review finding on
        // CODE-15). `sort_unstable_by_key` rather than a heap: this runs only when the map
        // is over a bound, and the bound is small.
        let mut by_age: Vec<(SafeKey, u64)> = memory
            .iter()
            .map(|(key, entry)| (key.clone(), entry.order))
            .collect();
        by_age.sort_unstable_by_key(|(_, order)| *order);

        let before = memory.len();
        for (key, _) in by_age {
            if !over(memory.len(), weight) {
                break;
            }
            if let Some(gone) = memory.remove(&key) {
                weight = weight.saturating_sub(gone.weight);
                dropped.push(key);
            }
        }
        tracing::debug!(
            evicted = before.saturating_sub(memory.len()),
            remaining = memory.len(),
            weight,
            "cache over its entry or byte bound; dropped the oldest"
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
    /// the rest wait and take its result, a failure included. That matters against
    /// portals that answered 502 on ten consecutive attempts — a thundering herd is how
    /// a flaky portal becomes a down one. Until 2026-12-07 only a success was shared:
    /// each caller queued behind a failing refresh tried the portal again in turn, so
    /// five callers made five attempts against a portal already known to be failing.
    ///
    /// The refresh runs as a task of its own. A caller that is cancelled, or abandoned at
    /// its deadline, stops waiting for it; the refresh goes on, fills the cache, and the
    /// callers queued behind it are answered from there. Run inside the first caller, it
    /// was dropped with that caller, and the next one started it again from nothing.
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
    ///
    /// # Panics
    ///
    /// When `refresh` panics, the panic is resumed here, in the caller, as if the refresh
    /// had run inline: the dispatch layer turns it into a readable error.
    pub async fn get_or_refresh<F, Fut, E>(
        &self,
        key: &SafeKey,
        refresh: F,
    ) -> Result<Cached<Arc<T>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
        E: fmt::Display + Clone + Send + Sync + 'static,
    {
        if let Some(hit) = self.get(key).await
            && !hit.freshness.is_stale()
        {
            // A hit is an answer that did not wait on the portal. Everything below
            // waited on a refresh — its own or another caller's — and is a miss,
            // whether the refresh succeeded or not.
            if let Some(metrics) = self.metrics() {
                metrics.record_cache_hit();
            }
            return Ok(hit);
        }
        if let Some(metrics) = self.metrics() {
            metrics.record_cache_miss();
        }

        // Serialise refreshes per key. The hold releases the key's gate on every path,
        // a dropped future included.
        let hold = GateHold::new(&self.inner, key);
        let seen = hold.gate.ended();
        let guard = Arc::clone(&hold.gate.lock).lock_owned().await;

        // Whoever was ahead of us may have just filled it.
        if let Some(hit) = self.get(key).await.filter(|hit| !hit.freshness.is_stale()) {
            return Ok(hit);
        }
        // Or just failed, while we waited: that failure is our answer too, rather than
        // another attempt at a portal that has just refused.
        if let Some(failure) = hold.gate.failed_since::<E>(seen) {
            drop(guard);
            drop(hold);
            return self.fall_back(key, failure).await;
        }

        let cache = self.clone();
        let task_key = key.clone();
        let task_hold = hold.another();
        let pending = refresh();
        let task = tokio::spawn(async move {
            // Dropped in reverse: the lock first, then the hold, which may then release
            // the key's gate.
            let _hold = task_hold;
            let _guard = guard;
            let result = pending.await.map(Arc::new);
            match &result {
                // The same `Arc` goes into the cache and back to the caller: no copy.
                Ok(value) => {
                    let _ = cache.insert_complete(&task_key, Arc::clone(value)).await;
                    _hold.gate.end(None);
                }
                // Recorded before the lock is released, so every caller queued behind
                // this refresh finds it.
                Err(e) => _hold.gate.end(Some(Arc::new(e.clone()))),
            }
            result
        });
        let result = match task.await {
            Ok(result) => result,
            Err(join) => std::panic::resume_unwind(if join.is_panic() {
                join.into_panic()
            } else {
                Box::new("the cache refresh task was cancelled: the runtime is shutting down")
            }),
        };
        drop(hold);

        match result {
            Ok(value) => Ok(Cached {
                value,
                freshness: crate::Freshness::Fresh {
                    age: std::time::Duration::ZERO,
                },
                terms_refs: self.inner.terms_refs.get().cloned().unwrap_or_default(),
            }),
            Err(e) => self.fall_back(key, e).await,
        }
    }

    /// After a failed refresh: the last complete value inside its grace period, marked
    /// stale, or the failure itself.
    async fn fall_back<E: fmt::Display>(&self, key: &SafeKey, e: E) -> Result<Cached<Arc<T>>, E> {
        match self.get(key).await {
            Some(stale) => {
                self.inner.stale_served.fetch_add(1, Ordering::Relaxed);
                if let Some(metrics) = self.metrics() {
                    metrics.record_cache_stale_served();
                }
                tracing::warn!(
                    %key,
                    error = %e,
                    age_secs = stale.freshness.age().as_secs(),
                    "refresh failed; serving the last complete value"
                );
                Ok(stale)
            }
            None => Err(e),
        }
    }
}

/// A key's refresh gate: the lock that serialises refreshes, and how the last one ended.
struct Flight {
    lock: Arc<Mutex<()>>,
    /// How many refreshes under this gate have ended, and the error of the last, if it
    /// failed. Type-erased because the map is shared by every caller's error type; a
    /// caller only takes a failure of its own type.
    ended: std::sync::Mutex<(u64, Option<Arc<dyn std::any::Any + Send + Sync>>)>,
}

impl Flight {
    fn new() -> Self {
        Self {
            lock: Arc::new(Mutex::new(())),
            ended: std::sync::Mutex::new((0, None)),
        }
    }

    fn state(
        &self,
    ) -> std::sync::MutexGuard<'_, (u64, Option<Arc<dyn std::any::Any + Send + Sync>>)> {
        self.ended
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// How many refreshes have ended so far.
    fn ended(&self) -> u64 {
        self.state().0
    }

    /// Record that a refresh ended, with its error if it failed.
    fn end(&self, failure: Option<Arc<dyn std::any::Any + Send + Sync>>) {
        let mut state = self.state();
        state.0 += 1;
        state.1 = failure;
    }

    /// The failure of a refresh that ended after `seen`, if the last one failed with an
    /// error of this type.
    fn failed_since<E: Clone + 'static>(&self, seen: u64) -> Option<E> {
        let state = self.state();
        if state.0 <= seen {
            return None;
        }
        state.1.as_ref()?.downcast_ref::<E>().cloned()
    }
}

/// One party's interest in a key's refresh gate: a caller waiting for it, or the refresh
/// task holding it.
///
/// # The gate map never shrank, and then shrank only on the happy path
///
/// `refreshing` serialises refreshes per key, and every key ever refreshed left its gate in
/// it permanently, until a release was added after the refresh returned. That release was
/// plain code after an `await`, so a call dropped mid-refresh, cancelled by its client or
/// past its deadline, skipped it and left the entry for ever, one per caller-chosen key.
///
/// The count of holders is kept beside the gate, under the map's lock, and a hold gives
/// its count back in `Drop`, which runs on every path. The entry goes when the last hold
/// does. The count is explicit rather than read off `Arc::strong_count`, which a pending
/// lock future also raises and drops in an order this code does not choose.
struct GateHold<T> {
    inner: Arc<Inner<T>>,
    key: SafeKey,
    gate: Arc<Flight>,
}

impl<T> GateHold<T> {
    fn new(inner: &Arc<Inner<T>>, key: &SafeKey) -> Self {
        let mut gates = lock_gates(&inner.refreshing);
        let (gate, holders) = gates
            .entry(key.clone())
            .or_insert_with(|| (Arc::new(Flight::new()), 0));
        *holders += 1;
        Self {
            inner: Arc::clone(inner),
            key: key.clone(),
            gate: Arc::clone(gate),
        }
    }

    /// A second hold on the same gate, for the refresh task.
    fn another(&self) -> Self {
        let mut gates = lock_gates(&self.inner.refreshing);
        if let Some((_, holders)) = gates.get_mut(&self.key) {
            *holders += 1;
        }
        Self {
            inner: Arc::clone(&self.inner),
            key: self.key.clone(),
            gate: Arc::clone(&self.gate),
        }
    }
}

impl<T> Drop for GateHold<T> {
    fn drop(&mut self) {
        let mut gates = lock_gates(&self.inner.refreshing);
        let last = gates.get_mut(&self.key).is_some_and(|(_, holders)| {
            *holders = holders.saturating_sub(1);
            *holders == 0
        });
        if last {
            gates.remove(&self.key);
        }
    }
}

/// The gate map's lock. Never held across an `await`, and a panic while it is held leaves
/// counts that are still right, so a poisoned lock is used as it is.
fn lock_gates(gates: &std::sync::Mutex<Gates>) -> std::sync::MutexGuard<'_, Gates> {
    gates
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Each key with a refresh in flight or wanted: its gate, and how many hold it.
type Gates = HashMap<SafeKey, (Arc<Flight>, usize)>;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::Flight;

    /// The rule `failed_since` exists for, checked directly. The integration tests cannot
    /// reach the case that needs the `seen` comparison — a caller arriving after a
    /// failure while queued callers still hold the gate — because the gate is gone by the
    /// time a test can start one (found by review, 2026-12-08).
    #[test]
    fn a_failure_is_shared_only_with_callers_that_were_waiting_when_it_ended() {
        let flight = Flight::new();
        let waiting = flight.ended();
        flight.end(Some(Arc::new("refused".to_owned())));
        let late = flight.ended();

        assert_eq!(
            flight.failed_since::<String>(waiting),
            Some("refused".to_owned())
        );
        assert_eq!(
            flight.failed_since::<String>(late),
            None,
            "a caller that arrived after the failure must try the portal again"
        );

        flight.end(None);
        assert_eq!(
            flight.failed_since::<String>(waiting),
            None,
            "a success since then is not a failure to share"
        );

        flight.end(Some(Arc::new(7_u32)));
        assert_eq!(
            flight.failed_since::<String>(waiting),
            None,
            "an error of another caller's type is not this caller's answer"
        );
    }
}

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
use tn_observability::{Trip, route::note_trip};
use tokio::sync::{Mutex, RwLock};

use crate::budget::ByteBudget;
use crate::clock::{Clock, SystemClock};
use crate::entry::{Cached, StoredEntry};
use crate::error::CacheError;
use crate::policy::CachePolicy;

/// How long a caller that holds an expired-but-usable value waits for its refresh before it
/// is handed that value, labelled with its age: 20 seconds (ADR-0010, ADR-0012).
///
/// The refresh is not stopped: it goes on under its own budget (one upstream request is
/// bounded at 270 seconds by `tn_http::TOTAL_BUDGET`) and fills the cache. A caller with
/// no value to fall back on has no deadline of its own; the refresh's budget bounds it.
pub const STALE_REFRESH_DEADLINE: std::time::Duration = std::time::Duration::from_secs(20);

/// How long a refresh that every caller has abandoned (cancelled, not timed out) is left
/// running before it is stopped: 20 seconds, so a refresh about to finish still fills the
/// cache for the next caller, and one nobody waits for stops holding the key's lock.
pub const ABANDONED_REFRESH_BOUND: std::time::Duration = std::time::Duration::from_secs(20);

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
    /// Held while a file is written or deleted, so disk changes happen one at a time and
    /// each can check memory first: a newer value is never replaced on disk by an older
    /// one, and a re-inserted key's file is not deleted by an eviction that came before
    /// it (#280). Taken before the memory lock, never after.
    disk_changes: tokio::sync::Mutex<()>,
    /// Terminal failures remembered for the policy's negative window, by key (#167).
    negatives: std::sync::Mutex<HashMap<SafeKey, Negative>>,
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

    /// The counters this cache feeds, as a handle a refresh can carry: for the one that
    /// finds drift while it reads and must count it where the server's other counters are.
    #[must_use]
    pub fn counters(&self) -> Option<Arc<tn_observability::Metrics>> {
        self.inner.metrics.get().cloned()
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
                disk_changes: tokio::sync::Mutex::new(()),
                negatives: std::sync::Mutex::new(HashMap::new()),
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
    ///
    /// What was noted when the value was fetched is noted again for the answer being built:
    /// its route, and whether the connection was encrypted ([`tn_observability::route`]).
    pub async fn get(&self, key: &SafeKey) -> Option<Cached<Arc<T>>> {
        let (hit, trip) = self.look_up(key).await?;
        note_trip(&trip);
        Some(hit)
    }

    /// [`get`](Self::get) without noting anything: the value may yet be replaced by a
    /// refresh, which has a route of its own.
    async fn look_up(&self, key: &SafeKey) -> Option<(Cached<Arc<T>>, Trip)> {
        if !self.inner.policy.is_enabled() {
            return None;
        }
        let now = self.inner.clock.now_unix();
        let memory = self.inner.memory.read().await;
        let entry = memory.get(key)?;
        let freshness = entry.freshness(now, &self.inner.policy)?;
        let hit = Cached {
            value: Arc::clone(&entry.value),
            freshness,
            terms_refs: entry.terms_refs.clone(),
        };
        Some((hit, entry.trip.clone()))
    }

    /// Drop a key from the cache.
    ///
    /// # Errors
    ///
    /// [`CacheError::Io`] if the on-disk entry could not be removed.
    pub async fn invalidate(&self, key: &SafeKey) -> Result<(), CacheError> {
        self.inner
            .negatives
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(key);
        let _changing = self.inner.disk_changes.lock().await;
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
        let crate::disk::Loaded {
            entries: loaded,
            other_version,
        } = disk.load_all::<T>().await?;
        let cache = Self::with_parts(policy, Some(disk), clock, None);

        let now = cache.inner.clock.now_unix();
        let mut memory = cache.inner.memory.write().await;
        let mut kept = 0_usize;
        let mut expired = 0_usize;
        let mut expired_keys = Vec::new();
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
                // Only when the clock says something: at zero (a pre-epoch clock) nothing
                // is servable, but that is the clock's fault and the files are kept (#286).
                if crate::entry::clock_is_known(now) {
                    expired_keys.push(key);
                }
            }
        }
        // A persisted cache can hold more files than the bound allows -- the bound is new,
        // the directories are not -- and without this the map would start over it and stay
        // there until the first insert. Sweeping here also deletes what the previous run
        // evicted from memory but could not prove it should delete.
        let mut evicted = cache.evict(&mut memory);
        let over_bound = evicted.len();
        drop(memory);
        // The files of entries too old to serve go too: they were read and decoded again
        // at every start and would never have been deleted (#286).
        evicted.extend(expired_keys);
        cache.forget_on_disk(&evicted).await;

        tracing::info!(
            kept,
            expired,
            over_bound,
            other_version,
            "opened persisted cache"
        );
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
        let Some(persisted) = self.publish(key, value, terms_refs, Trip::default()).await else {
            return Ok(());
        };
        self.persist(key, persisted).await;
        Ok(())
    }

    /// Put a complete value in memory, where callers see it at once, and return what is
    /// still to be written to disk (`None` when the cache is not persisted).
    ///
    /// Memory first and disk after (#151): a refresh's waiters used to be answered only
    /// once the entry had been serialised, written, synced and renamed.
    async fn publish(
        &self,
        key: &SafeKey,
        value: Arc<T>,
        terms_refs: Vec<String>,
        trip: Trip,
    ) -> Option<StoredEntry<T>> {
        // Weighed before anything else is read: weighing a large table takes long enough
        // for another insert to start and finish meanwhile.
        let weight = self.weigh(&value).await;

        let mut entry = StoredEntry {
            format_version: crate::entry::FORMAT_VERSION,
            cached_at_unix: self.inner.clock.now_unix(),
            weight,
            value,
            terms_refs,
            trip,
            order: 0,
        };
        let mut persisted = self.inner.disk.as_ref().map(|_| StoredEntry {
            format_version: crate::entry::FORMAT_VERSION,
            cached_at_unix: entry.cached_at_unix,
            weight: 0,
            value: Arc::clone(&entry.value),
            terms_refs: entry.terms_refs.clone(),
            trip: entry.trip.clone(),
            order: 0,
        });

        let evicted = {
            let mut memory = self.inner.memory.write().await;
            // Numbered under the lock, so the order is the order entries reached the map:
            // the entry inserted here is the newest when eviction runs, whatever other
            // inserts did while this one was weighing.
            entry.order = self.next_order();
            // The copy to be written carries the same place, so `persist` can tell whether
            // it is still the entry in memory (#280).
            if let Some(persisted) = &mut persisted {
                persisted.order = entry.order;
            }
            memory.insert(key.clone(), entry);
            self.evict(&mut memory)
        };
        self.forget_on_disk(&evicted).await;
        persisted
    }

    /// Write a published entry to disk. A failure is logged and swallowed: the value is
    /// already served from memory.
    async fn persist(&self, key: &SafeKey, entry: StoredEntry<T>) {
        let Some(disk) = &self.inner.disk else {
            return;
        };
        let _changing = self.inner.disk_changes.lock().await;
        // Only the entry memory still holds is written. One replaced or evicted while this
        // waited is older than what is there now, or gone: writing it would leave disk with
        // an older value than memory, or a file nothing owns (#280). The newer entry's own
        // write follows, and eviction removed the file of one that is gone.
        let current = self
            .inner
            .memory
            .read()
            .await
            .get(key)
            .is_some_and(|held| held.order == entry.order);
        if !current {
            return;
        }
        if let Err(e) = disk.write(key, entry).await {
            tracing::warn!(%key, error = %e, "cache entry not persisted; serving from memory");
        }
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
        // A clock reading of zero makes every entry unservable, which is the clock's fault:
        // nothing is dropped for it, so no file is deleted either (#286).
        let clock_known = crate::entry::clock_is_known(now);
        memory.retain(|key, entry| {
            let servable = !clock_known || entry.freshness(now, policy).is_some();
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
        let _changing = self.inner.disk_changes.lock().await;
        for key in keys {
            // Re-inserted since it was dropped: its file belongs to the new entry, which is
            // written, or about to be, under this same lock (#280).
            if self.inner.memory.read().await.contains_key(key) {
                continue;
            }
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
        self.refreshing_with(key, refresh, None).await
    }

    /// [`get_or_refresh`](Self::get_or_refresh) that also remembers a failure `terminal`
    /// calls terminal, for the policy's negative window (#167).
    ///
    /// A failure that will repeat for the same key, such as a file over the size limit, a
    /// parse over its budget or a format nothing reads, is kept with the key's cache entry
    /// bound, and calls within the window get the same error without a download or a
    /// parse. A transient failure, which `terminal` must refuse, is never kept: the next
    /// call asks the portal again. After the window the next call refreshes. A value that
    /// is cached, fresh or stale, is served as before; the remembered failure is read only
    /// when a refresh would otherwise start. A policy without a window remembers nothing.
    ///
    /// # Errors
    ///
    /// As [`get_or_refresh`](Self::get_or_refresh), with the remembered failure in place of
    /// a refresh.
    pub async fn get_or_refresh_remembering<F, Fut, E>(
        &self,
        key: &SafeKey,
        refresh: F,
        terminal: fn(&E) -> bool,
    ) -> Result<Cached<Arc<T>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
        E: fmt::Display + Clone + Send + Sync + 'static,
    {
        self.refreshing_with(key, refresh, Some(terminal)).await
    }

    async fn refreshing_with<F, Fut, E>(
        &self,
        key: &SafeKey,
        refresh: F,
        terminal: Option<fn(&E) -> bool>,
    ) -> Result<Cached<Arc<T>>, E>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
        E: fmt::Display + Clone + Send + Sync + 'static,
    {
        let first = match self.look_up(key).await {
            Some((hit, trip)) if !hit.freshness.is_stale() => {
                // A hit is an answer that did not wait on the portal. Everything below
                // waited on a refresh — its own or another caller's — and is a miss,
                // whether the refresh succeeded or not.
                if let Some(metrics) = self.metrics() {
                    metrics.record_cache_hit();
                }
                note_trip(&trip);
                return Ok(hit);
            }
            stale => stale,
        };
        // Before the key's lock is taken: a failure that will repeat is answered without
        // queueing behind anything, a stale value being preferred as for any failure.
        if terminal.is_some()
            && let Some(failure) = self.remembered::<E>(key)
        {
            return self.fall_back(key, failure).await;
        }
        if let Some(metrics) = self.metrics() {
            metrics.record_cache_miss();
        }

        // A caller holding an expired-but-usable value waits for the refresh only until
        // this deadline, then takes that value, labelled stale. One with nothing to fall
        // back on waits for the refresh itself, which the HTTP client's time budget bounds.
        let patience =
            first.map(|stale| (tokio::time::Instant::now() + STALE_REFRESH_DEADLINE, stale));

        // Serialise refreshes per key. The hold releases the key's gate on every path,
        // a dropped future included.
        let hold = GateHold::new(&self.inner, key);
        // This caller's interest in the refresh: when the last one is cancelled, the
        // refresh is stopped after `ABANDONED_REFRESH_BOUND`.
        let interest = Interest::new(&hold.gate);
        let seen = hold.gate.ended();
        let lock = Arc::clone(&hold.gate.lock).lock_owned();
        let guard = match patience {
            Some((deadline, _)) => match tokio::time::timeout_at(deadline, lock).await {
                Ok(guard) => guard,
                Err(_) => {
                    if let Some(served) = self.serve_stale_at_deadline(key, &interest).await {
                        return Ok(served);
                    }
                    // Aged out of its grace while it waited: nothing to hand over, so
                    // this caller waits for the refresh like one that never had a value.
                    Arc::clone(&hold.gate.lock).lock_owned().await
                }
            },
            None => lock.await,
        };

        // Whoever was ahead of us may have just filled it.
        if let Some((hit, trip)) = self
            .look_up(key)
            .await
            .filter(|(hit, _)| !hit.freshness.is_stale())
        {
            note_trip(&trip);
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
        // The refresh runs on a task of its own, where nothing it notes would reach the
        // caller: it is collected there, kept with the value, and noted here.
        let pending = tn_observability::route::collect(refresh());
        let mut task = tokio::spawn(async move {
            // Dropped in reverse: the lock first, then the hold, which may then release
            // the key's gate.
            let _hold = task_hold;
            let _guard = guard;
            let abandoned = _hold.gate.abandoned(ABANDONED_REFRESH_BOUND);
            tokio::pin!(pending, abandoned);
            let (result, trip) = tokio::select! {
                (result, trip) = &mut pending => (result.map(Arc::new), trip),
                () = &mut abandoned => {
                    tracing::warn!(key = %task_key, "every caller gave up on this refresh; stopping it");
                    _hold.gate.end(None);
                    return None;
                }
            };
            match &result {
                // The same `Arc` goes into the cache and back to the caller: no copy.
                Ok(value) => {
                    // In memory first: the callers waiting on this refresh are answered
                    // as soon as the value is published, and the disk write follows
                    // without them (#151).
                    let persisted = if cache.inner.policy.is_enabled() {
                        cache
                            .publish(
                                &task_key,
                                Arc::clone(value),
                                cache.default_terms_refs(),
                                trip.clone(),
                            )
                            .await
                    } else {
                        None
                    };
                    _hold.gate.end(None);
                    if let Some(persisted) = persisted {
                        tokio::spawn(async move { cache.persist(&task_key, persisted).await });
                    }
                }
                // Recorded before the lock is released, so every caller queued behind
                // this refresh finds it.
                Err(e) => {
                    if let Some(terminal) = terminal
                        && terminal(e)
                    {
                        cache.remember(&task_key, e.clone()).await;
                    }
                    _hold.gate.end(Some(Arc::new(e.clone())));
                }
            }
            Some((result, trip))
        });
        let joined = match patience {
            // Dropping the join handle at the deadline detaches the refresh: it goes on
            // and fills the cache for the next caller.
            Some((deadline, _)) => match tokio::time::timeout_at(deadline, &mut task).await {
                Ok(joined) => joined,
                Err(_) => match self.serve_stale_at_deadline(key, &interest).await {
                    Some(served) => return Ok(served),
                    None => task.await,
                },
            },
            None => task.await,
        };
        let (result, trip) = match joined {
            Ok(Some(refreshed)) => refreshed,
            // Not reachable while this caller waits: its interest keeps the refresh alive.
            Ok(None) => std::panic::resume_unwind(Box::new(
                "the cache refresh was stopped while a caller was still waiting",
            )),
            Err(join) => std::panic::resume_unwind(if join.is_panic() {
                join.into_panic()
            } else {
                Box::new("the cache refresh task was cancelled: the runtime is shutting down")
            }),
        };
        drop(hold);

        match result {
            Ok(value) => {
                note_trip(&trip);
                Ok(Cached {
                    value,
                    freshness: crate::Freshness::Fresh {
                        age: std::time::Duration::ZERO,
                    },
                    terms_refs: self.inner.terms_refs.get().cloned().unwrap_or_default(),
                })
            }
            Err(e) => self.fall_back(key, e).await,
        }
    }

    /// The caller's deadline passed with a refresh still running: hand it the value it
    /// holds, labelled stale, and leave the refresh to finish and fill the cache.
    async fn serve_stale_at_deadline(
        &self,
        key: &SafeKey,
        interest: &Interest,
    ) -> Option<Cached<Arc<T>>> {
        // The refresh was started for this caller or for one before it; either way it is
        // not abandoned, because a caller got its answer and the cache will be filled.
        interest.keep_refresh_running();
        // Read again: the refresh may have published in the instant since, and an entry
        // that aged out of its grace meanwhile must not be served, so it is `None` and the
        // caller goes on waiting.
        let stale = self.get(key).await?;
        if stale.freshness.is_stale() {
            self.inner.stale_served.fetch_add(1, Ordering::Relaxed);
            if let Some(metrics) = self.metrics() {
                metrics.record_cache_stale_served();
            }
            tracing::warn!(
                %key,
                age_secs = stale.freshness.age().as_secs(),
                deadline_secs = STALE_REFRESH_DEADLINE.as_secs(),
                "refresh still running at its deadline; serving the last complete value"
            );
        }
        Some(stale)
    }

    fn lock_negatives(&self) -> std::sync::MutexGuard<'_, HashMap<SafeKey, Negative>> {
        self.inner
            .negatives
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The failure remembered for `key`, if one is within its window and is an `E`.
    fn remembered<E: Clone + 'static>(&self, key: &SafeKey) -> Option<E> {
        let now = self.inner.clock.now_unix();
        let mut negatives = self.lock_negatives();
        match negatives.get(key) {
            Some(negative) if negative.expires_unix > now => {
                negative.error.downcast_ref::<E>().cloned()
            }
            Some(_) => {
                negatives.remove(key);
                None
            }
            None => None,
        }
    }

    /// Remember a terminal failure for the policy's window.
    ///
    /// Bounded with the values: expired failures go first, then the oldest, so that values
    /// and failures together stay within [`CachePolicy::max_entries`]. When the values
    /// alone fill the bound, nothing is remembered.
    async fn remember<E: Send + Sync + 'static>(&self, key: &SafeKey, error: E) {
        let policy = &self.inner.policy;
        let window = policy.negative_window();
        if window.is_zero() || !policy.is_enabled() {
            return;
        }
        let values = self.inner.memory.read().await.len();
        let now = self.inner.clock.now_unix();
        let mut negatives = self.lock_negatives();
        negatives.retain(|_, negative| negative.expires_unix > now);
        negatives.remove(key);
        while !negatives.is_empty() && values + negatives.len() >= policy.max_entries() {
            let oldest = negatives
                .iter()
                .min_by_key(|(_, negative)| negative.order)
                .map(|(key, _)| key.clone());
            match oldest {
                Some(oldest) => negatives.remove(&oldest),
                None => break,
            };
        }
        if values + negatives.len() >= policy.max_entries() {
            return;
        }
        negatives.insert(
            key.clone(),
            Negative {
                expires_unix: now.saturating_add(window.as_secs().max(1)),
                order: self.next_order(),
                error: Arc::new(error),
            },
        );
    }

    /// How many terminal failures are being remembered.
    #[must_use]
    pub fn remembered_failures(&self) -> usize {
        let now = self.inner.clock.now_unix();
        self.lock_negatives()
            .values()
            .filter(|negative| negative.expires_unix > now)
            .count()
    }

    /// The register ids a refreshed value is stored with unless it names its own.
    fn default_terms_refs(&self) -> Vec<String> {
        self.inner.terms_refs.get().cloned().unwrap_or_default()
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
    /// Who is waiting on the refresh, and whether it must outlive them. See [`Interest`].
    interest: std::sync::Mutex<Wanted>,
    /// Woken when `interest` changes.
    changed: tokio::sync::Notify,
    /// How many refreshes under this gate have ended, and the error of the last, if it
    /// failed. Type-erased because the map is shared by every caller's error type; a
    /// caller only takes a failure of its own type.
    ended: std::sync::Mutex<(u64, Option<Arc<dyn std::any::Any + Send + Sync>>)>,
}

impl Flight {
    fn new() -> Self {
        Self {
            lock: Arc::new(Mutex::new(())),
            interest: std::sync::Mutex::new(Wanted::default()),
            changed: tokio::sync::Notify::new(),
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
        {
            let mut state = self.state();
            state.0 += 1;
            state.1 = failure;
        }
        // The next refresh starts from what its own callers want.
        self.wanted().keep = false;
    }

    fn wanted(&self) -> std::sync::MutexGuard<'_, Wanted> {
        self.interest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Resolves once nobody has wanted the refresh for `bound`: every caller that waited
    /// for it was cancelled, none was answered from a stale value at its deadline, and no
    /// new one arrived meanwhile.
    async fn abandoned(&self, bound: std::time::Duration) {
        loop {
            // Created before the check, so a change between the two is not missed.
            let changed = self.changed.notified();
            if !self.wanted().is_wanted() {
                let again = self.changed.notified();
                tokio::select! {
                    () = tokio::time::sleep(bound) => {
                        if !self.wanted().is_wanted() {
                            return;
                        }
                    }
                    () = again => {}
                }
            } else {
                changed.await;
            }
        }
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

/// A terminal failure kept for a while, so the next call does not repeat the work (#167).
struct Negative {
    expires_unix: u64,
    /// Its place in insertion order, for dropping the oldest.
    order: u64,
    error: Arc<dyn std::any::Any + Send + Sync>,
}

/// The callers waiting on a key's refresh.
#[derive(Default)]
struct Wanted {
    /// Callers that have not yet been answered or cancelled.
    callers: usize,
    /// A caller was answered from its stale value at the deadline and left the refresh to
    /// fill the cache: it is wanted until it ends.
    keep: bool,
}

impl Wanted {
    fn is_wanted(&self) -> bool {
        self.callers > 0 || self.keep
    }
}

/// One caller's interest in the refresh of its key.
///
/// Counted from the caller's arrival to its return, and given back in `Drop`, which runs
/// when the caller is cancelled too. When the count reaches zero with nobody asking for
/// the refresh to go on, the refresh is stopped after [`ABANDONED_REFRESH_BOUND`]
/// (#151). A caller answered at its deadline with a stale value marks the refresh as
/// wanted instead, so that it fills the cache.
struct Interest {
    gate: Arc<Flight>,
}

impl Interest {
    fn new(gate: &Arc<Flight>) -> Self {
        gate.wanted().callers += 1;
        gate.changed.notify_waiters();
        Self {
            gate: Arc::clone(gate),
        }
    }

    fn keep_refresh_running(&self) {
        self.gate.wanted().keep = true;
        self.gate.changed.notify_waiters();
    }
}

impl Drop for Interest {
    fn drop(&mut self) {
        {
            let mut wanted = self.gate.wanted();
            wanted.callers = wanted.callers.saturating_sub(1);
        }
        self.gate.changed.notify_waiters();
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
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::{Cache, Flight, Trip};
    use crate::CachePolicy;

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

    /// A refresh publishes to memory before the disk write finishes (#151): the callers
    /// waiting on it are answered while the write is still going.
    #[tokio::test(start_paused = true)]
    async fn a_refresh_is_visible_in_memory_before_the_disk_write_completes() {
        let dir = std::env::temp_dir().join(format!("tn-cache-publish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache: Cache<u32> = Cache::open(
            CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600)),
            &dir,
        )
        .await
        .expect("open");
        let key = tn_mcp_security::validate::cache_key("publish-first").expect("key");
        // Keeps the disk write from finishing.
        let pause = Arc::clone(&cache.inner.disk.as_ref().expect("disk").pause);
        let held = pause.acquire().await.expect("permit");

        let answered = cache
            .get_or_refresh(&key, || async { Ok::<u32, String>(5) })
            .await
            .expect("answered");

        assert_eq!(*answered.value, 5);
        assert_eq!(*cache.get(&key).await.expect("in memory").value, 5);
        assert!(
            !dir.join(format!("{key}.json")).exists(),
            "the write was still held back"
        );

        drop(held);
        for _ in 0..50 {
            if dir.join(format!("{key}.json")).exists() {
                break;
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(dir.join(format!("{key}.json")).exists(), "persisted after");
        drop(cache);
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// Two inserts of one key whose disk writes run in the wrong order leave the newer
    /// value on disk (#280).
    #[tokio::test]
    async fn a_late_write_of_an_older_value_does_not_replace_a_newer_one() {
        let dir = std::env::temp_dir().join(format!("tn-cache-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let policy = CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600));
        let cache: Cache<u32> = Cache::open(policy, &dir).await.expect("open");
        let key = tn_mcp_security::validate::cache_key("ordered").expect("key");

        let older = cache
            .publish(&key, Arc::new(1), Vec::new(), Trip::default())
            .await
            .expect("persisted");
        let newer = cache
            .publish(&key, Arc::new(2), Vec::new(), Trip::default())
            .await
            .expect("persisted");
        cache.persist(&key, newer).await;
        cache.persist(&key, older).await;
        drop(cache);

        let reopened: Cache<u32> = Cache::open(policy, &dir).await.expect("reopen");
        assert_eq!(*reopened.get(&key).await.expect("kept").value, 2);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An eviction whose file deletion runs after the key was inserted again does not
    /// delete the new entry's file, and the evicted entry's late write does not bring its
    /// file back (#280).
    #[tokio::test]
    async fn a_late_eviction_does_not_delete_a_reinserted_keys_file() {
        let dir = std::env::temp_dir().join(format!("tn-cache-evict-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let policy =
            CachePolicy::new(Duration::from_secs(60), Duration::from_secs(600)).with_max_entries(1);
        let cache: Cache<u32> = Cache::open(policy, &dir).await.expect("open");
        let x = tn_mcp_security::validate::cache_key("x-key").expect("key");
        let y = tn_mcp_security::validate::cache_key("y-key").expect("key");

        // x is written, then y evicts it, then x is inserted again (evicting y).
        let first_x = cache
            .publish(&x, Arc::new(1), Vec::new(), Trip::default())
            .await
            .expect("persisted");
        let y_entry = cache
            .publish(&y, Arc::new(5), Vec::new(), Trip::default())
            .await
            .expect("persisted");
        let second_x = cache
            .publish(&x, Arc::new(2), Vec::new(), Trip::default())
            .await
            .expect("persisted");
        cache.persist(&x, second_x).await;
        // The delayed work of the earlier operations, in the worst order.
        cache.forget_on_disk(std::slice::from_ref(&x)).await;
        cache.persist(&x, first_x).await;
        cache.persist(&y, y_entry).await;
        assert!(
            dir.join("x-key.json").exists(),
            "the re-inserted key's file survives"
        );
        assert!(
            !dir.join("y-key.json").exists(),
            "an evicted entry is not written back"
        );
        drop(cache);

        let reopened: Cache<u32> = Cache::open(policy, &dir).await.expect("reopen");
        assert_eq!(*reopened.get(&x).await.expect("kept").value, 2);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

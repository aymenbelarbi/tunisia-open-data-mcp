//! Memory and disk caching with explicit ownership.
//!
//! **Every stateful cache has exactly one owner.** Two processes sharing a
//! cache directory is a configuration error, not a supported deployment mode,
//! so [`Cache::open`] takes a lock and a second opener gets
//! [`CacheError::AlreadyOwned`] rather than a corrupted index.
//!
//! Metadata outlives rows: catalog metadata is stable over hours, while
//! agridata publishes station readings that change hourly. INS observations are
//! never cached beyond a short deduplication window — portal downtime must fail
//! clearly rather than silently serving stale statistics. The table lives in
//! [`policy::presets`], mirroring `docs/06-runbooks/cache-refresh.md`.
//!
//! # Stale is a state; partial is not
//!
//! Serving a **stale but complete** cache during a refresh is acceptable.
//! Serving a **partial** one is not.
//!
//! Both halves are enforced by the API rather than by convention:
//!
//! - [`Cache::insert_complete`] is the only way to publish a value. There is no
//!   method that stores a partial one, so no caller can serve one by mistake.
//!   A producer that stopped early calls [`Cache::record_incomplete`], which
//!   logs and counts and leaves the previous complete value in place.
//! - [`Cache::get`] hands back a [`Cached`] carrying [`Freshness`] alongside the
//!   value, so "how old is this" cannot be skipped on the way to the data.
//! - A value past [`CachePolicy::max_age`] is not returned at all, which is why
//!   [`Freshness`] has no `Expired` variant to describe.
//!
//! # Example
//!
//! ```no_run
//! use tn_cache::{Cache, policy::presets};
//! use tn_mcp_security::validate;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let cache: Cache<Vec<String>> =
//!     Cache::open(presets::crawl_index(), "/var/cache/tn-mcp/catalog").await?;
//! let key = validate::cache_key("data-gov-tn-datasets")?;
//!
//! // The error is shared with every caller waiting on this refresh, so it must be
//! // `Clone`; an `Arc` makes any error so.
//! let hit = cache
//!     .get_or_refresh(&key, || async {
//!         fetch_dataset_names().await.map_err(std::sync::Arc::new)
//!     })
//!     .await?;
//!
//! if hit.freshness.is_stale() {
//!     // Tell the caller. `tn-mcp-common` turns this into `Caveat::Stale`.
//! }
//! # Ok(())
//! # }
//! # async fn fetch_dataset_names() -> Result<Vec<String>, std::io::Error> { todo!() }
//! ```

mod budget;
mod cache;
mod clock;
mod disk;
mod entry;
mod error;
pub mod policy;
mod private;

pub use budget::ByteBudget;
pub use cache::{ABANDONED_REFRESH_BOUND, Cache, STALE_REFRESH_DEADLINE};
pub use clock::{Clock, ManualClock, SystemClock};
pub use entry::{Cached, Freshness};
pub use error::CacheError;
pub use policy::CachePolicy;

//! Memory and disk caching with explicit ownership.
//!
//! **Every stateful cache has exactly one owner.** Two processes sharing a
//! cache directory is a configuration error, not a supported deployment mode.
//!
//! Metadata outlives rows: catalog metadata is stable over hours, while
//! agridata publishes station readings that change hourly. INS observations are
//! never cached beyond a short deduplication window — portal downtime must fail
//! clearly rather than silently serving stale statistics.
//!
//! Serving a **stale but complete** cache during a refresh is acceptable.
//! Serving a **partial** one is not.

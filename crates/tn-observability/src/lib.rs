//! Structured logging, metrics and drift detection.
//!
//! Beyond the usual per-tool latency and error counters, this crate exists to
//! surface **portal drift**, which is this project's characteristic failure
//! mode: five of nine documented endpoints had already drifted or died before a
//! line of code was written.
//!
//! Alertable signals:
//!
//! - a portal's detected CKAN capabilities changed between startups
//! - a mapped `resource_id` no longer resolves
//! - a resource stopped being `datastore_active`
//! - a scraper's selectors matched zero elements on a previously populated page
//! - the pinned TLS intermediate expired, or stopped being necessary
//!
//! Each is a silent-wrong-answer risk rather than a crash — exactly the class
//! of failure that metrics, not exceptions, have to catch.

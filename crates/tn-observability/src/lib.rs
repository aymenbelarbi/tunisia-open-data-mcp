//! Structured logging, metrics and drift detection.
//!
//! Beyond the usual per-tool latency and error counters, this crate exists to
//! surface **portal drift**, which is this project's characteristic failure
//! mode: five of nine documented endpoints had already drifted or died before a
//! line of code was written.
//!
//! Alertable signals ([`drift::DriftSignal`]):
//!
//! - a portal's detected CKAN capabilities changed between startups
//! - a mapped `resource_id` no longer resolves
//! - a resource stopped being `datastore_active`
//! - a scraper's selectors matched zero elements on a previously populated page
//! - the pinned TLS intermediate is expiring, or has expired (emitted by `tn-mcp-remote`)
//!
//! Each is a silent-wrong-answer risk rather than a crash — exactly the class
//! of failure that metrics, not exceptions, have to catch.
//!
//! # Shape
//!
//! - [`logging`] — one subscriber setup for every binary, always on stderr,
//!   because stdout carries the JSON-RPC stream.
//! - [`correlation`] — [`CallId`], so two concurrent tool calls do not
//!   interleave into one unreadable log.
//! - [`metrics`] — per-tool counts and latency, plus cache and retry counters,
//!   snapshot-able into anything.
//! - [`drift`] — the signals above, and the [`Baseline`] that makes
//!   "changed since last startup" answerable.
//! - [`route`] — whether an answer's data came directly, through the operator's relay or
//!   from a dated copy.
//!
//! # One dependency inside the workspace, deliberately
//!
//! This crate depends on one other crate in the workspace: `tn-mcp-security`,
//! for the single definition of hidden formatting characters that the human
//! log format escapes. That crate depends on nothing here. Servers call *into*
//! this crate; it calls into nothing that could call back. That keeps it
//! usable from `tn-http` and `tn-cache` — the two places retries and cache
//! outcomes are actually known — without creating a cycle.
//!
//! # Example
//!
//! ```
//! use std::time::Duration;
//! use tn_observability::{CallId, Metrics, Outcome};
//!
//! let metrics = Metrics::new();
//! let call = CallId::next();
//! let started = std::time::Instant::now();
//!
//! // ... the tool runs ...
//!
//! metrics.record_call("list_portals", true, Outcome::Ok, started.elapsed());
//! let snapshot = metrics.snapshot();
//! assert_eq!(snapshot.tools["list_portals"].ok, 1);
//! # let _ = (call, Duration::from_secs(0));
//! ```

pub mod admission;
pub mod correlation;
pub mod drift;
pub mod logging;
pub mod metrics;
pub mod parse_slots;
pub mod route;
pub mod stage;

pub use admission::{AdmissionGauges, PROCESS_ADMISSION};
pub use correlation::{CallId, boot_id, log_safe, tool_call_span};
pub use drift::{Baseline, BaselineError, DriftSignal};
pub use logging::{
    LogFormat, RMCP_CEILING, init, init_with, log_startup, untrusted_payloads_allowed,
};
pub use metrics::{InFlightGuard, LatencyBucket, Metrics, MetricsSnapshot, Outcome, ToolStats};
pub use parse_slots::{PROCESS_PARSE_SLOTS, ParseSlotGauges};
pub use route::{Route, Trip};
pub use stage::{Stage, stage, stage_in, staged};

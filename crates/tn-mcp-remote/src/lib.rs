//! Streamable HTTP transport, edge authentication and health probes.
//!
//! # A second mode, not a replacement
//!
//! `TRANSPORTS.md` is explicit that stdio is the default and the primary
//! install story. None of the *HTTP* machinery here is reachable unless a binary
//! is asked for remote mode, and a local user should never have to know it
//! exists.
//!
//! What is reachable either way is the choice itself. [`Transport::from_env`]
//! is read by all ten binaries, and in stdio mode it is the thing that decides
//! they stay there — so this crate is already on the stdio path, and
//! [`runtime::run`] joins it there rather than widening it.
//!
//! **HTTP+SSE is not implemented and will not be.** It is deprecated in the
//! current specification and excluded by the transport strategy; Streamable
//! HTTP is the only remote transport here.
//!
//! # What it adds over rmcp
//!
//! rmcp's `StreamableHttpService` already handles the protocol, payload caps,
//! DNS-rebinding protection, statelessness, and sessions for clients of earlier
//! revisions. This crate supplies the parts it cannot know about:
//!
//! - [`Authenticator`] — bearer tokens compared in constant time, with rotation
//!   support, because a caching retrying front end to four fragile ministry
//!   websites should not be open to the internet.
//! - [`oauth`] — the other way in: access tokens of an external authorization server,
//!   checked here, when its settings are given.
//! - [`RemoteConfig`] — configuration whose *unconfigured* outcome is the safe
//!   one: loopback by default, and a refusal to start with no token.
//! - Edge rate limiting, tuned to what the portals can absorb rather than to
//!   what this process could serve.
//! - How many sessions there may be, how long an idle one lasts, and that only the
//!   credential that opened one may use it (`sessions.rs`, ADR-0022).
//! - [`HealthReport`] — probes that deliberately do **not** gate readiness on
//!   portal availability.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! use std::sync::Arc;
//! use tn_mcp_remote::{PortalReporter, RemoteConfig, serve_http};
//!
//! let config = RemoteConfig::from_env()?;
//! let metrics = Arc::new(tn_observability::Metrics::new());
//!
//! serve_http("my-server", &config, metrics, PortalReporter::none(), || {
//!     // One server value per session.
//!     # unimplemented!() as Result<MyServer, std::io::Error>
//! })
//! .await?;
//! # Ok(())
//! # }
//! # #[derive(Debug, Clone)] struct MyServer;
//! # impl rmcp::ServerHandler for MyServer {}
//! ```
//!
//! # Not in scope
//!
//! TLS termination, per-address rate limiting, issuing OAuth tokens and multi-tenant
//! isolation are all deliberately absent. Each is a decision with a reason, and
//! the reasons are recorded once, in `docs/01-program/TRANSPORTS.md` — the same
//! document this module cites above for the stdio default. In short: TLS and
//! per-address limits belong to the proxy in front, which owns the certificate
//! and knows who the client is; the limits here are per token label, behind one
//! for the whole server, because that is what protects the portals (`limits.rs`). Multi-tenancy is blocked by the single-owner cache
//! rule rather than merely unimplemented.

mod answers;
pub mod auth;
mod cli;
pub mod config;
mod events;
pub mod health;
pub mod limits;
mod lines;
pub mod oauth;
mod origin;
mod owed;
mod pings;
pub mod refusals;
pub mod reload;
mod request_id;
pub mod runtime;
pub mod serve;
mod session_pings;
mod sessions;
pub mod slow;
mod stdio;
mod stdio_session;
pub mod tokens;

pub use auth::{AuthFailure, Authenticator};
pub use cli::{answer_info_flag, info_text};
pub use config::{ConfigError, MINIMUM_TOKEN_LENGTH, RemoteConfig, Transport};
pub use health::{
    CacheCounts, CallCounts, HealthReport, ParseCounts, PortalHealth, PortalReporter,
    SessionCounts, UpstreamCounts,
};
pub use runtime::{StartupError, preflight, run};
pub use serve::{
    HEALTH_PATH, MCP_PATH, READY_PATH, RemoteError, serve_http, serve_on, serve_until,
};

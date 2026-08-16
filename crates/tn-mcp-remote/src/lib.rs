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
//! is read by all eight binaries, and in stdio mode it is the thing that decides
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
//! DNS-rebinding protection and statelessness. This crate supplies the parts it
//! cannot know about:
//!
//! - [`Authenticator`] — bearer tokens compared in constant time, with rotation
//!   support, because a caching retrying front end to four fragile ministry
//!   websites should not be open to the internet.
//! - [`RemoteConfig`] — configuration whose *unconfigured* outcome is the safe
//!   one: loopback by default, and a refusal to start with no token.
//! - Edge rate limiting, tuned to what the portals can absorb rather than to
//!   what this process could serve.
//! - [`HealthReport`] — probes that deliberately do **not** gate readiness on
//!   portal availability.
//!
//! # Example
//!
//! ```no_run
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! use std::sync::Arc;
//! use tn_mcp_remote::{RemoteConfig, serve_http};
//!
//! let config = RemoteConfig::from_env()?;
//! let metrics = Arc::new(tn_observability::Metrics::new());
//!
//! serve_http("my-server", &config, metrics, Vec::new(), || {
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
//! - **TLS termination.** Deployments of this shape sit behind a reverse proxy
//!   or ingress that already terminates TLS, renews certificates and knows the
//!   real client address. Terminating here would mean a second certificate
//!   story for no gain, and there is already one pinned certificate in this
//!   project to keep track of.
//! - **Per-client rate limiting.** Behind a proxy every request appears to come
//!   from the proxy, and trusting `X-Forwarded-For` without knowing the hop
//!   count is a spoofing vector. The limit here is global, which is what
//!   protects the portals; per-client limits belong at the layer that knows who
//!   the client is.
//! - **Multi-tenant isolation.** Not attempted, and the cache design forbids it
//!   for now: `state-and-cache-policy.md` requires one cache volume per server
//!   with a single owner, so two tenants cannot share a process. Shared hosting
//!   needs a design pass first.

pub mod auth;
pub mod config;
pub mod health;
pub mod runtime;
pub mod serve;

pub use auth::{AuthFailure, Authenticator};
pub use config::{
    ConfigError, MINIMUM_TOKEN_LENGTH, PUBLIC_ACKNOWLEDGEMENT, RemoteConfig, Transport,
};
pub use health::{CallCounts, HealthReport, PortalHealth};
pub use runtime::{StartupError, preflight, run};
pub use serve::{HEALTH_PATH, MCP_PATH, READY_PATH, RemoteError, serve_http, serve_on};

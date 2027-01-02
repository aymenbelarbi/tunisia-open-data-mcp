//! Shared HTTP transport for the Tunisian open-data portals.
//!
//! Every portal client in the family goes through here, so four decisions are made once
//! rather than drifting apart across ten servers: which certificates to trust, how to
//! retry, how fast to go, and which hosts may be contacted at all — on which port, and at
//! which addresses: a family name that resolves only to non-public addresses is refused
//! before a connection is made.
//!
//! # The pinned intermediate
//!
//! `*.data.gov.tn` presents a certificate chain that cannot be built. The leaf is issued
//! by *Sectigo Public Server Authentication CA DV R36*, but the server sends the unrelated
//! legacy *Sectigo RSA Domain Validation Secure Server CA*. Browsers recover by following
//! the leaf's Authority Information Access extension; **rustls does not implement AIA
//! fetching**, so the correct intermediate is vendored and added as an extra trust anchor.
//! See [`TlsProfile`].
//!
//! Certificate verification is never disabled. CI fails the build if a bypass appears
//! anywhere in the tree.
//!
//! # Retries are mandatory
//!
//! Measured upstream behaviour, not hypothetical:
//!
//! - `registre.data.gov.tn` returned 502 on ~10 consecutive attempts.
//! - `opendata.interieur.gov.tn` round-robins three IPs and resets TCP connections. It also
//!   rejects `HEAD`, so probes must use `GET`.
//! - `dataportal.ins.tn` returned a transient DNS failure that succeeded on immediate retry.
//!
//! A client without backoff reports these portals as down when they are merely flaky.
//!
//! # Plaintext portals
//!
//! `www.openculture.gov.tn` and `dataportal.ins.tn` serve no HTTPS at all — port 443
//! resets. Plain HTTP is supported for those specific hosts as an explicit
//! [`TlsProfile::PlaintextHttp`], never as a silent fallback from a failed handshake.
//! Other sites without HTTPS are read only when they are on the list of [`plain_http`], and
//! every answer built from one says so.
//!
//! # Example
//!
//! ```no_run
//! use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
//! use url::Url;
//!
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let client = PortalClient::for_host(
//!     "catalog.data.gov.tn",
//!     HostAllowlist::portal_family(),
//!     PortalClientConfig::default(),
//! )?;
//!
//! let url = Url::parse("https://catalog.data.gov.tn/api/3/action/status_show")?;
//! let body: serde_json::Value = client.get_json(&url).await?;
//! # Ok(())
//! # }
//! ```

mod allowlist;
mod client;
mod error;
mod observe;
pub mod plain_http;
mod queue;
mod rate;
pub mod relay;
mod resolve;
mod retry;
mod tls;

/// Conversion into the MCP tool-error taxonomy. Enabled by the `mcp` feature.
#[cfg(feature = "mcp")]
mod mcp;

pub use allowlist::{
    HostAllowlist, api_hosts, geo_hosts, grid_stores, publisher_hosts, resource_hosts,
};
pub use client::{
    DEFAULT_MAX_RESPONSE_BYTES, Fetched, MAX_PART_BYTES, Part, PortalClient, PortalClientConfig,
    READ_ONLY_POST_PATHS, is_remote_transport, iso_date_to_days, plaintext_policy,
    plaintext_refused, refuses_plaintext,
};
pub use error::HttpError;
pub use observe::{Observers, TransportObserver};
pub use queue::{Queueing, mark_waiting_for_test, track_queueing};
pub use rate::{
    CONSERVATIVE_BURST, CONSERVATIVE_RPS, RateEvidence, RateProfile, unmeasured_on_purpose,
    why_unmeasured,
};
pub use relay::{Relay, RelaySettings, RelaySettingsError};
pub use retry::{RetryPolicy, TOTAL_BUDGET};
pub use tls::{
    TUNTRUST_NAME_CONSTRAINTS, TlsProfile, pinned_certificate_expiring_soon,
    pinned_certificate_remaining_life,
};

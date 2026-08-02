//! Error taxonomy for portal HTTP access.
//!
//! The variants are split by *who* is at fault and *what a caller can do*, because
//! `docs/01-program/` requires transport, protocol, upstream and business failures to be
//! distinguishable. "The portal is down" and "you asked for something that is not there"
//! demand different responses from a tool, and collapsing them loses that.

use std::time::Duration;

/// Anything that can go wrong reaching a portal.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HttpError {
    /// The URL's host is not part of the Tunisian open-data family.
    ///
    /// Reached most often through a resource download URL taken from portal metadata,
    /// which is untrusted input and may point anywhere.
    #[error("host `{host}` is not in the portal allowlist")]
    HostNotAllowed {
        /// The rejected host.
        host: String,
    },

    /// A URL that cannot be checked against the allowlist at all.
    #[error("url has no host and cannot be checked against the allowlist: {url}")]
    UrlMissingHost {
        /// The offending URL.
        url: String,
    },

    /// Plain HTTP was attempted against a host not marked as plaintext-only.
    ///
    /// Two portals genuinely serve no TLS, but that has to be opted into deliberately
    /// rather than reached by accident.
    #[error("plaintext HTTP is not permitted for `{host}`; only openculture and INS serve no TLS")]
    PlaintextNotPermitted {
        /// The host that was going to be contacted over plain HTTP.
        host: String,
    },

    /// The request never produced a response: DNS, connect, TLS or read failure.
    #[error("transport failure contacting {host} after {attempts} attempt(s)")]
    Transport {
        /// The host being contacted.
        host: String,
        /// How many attempts were made before giving up.
        attempts: u32,
        /// The underlying reqwest failure.
        #[source]
        source: reqwest::Error,
    },

    /// The portal answered, but with a 5xx, and retries were exhausted.
    #[error("{host} returned HTTP {status} after {attempts} attempt(s)")]
    UpstreamServerError {
        /// The host being contacted.
        host: String,
        /// The final status code observed.
        status: u16,
        /// How many attempts were made.
        attempts: u32,
    },

    /// The portal answered with a 4xx. Not retried — the request itself is wrong.
    #[error("{host} returned HTTP {status}: {body_excerpt}")]
    UpstreamClientError {
        /// The host being contacted.
        host: String,
        /// The status code.
        status: u16,
        /// A short, redacted excerpt of the body to make the failure diagnosable.
        body_excerpt: String,
    },

    /// The response exceeded the configured size cap and was abandoned mid-stream.
    #[error("response from {host} exceeded the {limit_bytes} byte cap")]
    ResponseTooLarge {
        /// The host being contacted.
        host: String,
        /// The cap that was exceeded.
        limit_bytes: u64,
    },

    /// The portal said "slow down" and asked for longer than we are willing to wait.
    #[error("{host} rate-limited the request and asked to retry after {retry_after:?}")]
    RateLimited {
        /// The host being contacted.
        host: String,
        /// The delay the portal requested.
        retry_after: Duration,
    },

    /// The vendored pinned certificate is unusable.
    #[error("pinned certificate problem: {0}")]
    PinnedCertificate(String),

    /// The HTTP client could not be constructed.
    #[error("failed to build the HTTP client")]
    ClientBuild(#[source] reqwest::Error),

    /// A response body was not valid JSON.
    #[error("{host} returned a body that is not valid JSON (content-type: {content_type})")]
    MalformedJson {
        /// The host being contacted.
        host: String,
        /// The declared content type, which is frequently `text/html` when a portal errors.
        content_type: String,
        /// The underlying parse failure.
        #[source]
        source: serde_json::Error,
    },
}

impl HttpError {
    /// Whether the condition might succeed on a later attempt.
    ///
    /// Used by callers deciding between surfacing a hard failure and scheduling a refresh.
    /// Three portals in this family are measurably flaky, so this distinction is load
    /// bearing rather than decorative.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Transport { .. } | Self::UpstreamServerError { .. } | Self::RateLimited { .. }
        )
    }
}

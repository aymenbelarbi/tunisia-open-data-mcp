//! Mapping transport failures onto the MCP tool-error taxonomy.
//!
//! Enabled by the `mcp` feature, which is off by default. The orphan rule
//! requires this impl to live in the crate that owns [`HttpError`] or the one
//! that owns `ToolFailure`; putting it there would give a protocol-glue crate a
//! dependency on HTTP, and putting it here unconditionally would make every
//! consumer of this crate compile the MCP SDK. A feature avoids both, and keeps
//! the mapping in one place instead of one copy per server.

use tn_mcp_common::{ToolErrorKind, ToolFailure};

use crate::error::HttpError;

impl From<HttpError> for ToolFailure {
    fn from(error: HttpError) -> Self {
        let message = error.to_string();
        let kind = match &error {
            // The model can act on these: try a sibling portal, or wait.
            HttpError::Transport { .. }
            | HttpError::UpstreamServerError { .. }
            | HttpError::RateLimited { .. } => ToolErrorKind::PortalUnavailable,

            HttpError::UpstreamClientError { status, .. } if *status == 404 => {
                ToolErrorKind::NotFound
            }
            HttpError::UpstreamClientError { .. } => ToolErrorKind::UpstreamRejected,

            // A redirect off the allowlist sits with `HostNotAllowed` because it is the
            // same refusal reached one hop later: this family declined to contact a host,
            // and the reason is the allowlist rather than anything about the portal's
            // health. Explicitly **not** `PortalUnavailable` — that kind's suggestion
            // tells the model to retry, and a retry refuses again for the same reason.
            HttpError::HostNotAllowed { .. }
            | HttpError::RedirectedOffAllowlist { .. }
            | HttpError::RedirectDowngradedToPlaintext { .. }
            | HttpError::PlaintextNotPermitted { .. } => ToolErrorKind::HostNotAllowed,

            HttpError::ResponseTooLarge { .. } => ToolErrorKind::BudgetExceeded,

            // A broken chain or a malformed body is not something the caller
            // chose and not something a retry fixes, but it *is* a property of
            // the portal — so the model still gets to read it rather than
            // receiving an opaque protocol error.
            HttpError::PinnedCertificate(_) | HttpError::MalformedJson { .. } => {
                ToolErrorKind::UpstreamRejected
            }

            // Deliberately **not** `PortalUnavailable`. The portal is available
            // — it completed a handshake — and that kind's suggestion tells the
            // model to retry, which here is advice to do the one thing that
            // cannot work. It sits with the other certificate-chain failures,
            // where the model gets to read what happened.
            HttpError::CertificateRejected { .. } => ToolErrorKind::UpstreamRejected,

            // These mean this server was configured or built wrong.
            HttpError::UrlMissingHost { .. } | HttpError::ClientBuild(_) => ToolErrorKind::Internal,
        };

        let failure = Self::new(kind, message);
        match &error {
            HttpError::Transport { .. }
            | HttpError::UpstreamServerError { .. }
            | HttpError::RateLimited { .. } => failure.suggesting(
                "This portal is intermittently unavailable. Retry, or try the national \
                 catalog at catalog.data.gov.tn, which harvests the sector portals.",
            ),
            HttpError::CertificateRejected { .. } => failure.suggesting(
                "Retrying will not help: the portal will present the same certificate and \
                 this client will refuse it again. Use the national catalog at \
                 catalog.data.gov.tn, which harvests the sector portals.",
            ),
            // Worth a suggestion of its own, because the bare message reads like the
            // portal misbehaved and the useful reading is narrower: the *resource URL*
            // points somewhere this family does not go. That is a property of one
            // record, so a sibling resource on the same portal will usually work.
            HttpError::RedirectDowngradedToPlaintext { .. } => failure.suggesting(
                "This resource redirects from HTTPS into plaintext HTTP, so it was not \
                 fetched. Retrying will not help. Try another resource on the same \
                 dataset, or read the dataset's metadata for a direct link.",
            ),
            HttpError::RedirectedOffAllowlist { .. } => failure.suggesting(
                "This resource redirects to a host outside the Tunisian open-data family, \
                 so it was not fetched. Retrying will not help. Try another resource on \
                 the same dataset, or read the dataset's metadata for a direct link.",
            ),
            _ => failure,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    /// A redirect refused by the allowlist is our decision, and must read as one.
    ///
    /// Classified with `HostNotAllowed` rather than `PortalUnavailable` on purpose:
    /// the portal is up and answering, and telling the model to retry would be advice
    /// to do the one thing guaranteed to fail the same way.
    #[test]
    fn a_refused_redirect_is_not_reported_as_the_portal_being_down() {
        let failure: ToolFailure = HttpError::RedirectedOffAllowlist {
            from: "catalog.data.gov.tn".to_owned(),
            to: "169.254.169.254".to_owned(),
        }
        .into();

        assert_eq!(
            failure.kind(),
            ToolErrorKind::HostNotAllowed,
            "a redirect off the allowlist is the allowlist refusing, not the portal failing"
        );
        assert!(
            failure.message().contains("169.254.169.254"),
            "the message should name where the portal tried to send us: {}",
            failure.message()
        );
        assert!(
            !failure.kind().is_retryable(),
            "a refused redirect must not be advertised as retryable"
        );
        let rendered = format!("{failure:?}");
        assert!(
            rendered.contains("Retrying will not help"),
            "the caller needs to be told a retry is pointless; got {rendered}"
        );
    }

    #[test]
    fn flaky_portals_become_readable_retryable_tool_errors() {
        // registre answered 502 on roughly ten consecutive attempts. If that
        // reached the model as a protocol error it would see only "tool result
        // missing due to internal error".
        let failure: ToolFailure = HttpError::UpstreamServerError {
            host: "registre.data.gov.tn".to_owned(),
            status: 502,
            attempts: 5,
        }
        .into();

        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
        assert!(!failure.kind().is_protocol_error());
        assert!(failure.kind().is_retryable());
        assert!(failure.message().contains("502"));
    }

    #[test]
    fn a_404_is_not_found_rather_than_a_generic_rejection() {
        let failure: ToolFailure = HttpError::UpstreamClientError {
            host: "catalog.data.gov.tn".to_owned(),
            status: 404,
            body_excerpt: String::new(),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::NotFound);

        let other: ToolFailure = HttpError::UpstreamClientError {
            host: "catalog.data.gov.tn".to_owned(),
            status: 400,
            body_excerpt: String::new(),
        }
        .into();
        assert_eq!(other.kind(), ToolErrorKind::UpstreamRejected);
    }

    #[test]
    fn an_off_family_host_is_reported_as_such_and_is_not_retryable() {
        let failure: ToolFailure = HttpError::HostNotAllowed {
            host: "www.agridata.tn".to_owned(),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
        assert!(!failure.kind().is_retryable());
    }

    #[test]
    fn misconfiguration_stays_a_protocol_error() {
        // Nothing the model did, and nothing it can do.
        let failure: ToolFailure = HttpError::UrlMissingHost {
            url: "file:///etc/passwd".to_owned(),
        }
        .into();
        assert!(failure.kind().is_protocol_error());
    }
}

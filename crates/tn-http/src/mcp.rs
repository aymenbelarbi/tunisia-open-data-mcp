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

/// The message a model reads: the failure, then what caused it.
///
/// Until 2026-12-08 this was `error.to_string()`, and `thiserror` prints one level,
/// so a model was told "transport failure contacting catalogue-data.transport.tn
/// after 5 attempt(s)" — a restatement of the question — while the `#[source]` it
/// dropped said "operation timed out" or "connection refused", which is the answer
/// (CODE-10). `list_portals` had been fixed the same way, once, for itself.
///
/// reqwest's own layer is skipped: it prints the whole request URL, query string
/// included, and this family strips query strings from everything a model sees.
/// Its causes do not carry the URL.
fn message_for(error: &HttpError) -> String {
    let top = error.to_string();
    let Some(source) = std::error::Error::source(error) else {
        return top;
    };
    let causes = match source.downcast_ref::<reqwest::Error>() {
        Some(request) => {
            std::error::Error::source(request).map(tn_mcp_common::describe_with_causes)
        }
        None => Some(tn_mcp_common::describe_with_causes(source)),
    };
    match causes {
        Some(causes) if !causes.is_empty() && !top.contains(&causes) => format!("{top}: {causes}"),
        _ => top,
    }
}

/// Whether the national catalogue may hold what this host holds: it harvests the portals, and
/// neither the publishers of files nor those of maps.
fn is_harvested(host: &str) -> bool {
    !crate::geo_hosts().contains(&host) && !crate::publisher_hosts().contains(&host)
}

impl From<HttpError> for ToolFailure {
    fn from(error: HttpError) -> Self {
        Self::from(&error)
    }
}

/// By reference, for a caller that holds the error inside one of its own: the crawl
/// servers' `CrawlError::Http`, which they map from a borrow.
impl From<&HttpError> for ToolFailure {
    fn from(error: &HttpError) -> Self {
        let message = message_for(error);
        let kind = match error {
            // The model can act on these: try a sibling portal, or wait.
            HttpError::Transport { .. }
            | HttpError::UnansweredOnBothWays { .. }
            | HttpError::RelayFailed { .. }
            | HttpError::UpstreamServerError { .. }
            | HttpError::RetryBudgetExhausted { .. }
            | HttpError::RateLimited { .. } => ToolErrorKind::PortalUnavailable,

            HttpError::UpstreamClientError { status, .. } if *status == 404 => {
                ToolErrorKind::NotFound
            }
            HttpError::UpstreamClientError { .. } => ToolErrorKind::UpstreamRejected,
            // The portal answered — its firewall did — and refused this request for what
            // it says. Not `PortalUnavailable`, whose suggestion is to retry.
            HttpError::FirewallBlocked { .. } => ToolErrorKind::UpstreamRejected,

            // A redirect off the allowlist sits with `HostNotAllowed` because it is the
            // same refusal reached one hop later: this family declined to contact a host,
            // and the reason is the allowlist rather than anything about the portal's
            // health. Explicitly **not** `PortalUnavailable` — that kind's suggestion
            // tells the model to retry, and a retry refuses again for the same reason.
            HttpError::HostNotAllowed { .. }
            | HttpError::PortNotAllowed { .. }
            | HttpError::AddressNotPublic { .. }
            | HttpError::RedirectedOffAllowlist { .. }
            | HttpError::RedirectDowngradedToPlaintext { .. }
            | HttpError::PlaintextNotPermitted { .. }
            | HttpError::PlaintextRefused { .. } => ToolErrorKind::HostNotAllowed,

            HttpError::ResponseTooLarge { .. } | HttpError::QueueWaitExceeded { .. } => {
                ToolErrorKind::BudgetExceeded
            }

            // A broken chain or a malformed body is not something the caller
            // chose and not something a retry fixes, but it *is* a property of
            // the portal — so the model still gets to read it rather than
            // receiving an opaque protocol error.
            HttpError::PinnedCertificate(_)
            | HttpError::MalformedJson { .. }
            | HttpError::TooManyRedirects { .. }
            | HttpError::UnexpectedRedirectStatus { .. }
            | HttpError::PartNotServed { .. } => ToolErrorKind::UpstreamRejected,

            // Deliberately **not** `PortalUnavailable`. The portal is available
            // — it completed a handshake — and that kind's suggestion tells the
            // model to retry, which here is advice to do the one thing that
            // cannot work. It sits with the other certificate-chain failures,
            // where the model gets to read what happened.
            HttpError::CertificateRejected { .. } | HttpError::CertificateExpired { .. } => {
                ToolErrorKind::UpstreamRejected
            }

            // These mean this server was configured or built wrong.
            HttpError::UrlMissingHost { .. }
            | HttpError::PostNotPermitted { .. }
            | HttpError::PartTooLarge { .. }
            | HttpError::ClientBuild(_) => ToolErrorKind::Internal,
        };

        let mut failure = Self::new(kind, message);
        // The delay the portal stated reaches the caller as a number (#155).
        if let Some(seconds) = error.stated_retry_after_seconds() {
            failure = failure.with_retry_after_seconds(seconds);
        }
        match error {
            HttpError::QueueWaitExceeded { .. } => failure
                .retryable()
                .suggesting("This server is busy with that portal; try again in a minute."),
            HttpError::Transport { host, .. }
            | HttpError::UnansweredOnBothWays { host, .. }
            | HttpError::RelayFailed { host, .. }
            | HttpError::UpstreamServerError { host, .. }
            | HttpError::RetryBudgetExhausted { host, .. }
            | HttpError::RateLimited { host, .. } => failure.suggesting(if is_harvested(host) {
                "This portal is intermittently unavailable. Retry, or try the national \
                 catalog at catalog.data.gov.tn, which harvests the sector portals."
            } else {
                "This publisher's site is unavailable for now. Ask again later."
            }),
            HttpError::FirewallBlocked { .. } => failure.suggesting(
                "The portal's web firewall refused this request because of what it contained, \
                 not because the portal is down. The same request will be refused again. \
                 Search with fewer or simpler values, one at a time; several quoted values \
                 joined by OR have tripped it.",
            ),
            HttpError::CertificateRejected { host, .. } => {
                failure.suggesting(if is_harvested(host) {
                    "Retrying will not help: the portal will present the same certificate and \
                     this client will refuse it again. Use the national catalog at \
                     catalog.data.gov.tn, which harvests the sector portals."
                } else {
                    "Retrying will not help: the site will present the same certificate and \
                     this client will refuse it again."
                })
            }
            HttpError::CertificateExpired { host, .. } => {
                failure.suggesting(if is_harvested(host) {
                    "No program should read this portal until its operator renews the \
                     certificate, so retrying today will not help. Use the national catalog at \
                     catalog.data.gov.tn, which harvests the sector portals."
                } else {
                    "No program should read this site until its operator renews the certificate. \
                     Ask again in a few days."
                })
            }
            // Worth a suggestion of its own, because the bare message reads like the
            // portal misbehaved and the useful reading is narrower: the *resource URL*
            // points somewhere this family does not go. That is a property of one
            // record, so a sibling resource on the same portal will usually work.
            HttpError::RedirectDowngradedToPlaintext { .. } => failure.suggesting(
                "This resource redirects from HTTPS into plaintext HTTP, so it was not \
                 fetched. Retrying will not help. Try another resource on the same \
                 dataset, or read the dataset's metadata for a direct link.",
            ),
            HttpError::TooManyRedirects { .. } | HttpError::UnexpectedRedirectStatus { .. } => {
                failure.suggesting(
                    "The portal answered with a redirect that leads nowhere, so no resource was \
                     read. Retrying will not help. Try another resource on the same dataset, \
                     or read the dataset's metadata for a direct link.",
                )
            }
            HttpError::PartNotServed { .. } => failure.suggesting(
                "The publisher's site did not send the part of the file that holds the answer, \
                 and the whole file is too large to read. Retrying will not help. Read \
                 another source of the same subject.",
            ),
            HttpError::PlaintextRefused { .. } => failure.suggesting(
                "This deployment refuses plaintext HTTP, and this portal serves no HTTPS, so \
                 it cannot be reached here. Retrying will not help. The national catalog \
                 at catalog.data.gov.tn, reached over HTTPS, harvests many sector portals.",
            ),
            HttpError::PortNotAllowed { .. } => failure.suggesting(
                "This resource's URL, or a redirect it answered with, names a non-standard \
                 port, and portals are contacted on their standard port only, so it was not \
                 fetched. Retrying will not help. Try another resource on the same dataset.",
            ),
            HttpError::AddressNotPublic { .. } => failure.suggesting(
                "The portal's name resolved to a local or private address, which this \
                 server never contacts: a broken or tampered DNS answer. Retrying will not \
                 help until it is corrected; try another portal meanwhile.",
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
    #![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

    use super::*;

    /// A request that times out, made for real against a listener that never
    /// answers, so the error chain is reqwest's own rather than a hand-built one.
    async fn a_timed_out_request() -> HttpError {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move {
            // Accept and hold, never answer.
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                held.push(socket);
            }
        });
        let client = crate::PortalClient::with_profile(
            crate::TlsProfile::PlaintextHttp,
            crate::HostAllowlist::from_hosts([address.to_string()]),
            crate::PortalClientConfig {
                request_timeout: std::time::Duration::from_millis(200),
                retry: crate::RetryPolicy::none(),
                ..crate::PortalClientConfig::default()
            },
        )
        .expect("client");
        let url = url::Url::parse(&format!(
            "http://{address}/api/3/action/package_search?q=secret-looking-query"
        ))
        .expect("url");
        client
            .get_bytes(&url)
            .await
            .expect_err("nothing ever answers")
    }

    #[tokio::test]
    async fn a_timeout_reaches_the_model_with_its_cause_and_without_the_query() {
        // CODE-10. The cause is the part a model can act on; the query string is
        // the part this family never shows it.
        let error = a_timed_out_request().await;
        assert!(matches!(error, HttpError::Transport { .. }), "{error:?}");

        let failure: ToolFailure = error.into();
        let message = failure.message();
        assert!(message.contains("after 1 attempt(s)"), "{message}");
        assert!(
            message.contains("timed out"),
            "the cause is missing: {message}"
        );
        assert!(!message.contains("secret-looking-query"), "{message}");
        assert!(!message.contains("http://"), "{message}");
    }

    /// On 2027-01-01 five sites answered in Tunis and nowhere abroad, where that looks like an
    /// outage. Only a Tunisian site can be closed that way.
    #[tokio::test]
    async fn no_answer_from_a_tunisian_site_says_that_it_may_answer_in_tunisia_only() {
        for (host, says_so) in [
            ("www.finances.gov.tn", true),
            ("data.humdata.org", false),
            ("example.tn.org", false),
        ] {
            let HttpError::Transport {
                attempts, source, ..
            } = a_timed_out_request().await
            else {
                panic!("the listener never answers");
            };
            let failure = ToolFailure::from(HttpError::Transport {
                host: host.to_owned(),
                attempts,
                source,
            });
            let message = failure.message();
            assert_eq!(
                message.contains("answer only inside Tunisia"),
                says_so,
                "{message}"
            );
            // The drift report and CONTRIBUTING read these words.
            assert!(
                message.starts_with(&format!(
                    "transport failure contacting {host} after 1 attempt(s)"
                )),
                "{message}"
            );
        }
    }

    /// The national catalogue is no second way to a file that it does not harvest.
    #[test]
    fn only_a_portal_is_looked_for_in_the_national_catalogue() {
        for (host, harvested) in [
            ("catalog.agridata.tn", true),
            ("s3-data.transport.tn", true),
            ("earthquake.usgs.gov", false),
            ("storage.googleapis.com", false),
            ("www.bct.gov.tn", false),
        ] {
            let failure = ToolFailure::from(HttpError::UpstreamServerError {
                host: host.to_owned(),
                status: 503,
                attempts: 5,
            });
            let suggestion = failure.suggestion().expect("a suggestion");
            assert_eq!(
                suggestion.contains("national catalog"),
                harvested,
                "{host}: {suggestion}"
            );
        }
    }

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

    /// The three refusals SEC-22 and DOC-21 added: each is this family declining, not a
    /// portal failing, and each tells the model a retry will not help.
    #[test]
    fn port_address_and_plaintext_refusals_say_a_retry_will_not_help() {
        for error in [
            HttpError::PortNotAllowed {
                host: "catalog.data.gov.tn".to_owned(),
                port: 22,
            },
            HttpError::AddressNotPublic {
                host: "www.openculture.gov.tn".to_owned(),
                addresses: "127.0.0.1".to_owned(),
            },
            HttpError::PlaintextRefused {
                host: "dataportal.ins.tn".to_owned(),
            },
        ] {
            assert!(
                !error.is_transient() && !error.is_portal_failure(),
                "{error}"
            );
            let failure: ToolFailure = error.into();
            assert_eq!(failure.kind(), ToolErrorKind::HostNotAllowed);
            assert!(!failure.kind().is_retryable());
            assert!(
                failure
                    .suggestion()
                    .is_some_and(|s| s.contains("Retrying will not help")),
                "{:?}",
                failure.suggestion()
            );
        }
    }

    /// A firewall block is the request being refused, not the portal failing: the model
    /// is told so, and not told to retry (see `HttpError::FirewallBlocked`).
    #[test]
    fn a_firewall_block_is_not_an_outage_to_retry() {
        let failure: ToolFailure = HttpError::FirewallBlocked {
            host: "catalog.data.gov.tn".to_owned(),
            attack_id: Some("20000008".to_owned()),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
        assert!(!failure.kind().is_retryable());
        assert!(
            failure.message().contains("web firewall"),
            "{}",
            failure.message()
        );
        let suggestion = failure.suggestion().expect("a suggestion");
        assert!(
            suggestion.contains("not because the portal is down"),
            "{suggestion}"
        );
        assert!(!suggestion.contains("Retry,"), "{suggestion}");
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

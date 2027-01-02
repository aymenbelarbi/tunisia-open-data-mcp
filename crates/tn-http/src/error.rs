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

    /// The URL's host is on the allowlist, but it names a port other than its scheme's
    /// default.
    ///
    /// Portals are contacted on 443 for `https` and 80 for `http` and on nothing else, so
    /// that a resource URL from portal metadata cannot aim a request at another service on
    /// a family host — `https://catalog.data.gov.tn:22/`, `http://www.openculture.gov.tn:6379/`.
    /// Until 2026-12-08 only the host was compared, and both would have been fetched
    /// (SEC-22).
    #[error(
        "port {port} on `{host}` is not in the portal allowlist; portals are contacted on their scheme's default port only"
    )]
    PortNotAllowed {
        /// The host, which is on the allowlist.
        host: String,
        /// The port the URL named.
        port: u16,
    },

    /// A host on the allowlist resolved only to addresses this client does not contact:
    /// loopback, private, link-local, shared, documentation, multicast or reserved.
    ///
    /// A portal's name resolving to `127.0.0.1` or `169.254.169.254` is a broken or
    /// tampered DNS answer, not a portal, and connecting would send the request to a
    /// service on this machine or its network. Refused before the connection is made
    /// (SEC-22). Not retried: the same answer comes back.
    #[error(
        "`{host}` resolved only to addresses that are not public ({addresses}), so it was not contacted"
    )]
    AddressNotPublic {
        /// The host name that was resolved.
        host: String,
        /// The addresses the answer held, comma-separated.
        addresses: String,
    },

    /// A portal answered with a redirect leaving the allowlist.
    ///
    /// The allowlist is checked on the URL a caller supplies, and that check is worth
    /// nothing on its own: a redirect chain is chosen by the *portal*, and portal
    /// responses are untrusted. Without this, a 302 was followed anywhere — including
    /// loopback and cloud-metadata addresses — under a TLS profile selected for a
    /// different host entirely.
    ///
    /// Refused before the second request is sent, which is the only point at which
    /// refusing means anything.
    #[error("{from} redirected to `{to}`, which is not in the portal allowlist")]
    RedirectedOffAllowlist {
        /// The allowlisted host that answered with the redirect.
        from: String,
        /// The host it pointed at.
        to: String,
    },

    /// A portal answered with a redirect from HTTPS into the clear.
    ///
    /// Distinct from [`Self::RedirectedOffAllowlist`] because the host may be perfectly
    /// legitimate — the *transport* is what changed. A portal that answers
    /// `https://…` with `Location: http://…` on its own hostname stays inside the
    /// allowlist and moves the exchange onto the wire unencrypted, and the
    /// [`Self::PlaintextNotPermitted`] gate never sees it: that check runs on the URL a
    /// caller supplied, once, before any hop.
    ///
    /// Only the two hosts that serve no TLS at all may be reached over `http`, and they
    /// are decided by [`crate::TlsProfile::for_host`] rather than named here.
    #[error("{from} redirected to `{to}` over plaintext HTTP, downgrading the transport")]
    RedirectDowngradedToPlaintext {
        /// The host that answered with the redirect.
        from: String,
        /// The host it pointed at, over `http`.
        to: String,
    },

    /// A redirect chain ran into the hop cap without reaching a resource.
    ///
    /// The cap is this client's decision, like [`Self::RedirectedOffAllowlist`], and the
    /// same chain comes back on a retry: a portal that redirects every URL to itself is
    /// the case on record. Until #210 the policy stopped at the cap and the last 3xx
    /// response was returned as if it were the resource.
    #[error("{host} redirected more than {limit} times without reaching a resource")]
    TooManyRedirects {
        /// The host that answered with the last redirect.
        host: String,
        /// The number of hops this client follows.
        limit: usize,
    },

    /// The portal answered with a 3xx that this client did not follow, and a redirect
    /// page is not a resource.
    ///
    /// A 300, a 304 nobody asked for, or a 301/302 without a usable `Location`. Not
    /// retried: the same answer comes back.
    #[error("{host} answered with redirect status {status} and no resource to follow")]
    UnexpectedRedirectStatus {
        /// The host that answered.
        host: String,
        /// The 3xx status code.
        status: u16,
    },

    /// A POST to a path that is not one of the INS query operations.
    ///
    /// This family is read-only. The one portal that needs a POST for a read, the INS
    /// statistics service, is let through at four known paths; any other POST is refused
    /// before a request is made (#212).
    #[error("POST to `{path}` is refused: this client posts only to the INS query operations")]
    PostNotPermitted {
        /// The path that was refused.
        path: String,
    },

    /// A URL that cannot be checked against the allowlist at all.
    #[error("url has no host and cannot be checked against the allowlist: {url}")]
    UrlMissingHost {
        /// The offending URL.
        url: String,
    },

    /// Plain HTTP was attempted against a host not marked as plaintext-only.
    ///
    /// Some sites genuinely serve no TLS, but that has to be opted into deliberately, by name,
    /// rather than reached by accident.
    #[error(
        "plaintext HTTP is not permitted for `{host}`; only the sites recorded as serving no \
         HTTPS are read without it"
    )]
    PlaintextNotPermitted {
        /// The host that was going to be contacted over plain HTTP.
        host: String,
    },

    /// Plain HTTP was attempted while the deployment refuses it (`TN_REFUSE_PLAINTEXT=1`, or remote mode without `TN_REFUSE_PLAINTEXT=0`).
    ///
    /// Distinct from [`Self::PlaintextNotPermitted`], which is this family's own rule and
    /// still lets the hosts that serve no HTTPS through: this is a deployment's
    /// decision to reach no host in the clear, those included, so the reason and
    /// the remedy differ.
    #[error(
        "plaintext HTTP to `{host}` is refused by this deployment (TN_REFUSE_PLAINTEXT: remote mode refuses by default, `TN_REFUSE_PLAINTEXT=0` allows it)"
    )]
    PlaintextRefused {
        /// The host that would have been contacted over plain HTTP.
        host: String,
    },

    /// The portal answered, and this client refused its certificate.
    ///
    /// # Why this is not [`Self::Transport`]
    ///
    /// It was, until 2026-08-15, and that cost two portals their reachability.
    /// A rejected certificate is the opposite of a transport failure in both
    /// respects that matter:
    ///
    /// - **Who failed.** The portal is up, listening, and completed a TLS
    ///   handshake. Reporting it as "transport failure contacting X" points the
    ///   reader at the portal for a decision this client made.
    /// - **What to do.** Every other transport failure might succeed on a
    ///   retry. This one cannot: the same chain will be presented and the same
    ///   verifier will reject it. It was retried five times, with backoff,
    ///   against a public service, every time.
    ///
    /// The consequence was recorded in `fixtures/portals/characterisation-2026-08-06.json`
    /// as `agridata` and `transport` having *"refused the connection at
    /// concurrency 1"*, and in issue #47 as two portals that *"do not answer"*.
    /// Both answer. Their certificates chain through `TunTrust Services CA`,
    /// whose critical name-constraints extension names a `directoryName`
    /// subtree that `rustls-webpki` will not evaluate, so it fails closed —
    /// correctly, and with nothing whatever to do with the portals being up.
    #[error("{host} presented a certificate this client will not accept: {detail}")]
    CertificateRejected {
        /// The host being contacted.
        host: String,
        /// The verifier's own words. Not interpreted: the point of recording it
        /// verbatim is that the next reader can look it up.
        detail: String,
    },

    /// The site let its certificate run out.
    ///
    /// Apart from [`Self::CertificateRejected`] because of who has to act. Any other refusal can
    /// be this project's doing: a pinned certificate that no longer fits, an authority that is
    /// missing from the list. This one ends when the site's operator installs a new certificate,
    /// and nothing here can bring that day nearer.
    #[error("the certificate of {host} has run out: {detail}")]
    CertificateExpired {
        /// The host being contacted.
        host: String,
        /// The verifier's own words, with the day it ran out.
        detail: String,
    },

    /// The request never produced a response: DNS, connect or read failure.
    ///
    /// Not certificate rejection — that is [`Self::CertificateRejected`], for
    /// the reasons given there.
    #[error(
        "transport failure contacting {host} after {attempts} attempt(s){}",
        from_abroad(host)
    )]
    Transport {
        /// The host being contacted.
        host: String,
        /// How many attempts were made before giving up.
        attempts: u32,
        /// The underlying reqwest failure.
        #[source]
        source: reqwest::Error,
    },

    /// Neither this process nor the relay got an answer from the site.
    ///
    /// The stronger of the two findings about a silent Tunisian site: it was asked from inside
    /// the country as well, so it is down and not merely closed to the outside.
    #[error(
        "{host} answered neither this server nor the relay inside Tunisia, after {attempts} attempt(s)"
    )]
    UnansweredOnBothWays {
        /// The host being contacted.
        host: String,
        /// How many attempts were made before giving up.
        attempts: u32,
    },

    /// The site did not answer this process, and the relay could not be used.
    ///
    /// Says nothing about the site: it may be working and closed to the outside.
    #[error(
        "{host} did not answer this server after {attempts} attempt(s) ({silence}), and the relay could not be used: {reason}"
    )]
    RelayFailed {
        /// The host being contacted.
        host: String,
        /// How many attempts were made before giving up.
        attempts: u32,
        /// Why the site is taken not to have answered.
        silence: String,
        /// What was wrong with the relay, in this crate's words.
        reason: String,
    },

    /// The overall time budget of one request was spent, so the time budget and not the
    /// attempt limit ended it (#149).
    ///
    /// A portal that accepts connections and never answers would otherwise cost every
    /// attempt at its full timeout. Transient: a later call may find the portal back.
    #[error(
        "the {budget_secs} s time budget for {host} was spent after {attempts} attempt(s); \
         the time budget, not the attempt limit, ended the request"
    )]
    RetryBudgetExhausted {
        /// The host being contacted.
        host: String,
        /// The budget, in whole seconds.
        budget_secs: u64,
        /// How many attempts were started.
        attempts: u32,
    },

    /// The request waited for this process's own rate limiter longer than the limit and was
    /// never sent (#161).
    ///
    /// The portal is not at fault, and this is not retried inside the request: the queue is
    /// this process's, and more waiting would only lengthen it.
    #[error(
        "the request to {host} was not sent: it waited {waited_secs} s for this server's \
         rate limit for that host and gave up, because too many requests were queued"
    )]
    QueueWaitExceeded {
        /// The host being contacted.
        host: String,
        /// How long it waited, in whole seconds.
        waited_secs: u64,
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

    /// The portal's web firewall refused the request and answered with its block page.
    ///
    /// `catalog.data.gov.tn` sits behind one. On 2026-12-11 it answered
    /// `fq=spatial_geoName:("Sfax" OR "Safaqis")` with HTTP 500 and a page reading "The
    /// URL you requested has been blocked … Attack ID: 20000008", while each name alone,
    /// and the same two in the other order, passed: it judges the request's text, not
    /// the portal's health. So this is not an [`Self::UpstreamServerError`]: that is
    /// retried five times and reported as an outage worth retrying, and the same request
    /// is blocked every time. Not retried, and not counted as a portal failure.
    #[error("{host}'s web firewall blocked this request{}", attack_suffix(.attack_id.as_deref()))]
    FirewallBlocked {
        /// The host whose firewall answered.
        host: String,
        /// The firewall's attack id, digits only, when its page gave one.
        attack_id: Option<String>,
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

    /// Part of a file was asked for, and the site answered with something else: the whole
    /// file, or another part (`PortalClient::get_part`).
    ///
    /// Not retried: a site that does not serve parts of its files does not start to on the
    /// second request.
    #[error("{host} was asked for part of a file and answered with {answered}")]
    PartNotServed {
        /// The host being contacted.
        host: String,
        /// What it answered instead.
        answered: String,
    },

    /// A caller asked for no bytes of a file, or for more than this client takes at once.
    /// Refused before a request is made.
    #[error("{asked_bytes} bytes of a file were asked for; one request takes 1 to {limit_bytes}")]
    PartTooLarge {
        /// The bytes asked for.
        asked_bytes: u64,
        /// The most one request takes.
        limit_bytes: u64,
    },

    /// The portal said "slow down" and asked for longer than we are willing to wait.
    #[error("{host} rate-limited the request and asked to retry after {retry_after:?}")]
    RateLimited {
        /// The host being contacted.
        host: String,
        /// The delay the portal requested; one second when it stated none.
        retry_after: Duration,
        /// Whether the portal stated the delay. A default is not worth reporting to a caller.
        stated: bool,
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
        // `FirewallBlocked` is absent on purpose: the same request is blocked again.
        matches!(
            self,
            Self::Transport { .. }
                | Self::UnansweredOnBothWays { .. }
                | Self::RelayFailed { .. }
                | Self::UpstreamServerError { .. }
                | Self::RateLimited { .. }
                | Self::RetryBudgetExhausted { .. }
        )
    }

    /// The delay, in whole seconds rounded up, that a rate-limited portal stated in its
    /// `Retry-After` header; `None` for any other failure and when the portal stated none.
    #[must_use]
    pub fn stated_retry_after_seconds(&self) -> Option<u64> {
        match self {
            Self::RateLimited {
                retry_after,
                stated: true,
                ..
            } => Some(retry_after.as_secs() + u64::from(retry_after.subsec_nanos() > 0)),
            _ => None,
        }
    }

    /// Whether this failure means the portal did not serve the request: it could not be
    /// reached, kept answering with server errors or "too many requests" past the retries,
    /// or presented a certificate that has run out or that this client will not accept.
    ///
    /// What `upstream_failures` counts. Not a 4xx, which is the portal answering that the
    /// request was wrong — a dataset id a model guessed, a filter on a column that does
    /// not exist — and not a redirect this client refused or a response too large to
    /// take: in each of those the portal served, and an operator reading the counter as
    /// "portals failing" would be misled by them.
    #[must_use]
    pub fn is_portal_failure(&self) -> bool {
        matches!(
            self,
            Self::Transport { .. }
                | Self::UnansweredOnBothWays { .. }
                | Self::RelayFailed { .. }
                | Self::UpstreamServerError { .. }
                | Self::RateLimited { .. }
                | Self::RetryBudgetExhausted { .. }
                | Self::CertificateRejected { .. }
                | Self::CertificateExpired { .. }
        )
    }

    /// Whether the site is out of service for everybody: it cannot be reached, or its
    /// certificate has run out.
    ///
    /// A weekly check of a live site skips on these and on nothing else, and the report counts
    /// the host by the wording of these two messages (`scripts/drift-unreachable.sh`). Every
    /// other failure is an answer that the check has to judge.
    #[must_use]
    pub const fn is_outage(&self) -> bool {
        matches!(
            self,
            Self::Transport { .. } | Self::CertificateExpired { .. }
        )
    }

    /// Read a request failure as a certificate rejection, if that is what it is.
    ///
    /// # Why this digs through the error chain instead of matching a string
    ///
    /// The verifier's verdict is four or five levels down: `reqwest::Error`, `hyper_util`'s
    /// connect error, one `std::io::Error` through a proxy and two of them without one, and
    /// the [`rustls::Error`] itself, which only [`std::io::Error::get_ref`] reaches
    /// (`layers`, below). Nothing above the bottom layer says "certificate": the top-level display
    /// is `error sending request`.
    ///
    /// So this downcasts to the real type rather than searching the formatted
    /// text for a word. A string match would silently stop working the day
    /// rustls rewrites a message, and would silently start matching the day a
    /// portal serves a 500 whose body mentions certificates.
    ///
    /// `None` for every other failure, including the ones that *are* transport
    /// problems — this is a narrowing, not a reclassification of everything.
    #[must_use]
    pub fn certificate_rejection(host: &str, source: &reqwest::Error) -> Option<Self> {
        layers(source)
            .filter_map(|error| error.downcast_ref::<rustls::Error>())
            .find_map(|error| Self::of_the_verdict(host, error))
    }

    /// What a verdict on a certificate says about `host`. `None` for an error that is none.
    fn of_the_verdict(host: &str, error: &rustls::Error) -> Option<Self> {
        use rustls::CertificateError::{Expired, ExpiredContext};
        let rustls::Error::InvalidCertificate(verdict) = error else {
            return None;
        };
        let (host, detail) = (host.to_owned(), error.to_string());
        Some(match verdict {
            Expired | ExpiredContext { .. } => Self::CertificateExpired { host, detail },
            _ => Self::CertificateRejected { host, detail },
        })
    }
}

/// An error and everything under it, including what a `std::io::Error` was made from.
///
/// [`std::error::Error::source`] of such an error is the source of what it holds, so a walk by
/// `source` alone steps over the held error without showing it. hyper-rustls puts a failed
/// handshake, an `std::io::Error` already, into a second one: a refused certificate was then
/// reported as a connection that failed, and tried again, by every program that does not go
/// through a proxy.
pub(crate) fn layers<'a>(
    error: &'a (dyn std::error::Error + 'static),
) -> impl Iterator<Item = &'a (dyn std::error::Error + 'static)> {
    std::iter::successors(Some(error), |error| {
        match error
            .downcast_ref::<std::io::Error>()
            .and_then(std::io::Error::get_ref)
        {
            Some(held) => Some(held as &(dyn std::error::Error + 'static)),
            None => error.source(),
        }
    })
}

/// ` (attack id N)`, or nothing when the block page gave none.
fn attack_suffix(attack_id: Option<&str>) -> String {
    attack_id.map_or_else(String::new, |id| format!(" (attack id {id})"))
}

/// Whether `body`, served with `content_type`, is a web firewall's block page, and if
/// so its attack id.
///
/// Both phrases are required — the page's "has been blocked" and its "Attack ID" line —
/// so an ordinary error page that mentions blocking is not mistaken for one. Only the
/// start of the body is read: the recorded page is 39 KB, its text near the end, so 64
/// KB covers it. The id is kept to digits, so nothing else from the page reaches a
/// message.
#[must_use]
pub(crate) fn firewall_block(content_type: &str, body: &[u8]) -> Option<Option<String>> {
    if !(content_type.is_empty() || content_type.to_ascii_lowercase().contains("html")) {
        return None;
    }
    let head = String::from_utf8_lossy(body.get(..body.len().min(64 * 1024)).unwrap_or(body));
    if !(head.contains("has been blocked") && head.contains("Attack ID")) {
        return None;
    }
    let id = head.split_once("Attack ID").map(|(_, rest)| {
        rest.trim_start_matches(|c: char| c == ':' || c.is_whitespace())
            .chars()
            .take_while(char::is_ascii_digit)
            .take(20)
            .collect::<String>()
    });
    Some(id.filter(|id| !id.is_empty()))
}

/// What silence can mean from abroad: on 2027-01-01 five of the sites answered a probe in Tunis and
/// none elsewhere (`docs/07-reference/REVERIFY-2027-01-01.md`).
fn from_abroad(host: &str) -> &'static str {
    if host.ends_with(".tn") {
        " (some Tunisian sites answer only inside Tunisia, so from abroad it may look down and be working)"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const BLOCK_PAGE: &str = include_str!("../../../fixtures/http/firewall-block-2026-12-11.html");

    /// The national catalogue's block page, recorded on 2026-12-11, is recognised, and
    /// its attack id read; nothing else is (see `HttpError::FirewallBlocked`).
    #[test]
    fn the_firewall_block_page_is_recognised_and_nothing_else_is() {
        assert_eq!(
            firewall_block("text/html", BLOCK_PAGE.as_bytes()),
            Some(Some("20000008".to_owned()))
        );
        // Served with no content type at all, it is still the page.
        assert!(firewall_block("", BLOCK_PAGE.as_bytes()).is_some());
        // Not as JSON: an API's error body that quotes the phrase is not the firewall.
        assert_eq!(
            firewall_block("application/json", BLOCK_PAGE.as_bytes()),
            None
        );
        // An ordinary error page, and one that mentions blocking without the id line.
        for page in [
            "<html><body><h1>500 Internal Server Error</h1></body></html>",
            "<html><body>Your account has been blocked.</body></html>",
        ] {
            assert_eq!(firewall_block("text/html", page.as_bytes()), None, "{page}");
        }
        // An id that is not digits gives no id, and never the page's other text.
        let odd = "has been blocked. Attack ID: <script>";
        assert_eq!(firewall_block("text/html", odd.as_bytes()), Some(None));
        let blocked = HttpError::FirewallBlocked {
            host: "catalog.data.gov.tn".to_owned(),
            attack_id: Some("20000008".to_owned()),
        };
        assert!(!blocked.is_transient(), "the same request is blocked again");
        assert!(!blocked.is_portal_failure(), "the portal answered");
        assert_eq!(
            blocked.to_string(),
            "catalog.data.gov.tn's web firewall blocked this request (attack id 20000008)"
        );
    }

    #[test]
    fn a_refused_certificate_is_never_retried() {
        // The whole reason for the variant. Retrying it cannot succeed: the
        // same chain is presented and the same verifier rejects it. It was
        // retried five times, with backoff, against a public service.
        let refused = HttpError::CertificateRejected {
            host: "catalog.agridata.tn".to_owned(),
            detail: "invalid peer certificate: Other(NameConstraintViolation)".to_owned(),
        };
        assert!(!refused.is_transient());

        // And the message must not read as the portal's failure.
        let message = refused.to_string();
        assert!(
            message.contains("this client will not accept"),
            "the message must say who refused: {message}"
        );
        assert!(
            !message.contains("transport failure"),
            "that is the sentence that got two live portals recorded as down: {message}"
        );
    }

    /// A certificate that ran out is the operator's to renew. Any other verdict may be ours to
    /// repair, so the two are never confused.
    #[test]
    fn a_certificate_that_ran_out_is_told_apart_from_one_that_is_refused() {
        use rustls::CertificateError::{Expired, NotValidYet, UnknownIssuer};
        let read = |verdict| {
            let error = rustls::Error::InvalidCertificate(verdict);
            HttpError::of_the_verdict("catalog.agridata.tn", &error).expect("a verdict")
        };
        let ran_out = read(Expired);
        assert!(matches!(ran_out, HttpError::CertificateExpired { .. }));
        assert!(ran_out.is_outage() && ran_out.is_portal_failure() && !ran_out.is_transient());
        assert!(
            ran_out
                .to_string()
                .starts_with("the certificate of catalog.agridata.tn has run out: ")
        );
        for other in [NotValidYet, UnknownIssuer] {
            let refused = read(other);
            assert!(matches!(refused, HttpError::CertificateRejected { .. }));
            assert!(!refused.is_outage());
        }
        let not_a_verdict = rustls::Error::DecryptError;
        assert!(HttpError::of_the_verdict("catalog.agridata.tn", &not_a_verdict).is_none());
    }

    #[tokio::test]
    async fn an_ordinary_connect_failure_is_not_read_as_a_certificate_problem() {
        // The narrowing has to hold in both directions, or the new variant just
        // relabels every transport failure and loses the distinction it was
        // added to draw. Port 1 on loopback refuses; no network involved.
        let source = reqwest::Client::new()
            .get("http://127.0.0.1:1/")
            .send()
            .await
            .expect_err("a closed port refuses");

        assert!(
            HttpError::certificate_rejection("127.0.0.1", &source).is_none(),
            "a refused TCP connection is a transport failure, not a trust decision"
        );
    }
}

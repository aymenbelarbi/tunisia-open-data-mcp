//! The portal HTTP client.
//!
//! One [`PortalClient`] per portal, because rate limits, TLS profiles and timeouts are all
//! per-portal facts. Sharing a client across portals would mean sharing a token bucket,
//! and — worse — trusting the pinned Sectigo intermediate on hosts that have no business
//! with it.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use governor::{DefaultDirectRateLimiter, Jitter, Quota, RateLimiter};
use serde::de::DeserializeOwned;
use url::Url;

use crate::allowlist::HostAllowlist;
use crate::error::HttpError;
use crate::retry::RetryPolicy;
use crate::tls::{self, TlsProfile};

/// Default ceiling on a single response body.
///
/// The largest bulk export observed is `/catalog.jsonld` at 612 KB, so 32 MiB leaves
/// generous headroom for spreadsheet downloads while still bounding memory against a
/// hostile or broken upstream.
pub const DEFAULT_MAX_RESPONSE_BYTES: u64 = 32 * 1024 * 1024;

/// How a portal client behaves.
#[derive(Debug, Clone)]
pub struct PortalClientConfig {
    /// Requests per second.
    pub requests_per_second: u32,
    /// Burst allowance above the sustained rate.
    pub burst: u32,
    /// Connect timeout.
    pub connect_timeout: Duration,
    /// Whole-request timeout.
    pub request_timeout: Duration,
    /// Cap on a single response body.
    pub max_response_bytes: u64,
    /// Retry behaviour.
    pub retry: RetryPolicy,
    /// Value sent in `User-Agent`.
    pub user_agent: String,
}

impl Default for PortalClientConfig {
    /// 5 rps with burst 10, the default the per-MCP specs settled on.
    fn default() -> Self {
        Self {
            requests_per_second: 5,
            burst: 10,
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(60),
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            retry: RetryPolicy::default(),
            user_agent: concat!("tn-gov-data-mcp/", env!("CARGO_PKG_VERSION")).to_owned(),
        }
    }
}

/// A rate-limited, retrying, allowlisted HTTP client for one portal.
#[derive(Clone)]
pub struct PortalClient {
    inner: reqwest::Client,
    limiter: Arc<DefaultDirectRateLimiter>,
    allowlist: HostAllowlist,
    config: PortalClientConfig,
    tls_profile: TlsProfile,
}

impl std::fmt::Debug for PortalClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The rate limiter has no useful Debug output and the reqwest client's is noisy.
        f.debug_struct("PortalClient")
            .field("tls_profile", &self.tls_profile)
            .field("allowlist", &self.allowlist)
            .field("requests_per_second", &self.config.requests_per_second)
            .finish_non_exhaustive()
    }
}

impl PortalClient {
    /// Build a client for `host`, with **both** its TLS profile and its rate
    /// limit taken from measured portal behaviour.
    ///
    /// # The rate comes from the host, not from `config`
    ///
    /// This already derived [`TlsProfile`] from the host, because which
    /// certificate chain a portal needs is a fact about the portal rather than
    /// a caller's preference. How fast a portal may be addressed is the same
    /// kind of fact, and it was not treated that way: every caller passed
    /// [`PortalClientConfig::default`] and every portal therefore got the same
    /// guessed 5 rps — including [`crate::PortalClient`]s built for arbitrary
    /// hosts harvested from portal metadata, which nobody had considered at all.
    ///
    /// So [`RateProfile::for_host`] is applied over whatever `config` carries.
    /// The rest of `config` — response cap, user agent, connect timeout, retry
    /// policy — is honoured untouched, because none of it is per-portal.
    ///
    /// A caller that genuinely needs a rate this host is not configured for —
    /// the characterisation harness, which measures what the limit should be
    /// and so cannot be bound by it — should use [`Self::with_profile`], where
    /// nothing is derived and the intent is visible.
    ///
    /// # Errors
    ///
    /// Fails if the pinned certificate is unusable or expired, or if reqwest cannot build
    /// the underlying client.
    pub fn for_host(
        host: &str,
        allowlist: HostAllowlist,
        config: PortalClientConfig,
    ) -> Result<Self, HttpError> {
        let tls_profile = TlsProfile::for_host(host);
        let config = crate::rate::RateProfile::for_host(host).apply(config);
        // Retry is per-host too, and separately from rate: the rate profile answers
        // "how fast may this portal be addressed", the retry policy answers "how long
        // should we keep trying when it is not answering at all". One host's measured
        // failure mode does not fit the default, and folding that into `RateProfile`
        // would have put two unrelated decisions behind one name.
        let config = PortalClientConfig {
            retry: RetryPolicy::for_host(host),
            ..config
        };
        Self::with_profile(tls_profile, allowlist, config)
    }

    /// Build a client with an explicit TLS profile.
    ///
    /// # Errors
    ///
    /// As [`Self::for_host`].
    pub fn with_profile(
        tls_profile: TlsProfile,
        allowlist: HostAllowlist,
        config: PortalClientConfig,
    ) -> Result<Self, HttpError> {
        let inner = tls::build_client(
            tls_profile,
            config.connect_timeout,
            config.request_timeout,
            &config.user_agent,
            &allowlist,
        )?;

        let rps = NonZeroU32::new(config.requests_per_second).unwrap_or(NonZeroU32::MIN);
        let burst = NonZeroU32::new(config.burst.max(config.requests_per_second))
            .unwrap_or(NonZeroU32::MIN);
        let quota = Quota::per_second(rps).allow_burst(burst);

        Ok(Self {
            inner,
            limiter: Arc::new(RateLimiter::direct(quota)),
            allowlist,
            config,
            tls_profile,
        })
    }

    /// The TLS profile in force.
    #[must_use]
    pub fn tls_profile(&self) -> TlsProfile {
        self.tls_profile
    }

    /// GET a URL and deserialise the body as JSON.
    ///
    /// # Errors
    ///
    /// See [`HttpError`]. Note that a portal answering HTML with a 200 — which one host in
    /// this family does for every path — surfaces as [`HttpError::MalformedJson`] carrying
    /// the declared content type, rather than as a confusing serde error.
    pub async fn get_json<T: DeserializeOwned>(&self, url: &Url) -> Result<T, HttpError> {
        let (body, content_type, host) = self.get_bytes_with_type(url).await?;
        serde_json::from_slice(&body).map_err(|source| HttpError::MalformedJson {
            host,
            content_type,
            source,
        })
    }

    /// GET a URL and return the raw body, subject to the size cap.
    ///
    /// # Errors
    ///
    /// See [`HttpError`].
    pub async fn get_bytes(&self, url: &Url) -> Result<Vec<u8>, HttpError> {
        self.get_bytes_with_type(url).await.map(|(b, _, _)| b)
    }

    /// POST a body and return the raw response, subject to the same caps,
    /// rate limiting, retries and allowlist as a GET.
    ///
    /// # POST is a read verb on one portal in this family
    ///
    /// `dataportal.ins.tn` is a Prognoz WCF service whose *query* operations
    /// are POSTs carrying an XML `QueryMessage`. Nothing here mutates anything
    /// upstream — the family remains strictly read-only, and CI still fails the
    /// build if a portal write operation is referenced by name.
    ///
    /// Retries apply. That is safe precisely because these POSTs are reads: a
    /// repeated `GetStructure` costs the portal a second lookup and nothing
    /// else. Do not reach for this method for anything that is not idempotent.
    ///
    /// # Errors
    ///
    /// See [`HttpError`].
    pub async fn post_bytes(
        &self,
        url: &Url,
        content_type: &'static str,
        body: String,
    ) -> Result<Vec<u8>, HttpError> {
        self.send_with_retry(url, Some((content_type, body)))
            .await
            .map(|(b, _, _, _)| b)
    }

    /// Fetch a URL and return its response headers, discarding the body.
    ///
    /// # What this is for
    ///
    /// Asking a portal what it says about itself. Several CKAN deployments
    /// declare their own rate limits in `RateLimit-*` or `X-RateLimit-*`
    /// headers, and this project spent its first weeks throttling every portal
    /// at a guessed 5 rps without ever looking. The same call answers the CORS
    /// question, which `KNOWN-LIMITATIONS.md` has recorded as "not probed"
    /// since the beginning.
    ///
    /// A **GET**, not a HEAD, for the reason given in [`Self::attempt`]:
    /// `opendata.interieur.gov.tn` resets HEAD requests, and a probe that works
    /// on five portals and hangs on the sixth is worse than one extra body.
    /// The body is read and dropped rather than streamed away, so the response
    /// cap still applies.
    ///
    /// Header names are lowercased; HTTP header names are case-insensitive and
    /// portals in this family disagree about casing.
    ///
    /// # Errors
    ///
    /// See [`HttpError`]. A 4xx or 5xx is an error here as everywhere else, so
    /// a caller probing an endpoint that refuses learns that rather than
    /// receiving an empty map.
    pub async fn response_headers(
        &self,
        url: &Url,
    ) -> Result<std::collections::BTreeMap<String, String>, HttpError> {
        self.send_with_retry(url, None)
            .await
            .map(|(_, _, _, headers)| headers)
    }

    async fn get_bytes_with_type(&self, url: &Url) -> Result<(Vec<u8>, String, String), HttpError> {
        self.send_with_retry(url, None)
            .await
            .map(|(b, c, h, _)| (b, c, h))
    }

    /// Returns the body, the content type, the host, and the response headers.
    ///
    /// The headers ride along rather than being fetched by a second request:
    /// [`Self::response_headers`] would otherwise have to re-ask the portal for
    /// something the first response already carried.
    async fn send_with_retry(
        &self,
        url: &Url,
        body: Option<(&'static str, String)>,
    ) -> Result<(Vec<u8>, String, String, BTreeMap<String, String>), HttpError> {
        let host = self.allowlist.check(url)?;

        if url.scheme() == "http" && !self.tls_profile.is_plaintext() {
            return Err(HttpError::PlaintextNotPermitted { host });
        }

        let mut attempt: u32 = 0;
        loop {
            attempt = attempt.saturating_add(1);

            // Rate limit before every attempt, retries included: a retry storm is exactly
            // when a struggling portal least wants extra load.
            self.limiter
                .until_ready_with_jitter(Jitter::up_to(Duration::from_millis(50)))
                .await;

            match self.attempt(url, &host, attempt, body.as_ref()).await {
                Ok(out) => return Ok(out),
                Err(err) => {
                    if !err.is_transient() || !self.config.retry.should_retry(attempt) {
                        return Err(err);
                    }
                    let delay = match &err {
                        HttpError::RateLimited { retry_after, .. } => {
                            if *retry_after > self.config.retry.max_retry_after {
                                return Err(err);
                            }
                            *retry_after
                        }
                        _ => self.config.retry.backoff_for(attempt),
                    };
                    tracing::debug!(
                        host = %host,
                        attempt,
                        delay_ms = delay.as_millis(),
                        error = %err,
                        "retrying portal request"
                    );
                    tokio::time::sleep(delay).await;
                }
            }
        }
    }

    async fn attempt(
        &self,
        url: &Url,
        host: &str,
        attempt: u32,
        body: Option<&(&'static str, String)>,
    ) -> Result<(Vec<u8>, String, String, BTreeMap<String, String>), HttpError> {
        // GET rather than HEAD throughout: opendata.interieur.gov.tn resets HEAD requests.
        let request = match body {
            Some((content_type, payload)) => self
                .inner
                .post(url.clone())
                .header(reqwest::header::CONTENT_TYPE, *content_type)
                .body(payload.clone()),
            None => self.inner.get(url.clone()),
        };

        let response = request.send().await.map_err(|source| {
            // A redirect refused by the allowlist policy is our decision, not the
            // portal's failure. Reported as itself so a caller can tell "this portal
            // tried to send us somewhere we do not go" from "this portal is down" —
            // and so it is not retried, because retrying will refuse it again.
            if let Some(refusal) = source
                .is_redirect()
                .then(|| redirect_refusal(&source))
                .flatten()
            {
                return refusal;
            }
            // A rejected certificate is separated out here, before the failure
            // is called transport. It is not retried and it does not describe
            // the portal — see `HttpError::CertificateRejected`.
            HttpError::certificate_rejection(host, &source).unwrap_or(HttpError::Transport {
                host: host.to_owned(),
                attempts: attempt,
                source,
            })
        })?;

        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();

        if status.as_u16() == 429 {
            let retry_after = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .map_or(Duration::from_secs(1), Duration::from_secs);
            return Err(HttpError::RateLimited {
                host: host.to_owned(),
                retry_after,
            });
        }

        if status.is_server_error() {
            return Err(HttpError::UpstreamServerError {
                host: host.to_owned(),
                status: status.as_u16(),
                attempts: attempt,
            });
        }

        if status.is_client_error() {
            let body = self.read_capped(response, host).await.unwrap_or_default();
            let excerpt: String = String::from_utf8_lossy(&body).chars().take(200).collect();
            return Err(HttpError::UpstreamClientError {
                host: host.to_owned(),
                status: status.as_u16(),
                body_excerpt: excerpt,
            });
        }

        let headers: BTreeMap<String, String> = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                value
                    .to_str()
                    .ok()
                    .map(|v| (name.as_str().to_ascii_lowercase(), v.to_owned()))
            })
            .collect();

        let body = self.read_capped(response, host).await?;
        Ok((body, content_type, host.to_owned(), headers))
    }

    /// Read a body, abandoning it the moment it crosses the cap.
    ///
    /// Streaming rather than `bytes()` so a hostile or broken upstream cannot force an
    /// unbounded allocation before we notice.
    async fn read_capped(
        &self,
        response: reqwest::Response,
        host: &str,
    ) -> Result<Vec<u8>, HttpError> {
        let limit = self.config.max_response_bytes;

        if let Some(len) = response.content_length()
            && len > limit
        {
            return Err(HttpError::ResponseTooLarge {
                host: host.to_owned(),
                limit_bytes: limit,
            });
        }

        let mut out: Vec<u8> = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|source| HttpError::Transport {
                host: host.to_owned(),
                attempts: 1,
                source,
            })?;
            if out.len().saturating_add(chunk.len()) as u64 > limit {
                return Err(HttpError::ResponseTooLarge {
                    host: host.to_owned(),
                    limit_bytes: limit,
                });
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }
}

/// Recover the allowlist refusal a redirect policy raised, if that is what happened.
///
/// `reqwest` wraps whatever the policy returned, so the variant is one level down the
/// error chain. Downcast rather than match on the formatted text, for the reason
/// `HttpError::certificate_rejection` gives at length: a string match stops working the
/// day the wrapper is reworded, and starts matching the day a portal serves a body that
/// happens to contain the word.
fn redirect_refusal(source: &reqwest::Error) -> Option<HttpError> {
    let mut next: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(source);
    while let Some(err) = next {
        if let Some(HttpError::RedirectedOffAllowlist { from, to }) =
            err.downcast_ref::<HttpError>()
        {
            return Some(HttpError::RedirectedOffAllowlist {
                from: from.clone(),
                to: to.clone(),
            });
        }
        next = std::error::Error::source(err);
    }
    None
}

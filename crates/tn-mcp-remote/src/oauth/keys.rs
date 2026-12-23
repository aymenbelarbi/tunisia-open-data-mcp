//! The issuer's keys: where they are fetched from, and how they are kept fresh.
//!
//! This is the one place in the programs that fetches something other than a portal. It
//! sends a `GET` with no credential to the host the operator configured, or the one that
//! host's own metadata names, and nothing else: no other method, no request built from what
//! a caller sent. `tests/conformance/tests/read_only.rs` holds it to that. No tool can reach
//! it.

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use reqwest::Url;
use serde::Deserialize;
use tn_observability::Metrics;
use tokio_util::sync::CancellationToken;

use super::jwt::{Claims, KeySet, Parsed, TokenProblem};
use super::{OauthConfig, is_https_or_loopback, is_loopback};

/// How long one fetch may take, from start to end.
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);
/// The most bytes read of a key set or a metadata document.
const MAXIMUM_DOCUMENT_BYTES: usize = 256 * 1024;
/// The most redirects followed.
const MAXIMUM_REDIRECTS: usize = 3;

/// The issuer's keys could not be had.
#[derive(Debug, thiserror::Error)]
pub enum KeyFetchError {
    /// The HTTP client could not be built.
    #[error("the client that fetches the issuer's keys could not be built")]
    Client(#[source] reqwest::Error),
    /// The request failed: the host, its certificate, a redirect refused or the time limit.
    #[error("the issuer's document at {url} could not be fetched")]
    Request {
        /// What was asked for.
        url: String,
        /// Why it failed.
        #[source]
        source: reqwest::Error,
    },
    /// The answer was not `200`.
    #[error("the issuer answered {status} for {url}")]
    Status {
        /// What was asked for.
        url: String,
        /// The status.
        status: u16,
    },
    /// The document is over the size limit.
    #[error("the issuer's document at {url} is over {MAXIMUM_DOCUMENT_BYTES} bytes")]
    TooLarge {
        /// What was asked for.
        url: String,
    },
    /// The key set is not one, or nothing in it can check a token.
    #[error(
        "the key set at {url} holds no usable key: an RSA key of 2048 bits or more, an EC key \
         on P-256 or P-384, or an Ed25519 key, for signatures"
    )]
    NoUsableKey {
        /// What was asked for.
        url: String,
    },
    /// Neither metadata document names a key set.
    #[error(
        "no key set was found from TN_MCP_OAUTH_ISSUER: neither {oauth} nor {openid} gave a \
         document with a usable `jwks_uri`. Set TN_MCP_OAUTH_JWKS_URL if the issuer publishes \
         its keys elsewhere"
    )]
    NotDiscovered {
        /// The RFC 8414 document's address.
        oauth: String,
        /// The OpenID Connect discovery document's address.
        openid: String,
    },
    /// The metadata names another issuer than the one configured.
    #[error(
        "the metadata at {url} names another issuer than TN_MCP_OAUTH_ISSUER. The two must be \
         the same text, a final `/` included"
    )]
    WrongIssuer {
        /// Where the document was.
        url: String,
    },
    /// A configured address is not a URL. [`OauthConfig::resolve`] refuses such a setting
    /// first; this is for a configuration built by hand.
    #[error("an OAuth setting is not a URL")]
    BadUrl,
}

/// The keys in force, and what is needed to replace them.
pub(crate) struct KeyStore {
    client: reqwest::Client,
    url: Url,
    keys: RwLock<Arc<KeySet>>,
    /// When a fetch was last made for an unknown key. Held while a fetch runs, so there is
    /// one at a time.
    asked: Arc<tokio::sync::Mutex<Option<Instant>>>,
    refresh_interval: Duration,
    unknown_key_interval: Duration,
    metrics: Arc<Metrics>,
}

impl KeyStore {
    /// Find the key set and fetch it.
    pub(crate) async fn start(
        config: &OauthConfig,
        metrics: Arc<Metrics>,
    ) -> Result<Self, KeyFetchError> {
        let issuer = Url::parse(&config.issuer).map_err(|_| KeyFetchError::BadUrl)?;
        let given = match &config.jwks_url {
            Some(url) => Some(Url::parse(url).map_err(|_| KeyFetchError::BadUrl)?),
            None => None,
        };
        let client = client(is_loopback(given.as_ref().unwrap_or(&issuer)))?;
        let url = match given {
            Some(url) => url,
            None => discover(&client, &config.issuer, &issuer).await?,
        };
        let keys = fetch_keys(&client, &url).await?;
        tracing::info!(url = %url, keys = keys.len(), "OAuth mode: the issuer's keys are loaded");
        Ok(Self {
            client,
            url,
            keys: RwLock::new(Arc::new(keys)),
            asked: Arc::default(),
            refresh_interval: config.key_refresh_interval,
            unknown_key_interval: config.unknown_key_interval,
            metrics,
        })
    }

    fn current(&self) -> Arc<KeySet> {
        let guard = self
            .keys
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(&guard)
    }

    /// Check a token's signature. A token that names a key not held causes one fetch, at
    /// most once in the interval, and is then checked again.
    pub(crate) async fn verify(
        self: &Arc<Self>,
        token: &Parsed<'_>,
    ) -> Result<Claims, TokenProblem> {
        let keys = self.current();
        if token.names_a_key_missing_from(&keys) {
            self.refresh_for_unknown_key(token).await;
        }
        token.verify(&self.current())
    }

    async fn refresh_for_unknown_key(self: &Arc<Self>, token: &Parsed<'_>) {
        let mut asked = Arc::clone(&self.asked).lock_owned().await;
        // Another request may have fetched while this one waited.
        if !token.names_a_key_missing_from(&self.current()) {
            return;
        }
        let now = Instant::now();
        if asked.is_some_and(|at| now.duration_since(at) < self.unknown_key_interval) {
            return;
        }
        *asked = Some(now);
        // A task of its own: a caller that hangs up would otherwise end the fetch, and no
        // other could be made until the interval has passed.
        let store = Arc::clone(self);
        let fetch = tokio::spawn(async move {
            store.refresh().await;
            drop(asked);
        });
        let _ = fetch.await;
    }

    /// Fetch the set again. A failure keeps the one in force, and is logged and counted.
    async fn refresh(&self) {
        match fetch_keys(&self.client, &self.url).await {
            Ok(keys) => {
                tracing::debug!(keys = keys.len(), "the issuer's keys were fetched again");
                *self
                    .keys
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(keys);
            }
            Err(error) => {
                self.metrics.record_oauth_key_refresh_failure();
                tracing::warn!(
                    event = "oauth_keys_not_refreshed",
                    boot = tn_observability::boot_id(),
                    error = %error,
                    cause = std::error::Error::source(&error).map(tracing::field::display),
                    "the issuer's keys could not be fetched again; the last good set stays in force"
                );
            }
        }
    }

    /// Fetch the set at every interval until `stop`.
    pub(crate) async fn keep_fresh(&self, stop: CancellationToken) {
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                () = tokio::time::sleep(self.refresh_interval) => {}
            }
            // The lock keeps this fetch and one for an unknown key apart.
            let asked = self.asked.lock().await;
            self.refresh().await;
            drop(asked);
        }
    }
}

/// A client that follows a redirect only to `https`, and gives up in ten seconds. A loopback
/// issuer is asked directly, never through a proxy.
fn client(loopback: bool) -> Result<reqwest::Client, KeyFetchError> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.url().scheme() != "https" {
            attempt.error("a redirect to a URL that is not https")
        } else if attempt.previous().len() > MAXIMUM_REDIRECTS {
            attempt.error("too many redirects")
        } else {
            attempt.follow()
        }
    });
    let builder = reqwest::Client::builder()
        .redirect(policy)
        .timeout(FETCH_TIMEOUT);
    let builder = if loopback {
        builder.no_proxy()
    } else {
        builder
    };
    builder.build().map_err(KeyFetchError::Client)
}

/// `GET` a JSON document, at most [`MAXIMUM_DOCUMENT_BYTES`] of it.
async fn fetch(client: &reqwest::Client, url: &Url) -> Result<Vec<u8>, KeyFetchError> {
    let failed = |source: reqwest::Error| KeyFetchError::Request {
        url: url.to_string(),
        source: source.without_url(),
    };
    let mut response = client
        .get(url.clone())
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .map_err(failed)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(KeyFetchError::Status {
            url: url.to_string(),
            status: response.status().as_u16(),
        });
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if body.len() + chunk.len() > MAXIMUM_DOCUMENT_BYTES {
            return Err(KeyFetchError::TooLarge {
                url: url.to_string(),
            });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn fetch_keys(client: &reqwest::Client, url: &Url) -> Result<KeySet, KeyFetchError> {
    KeySet::read(&fetch(client, url).await?).ok_or_else(|| KeyFetchError::NoUsableKey {
        url: url.to_string(),
    })
}

/// The members read of either metadata document.
#[derive(Deserialize)]
struct IssuerMetadata {
    issuer: String,
    #[serde(default)]
    jwks_uri: Option<String>,
}

/// Where an issuer's two metadata documents are: RFC 8414 puts its well-known path before
/// the issuer's own, OpenID Connect Discovery after it.
fn metadata_urls(issuer: &Url) -> [Url; 2] {
    let own = issuer.path().trim_end_matches('/').to_owned();
    let at = |path: String| {
        let mut url = issuer.clone();
        url.set_path(&path);
        url
    };
    [
        at(format!("/.well-known/oauth-authorization-server{own}")),
        at(format!("{own}/.well-known/openid-configuration")),
    ]
}

/// Find the key set from the issuer's metadata. A document that names another issuer ends
/// the search: it is a wrong setting or a wrong server, and neither should be worked around.
async fn discover(
    client: &reqwest::Client,
    configured: &str,
    issuer: &Url,
) -> Result<Url, KeyFetchError> {
    let [oauth, openid] = metadata_urls(issuer);
    for url in [&oauth, &openid] {
        let document = match fetch(client, url).await {
            Ok(document) => document,
            Err(error) => {
                tracing::info!(
                    error = %error,
                    cause = std::error::Error::source(&error).map(tracing::field::display),
                    "no issuer metadata here"
                );
                continue;
            }
        };
        let Ok(metadata) = serde_json::from_slice::<IssuerMetadata>(&document) else {
            tracing::info!(url = %url, "this is not issuer metadata");
            continue;
        };
        if metadata.issuer != configured {
            return Err(KeyFetchError::WrongIssuer {
                url: url.to_string(),
            });
        }
        if let Some(keys) = metadata
            .jwks_uri
            .and_then(|uri| Url::parse(&uri).ok())
            // A loopback address is only for an issuer that is itself on this machine.
            .filter(|uri| is_https_or_loopback(uri) && (!is_loopback(uri) || is_loopback(issuer)))
        {
            return Ok(keys);
        }
    }
    Err(KeyFetchError::NotDiscovered {
        oauth: oauth.to_string(),
        openid: openid.to_string(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn the_metadata_addresses_follow_each_standard() {
        let at =
            |issuer: &str| metadata_urls(&Url::parse(issuer).unwrap()).map(|url| url.to_string());
        assert_eq!(
            at("https://a.example"),
            [
                "https://a.example/.well-known/oauth-authorization-server",
                "https://a.example/.well-known/openid-configuration"
            ]
        );
        assert_eq!(
            at("https://a.example/tenant/"),
            [
                "https://a.example/.well-known/oauth-authorization-server/tenant",
                "https://a.example/tenant/.well-known/openid-configuration"
            ]
        );
    }
}

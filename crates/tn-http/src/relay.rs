//! The second way to a Tunisian site: a relay that runs inside the country.
//!
//! Many Tunisian public sites answer only inside Tunisia. Measured on 2027-01-01 and
//! 2027-01-02, the statistics institute, the national catalogue, and the ministries of finance
//! and energy answered a probe in Tunis and none in France, Germany, the United States or
//! Egypt (`docs/07-reference/GEO-RECON-2027-01.md`). An operator who has a machine in Tunisia
//! can run `tn-relay` on it and give its address here in `TN_RELAY_URL`.
//!
//! # The order of the two ways
//!
//! 1. This process asks the site itself, and waits 4 seconds for a connection instead of 10.
//! 2. If the site did not send the first byte of an answer, the relay is asked the same thing.
//! 3. For ten minutes the site is then asked through the relay first. After that it is asked
//!    directly again, so that the relay carries nothing on the days the sites are open.
//!
//! An answer from the site ends it, whatever its status: a 404 or a 500 is the site speaking,
//! and the relay would bring back the same. A refused certificate ends it too. When the relay
//! itself cannot be used, it is left alone for a minute and the site is asked directly.
//!
//! Without `TN_RELAY_URL` none of this happens and every request is what it was.
//!
//! # What goes through it
//!
//! Only what this client would have sent itself. The allowlist, the refusal of plain HTTP, the
//! rate limit and the size cap are applied here before a request leaves for the relay, and the
//! relay applies them again with the same code. [`relayed_hosts`] is the whole set of sites it
//! can be asked for.
//!
//! # What both ends share
//!
//! This module is the one definition of the exchange, used by `tn-relay` as well: the request
//! ([`RelayRequest`]), the refusals ([`Refusal`]) and the names of the headers. The address of
//! the page travels in the request's body, so that a tunnel or proxy on the way, which logs
//! addresses, learns nothing about what was asked.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use tokio::time::Instant;
use url::Url;

use crate::error::HttpError;

/// How long a connection to a site is waited for when the relay stands behind it. A site that
/// drops packets would otherwise cost the full ten seconds before the relay is asked.
pub const CONNECT_WAIT_BEFORE_RELAY: Duration = Duration::from_secs(4);

/// How long a site that did not answer directly is asked through the relay first.
pub const DIRECT_RETRIED_AFTER: Duration = Duration::from_secs(600);

/// How long a relay that could not be used is left alone.
pub const RELAY_RETRIED_AFTER: Duration = Duration::from_secs(60);

/// How much longer than the site's own time limit the relay is waited for. The relay gives the
/// site that limit itself, and has to be heard when it says that the site did not answer.
const WAIT_FOR_THE_RELAY: Duration = Duration::from_secs(15);

/// Shortest token accepted, the same as for the programs' own remote mode: 128 bits of hex.
pub const MINIMUM_RELAY_TOKEN_LENGTH: usize = 32;

/// The path requests are posted to, below the address in `TN_RELAY_URL`.
pub const FETCH_PATH: &str = "fetch";

/// The header by which an answer says a relay wrote it. Its value is [`PROTOCOL`].
pub const PROTOCOL_HEADER: &str = "tn-relay";

/// The version of this exchange.
pub const PROTOCOL: &str = "1";

/// The header that carries the status the site answered with.
pub const STATUS_HEADER: &str = "tn-relay-status";

/// The header that carries the code of a [`Refusal`].
pub const REFUSAL_HEADER: &str = "tn-relay-refusal";

/// The header by which the relay says that it read the site without encryption, because the
/// site serves no HTTPS ([`crate::plain_http`]). Left out of every other answer.
pub const IN_THE_CLEAR_HEADER: &str = "tn-relay-in-the-clear";

/// What is put before the name of each header of the site's answer.
pub const ORIGIN_HEADER_PREFIX: &str = "tn-origin-";

/// The largest request the relay reads. The longest thing asked is a query of the statistics
/// portal, a few kilobytes of XML.
pub const MAX_REQUEST_BYTES: usize = 256 * 1024;

/// How many headers of a site's answer are handed on.
const MAX_ORIGIN_HEADERS: usize = 64;

/// Tunisian sites the relay is never asked for, each with the reason.
///
/// A relay carries the project's name to the site on every request, so it asks only where the
/// site's robots file could be read. These could not be: nobody answered, inside Tunisia
/// either, or the site answered with an error, which RFC 9309 tells a program to take as "stay
/// away". A name leaves the list with a dated reading in
/// `docs/07-reference/GEO-RECON-2027-01.md` and an entry in `tn-relay`'s table of rules.
const NEVER_RELAYED: &[(&str, &str)] = &[
    (
        "catalogue-data.transport.tn",
        "answered from nowhere on 2027-01-01 and 2027-01-02, inside Tunisia included",
    ),
    (
        "data.transport.tn",
        "answered from nowhere on 2027-01-01 and 2027-01-02, inside Tunisia included",
    ),
    (
        "s3-data.transport.tn",
        "answered from nowhere on 2027-01-02, inside Tunisia included",
    ),
    (
        "www.commune-metouia.gov.tn",
        "answered from nowhere on 2027-01-02, inside Tunisia included",
    ),
    (
        "www.commune-jendouba.gov.tn",
        "answered from nowhere on 2027-01-02, inside Tunisia included",
    ),
    (
        "registre.data.gov.tn",
        "its robots file answered 502 on 2027-01-02",
    ),
    (
        "opendata.interieur.gov.tn",
        "its robots file could not be read on 2027-01-01 and 2027-01-02",
    ),
    (
        "www.bct.gov.tn",
        "its robots file could not be read on 2027-01-01 and 2027-01-02",
    ),
];

/// The sites the relay may be asked for: every Tunisian host on the recorded lists, except
/// those of `NEVER_RELAYED`.
#[must_use]
pub fn relayed_hosts() -> Vec<&'static str> {
    let mut hosts: Vec<&'static str> = crate::allowlist::every_host()
        .filter(|host| is_tunisian(host) && !is_never_relayed(host))
        .collect();
    hosts.sort_unstable();
    hosts.dedup();
    hosts
}

/// The Tunisian hosts of the recorded lists that the relay is not asked for, with the reason.
#[must_use]
pub fn never_relayed_hosts() -> &'static [(&'static str, &'static str)] {
    NEVER_RELAYED
}

fn is_tunisian(host: &str) -> bool {
    host.ends_with(".tn")
}

fn is_never_relayed(host: &str) -> bool {
    NEVER_RELAYED.iter().any(|(name, _)| *name == host)
}

// ---------------------------------------------------------------------------
// The exchange
// ---------------------------------------------------------------------------

/// What a program asks the relay to read.
///
/// A GET of one address, in one of the forms this client sends, or one of the statistics
/// portal's read-only queries, which its service takes by POST. Nothing else can be said in
/// it: there is no field for another method or for a header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayRequest {
    /// The address, which has to be on a host of [`relayed_hosts`].
    pub url: String,
    /// The bytes wanted of a file, where not all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<RelayPart>,
    /// Whether the request is for the data a page of the site loads for itself
    /// ([`crate::PortalClient::get_feed`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feed: bool,
    /// The body of a query of the statistics portal ([`crate::READ_ONLY_POST_PATHS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<RelayQuery>,
}

/// Some bytes of a file, counted from 0, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayPart {
    /// The first byte.
    pub first: u64,
    /// The last byte.
    pub last: u64,
}

/// The body of a query, and its type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayQuery {
    /// The `Content-Type` it is sent with.
    pub content_type: String,
    /// The query.
    pub body: String,
}

/// Why the relay did not bring an answer of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The bearer token is missing or not one of the relay's.
    Unauthorised,
    /// The request is not in the form of [`RelayRequest`].
    BadRequest,
    /// The relay does not read that address: its host, its port, the site's robots rules, or a
    /// redirect it answered with.
    NotAllowed,
    /// This token, or the relay as a whole, has made too many requests.
    TooManyRequests,
    /// The answer is larger than the relay carries.
    TooLarge,
    /// The site did not answer the relay either.
    Unanswered,
    /// The relay refused the site's certificate.
    Certificate,
    /// The relay failed for a reason of its own.
    Failed,
}

impl Refusal {
    /// Every refusal, for the tests of both ends.
    pub const ALL: [Self; 8] = [
        Self::Unauthorised,
        Self::BadRequest,
        Self::NotAllowed,
        Self::TooManyRequests,
        Self::TooLarge,
        Self::Unanswered,
        Self::Certificate,
        Self::Failed,
    ];

    /// The word in [`REFUSAL_HEADER`].
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unauthorised => "unauthorised",
            Self::BadRequest => "bad_request",
            Self::NotAllowed => "not_allowed",
            Self::TooManyRequests => "too_many_requests",
            Self::TooLarge => "too_large",
            Self::Unanswered => "unanswered",
            Self::Certificate => "certificate",
            Self::Failed => "failed",
        }
    }

    /// The HTTP status it is answered with.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::Unauthorised => 401,
            Self::BadRequest => 400,
            Self::NotAllowed => 403,
            Self::TooManyRequests => 429,
            Self::TooLarge => 413,
            Self::Unanswered | Self::Certificate => 502,
            Self::Failed => 500,
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|refusal| refusal.code() == code)
    }
}

/// The headers of a site's answer, renamed for the way back: [`ORIGIN_HEADER_PREFIX`] before
/// each name.
///
/// Headers that speak of one connection or of how the body was packed are left out, because
/// the body travels again in another connection and another packing. So are cookies, which
/// this client does not keep.
#[must_use]
pub fn origin_headers(headers: &BTreeMap<String, String>) -> Vec<(HeaderName, HeaderValue)> {
    const LEFT_OUT: &[&str] = &[
        "connection",
        "content-encoding",
        "content-length",
        "keep-alive",
        "proxy-authenticate",
        "set-cookie",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ];
    headers
        .iter()
        .filter(|(name, _)| !LEFT_OUT.contains(&name.as_str()))
        .filter_map(|(name, value)| {
            let name = HeaderName::try_from(format!("{ORIGIN_HEADER_PREFIX}{name}")).ok()?;
            Some((name, HeaderValue::from_str(value).ok()?))
        })
        .take(MAX_ORIGIN_HEADERS)
        .collect()
}

/// The reverse of [`origin_headers`].
fn headers_of_the_site(headers: &HeaderMap) -> HeaderMap {
    headers
        .iter()
        .filter_map(|(name, value)| {
            let name = name.as_str().strip_prefix(ORIGIN_HEADER_PREFIX)?;
            Some((HeaderName::try_from(name).ok()?, value.clone()))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

/// What is wrong with the relay's settings. No message carries the token.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RelaySettingsError {
    /// `TN_RELAY_URL` is not an address.
    #[error("TN_RELAY_URL is not an address: {reason}")]
    NotAnAddress {
        /// What the parser said.
        reason: String,
    },
    /// The address is not `https`, and not on this machine.
    #[error(
        "TN_RELAY_URL has to start with https://. Plain http:// is accepted only for a tunnel \
         that ends on this machine, such as http://127.0.0.1:8090: the token would cross a \
         network unencrypted otherwise"
    )]
    NotEncrypted,
    /// The address holds more than a scheme, a host, a port and a path.
    #[error("TN_RELAY_URL holds a user name, a query or a fragment; give the address alone")]
    MoreThanAnAddress,
    /// No token was given.
    #[error(
        "TN_RELAY_URL is set and no token is. Put the token the relay's operator gave you in \
         TN_RELAY_TOKEN, or its file's path in TN_RELAY_TOKEN_FILE"
    )]
    NoToken,
    /// Two tokens were given.
    #[error("TN_RELAY_TOKEN and TN_RELAY_TOKEN_FILE are both set; keep one")]
    TokenInTwoPlaces,
    /// The token's file could not be used.
    #[error("TN_RELAY_TOKEN_FILE could not be read: {reason}")]
    TokenFile {
        /// Why.
        reason: String,
    },
    /// The token cannot be one the relay gave.
    #[error(
        "the relay's token has to be at least {MINIMUM_RELAY_TOKEN_LENGTH} printable characters \
         without spaces"
    )]
    NotAToken,
    /// A token was given and no address.
    #[error("a relay token is set and TN_RELAY_URL is not")]
    TokenWithoutAddress,
}

/// Where the relay is, and the token it wants.
#[derive(Clone, PartialEq, Eq)]
pub struct RelaySettings {
    address: Url,
    token: String,
}

impl std::fmt::Debug for RelaySettings {
    /// Prints neither the address nor the token: both are the operator's.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RelaySettings").finish_non_exhaustive()
    }
}

impl RelaySettings {
    /// Settings given directly, by a test.
    ///
    /// # Errors
    ///
    /// As [`Self::resolve`].
    pub fn new(address: &str, token: &str) -> Result<Self, RelaySettingsError> {
        let address = Url::parse(address.trim()).map_err(|e| RelaySettingsError::NotAnAddress {
            reason: e.to_string(),
        })?;
        if !(address.scheme() == "https" || address.scheme() == "http" && on_this_machine(&address))
        {
            return Err(RelaySettingsError::NotEncrypted);
        }
        if !address.username().is_empty()
            || address.password().is_some()
            || address.query().is_some()
            || address.fragment().is_some()
        {
            return Err(RelaySettingsError::MoreThanAnAddress);
        }
        let token = token.trim();
        if token.len() < MINIMUM_RELAY_TOKEN_LENGTH
            || !token.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(RelaySettingsError::NotAToken);
        }
        Ok(Self {
            address,
            token: token.to_owned(),
        })
    }

    /// Read `TN_RELAY_URL`, `TN_RELAY_TOKEN` and `TN_RELAY_TOKEN_FILE`. `None` when no relay
    /// is configured.
    ///
    /// # Errors
    ///
    /// [`RelaySettingsError`] for settings that cannot work, so that a program refuses to
    /// start instead of leaving its user without the relay they configured.
    pub fn from_env() -> Result<Option<Self>, RelaySettingsError> {
        Self::resolve(|name| std::env::var(name).ok())
    }

    /// As [`Self::from_env`], with the variables read by `get`.
    ///
    /// # Errors
    ///
    /// As [`Self::from_env`].
    pub fn resolve(
        get: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, RelaySettingsError> {
        let given = |name| get(name).filter(|value| !value.trim().is_empty());
        let (token, file) = (given("TN_RELAY_TOKEN"), given("TN_RELAY_TOKEN_FILE"));
        let Some(address) = given("TN_RELAY_URL") else {
            return if token.is_some() || file.is_some() {
                Err(RelaySettingsError::TokenWithoutAddress)
            } else {
                Ok(None)
            };
        };
        let token = match (token, file) {
            (Some(_), Some(_)) => return Err(RelaySettingsError::TokenInTwoPlaces),
            (Some(token), None) => token,
            (None, Some(path)) => token_in(&path)?,
            (None, None) => return Err(RelaySettingsError::NoToken),
        };
        Self::new(&address, &token).map(Some)
    }
}

/// Whether the address is this machine's own, by its number or as `localhost`.
fn on_this_machine(address: &Url) -> bool {
    match address.host() {
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        Some(url::Host::Domain(name)) => name == "localhost",
        None => false,
    }
}

/// The first line of the token's file. Only its beginning is read: a token is one short line.
fn token_in(path: &str) -> Result<String, RelaySettingsError> {
    use std::io::Read as _;
    let failed = |e: std::io::Error| RelaySettingsError::TokenFile {
        reason: e.to_string(),
    };
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(failed)?
        .take(4096)
        .read_to_string(&mut text)
        .map_err(failed)?;
    Ok(text.lines().next().unwrap_or_default().trim().to_owned())
}

// ---------------------------------------------------------------------------
// The client's side
// ---------------------------------------------------------------------------

/// What the relay brought back: the site's status and headers, and a body still to be read.
pub(crate) struct Brought {
    pub(crate) status: reqwest::StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) response: reqwest::Response,
    pub(crate) in_the_clear: bool,
}

/// Why the relay brought nothing.
#[derive(Debug)]
pub(crate) enum NotBrought {
    /// The site did not answer the relay either.
    Unanswered,
    /// Something the site's own failure types describe: an oversized answer, a certificate.
    Site(HttpError),
    /// The relay did not do its part. The text is written here, not by the relay.
    Relay(String),
}

/// Which way a site is asked first, and until when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    Relay,
    /// The relay said it does not read this address, so asking it again wastes a request.
    Direct,
}

/// A configured relay, and what was learnt about which way each site answers.
///
/// One value for the whole process, shared by every client, so that the first request to find
/// a site closed spares the others the wait.
pub struct Relay {
    endpoint: Url,
    token: HeaderValue,
    client: reqwest::Client,
    /// The sites it may be asked for.
    sites: BTreeSet<String>,
    /// Keyed by host, and only hosts of `sites`, which bounds it.
    learnt: Mutex<HashMap<String, (First, Instant)>>,
    resting_until: Mutex<Option<Instant>>,
}

impl std::fmt::Debug for Relay {
    /// Prints neither the address nor the token.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Relay").finish_non_exhaustive()
    }
}

impl Relay {
    /// A relay with these settings, for the sites of [`relayed_hosts`].
    ///
    /// # Errors
    ///
    /// [`HttpError::ClientBuild`] when its HTTP client cannot be built.
    pub fn new(settings: &RelaySettings) -> Result<Self, HttpError> {
        Self::for_sites(settings, relayed_hosts())
    }

    /// As [`Self::new`], for other sites: a test's stand-in has an address of its own.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn for_sites<'a>(
        settings: &RelaySettings,
        sites: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, HttpError> {
        let mut endpoint = settings.address.clone();
        // `TN_RELAY_URL` may end in a path, with or without its slash.
        let base = endpoint.path().trim_end_matches('/').to_owned();
        endpoint.set_path(&format!("{base}/{FETCH_PATH}"));
        // The settings admit only characters a header can carry, so this does not fail.
        let mut token = HeaderValue::from_str(&format!("Bearer {}", settings.token))
            .unwrap_or_else(|_| HeaderValue::from_static("Bearer"));
        token.set_sensitive(true);
        let client = reqwest::Client::builder()
            .user_agent(crate::client::USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            // A relay answers itself. A redirect would carry the token elsewhere.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(HttpError::ClientBuild)?;
        Ok(Self {
            endpoint,
            token,
            client,
            sites: sites.into_iter().map(str::to_owned).collect(),
            learnt: Mutex::new(HashMap::new()),
            resting_until: Mutex::new(None),
        })
    }

    /// The relay this process was configured with, or `None`.
    ///
    /// Settings that cannot work are refused when a program starts
    /// (`tn_mcp_remote::runtime::preflight`), so here they only mean that there is none.
    #[must_use]
    pub fn of_this_process() -> Option<Arc<Self>> {
        static RELAY: LazyLock<Option<Arc<Relay>>> = LazyLock::new(|| {
            let settings = match RelaySettings::from_env() {
                Ok(settings) => settings?,
                Err(error) => {
                    tracing::error!(%error, "the relay's settings cannot be used; no relay is asked");
                    return None;
                }
            };
            match Relay::new(&settings) {
                Ok(relay) => {
                    tracing::info!(
                        sites = relayed_hosts().len(),
                        "a relay is configured: a Tunisian site that does not answer this \
                         program is asked through it"
                    );
                    Some(Arc::new(relay))
                }
                Err(error) => {
                    tracing::error!(%error, "the relay's client could not be built; no relay is asked");
                    None
                }
            }
        });
        RELAY.clone()
    }

    /// Whether a request for `host` may go through this relay.
    #[must_use]
    pub fn reads(&self, host: &str) -> bool {
        self.sites
            .contains(&host.trim_end_matches('.').to_ascii_lowercase())
    }

    /// Whether `host` is to be asked directly before the relay.
    pub(crate) fn asks_directly_first(&self, host: &str) -> bool {
        self.is_resting() || self.learnt_about(host) != Some(First::Relay)
    }

    /// Whether the relay is to be asked about `host` at all, now.
    pub(crate) fn can_be_asked(&self, host: &str) -> bool {
        !self.is_resting() && self.learnt_about(host) != Some(First::Direct)
    }

    /// `host` did not answer directly.
    pub(crate) fn did_not_answer(&self, host: &str) {
        self.learn(host, First::Relay);
    }

    /// `host` answered directly: nothing is remembered against it.
    pub(crate) fn answered(&self, host: &str) {
        self.learnt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(host);
    }

    fn learn(&self, host: &str, first: First) {
        self.learnt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                host.to_owned(),
                (first, Instant::now() + DIRECT_RETRIED_AFTER),
            );
    }

    fn learnt_about(&self, host: &str) -> Option<First> {
        self.learnt
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(host)
            .filter(|(_, until)| *until > Instant::now())
            .map(|(first, _)| *first)
    }

    fn is_resting(&self) -> bool {
        self.resting_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|until| until > Instant::now())
    }

    /// Leave the relay alone for a while, and say why once.
    fn rest(&self, reason: &str) {
        *self
            .resting_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now() + RELAY_RETRIED_AFTER);
        tracing::warn!(
            reason,
            retried_after_secs = RELAY_RETRIED_AFTER.as_secs(),
            "the relay cannot be used; sites are asked directly until it is tried again"
        );
    }

    /// Ask the relay for what `request` names on `host`.
    pub(crate) async fn bring(
        &self,
        host: &str,
        request: &RelayRequest,
        timeout: Duration,
        limit_bytes: u64,
    ) -> Result<Brought, NotBrought> {
        let body = serde_json::to_vec(request)
            .map_err(|e| NotBrought::Relay(format!("the request could not be written: {e}")))?;
        let sent = self
            .client
            .post(self.endpoint.clone())
            .header(reqwest::header::AUTHORIZATION, self.token.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .timeout(timeout + WAIT_FOR_THE_RELAY)
            .body(body)
            .send()
            .await;
        let response = match sent {
            Ok(response) => response,
            // Connected, and no answer in time: one slow site, which says nothing of the relay.
            Err(error) if error.is_timeout() && !error.is_connect() => {
                return Err(NotBrought::Relay(
                    "the relay did not answer in time".to_owned(),
                ));
            }
            Err(error) => {
                self.rest(&causes(&error));
                return Err(NotBrought::Relay("the relay did not answer".to_owned()));
            }
        };
        let headers = response.headers();
        let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
        if text(PROTOCOL_HEADER) != Some(PROTOCOL) {
            self.rest("what answered at its address is not a relay, or is one of another version");
            return Err(NotBrought::Relay(format!(
                "what answered at the relay's address, with status {}, is not a relay of this \
                 version",
                response.status().as_u16()
            )));
        }
        if let Some(refusal) = text(REFUSAL_HEADER) {
            let refusal = Refusal::from_code(refusal);
            return Err(self.refused(host, refusal, limit_bytes));
        }
        let status = text(STATUS_HEADER)
            .and_then(|status| status.parse::<u16>().ok())
            .and_then(|status| reqwest::StatusCode::from_u16(status).ok());
        let Some(status) = status else {
            self.rest("its answer names no status");
            return Err(NotBrought::Relay(
                "the relay's answer could not be read".to_owned(),
            ));
        };
        let in_the_clear = headers.contains_key(IN_THE_CLEAR_HEADER);
        let headers = headers_of_the_site(headers);
        Ok(Brought {
            status,
            headers,
            response,
            in_the_clear,
        })
    }

    fn refused(&self, host: &str, refusal: Option<Refusal>, limit_bytes: u64) -> NotBrought {
        match refusal {
            Some(Refusal::Unanswered) => NotBrought::Unanswered,
            Some(Refusal::TooLarge) => NotBrought::Site(HttpError::ResponseTooLarge {
                host: host.to_owned(),
                limit_bytes,
            }),
            Some(Refusal::Certificate) => NotBrought::Site(HttpError::CertificateRejected {
                host: host.to_owned(),
                detail: "the relay's verifier refused it".to_owned(),
            }),
            Some(Refusal::TooManyRequests) => {
                NotBrought::Relay("the relay is answering too many requests".to_owned())
            }
            Some(Refusal::NotAllowed) => {
                self.learn(host, First::Direct);
                NotBrought::Relay("the relay does not read that address".to_owned())
            }
            Some(Refusal::Unauthorised) => {
                self.rest("it refused this program's token");
                NotBrought::Relay("the relay refused this program's token".to_owned())
            }
            Some(Refusal::BadRequest | Refusal::Failed) | None => {
                self.rest("it failed");
                NotBrought::Relay("the relay failed".to_owned())
            }
        }
    }
}

/// What a failed request says under reqwest's own sentence, which carries the address.
pub(crate) fn causes(error: &reqwest::Error) -> String {
    let mut text = String::new();
    let mut next = std::error::Error::source(error);
    while let Some(cause) = next {
        if !text.is_empty() {
            text.push_str(": ");
        }
        text.push_str(&cause.to_string());
        next = cause.source();
    }
    if text.is_empty() {
        "no answer".to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn resolve(pairs: &[(&str, &str)]) -> Result<Option<RelaySettings>, RelaySettingsError> {
        RelaySettings::resolve(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn no_setting_means_no_relay() {
        assert_eq!(resolve(&[]), Ok(None));
        assert_eq!(resolve(&[("TN_RELAY_URL", "  ")]), Ok(None));
    }

    #[test]
    fn an_address_over_https_and_a_token_make_a_relay() {
        for address in [
            "https://relay.example.org",
            "https://relay.example.org/tunis/",
            "http://127.0.0.1:8090",
            "http://localhost:8090",
            "http://[::1]:8090",
        ] {
            let settings = resolve(&[("TN_RELAY_URL", address), ("TN_RELAY_TOKEN", TOKEN)]);
            assert!(matches!(settings, Ok(Some(_))), "{address}: {settings:?}");
        }
    }

    #[test]
    fn settings_that_cannot_work_are_refused_by_name() {
        let with = |address| resolve(&[("TN_RELAY_URL", address), ("TN_RELAY_TOKEN", TOKEN)]);
        for open in [
            "http://relay.example.org",
            "http://10.0.0.8:8090",
            "ftp://relay.example.org",
        ] {
            assert_eq!(with(open), Err(RelaySettingsError::NotEncrypted), "{open}");
        }
        assert!(matches!(
            with("relay.example.org"),
            Err(RelaySettingsError::NotAnAddress { .. })
        ));
        for more in [
            "https://me@relay.example.org",
            "https://relay.example.org/?a=b",
            "https://relay.example.org/#a",
        ] {
            assert_eq!(with(more), Err(RelaySettingsError::MoreThanAnAddress));
        }
        let address = ("TN_RELAY_URL", "https://relay.example.org");
        assert_eq!(resolve(&[address]), Err(RelaySettingsError::NoToken));
        assert_eq!(
            resolve(&[
                address,
                ("TN_RELAY_TOKEN", TOKEN),
                ("TN_RELAY_TOKEN_FILE", "/x")
            ]),
            Err(RelaySettingsError::TokenInTwoPlaces)
        );
        for token in [
            "short",
            "0123456789abcdef 0123456789abcdef",
            "ééééééééééééééééé",
        ] {
            assert_eq!(
                resolve(&[address, ("TN_RELAY_TOKEN", token)]),
                Err(RelaySettingsError::NotAToken),
                "{token}"
            );
        }
        assert_eq!(
            resolve(&[("TN_RELAY_TOKEN", TOKEN)]),
            Err(RelaySettingsError::TokenWithoutAddress)
        );
    }

    #[test]
    fn the_token_is_read_from_the_first_line_of_its_file() {
        let path = std::env::temp_dir().join(format!("tn-relay-token-{}", std::process::id()));
        std::fs::write(&path, format!("{TOKEN}\n# of the relay in Tunis\n")).unwrap();
        let file = path.to_str().unwrap();
        let address = ("TN_RELAY_URL", "https://relay.example.org");
        let settings = resolve(&[address, ("TN_RELAY_TOKEN_FILE", file)]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(settings.unwrap().unwrap().token, TOKEN);
        assert!(matches!(
            resolve(&[address, ("TN_RELAY_TOKEN_FILE", file)]),
            Err(RelaySettingsError::TokenFile { .. })
        ));
    }

    /// No value of this module prints the address or the token.
    #[test]
    fn nothing_prints_the_address_or_the_token() {
        let settings = RelaySettings::new("https://relay.example.org", TOKEN).unwrap();
        let relay = Relay::new(&settings).unwrap();
        for shown in [format!("{settings:?}"), format!("{relay:?}")] {
            assert!(
                !shown.contains(TOKEN) && !shown.contains("relay.example.org"),
                "{shown}"
            );
        }
        for error in [
            RelaySettings::new("http://relay.example.org", TOKEN).unwrap_err(),
            RelaySettings::new("https://relay.example.org", "secret").unwrap_err(),
        ] {
            let shown = error.to_string();
            assert!(
                !shown.contains(TOKEN) && !shown.contains("secret"),
                "{shown}"
            );
        }
    }

    #[test]
    fn the_relay_is_for_tunisian_hosts_of_the_lists_and_no_other() {
        let hosts = relayed_hosts();
        assert!(hosts.contains(&"www.ins.tn") && hosts.contains(&"catalog.data.gov.tn"));
        for host in &hosts {
            assert!(host.ends_with(".tn"), "{host}");
            assert!(crate::allowlist::every_host().any(|h| h == *host), "{host}");
        }
        for (host, reason) in NEVER_RELAYED {
            assert!(!hosts.contains(host), "{host}");
            assert!(
                crate::allowlist::every_host().any(|h| h == *host) && is_tunisian(host),
                "{host} is not a Tunisian host of the lists, so its entry says nothing"
            );
            assert!(reason.contains("2027-"), "{host}: the reason has no date");
        }
        let settings = RelaySettings::new("https://relay.example.org", TOKEN).unwrap();
        let relay = Relay::new(&settings).unwrap();
        assert!(relay.reads("WWW.ins.tn."));
        for host in ["earthquake.usgs.gov", "data.transport.tn", "example.tn", ""] {
            assert!(!relay.reads(host), "{host}");
        }
    }

    /// A site is asked directly again after ten minutes, and a relay after one.
    #[tokio::test(start_paused = true)]
    async fn what_was_learnt_about_a_way_wears_off() {
        let settings = RelaySettings::new("https://relay.example.org", TOKEN).unwrap();
        let relay = Relay::new(&settings).unwrap();
        let ways = |host: &str| (relay.asks_directly_first(host), relay.can_be_asked(host));
        assert_eq!(ways("www.ins.tn"), (true, true));

        relay.did_not_answer("www.ins.tn");
        assert_eq!(ways("www.ins.tn"), (false, true));
        assert_eq!(ways("catalog.data.gov.tn"), (true, true), "each site alone");
        tokio::time::advance(DIRECT_RETRIED_AFTER + Duration::from_secs(1)).await;
        assert_eq!(ways("www.ins.tn"), (true, true));

        relay.did_not_answer("www.ins.tn");
        relay.rest("a test");
        assert_eq!(ways("www.ins.tn"), (true, false), "directly, and only so");
        tokio::time::advance(RELAY_RETRIED_AFTER + Duration::from_secs(1)).await;
        assert_eq!(ways("www.ins.tn"), (false, true));

        relay.answered("www.ins.tn");
        assert_eq!(ways("www.ins.tn"), (true, true));
    }

    #[test]
    fn a_sites_headers_come_back_as_they_were() {
        let sent = BTreeMap::from([
            ("content-type".to_owned(), "text/csv".to_owned()),
            ("etag".to_owned(), "\"a1\"".to_owned()),
            ("set-cookie".to_owned(), "a=b".to_owned()),
            ("content-length".to_owned(), "12".to_owned()),
            ("transfer-encoding".to_owned(), "chunked".to_owned()),
        ]);
        let mut carried: HeaderMap = origin_headers(&sent).into_iter().collect();
        // The relay's own headers, and those a tunnel adds, are not the site's.
        carried.insert("server", HeaderValue::from_static("tunnel"));
        let back = headers_of_the_site(&carried);
        assert_eq!(back.len(), 2);
        assert_eq!(back.get("content-type").unwrap(), "text/csv");
        assert_eq!(back.get("etag").unwrap(), "\"a1\"");
    }

    #[test]
    fn each_refusal_has_a_word_of_its_own() {
        for refusal in Refusal::ALL {
            assert_eq!(Refusal::from_code(refusal.code()), Some(refusal));
            assert!((400..600).contains(&refusal.status()));
        }
        assert_eq!(Refusal::from_code("other"), None);
    }

    /// The request has no room for anything else.
    #[test]
    fn a_request_with_a_word_it_does_not_know_is_refused() {
        let plain: RelayRequest = serde_json::from_str(r#"{"url":"https://www.ins.tn/"}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"url":"https://www.ins.tn/"}"#
        );
        for more in [
            r#"{"url":"https://www.ins.tn/","method":"DELETE"}"#,
            r#"{"url":"https://www.ins.tn/","headers":{"cookie":"a"}}"#,
            r#"{"part":{"first":0,"last":1}}"#,
        ] {
            assert!(
                serde_json::from_str::<RelayRequest>(more).is_err(),
                "{more}"
            );
        }
    }
}

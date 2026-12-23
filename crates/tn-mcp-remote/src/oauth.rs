//! OAuth mode: the edge as an OAuth 2.1 resource server (#544, ADR-0021).
//!
//! # What it does
//!
//! With `TN_MCP_OAUTH_ISSUER` set, the edge accepts access tokens an external authorization
//! server issued for it, and nothing else: no static token is configured in this mode. It
//! publishes its protected resource metadata (RFC 9728), so a client can find that server,
//! and checks every request's token itself: signature, issuer, audience, time and scopes
//! (the `jwt` module), with keys it fetches from the issuer (the `keys` module).
//!
//! # What it does not do
//!
//! It issues no token, registers no client and calls the authorization server for nothing
//! but its public documents. Opaque tokens, introspection and sender-constrained tokens are
//! not supported. A token is never passed on: portals are asked without a credential.
//!
//! # What is written down
//!
//! Neither a token nor the value of a claim is logged, answered or counted. A caller is
//! named by a hash of who it is (`caller_label`), and a refusal by its class.

mod jwt;
mod keys;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use serde_json::json;
use tn_observability::Metrics;
use tokio_util::sync::CancellationToken;

use crate::auth::AuthFailure;

pub use jwt::TokenProblem;
pub use keys::KeyFetchError;

/// Where RFC 9728 puts the metadata document of a protected resource.
pub const METADATA_PATH: &str = "/.well-known/oauth-protected-resource";
/// How often the key set is fetched again.
pub const KEY_REFRESH_INTERVAL: Duration = Duration::from_secs(600);
/// The shortest time between two fetches made because a token named an unknown key.
pub const UNKNOWN_KEY_INTERVAL: Duration = Duration::from_secs(60);
/// How many callers the ceiling for the whole server is sized for. Static tokens are
/// counted; the users of an authorization server are not known in advance. At one, a single
/// caller could spend the ceiling and refuse every other.
pub(crate) const CALLERS_SIZED_FOR: usize = 4;

const ISSUER: &str = "TN_MCP_OAUTH_ISSUER";
const RESOURCE: &str = "TN_MCP_OAUTH_RESOURCE";
const JWKS_URL: &str = "TN_MCP_OAUTH_JWKS_URL";
const SCOPES: &str = "TN_MCP_OAUTH_SCOPES";
const SCOPE_IMPLIES: &str = "TN_MCP_OAUTH_SCOPE_IMPLIES";
/// The most pairs `TN_MCP_OAUTH_SCOPE_IMPLIES` may hold.
const MAXIMUM_SCOPE_PAIRS: usize = 64;
/// The scope a client adds to ask for a refresh token.
const OFFLINE_ACCESS: &str = "offline_access";

/// The OAuth settings cannot be used as they stand.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OauthSettingsError {
    /// One setting is present without another it needs.
    #[error(
        "{present} is set but {missing} is not. OAuth mode needs both TN_MCP_OAUTH_ISSUER and \
         TN_MCP_OAUTH_RESOURCE; without OAuth mode, set neither. Refused rather than ignored: \
         the server would otherwise start in a mode nobody chose."
    )]
    Incomplete {
        /// The setting that was given.
        present: &'static str,
        /// The setting it needs.
        missing: &'static str,
    },
    /// OAuth mode and static tokens were both configured.
    #[error(
        "TN_MCP_OAUTH_ISSUER and TN_MCP_OAUTH_RESOURCE turn OAuth mode on, and {variable} \
         configures static tokens. Use one or the other: no static token is accepted in OAuth \
         mode."
    )]
    WithStaticTokens {
        /// The static-token setting that was given.
        variable: &'static str,
    },
    /// A setting is not a URL OAuth mode can use. The value is not repeated: it may hold a
    /// credential.
    #[error("{variable} {reason}")]
    BadUrl {
        /// Which setting.
        variable: &'static str,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// `TN_MCP_OAUTH_SCOPES` holds a character no scope may.
    #[error(
        "TN_MCP_OAUTH_SCOPES must be scopes separated by spaces, each of printable ASCII \
         without `\"` or `\\`"
    )]
    BadScope,
    /// `TN_MCP_OAUTH_SCOPES` holds `offline_access`.
    #[error(
        "TN_MCP_OAUTH_SCOPES must not hold offline_access. A server asks for the scopes of its \
         operations; whether to ask for a refresh token is the client's decision. Remove it."
    )]
    OfflineAccess,
    /// `TN_MCP_OAUTH_SCOPE_IMPLIES` cannot be read.
    #[error(
        "TN_MCP_OAUTH_SCOPE_IMPLIES {reason}. It is a list of pairs broader>narrower separated \
         by spaces, for example mcp:admin>mcp:read"
    )]
    BadScopePairs {
        /// What is wrong with it.
        reason: &'static str,
    },
}

/// What OAuth mode was configured with.
#[derive(Debug, Clone)]
pub struct OauthConfig {
    /// The issuer identifier, exactly as given: tokens must carry the same text.
    pub issuer: String,
    /// This server's own URI, in its canonical form (scheme and host in lower case, no
    /// trailing slash): tokens must name it as their audience.
    pub resource: String,
    /// The key set's URL, when it is not to be discovered from the issuer.
    pub jwks_url: Option<String>,
    /// The scopes every request must hold, in the order given.
    pub scopes: Vec<String>,
    /// The scopes that stand for another: each pair is the broader one and the narrower one
    /// it implies. A token that holds the first is taken to hold the second.
    pub scope_implies: Vec<(String, String)>,
    /// How often the key set is fetched again. [`KEY_REFRESH_INTERVAL`] unless a test
    /// changes it.
    pub key_refresh_interval: Duration,
    /// The shortest time between two fetches for an unknown key. [`UNKNOWN_KEY_INTERVAL`]
    /// unless a test changes it.
    pub unknown_key_interval: Duration,
}

impl OauthConfig {
    /// Read the five settings; `None` when none of them is given.
    ///
    /// # Errors
    ///
    /// [`OauthSettingsError`] when they are incomplete, mixed with static tokens or not
    /// usable.
    pub fn resolve(
        get: &impl Fn(&str) -> Option<String>,
    ) -> Result<Option<Self>, OauthSettingsError> {
        let read = |key: &str| {
            get(key)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let (issuer, resource) = match (read(ISSUER), read(RESOURCE)) {
            (Some(issuer), Some(resource)) => (issuer, resource),
            (Some(_), None) => return Err(incomplete(ISSUER, RESOURCE)),
            (None, Some(_)) => return Err(incomplete(RESOURCE, ISSUER)),
            (None, None) => {
                // Alone, these three would look as if they were in force.
                return match [JWKS_URL, SCOPES, SCOPE_IMPLIES]
                    .into_iter()
                    .find(|key| read(key).is_some())
                {
                    Some(present) => Err(incomplete(present, ISSUER)),
                    None => Ok(None),
                };
            }
        };
        for variable in ["TN_MCP_TOKEN", "TN_MCP_TOKEN_FILE"] {
            if read(variable).is_some() {
                return Err(OauthSettingsError::WithStaticTokens { variable });
            }
        }
        let parsed = usable_url(ISSUER, &issuer)?;
        if parsed.query().is_some() {
            return Err(OauthSettingsError::BadUrl {
                variable: ISSUER,
                reason: "must have no query",
            });
        }
        usable_url(RESOURCE, &resource)?;
        let resource = canonical_uri(&resource);
        // One slash was dropped. Another would name a path no token's audience can match.
        if canonical_uri(&resource) != resource {
            return Err(OauthSettingsError::BadUrl {
                variable: RESOURCE,
                reason: "must not end its path in more than one slash",
            });
        }
        let jwks_url = read(JWKS_URL);
        if let Some(url) = &jwks_url {
            usable_url(JWKS_URL, url)?;
        }
        let scopes: Vec<String> = read(SCOPES)
            .unwrap_or_default()
            .split_ascii_whitespace()
            .map(str::to_owned)
            .collect();
        if !scopes.iter().all(|scope| is_scope(scope)) {
            return Err(OauthSettingsError::BadScope);
        }
        // In any case: `Offline_Access` is the same mistake.
        if scopes
            .iter()
            .any(|scope| scope.eq_ignore_ascii_case(OFFLINE_ACCESS))
        {
            return Err(OauthSettingsError::OfflineAccess);
        }
        let scope_implies = scope_pairs(&read(SCOPE_IMPLIES).unwrap_or_default())?;
        Ok(Some(Self {
            issuer,
            resource,
            jwks_url,
            scopes,
            scope_implies,
            key_refresh_interval: KEY_REFRESH_INTERVAL,
            unknown_key_interval: UNKNOWN_KEY_INTERVAL,
        }))
    }
}

const fn incomplete(present: &'static str, missing: &'static str) -> OauthSettingsError {
    OauthSettingsError::Incomplete { present, missing }
}

/// RFC 6749 section 3.3. These go into a response header, so nothing else may pass.
fn is_scope(scope: &str) -> bool {
    scope
        .bytes()
        .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\')
}

/// Read `TN_MCP_OAUTH_SCOPE_IMPLIES`. `>` may stand in a scope by RFC 6749, but a pair with two
/// of them could be read two ways, so it is refused.
fn scope_pairs(value: &str) -> Result<Vec<(String, String)>, OauthSettingsError> {
    let bad = |reason| OauthSettingsError::BadScopePairs { reason };
    let mut pairs = Vec::new();
    for pair in value.split_ascii_whitespace() {
        let (broader, narrower) = pair
            .split_once('>')
            .ok_or_else(|| bad("holds a pair without a >"))?;
        if broader.is_empty() || narrower.is_empty() {
            return Err(bad("holds a pair without a scope on each side of the >"));
        }
        if narrower.contains('>') {
            return Err(bad("holds a pair with more than one >"));
        }
        if !is_scope(broader) || !is_scope(narrower) {
            return Err(bad(
                "holds a scope that is not printable ASCII without `\"` or `\\`",
            ));
        }
        if broader == narrower {
            return Err(bad("holds a pair that names the same scope on both sides"));
        }
        pairs.push((broader.to_owned(), narrower.to_owned()));
    }
    if pairs.len() > MAXIMUM_SCOPE_PAIRS {
        return Err(bad("holds more than 64 pairs"));
    }
    Ok(pairs)
}

/// The scopes any one of which is enough where `required` is: itself, and each that implies it,
/// directly or through other pairs.
fn sufficient_for(required: &str, implies: &[(String, String)]) -> BTreeSet<String> {
    let mut enough = BTreeSet::from([required.to_owned()]);
    loop {
        let before = enough.len();
        for (broader, narrower) in implies {
            if enough.contains(narrower) {
                enough.insert(broader.clone());
            }
        }
        // A pass that adds nothing is the last, also when the pairs make a circle.
        if enough.len() == before {
            return enough;
        }
    }
}

/// A URI with its scheme and host in lower case and without the slash its path ends in: the one
/// form in which the resource is published and compared with a token's audience.
///
/// Only one slash is dropped: a path that ends in two is another path. Nothing else is changed:
/// not the port, not the case of the path, not percent-encoding. Text
/// that is not a URI with a host is returned as it is.
fn canonical_uri(uri: &str) -> String {
    let Some((scheme, rest)) = uri.split_once("://") else {
        return uri.to_owned();
    };
    let split = |text: &'_ str, at: &[char]| {
        let end = text.find(at).unwrap_or(text.len());
        let (head, tail) = text.split_at_checked(end).unwrap_or((text, ""));
        (head.to_owned(), tail.to_owned())
    };
    let (location, query) = split(rest, &['?', '#']);
    let (host, path) = split(&location, &['/']);
    format!(
        "{}://{}{}{query}",
        scheme.to_ascii_lowercase(),
        host.to_ascii_lowercase(),
        path.strip_suffix('/').unwrap_or(&path),
    )
}

/// Parse a setting as a URL that is `https`, or `http` to a loopback host, with no fragment
/// and no credentials.
fn usable_url(variable: &'static str, value: &str) -> Result<Url, OauthSettingsError> {
    let bad = |reason| OauthSettingsError::BadUrl { variable, reason };
    let url = Url::parse(value).map_err(|_| bad("is not an absolute URL"))?;
    if !is_https_or_loopback(&url) {
        return Err(bad("must be an https URL (http only for a loopback host)"));
    }
    if url.fragment().is_some() {
        return Err(bad("must have no fragment"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad("must hold no user name or password"));
    }
    Ok(url)
}

/// Whether a URL is `https`, or `http` to a host that never leaves this machine.
fn is_https_or_loopback(url: &Url) -> bool {
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => is_loopback(url),
        _ => false,
    }
}

/// Whether a URL's host is `localhost` or a loopback address.
fn is_loopback(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    host == "localhost"
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// The edge's OAuth state: the settings, what is published from them, and the keys.
pub(crate) struct ResourceServer {
    issuer: String,
    resource: String,
    scopes: Vec<String>,
    /// For each required scope, the scopes any one of which is enough.
    sufficient: Vec<BTreeSet<String>>,
    /// The metadata document, ready to send.
    metadata: String,
    /// The second path the document is served at: [`METADATA_PATH`] and the resource's own.
    metadata_path: String,
    /// The `resource_metadata` parameter of every challenge.
    metadata_url: String,
    keys: Arc<keys::KeyStore>,
}

impl ResourceServer {
    /// Build it, fetching the keys. `name` is the program's.
    ///
    /// # Errors
    ///
    /// [`KeyFetchError`] when the key set cannot be fetched or holds no usable key.
    pub(crate) async fn start(
        name: &str,
        config: &OauthConfig,
        metrics: Arc<Metrics>,
    ) -> Result<Self, KeyFetchError> {
        let mut metadata = json!({
            "resource": config.resource,
            "authorization_servers": [config.issuer],
            "bearer_methods_supported": ["header"],
            "resource_name": name,
        });
        if !config.scopes.is_empty()
            && let Some(document) = metadata.as_object_mut()
        {
            document.insert("scopes_supported".to_owned(), json!(config.scopes));
        }
        let mut url = Url::parse(&config.resource).map_err(|_| KeyFetchError::BadUrl)?;
        // RFC 9728 section 3.1: the well-known path goes between the host and the
        // resource's own path, and a path that is only `/` adds nothing.
        let own = Some(url.path()).filter(|path| *path != "/");
        let metadata_path = format!("{METADATA_PATH}{}", own.unwrap_or_default());
        url.set_path(&metadata_path);
        Ok(Self {
            issuer: config.issuer.clone(),
            resource: config.resource.clone(),
            scopes: config.scopes.clone(),
            sufficient: config
                .scopes
                .iter()
                .map(|scope| sufficient_for(scope, &config.scope_implies))
                .collect(),
            metadata: metadata.to_string(),
            metadata_path,
            metadata_url: url.to_string(),
            keys: Arc::new(keys::KeyStore::start(config, metrics).await?),
        })
    }

    /// Whether `path` is one of the two the metadata document is served at.
    pub(crate) fn serves_metadata_at(&self, path: &str) -> bool {
        path == METADATA_PATH || path == self.metadata_path
    }

    /// The metadata document, as JSON.
    pub(crate) fn metadata(&self) -> &str {
        &self.metadata
    }

    /// Fetch the keys again and again until `stop`.
    pub(crate) async fn keep_keys_fresh(self: Arc<Self>, stop: CancellationToken) {
        self.keys.keep_fresh(stop).await;
    }

    /// Check a token, and name the caller it was issued to.
    pub(crate) async fn check(&self, token: &str) -> Result<Arc<str>, AuthFailure> {
        let parsed = jwt::Parsed::read(token)?;
        let claims = self.keys.verify(&parsed).await?;
        claims.check(&self.issuer, &self.resource, jwt::now())?;
        let held = claims.scopes();
        if !self
            .sufficient
            .iter()
            .all(|enough| held.iter().any(|scope| enough.contains(*scope)))
        {
            return Err(AuthFailure::InsufficientScope);
        }
        Ok(caller_label(&claims))
    }

    /// The `WWW-Authenticate` value for a refusal.
    pub(crate) fn challenge(&self, failure: AuthFailure) -> String {
        let mut parameters = Vec::new();
        if let Some(error) = failure.error_code() {
            parameters.push(format!("error=\"{error}\""));
        }
        if let AuthFailure::Token(problem) = failure {
            parameters.push(format!("error_description=\"{}\"", problem.description()));
        }
        parameters.push(format!("resource_metadata=\"{}\"", self.metadata_url));
        if !self.scopes.is_empty() {
            parameters.push(format!("scope=\"{}\"", self.scopes.join(" ")));
        }
        format!("Bearer {}", parameters.join(", "))
    }
}

/// The name a caller is limited and logged under: a hash of the issuer, the subject and the
/// client, so the same caller always has the same one and nobody can read who it is.
///
/// Each part is written with its length, so no two sets of parts make the same input.
fn caller_label(claims: &jwt::Claims) -> Arc<str> {
    let mut input = Vec::new();
    for part in [
        claims.issuer(),
        claims.subject(),
        claims.client().unwrap_or_default(),
    ] {
        input.extend_from_slice(&u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
        input.extend_from_slice(part.as_bytes());
    }
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &input);
    let mut label = String::from("oauth-");
    for byte in digest.as_ref().iter().take(12) {
        let _ = write!(label, "{byte:02x}");
    }
    Arc::from(label)
}

/// The scopes in a space-separated list.
fn split_scopes(list: &str) -> BTreeSet<&str> {
    list.split_ascii_whitespace().collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    const ISSUER_URL: &str = "https://login.example.org/tenant";
    const RESOURCE_URL: &str = "https://mcp.example.org/mcp";

    fn resolve(pairs: &[(&str, &str)]) -> Result<Option<OauthConfig>, OauthSettingsError> {
        OauthConfig::resolve(&|key: &str| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn the_mode_is_off_when_nothing_is_set() {
        assert!(resolve(&[]).unwrap().is_none());
        assert!(resolve(&[(ISSUER, " "), (RESOURCE, "")]).unwrap().is_none());
    }

    #[test]
    fn the_settings_are_kept_as_written() {
        let config = resolve(&[
            (ISSUER, ISSUER_URL),
            (RESOURCE, RESOURCE_URL),
            (SCOPES, " mcp:read  mcp:search "),
        ])
        .unwrap()
        .expect("on");
        assert_eq!(config.issuer, ISSUER_URL);
        assert_eq!(config.resource, RESOURCE_URL);
        assert_eq!(config.scopes, ["mcp:read", "mcp:search"]);
        assert!(config.scope_implies.is_empty());
        assert_eq!(config.key_refresh_interval, Duration::from_secs(600));
        assert_eq!(config.unknown_key_interval, Duration::from_secs(60));
    }

    #[test]
    fn a_setting_without_the_one_it_needs_is_refused_naming_both() {
        for (pairs, present, missing) in [
            (&[(ISSUER, ISSUER_URL)][..], ISSUER, RESOURCE),
            (&[(RESOURCE, RESOURCE_URL)][..], RESOURCE, ISSUER),
            (&[(JWKS_URL, ISSUER_URL)][..], JWKS_URL, ISSUER),
            (&[(SCOPES, "a")][..], SCOPES, ISSUER),
            (&[(SCOPE_IMPLIES, "a>b")][..], SCOPE_IMPLIES, ISSUER),
        ] {
            let error = resolve(pairs).unwrap_err();
            assert_eq!(error, incomplete(present, missing));
            let shown = error.to_string();
            assert!(
                shown.contains(present) && shown.contains(missing),
                "{shown}"
            );
        }
    }

    #[test]
    fn static_tokens_beside_oauth_are_refused_naming_the_settings() {
        for variable in ["TN_MCP_TOKEN", "TN_MCP_TOKEN_FILE"] {
            let error = resolve(&[
                (ISSUER, ISSUER_URL),
                (RESOURCE, RESOURCE_URL),
                (variable, "0123456789abcdef0123456789abcdef"),
            ])
            .unwrap_err();
            let shown = error.to_string();
            for name in [ISSUER, RESOURCE, variable] {
                assert!(shown.contains(name), "{shown}");
            }
            assert!(!shown.contains("0123456789"), "{shown}");
        }
    }

    #[test]
    fn a_url_that_is_not_https_or_loopback_is_refused() {
        for good in [
            "https://a.example",
            "http://localhost:8080/x",
            "http://127.0.0.1:1",
            "http://[::1]:1/mcp",
        ] {
            assert!(
                resolve(&[(ISSUER, good), (RESOURCE, good), (JWKS_URL, good)]).is_ok(),
                "{good}"
            );
        }
        for bad in [
            "http://a.example",
            "http://localhost.example.org",
            "ftp://a.example",
            "a.example/mcp",
            "https://a.example/#part",
            "https://user:hunter2@a.example",
        ] {
            for variable in [ISSUER, RESOURCE, JWKS_URL] {
                let mut pairs = vec![(variable, bad)];
                pairs.extend([(ISSUER, ISSUER_URL), (RESOURCE, RESOURCE_URL)]);
                let error = resolve(&pairs).unwrap_err();
                assert!(
                    matches!(&error, OauthSettingsError::BadUrl { variable: v, .. } if *v == variable),
                    "{variable}={bad}: {error}"
                );
                assert!(!error.to_string().contains("hunter2"), "{error}");
            }
        }
        assert!(resolve(&[(ISSUER, "https://a.example/?t=1"), (RESOURCE, RESOURCE_URL)]).is_err());
    }

    #[test]
    fn a_scope_that_would_break_the_header_is_refused() {
        for bad in ["a\"b", "a\\b", "caf\u{e9}"] {
            assert_eq!(
                resolve(&[
                    (ISSUER, ISSUER_URL),
                    (RESOURCE, RESOURCE_URL),
                    (SCOPES, bad)
                ])
                .unwrap_err(),
                OauthSettingsError::BadScope,
                "{bad}"
            );
        }
    }

    /// #547: only the scheme, the host and the end of the path are changed.
    #[test]
    fn a_uri_has_one_canonical_form() {
        for (written, canonical) in [
            ("https://Example.COM/", "https://example.com"),
            ("https://example.com", "https://example.com"),
            ("https://example.com/mcp/", "https://example.com/mcp"),
            (
                "HTTPS://Example.com:443/A%2fb/",
                "https://example.com:443/A%2fb",
            ),
            (
                "https://example.com/Mcp/?Q=/",
                "https://example.com/Mcp?Q=/",
            ),
            ("https://example.com?Q=A/", "https://example.com?Q=A/"),
            ("http://[::1]:80/", "http://[::1]:80"),
            ("Some-Audience/", "Some-Audience/"),
            ("", ""),
        ] {
            assert_eq!(canonical_uri(written), canonical, "{written}");
            assert_eq!(canonical_uri(canonical), canonical, "stable");
        }
        // Two slashes are another path, which no setting may name.
        assert_eq!(
            canonical_uri("https://example.com/mcp//"),
            "https://example.com/mcp/"
        );
        for doubled in ["https://example.com//", "https://example.com/mcp//?x"] {
            assert!(
                matches!(
                    resolve(&[(ISSUER, ISSUER_URL), (RESOURCE, doubled)]),
                    Err(OauthSettingsError::BadUrl {
                        variable: RESOURCE,
                        ..
                    })
                ),
                "{doubled}"
            );
        }
    }

    #[test]
    fn a_circle_of_scopes_ends_and_makes_them_equal() {
        let pairs = scope_pairs("a>b b>c c>a d>e").unwrap();
        for scope in ["a", "b", "c"] {
            assert_eq!(
                sufficient_for(scope, &pairs),
                ["a", "b", "c"].map(str::to_owned).into()
            );
        }
        assert_eq!(sufficient_for("d", &pairs), ["d"].map(str::to_owned).into());
    }

    #[test]
    fn a_caller_has_one_stable_label_that_says_nothing_about_it() {
        let label = |iss: &str, sub: &str, client: Option<&str>| {
            let claims = json!({
                "iss": iss, "sub": sub, "aud": "x", "exp": 1, "client_id": client,
            });
            caller_label(&serde_json::from_value(claims).unwrap())
        };
        let one = label("https://a.example", "alice", None);
        assert_eq!(one, label("https://a.example", "alice", None));
        assert!(one.starts_with("oauth-") && one.len() == 30, "{one}");
        assert!(!one.contains("alice"));
        for other in [
            label("https://b.example", "alice", None),
            label("https://a.example", "bob", None),
            label("https://a.example", "alice", Some("app")),
            label("https://a.examplea", "lice", None),
        ] {
            assert_ne!(one, other);
        }
    }
}

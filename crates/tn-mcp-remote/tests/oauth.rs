//! OAuth mode over a real socket (#544): an issuer on a loopback port, keys made for the
//! test, and the answers a client would see.
//!
//! The unit tests in `src/oauth` hold the parts to their rules. These hold the edge to them:
//! that the check is reached, on every request, with the keys the issuer publishes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{self, KeyPair as _, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rmcp::ServerHandler;
use serde_json::{Value, json};
use tn_mcp_remote::{ConfigError, PortalReporter, RemoteConfig, RemoteError, serve_on};
use tn_observability::Metrics;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

const RESOURCE: &str = "https://mcp.example.org/mcp";
const METADATA_URL: &str = "https://mcp.example.org/.well-known/oauth-protected-resource/mcp";
const STATIC: &str = "0123456789abcdef0123456789abcdef";

#[derive(Debug, Clone)]
struct Bare;
impl ServerHandler for Bare {}

// ------------------------------------------------------------------ the issuer

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A signing key with its name in the key set.
struct SigningKey {
    kid: &'static str,
    pair: RsaKeyPair,
}

impl SigningKey {
    fn new(kid: &'static str) -> Self {
        Self {
            kid,
            pair: RsaKeyPair::generate(KeySize::Rsa2048).expect("key"),
        }
    }

    fn jwk(&self) -> Value {
        // The DER of a 2048-bit key (RFC 8017 appendix A.1.1): nine bytes, the modulus, two
        // bytes, the exponent.
        let der = self.pair.public_key().as_ref();
        json!({
            "kty": "RSA", "kid": self.kid, "use": "sig", "alg": "RS256",
            "n": b64(der.get(9..265).expect("modulus")),
            "e": b64(der.get(267..).expect("exponent")),
        })
    }

    fn sign(&self, header: &Value, claims: &Value) -> String {
        let signed = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let mut out = vec![0; self.pair.public_modulus_len()];
        self.pair
            .sign(
                &signature::RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signed.as_bytes(),
                &mut out,
            )
            .expect("sign");
        format!("{signed}.{}", b64(&out))
    }

    fn token(&self, claims: &Value) -> String {
        self.sign(
            &json!({"alg": "RS256", "typ": "at+jwt", "kid": self.kid}),
            claims,
        )
    }
}

/// A document the issuer answers with: a status, a header line or none, and a body.
type Page = (u16, String, String);

/// A loopback web server standing in for the authorization server. A path it does not hold
/// is a `404`.
#[derive(Clone)]
struct Issuer {
    url: String,
    pages: Arc<Mutex<HashMap<String, Page>>>,
    asked: Arc<Mutex<Vec<String>>>,
    /// How long it takes to answer, in milliseconds.
    delay: Arc<AtomicU64>,
}

impl Issuer {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let issuer = Self {
            url: format!("http://{}", listener.local_addr().expect("address")),
            pages: Arc::default(),
            asked: Arc::default(),
            delay: Arc::default(),
        };
        let served = issuer.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let served = served.clone();
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut byte = [0; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if stream.read(&mut byte).await.unwrap_or(0) == 0 {
                            return;
                        }
                        head.extend_from_slice(&byte);
                    }
                    let head = String::from_utf8_lossy(&head).into_owned();
                    let mut words = head.split(' ');
                    let asked = format!(
                        "{} {}",
                        words.next().unwrap_or_default(),
                        words.next().unwrap_or_default()
                    );
                    let path = asked.split(' ').nth(1).unwrap_or_default().to_owned();
                    served.asked.lock().expect("lock").push(asked);
                    let (status, extra, body) = served
                        .pages
                        .lock()
                        .expect("lock")
                        .get(&path)
                        .cloned()
                        .unwrap_or((404, String::new(), String::new()));
                    let delay = Duration::from_millis(served.delay.load(Ordering::Relaxed));
                    tokio::time::sleep(delay).await;
                    let answer = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(answer.as_bytes()).await;
                });
            }
        });
        issuer
    }

    fn page(&self, path: &str, status: u16, extra: &str, body: &str) {
        self.pages
            .lock()
            .expect("lock")
            .insert(path.to_owned(), (status, extra.to_owned(), body.to_owned()));
    }

    fn publish(&self, keys: &[&SigningKey]) {
        let keys: Vec<Value> = keys.iter().map(|key| key.jwk()).collect();
        self.page("/keys", 200, "", &json!({"keys": keys}).to_string());
    }

    fn describe(&self, path: &str, issuer: &str) {
        let document = json!({"issuer": issuer, "jwks_uri": format!("{}/keys", self.url)});
        self.page(path, 200, "", &document.to_string());
    }

    fn times_asked(&self, what: &str) -> usize {
        self.asked
            .lock()
            .expect("lock")
            .iter()
            .filter(|asked| *asked == what)
            .count()
    }
}

// ------------------------------------------------------------------ the edge

fn config(issuer: &Issuer, more: &[(&str, &str)]) -> RemoteConfig {
    resolve(issuer, more).expect("valid configuration")
}

fn resolve(issuer: &Issuer, more: &[(&str, &str)]) -> Result<RemoteConfig, ConfigError> {
    let mut all: Vec<(String, String)> = more
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    for (key, value) in [
        ("TN_MCP_OAUTH_ISSUER", issuer.url.clone()),
        ("TN_MCP_OAUTH_RESOURCE", RESOURCE.to_owned()),
        ("TN_MCP_OAUTH_JWKS_URL", format!("{}/keys", issuer.url)),
        ("TN_MCP_BIND", "127.0.0.1:0".to_owned()),
        ("TN_MCP_RPS", "1000".to_owned()),
        ("TN_MCP_BURST", "1000".to_owned()),
    ] {
        all.push((key.to_owned(), value));
    }
    RemoteConfig::resolve(move |key| all.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
}

async fn start(config: RemoteConfig) -> (String, Arc<Metrics>) {
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("address");
    let metrics = Arc::new(Metrics::new());
    let served = Arc::clone(&metrics);
    tokio::spawn(async move {
        serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            served,
            PortalReporter::none(),
            || Ok(Bare),
        )
        .await
        .expect("served");
    });
    let url = format!("http://{address}");
    // Answered only once the keys are loaded, so what a test does next comes after that.
    let up = client().get(format!("{url}/healthz")).send().await;
    assert_eq!(up.expect("the edge started").status(), 200);
    (url, metrics)
}

/// Start an edge that is expected to refuse to.
async fn refuses_to_start(config: RemoteConfig) -> String {
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let outcome = tokio::time::timeout(
        Duration::from_secs(5),
        serve_on(
            listener,
            "tn-opendata-mcp",
            &config,
            Arc::new(Metrics::new()),
            PortalReporter::none(),
            || Ok(Bare),
        ),
    )
    .await
    .expect("the edge started");
    let Err(RemoteError::Oauth(error)) = outcome else {
        panic!("not refused for its keys: {outcome:?}");
    };
    error.to_string()
}

/// An edge on one key, which most tests need.
async fn edge(more: &[(&str, &str)]) -> (String, Arc<Metrics>, Issuer, SigningKey) {
    let issuer = Issuer::start().await;
    let key = SigningKey::new("one");
    issuer.publish(&[&key]);
    let (url, metrics) = start(config(&issuer, more)).await;
    (url, metrics, issuer, key)
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client")
}

async fn post(url: &str, authorization: &[&str]) -> reqwest::Response {
    let mut request = client()
        .post(url)
        .header("Accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "oauth-test", "version": "0"}
            }
        }));
    for value in authorization {
        request = request.header("Authorization", *value);
    }
    request.send().await.expect("request")
}

async fn call(url: &str, token: &str) -> reqwest::Response {
    post(&format!("{url}/mcp"), &[&format!("Bearer {token}")]).await
}

fn challenge(response: &reqwest::Response) -> String {
    response
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// The claims of a good token, with `changes` made; a `null` removes a claim.
fn claims(issuer: &Issuer, changes: &Value) -> Value {
    let mut claims = json!({
        "iss": issuer.url, "sub": "user-4711", "aud": RESOURCE,
        "exp": now() + 300, "iat": now(), "client_id": "app-1",
    });
    let map = claims.as_object_mut().expect("object");
    for (name, value) in changes.as_object().expect("object") {
        if value.is_null() {
            map.remove(name);
        } else {
            map.insert(name.clone(), value.clone());
        }
    }
    claims
}

// ------------------------------------------------------------------ tokens

#[tokio::test]
async fn a_token_of_the_issuer_for_this_server_reaches_the_protocol() {
    let (url, metrics, issuer, key) = edge(&[]).await;
    for changes in [
        json!({}),
        json!({"aud": ["https://other.example", RESOURCE]}),
        // Within the leeway.
        json!({"exp": now() - 30, "nbf": now() + 30}),
    ] {
        let response = call(&url, &key.token(&claims(&issuer, &changes))).await;
        assert_eq!(response.status(), 200, "{changes}");
        let body = response.text().await.expect("body");
        assert!(body.contains("protocolVersion"), "{body}");
    }
    // One key fits, so it need not be named.
    let unnamed = key.sign(&json!({"alg": "RS256"}), &claims(&issuer, &json!({})));
    assert_eq!(call(&url, &unnamed).await.status(), 200);
    assert_eq!(metrics.snapshot().auth_failures, 0);
}

#[tokio::test]
async fn each_wrong_token_is_refused_with_the_class_of_what_is_wrong() {
    let (url, metrics, issuer, key) = edge(&[]).await;
    let stranger = SigningKey::new("one");
    let unknown = SigningKey::new("two");
    let good = claims(&issuer, &json!({}));
    let changed = |changes: Value| key.token(&claims(&issuer, &changes));

    let none = format!(
        "{}.{}.",
        b64(br#"{"alg":"none"}"#),
        b64(good.to_string().as_bytes())
    );
    // The confusion attack: the public key, which everyone has, used as an HMAC secret.
    let signed = format!(
        "{}.{}",
        b64(br#"{"alg":"HS256","kid":"one"}"#),
        b64(good.to_string().as_bytes())
    );
    let secret = aws_lc_rs::hmac::Key::new(
        aws_lc_rs::hmac::HMAC_SHA256,
        key.jwk().to_string().as_bytes(),
    );
    let hmac = format!(
        "{signed}.{}",
        b64(aws_lc_rs::hmac::sign(&secret, signed.as_bytes()).as_ref())
    );

    let cases = [
        (
            "expired",
            changed(json!({"exp": now() - 120})),
            "token_expired",
            "the token has expired",
        ),
        (
            "not yet valid",
            changed(json!({"nbf": now() + 120})),
            "token_not_yet_valid",
            "the token is not yet valid",
        ),
        (
            "issued in the future",
            changed(json!({"iat": now() + 120})),
            "token_not_yet_valid",
            "the token is not yet valid",
        ),
        (
            "wrong issuer",
            changed(json!({"iss": "https://other.example"})),
            "token_wrong_issuer",
            "the token has the wrong issuer",
        ),
        (
            "wrong audience",
            changed(json!({"aud": "https://other.example"})),
            "token_wrong_audience",
            "the token has the wrong audience",
        ),
        (
            "no audience",
            changed(json!({"aud": null})),
            "token_wrong_audience",
            "the token has the wrong audience",
        ),
        (
            "bad signature",
            stranger.token(&good),
            "token_bad_signature",
            "the token has a bad signature",
        ),
        (
            "unknown key",
            unknown.token(&good),
            "token_unknown_key",
            "the token was signed with an unknown key",
        ),
        (
            "no end",
            changed(json!({"exp": null})),
            "token_malformed",
            "the token is malformed",
        ),
        (
            "no algorithm",
            none,
            "token_malformed",
            "the token is malformed",
        ),
        ("an HMAC", hmac, "token_malformed", "the token is malformed"),
        (
            "too large",
            changed(json!({"pad": "x".repeat(8 * 1024)})),
            "token_malformed",
            "the token is malformed",
        ),
        (
            "not a JWT",
            STATIC.to_owned(),
            "token_malformed",
            "the token is malformed",
        ),
    ];
    let mut expected: HashMap<&str, u64> = HashMap::new();
    for (case, token, class, description) in &cases {
        let response = call(&url, token).await;
        assert_eq!(response.status(), 401, "{case}");
        assert_eq!(
            challenge(&response),
            format!(
                "Bearer error=\"invalid_token\", error_description=\"{description}\", \
                 resource_metadata=\"{METADATA_URL}\""
            ),
            "{case}"
        );
        let body = response.text().await.expect("body");
        assert!(!body.contains("protocolVersion"), "{case}: {body}");
        *expected.entry(class).or_default() += 1;
    }
    let snapshot = metrics.snapshot();
    assert_eq!(snapshot.auth_failures, cases.len() as u64);
    assert_eq!(
        snapshot
            .auth_refusals
            .into_iter()
            .collect::<HashMap<_, _>>(),
        expected
    );
}

#[tokio::test]
async fn no_credential_is_told_where_to_get_one() {
    let (url, _, _, _) = edge(&[("TN_MCP_OAUTH_SCOPES", "mcp:read mcp:more")]).await;
    let response = post(&format!("{url}/mcp"), &[]).await;
    assert_eq!(response.status(), 401);
    assert_eq!(
        challenge(&response),
        format!("Bearer resource_metadata=\"{METADATA_URL}\", scope=\"mcp:read mcp:more\"")
    );
}

#[tokio::test]
async fn a_token_without_a_required_scope_is_forbidden() {
    let (url, metrics, issuer, key) = edge(&[("TN_MCP_OAUTH_SCOPES", "mcp:read mcp:more")]).await;
    for changes in [
        json!({}),
        json!({"scope": "mcp:read"}),
        json!({"scp": ["mcp:readmcp:more"]}),
    ] {
        let response = call(&url, &key.token(&claims(&issuer, &changes))).await;
        assert_eq!(response.status(), 403, "{changes}");
        assert_eq!(
            challenge(&response),
            format!(
                "Bearer error=\"insufficient_scope\", resource_metadata=\"{METADATA_URL}\", \
                 scope=\"mcp:read mcp:more\""
            )
        );
    }
    for changes in [
        json!({"scope": "mcp:more other mcp:read"}),
        json!({"scp": ["mcp:read", "mcp:more"]}),
    ] {
        let response = call(&url, &key.token(&claims(&issuer, &changes))).await;
        assert_eq!(response.status(), 200, "{changes}");
    }
    assert_eq!(
        metrics.snapshot().auth_refusals.get("insufficient_scope"),
        Some(&3)
    );
}

/// #547: "Servers MUST account for scope hierarchies, where a broader scope implies narrower
/// ones, when deciding whether a token is sufficient for an operation."
#[tokio::test]
async fn a_broader_scope_stands_for_the_narrower_ones_it_implies() {
    let (url, metrics, issuer, key) = edge(&[
        ("TN_MCP_OAUTH_SCOPES", "mcp:read mcp:more"),
        (
            "TN_MCP_OAUTH_SCOPE_IMPLIES",
            " mcp:admin>mcp:write  mcp:write>mcp:read mcp:admin>mcp:more mcp:read>mcp:admin2",
        ),
    ])
    .await;
    for (scope, status) in [
        // Directly for `mcp:more`, through `mcp:write` for `mcp:read`.
        ("mcp:admin", 200),
        ("mcp:write mcp:more", 200),
        ("mcp:read mcp:more", 200),
        // One required scope is still missing.
        ("mcp:write", 403),
        // A narrower scope does not stand for the broader one, nor does a like name.
        ("mcp:admin2 mcp:more", 403),
        ("mcp:admi mcp:administrator", 403),
    ] {
        let token = key.token(&claims(&issuer, &json!({"scope": scope})));
        let response = call(&url, &token).await;
        assert_eq!(response.status(), status, "{scope}");
        if status == 403 {
            // The required scopes only: the pairs are the operator's own business.
            assert_eq!(
                challenge(&response),
                format!(
                    "Bearer error=\"insufficient_scope\", resource_metadata=\"{METADATA_URL}\", \
                     scope=\"mcp:read mcp:more\""
                )
            );
        }
    }
    assert_eq!(
        metadata(&url, "").await.get("scopes_supported"),
        Some(&json!(["mcp:read", "mcp:more"]))
    );
    assert_eq!(
        metrics.snapshot().auth_refusals.get("insufficient_scope"),
        Some(&3)
    );
}

#[tokio::test]
async fn without_the_setting_no_scope_implies_another() {
    let (url, _, issuer, key) = edge(&[("TN_MCP_OAUTH_SCOPES", "mcp:read")]).await;
    let token = key.token(&claims(&issuer, &json!({"scope": "mcp:admin mcp"})));
    let response = call(&url, &token).await;
    assert_eq!(response.status(), 403);
    assert!(challenge(&response).starts_with("Bearer error=\"insufficient_scope\""));
}

#[tokio::test]
async fn a_scope_setting_that_cannot_be_used_refuses_the_start() {
    let issuer = Issuer::start().await;
    let pairs = |count: usize| {
        (0..count)
            .map(|n| format!("a{n}>b"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let implies = "TN_MCP_OAUTH_SCOPE_IMPLIES";
    assert!(resolve(&issuer, &[(implies, &pairs(64))]).is_ok());
    for value in [
        "mcp:admin",
        "mcp:admin>",
        ">mcp:read",
        ">",
        "a>b>c",
        "a > b",
        "a>b,c\"d>e",
        "a>caf\u{e9}",
        "mcp:read>mcp:read",
        &pairs(65),
    ] {
        let error = resolve(&issuer, &[(implies, value)]).expect_err(value);
        assert!(error.to_string().contains(implies), "{value}: {error}");
    }

    // #547: the client decides about refresh tokens, so a server does not ask for this one.
    for scopes in ["mcp:read offline_access", "Offline_Access"] {
        let error = resolve(&issuer, &[("TN_MCP_OAUTH_SCOPES", scopes)]).expect_err(scopes);
        let shown = error.to_string();
        for needed in ["TN_MCP_OAUTH_SCOPES", "offline_access", "refresh token"] {
            assert!(shown.contains(needed), "{shown}");
        }
    }
}

/// #547: one form of the resource is published and compared, whichever the operator or the
/// authorization server wrote.
#[tokio::test]
async fn the_resource_has_one_form_whatever_its_case_or_trailing_slash() {
    let (url, _, issuer, key) =
        edge(&[("TN_MCP_OAUTH_RESOURCE", "HTTPS://MCP.Example.ORG/mcp/")]).await;
    for path in ["", "/mcp"] {
        assert_eq!(
            metadata(&url, path).await.get("resource"),
            Some(&json!(RESOURCE)),
            "{path}"
        );
    }
    assert!(challenge(&post(&format!("{url}/mcp"), &[]).await).contains(METADATA_URL));

    for (audience, status) in [
        (json!(RESOURCE), 200),
        (json!("HTTPS://mcp.example.org/mcp"), 200),
        (json!("https://MCP.example.ORG/mcp"), 200),
        (json!("https://mcp.example.org/mcp/"), 200),
        (
            json!(["https://other.example", "https://MCP.example.org/mcp/"]),
            200,
        ),
        (json!("https://mcp.example.org"), 401),
        (json!("https://mcp.example.org/mcp//"), 401),
        (json!("https://mcp.example.org/mcp/more"), 401),
        (json!("https://mcp.example.org/MCP"), 401),
        (json!("https://mcp.example.org/%6dcp"), 401),
        (json!("https://mcp.example.org:443/mcp"), 401),
        (json!("https://mcp.example.org:8443/mcp"), 401),
        (json!("http://mcp.example.org/mcp"), 401),
        (json!("https://mcp.example.org/mcp?x"), 401),
        (json!("https://mcp.example.org./mcp"), 401),
        (json!("mcp.example.org/mcp"), 401),
    ] {
        let token = key.token(&claims(&issuer, &json!({"aud": audience})));
        assert_eq!(call(&url, &token).await.status(), status, "{audience}");
    }
    // The issuer is still compared exactly.
    let slashed = format!("{}/", issuer.url);
    let token = key.token(&claims(&issuer, &json!({"iss": slashed})));
    assert_eq!(call(&url, &token).await.status(), 401);
}

#[tokio::test]
async fn a_header_that_is_not_one_bearer_token_is_a_bad_request() {
    let (url, _, issuer, key) = edge(&[]).await;
    let token = key.token(&claims(&issuer, &json!({})));
    let good = format!("Bearer {token}");
    let mcp = format!("{url}/mcp");
    for headers in [
        &["Bearer"][..],
        &[&format!("Bearer: {token}")],
        &[&format!("Bearer {token} {token}")],
        &[&format!("Bearer {token}, Bearer {token}")],
        &[&format!("Bearer \"{token}\"")],
        &[&good, &good],
        &["Basic dTpw", "Basic dTpw"],
    ] {
        let response = post(&mcp, headers).await;
        assert_eq!(response.status(), 400);
        assert!(
            challenge(&response).starts_with("Bearer error=\"invalid_request\""),
            "{}",
            challenge(&response)
        );
    }
}

/// #547, OAuth 2.1 section 5.3: a client that used another method has sent no credential of
/// this kind, and is told where to get one, with no error code.
#[tokio::test]
async fn a_header_of_another_scheme_is_answered_like_no_header() {
    let (url, metrics, issuer, key) = edge(&[("TN_MCP_OAUTH_SCOPES", "mcp:read")]).await;
    let token = key.token(&claims(&issuer, &json!({"scope": "mcp:read"})));
    let mcp = format!("{url}/mcp");
    let others = [
        "Basic dTpw".to_owned(),
        format!("Basic {token}"),
        format!("DPoP {token}"),
        format!("Bearers {token}"),
        token.clone(),
        String::new(),
    ];
    let expected = format!("Bearer resource_metadata=\"{METADATA_URL}\", scope=\"mcp:read\"");
    for header in &others {
        let response = post(&mcp, &[header]).await;
        assert_eq!(response.status(), 401, "{header:?}");
        assert_eq!(challenge(&response), expected, "{header:?}");
    }
    assert_eq!(challenge(&post(&mcp, &[]).await), expected);
    assert_eq!(
        metrics.snapshot().auth_refusals,
        [("no_authorization_header", others.len() as u64 + 1)].into()
    );
}

#[tokio::test]
async fn a_token_in_the_query_string_is_not_a_credential() {
    let (url, _, issuer, key) = edge(&[]).await;
    let token = key.token(&claims(&issuer, &json!({})));
    let with_query = format!("{url}/mcp?access_token={token}");
    let response = post(&with_query, &[]).await;
    assert_eq!(response.status(), 401);
    assert!(
        !challenge(&response).contains("error"),
        "as if none was sent"
    );
    // Beside a good header it changes nothing, even when it is wrong.
    let response = post(
        &format!("{url}/mcp?access_token=wrong"),
        &[&format!("Bearer {token}")],
    )
    .await;
    assert_eq!(response.status(), 200);
}

// ------------------------------------------------------------------ callers

#[tokio::test]
async fn callers_have_their_own_rate_limit_and_the_full_readiness_report() {
    let (url, _, issuer, key) = edge(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "2")]).await;
    let alice = key.token(&claims(&issuer, &json!({"sub": "alice"})));
    // Another token of the same caller.
    let again = key.token(&claims(&issuer, &json!({"sub": "alice", "jti": "2"})));
    let bob = key.token(&claims(&issuer, &json!({"sub": "bob"})));
    let mut limited = false;
    for token in [&alice, &again, &alice, &again, &alice] {
        limited |= call(&url, token).await.status() == 429;
    }
    assert!(limited, "two tokens of one caller share one bucket");
    assert_eq!(call(&url, &bob).await.status(), 200);

    let readiness = |token: Option<&str>| {
        let mut request = client().get(format!("{url}/readyz"));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        async { request.send().await.expect("readyz").json::<Value>().await }
    };
    assert_eq!(
        readiness(None).await.expect("json"),
        json!({"status": "ok"})
    );
    assert_eq!(
        readiness(Some(STATIC)).await.expect("json"),
        json!({"status": "ok"})
    );
    let report = readiness(Some(&bob)).await.expect("json");
    assert_eq!(report.pointer("/auth"), Some(&json!("oauth")), "{report}");
    assert_eq!(
        report.pointer("/oauth_key_refresh_failures"),
        Some(&json!(0))
    );
    assert!(report.pointer("/auth_refusals").is_some(), "{report}");
}

// ------------------------------------------------------------------ metadata

/// The metadata document at its well-known path followed by `own`.
async fn metadata(url: &str, own: &str) -> Value {
    client()
        .get(format!("{url}/.well-known/oauth-protected-resource{own}"))
        .send()
        .await
        .expect("metadata")
        .json()
        .await
        .expect("json")
}

#[tokio::test]
async fn the_metadata_document_is_at_both_paths_without_a_token() {
    let (url, _, issuer, _) = edge(&[("TN_MCP_OAUTH_SCOPES", "mcp:read")]).await;
    for path in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let response = client()
            .get(format!("{url}{path}"))
            .send()
            .await
            .expect("metadata");
        assert_eq!(response.status(), 200, "{path}");
        assert_eq!(
            response.headers().get("content-type").map(|v| v.as_bytes()),
            Some(&b"application/json"[..])
        );
        assert_eq!(
            response.json::<Value>().await.expect("json"),
            json!({
                "resource": RESOURCE,
                "authorization_servers": [issuer.url],
                "bearer_methods_supported": ["header"],
                "scopes_supported": ["mcp:read"],
                "resource_name": "tn-opendata-mcp",
            })
        );
        for (header, value) in [
            ("Origin", "https://page.example"),
            ("Host", "attacker.example"),
        ] {
            let response = client()
                .get(format!("{url}{path}"))
                .header(header, value)
                .send()
                .await
                .expect("metadata");
            assert_eq!(response.status(), 403, "{path} with {header}: {value}");
        }
    }
    let elsewhere = client()
        .get(format!("{url}/.well-known/oauth-protected-resource/other"))
        .send()
        .await
        .expect("answer");
    assert_eq!(elsewhere.status(), 404);
}

#[tokio::test]
async fn without_scopes_the_metadata_document_names_none() {
    let (url, _, _, _) = edge(&[]).await;
    assert_eq!(metadata(&url, "").await.get("scopes_supported"), None);
}

// ------------------------------------------------------------------ keys

#[tokio::test]
async fn a_rotated_key_is_fetched_when_a_token_names_it_and_not_again_at_once() {
    let (url, metrics, issuer, old) = edge(&[]).await;
    let new = SigningKey::new("two");
    issuer.publish(&[&new]);
    assert_eq!(issuer.times_asked("GET /keys"), 1);

    let token = new.token(&claims(&issuer, &json!({})));
    assert_eq!(
        call(&url, &token).await.status(),
        200,
        "the new key is found"
    );
    assert_eq!(issuer.times_asked("GET /keys"), 2);
    // A key the issuer took away is gone, and asking for it again within the minute does
    // not make the server ask the issuer again.
    let token = old.token(&claims(&issuer, &json!({})));
    for _ in 0..5 {
        assert_eq!(call(&url, &token).await.status(), 401);
    }
    assert_eq!(issuer.times_asked("GET /keys"), 2);
    assert_eq!(metrics.snapshot().oauth_key_refresh_failures, 0);
}

/// The fetch belongs to the server, not to the request that caused it. Otherwise a caller who
/// hangs up spends the minute's one fetch for nothing, and a rotated key stays unknown.
#[tokio::test]
async fn a_caller_that_hangs_up_does_not_end_the_fetch_it_caused() {
    let (url, _, issuer, _) = edge(&[]).await;
    let new = SigningKey::new("two");
    issuer.publish(&[&new]);
    issuer.delay.store(500, Ordering::Relaxed);
    let token = new.token(&claims(&issuer, &json!({})));
    let hung_up = tokio::time::timeout(Duration::from_millis(200), call(&url, &token)).await;
    assert!(hung_up.is_err(), "the caller left before the answer");
    assert_eq!(issuer.times_asked("GET /keys"), 2);

    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(call(&url, &token).await.status(), 200);
    assert_eq!(issuer.times_asked("GET /keys"), 2);
}

#[tokio::test]
async fn a_failed_refresh_keeps_the_last_good_keys_and_is_counted() {
    let issuer = Issuer::start().await;
    let key = SigningKey::new("one");
    issuer.publish(&[&key]);
    let mut config = config(&issuer, &[]);
    if let Some(oauth) = &mut config.oauth {
        oauth.key_refresh_interval = Duration::from_millis(50);
    }
    let (url, metrics) = start(config).await;
    let token = key.token(&claims(&issuer, &json!({})));
    assert_eq!(call(&url, &token).await.status(), 200);

    let failures = async |over: u64| {
        for _ in 0..80 {
            if metrics.snapshot().oauth_key_refresh_failures > over {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no failure was counted");
    };
    issuer.page("/keys", 500, "", "");
    failures(0).await;
    // A set with nothing usable in it is a failure too, not an empty set.
    issuer.page("/keys", 200, "", r#"{"keys":[]}"#);
    failures(metrics.snapshot().oauth_key_refresh_failures + 1).await;
    assert_eq!(call(&url, &token).await.status(), 200);

    // And the interval alone picks up a new set.
    let new = SigningKey::new("two");
    issuer.publish(&[&new]);
    let asked = issuer.times_asked("GET /keys");
    while issuer.times_asked("GET /keys") < asked + 2 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(call(&url, &token).await.status(), 401);
}

/// A configuration that leaves the key set to be found.
fn discovering(issuer: &Issuer) -> RemoteConfig {
    config(issuer, &[("TN_MCP_OAUTH_JWKS_URL", "")])
}

#[tokio::test]
async fn the_key_set_is_found_from_either_metadata_document() {
    for path in [
        "/.well-known/oauth-authorization-server",
        "/.well-known/openid-configuration",
    ] {
        let issuer = Issuer::start().await;
        let key = SigningKey::new("one");
        issuer.publish(&[&key]);
        issuer.describe(path, &issuer.url);
        let (url, _) = start(discovering(&issuer)).await;
        let token = key.token(&claims(&issuer, &json!({})));
        assert_eq!(call(&url, &token).await.status(), 200, "{path}");
    }
}

#[tokio::test]
async fn the_edge_does_not_start_without_keys_it_can_use() {
    let issuer = Issuer::start().await;
    let shown = refuses_to_start(config(&issuer, &[])).await;
    assert!(shown.contains("404"), "{shown}");

    issuer.page("/keys", 200, "", r#"{"keys":[{"kty":"oct","k":"AAAA"}]}"#);
    let shown = refuses_to_start(config(&issuer, &[])).await;
    assert!(shown.contains("no usable key"), "{shown}");

    issuer.page("/keys", 200, "", &" ".repeat(256 * 1024 + 1));
    let shown = refuses_to_start(config(&issuer, &[])).await;
    assert!(shown.contains("over 262144 bytes"), "{shown}");

    // A redirect to a place that is not https is not followed, wherever it leads.
    let key = SigningKey::new("one");
    issuer.publish(&[&key]);
    let target = format!("Location: {}/keys\r\n", issuer.url);
    issuer.page("/moved", 302, &target, "");
    let moved = format!("{}/moved", issuer.url);
    refuses_to_start(config(&issuer, &[("TN_MCP_OAUTH_JWKS_URL", &moved)])).await;
    assert_eq!(issuer.times_asked("GET /moved"), 1);

    let shown = refuses_to_start(discovering(&issuer)).await;
    assert!(shown.contains("TN_MCP_OAUTH_JWKS_URL"), "{shown}");

    // Another issuer's metadata is not used, and the next document is not tried instead.
    let first = "/.well-known/oauth-authorization-server";
    issuer.describe(first, "https://other.example");
    issuer.describe("/.well-known/openid-configuration", &issuer.url);
    let shown = refuses_to_start(discovering(&issuer)).await;
    assert!(shown.contains("another issuer"), "{shown}");
}

// ------------------------------------------------------------------ logs

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The only test that installs a subscriber; it is process-wide, so every other test's lines
/// go to it too, which only makes the search wider.
#[tokio::test]
async fn no_log_line_holds_a_token_or_the_value_of_a_claim() {
    let captured = Captured::default();
    let writer = captured.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let (url, _, issuer, key) = edge(&[
        ("TN_MCP_OAUTH_SCOPES", "mcp:read"),
        ("TN_MCP_TLS_AT_PROXY", "1"),
    ])
    .await;
    let secret = "claim-value-9f86d081";
    let unknown = SigningKey::new("kid-value-9f86d081");
    let tokens = [
        key.token(&claims(
            &issuer,
            &json!({"sub": secret, "client_id": secret, "scope": "mcp:read"}),
        )),
        key.token(&claims(&issuer, &json!({"sub": secret, "scope": secret}))),
        key.token(&claims(&issuer, &json!({"iss": secret}))),
        key.token(&claims(&issuer, &json!({"aud": secret}))),
        unknown.token(&claims(&issuer, &json!({}))),
    ];
    let mut statuses = Vec::new();
    for token in &tokens {
        statuses.push(call(&url, token).await.status().as_u16());
    }
    assert_eq!(statuses, [200, 403, 401, 401, 401]);

    let log = String::from_utf8_lossy(&captured.0.lock().expect("lock")).into_owned();
    for needed in [
        "token=oauth-",
        "token_wrong_issuer",
        "insufficient_scope",
        "status=403",
        "the operator states that a proxy ends TLS",
    ] {
        assert!(log.contains(needed), "{needed} is not in the log:\n{log}");
    }
    for token in &tokens {
        for part in token.split('.').skip(1) {
            assert!(!log.contains(part), "part of a token is in the log");
        }
    }
    for value in [secret, "kid-value-9f86d081"] {
        assert!(!log.contains(value), "a value of the token is in the log");
    }
}

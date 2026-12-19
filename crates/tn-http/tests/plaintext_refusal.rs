//! `TN_REFUSE_PLAINTEXT=1`: a deployment that must send nothing in the clear.
//!
//! Two portals serve no HTTPS, and this family reaches them in plaintext by default, with
//! a caveat on every affected result. `SECURITY.md` said an operator had to opt into that;
//! no switch existed (DOC-21). This is the switch, the other way round: an opt-out, so a
//! deployment that never heard of it behaves as before.
//!
//! The variable is read once per process, and tests cannot set process environment
//! (`unsafe` under edition 2024, forbidden here), so these set the configuration field it
//! defaults, and a unit test covers how the value is read.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// A plaintext server that answers `200 ok` and counts its connections.
async fn plaintext_portal() -> (Url, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    let contacted = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&contacted);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::SeqCst);
            let mut buffer = [0_u8; 1024];
            let _ = socket.read(&mut buffer).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await;
            let _ = socket.shutdown().await;
        }
    });
    (
        Url::parse(&format!("http://{address}/api")).expect("url"),
        contacted,
    )
}

fn client(portal: &Url, refuse_plaintext: bool) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            portal.host_str().expect("host"),
            portal.port().expect("port")
        )]),
        PortalClientConfig {
            request_timeout: Duration::from_secs(5),
            refuse_plaintext,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

#[tokio::test]
async fn a_refusing_deployment_sends_nothing_in_the_clear() {
    let (portal, contacted) = plaintext_portal().await;
    match client(&portal, true).get_bytes(&portal).await {
        Err(HttpError::PlaintextRefused { host }) => assert_eq!(host, "127.0.0.1"),
        other => panic!("expected the plaintext request to be refused, got {other:?}"),
    }
    assert_eq!(
        contacted.load(Ordering::SeqCst),
        0,
        "the request was sent before it was refused"
    );
}

/// The control: the same client without the refusal reaches the same server, so the
/// refusal above is the switch and not a dead server.
#[tokio::test]
async fn without_the_switch_the_plaintext_portal_is_reached_as_before() {
    let (portal, contacted) = plaintext_portal().await;
    let body = client(&portal, false)
        .get_bytes(&portal)
        .await
        .expect("a plaintext portal is reached by default");
    assert_eq!(body, b"ok");
    assert_eq!(contacted.load(Ordering::SeqCst), 1);
}

/// Over stdio the switch is an opt-out of nothing: only exactly `1` refuses.
#[test]
fn over_stdio_only_exactly_one_refuses() {
    assert!(tn_http::refuses_plaintext(Some("1"), false));
    for value in [
        None,
        Some(""),
        Some("0"),
        Some("true"),
        Some("yes"),
        Some("1 "),
    ] {
        assert!(!tn_http::refuses_plaintext(value, false), "{value:?}");
    }
}

/// Remote mode refuses unless the operator wrote exactly `0` (#371, ADR-0009): unset, empty
/// and every value that is not plainly "no" refuse, so a typo cannot open plaintext.
#[test]
fn in_remote_mode_only_exactly_zero_allows_plaintext() {
    assert!(!tn_http::refuses_plaintext(Some("0"), true));
    for value in [
        None,
        Some(""),
        Some("1"),
        Some("false"),
        Some("no"),
        Some("0 "),
    ] {
        assert!(tn_http::refuses_plaintext(value, true), "{value:?}");
    }
}

/// The remote transport is read from `TN_MCP_TRANSPORT` the way the server reads it.
#[test]
fn the_transport_value_decides_the_mode() {
    for remote in [Some("http"), Some("HTTP"), Some(" http ")] {
        assert!(tn_http::is_remote_transport(remote), "{remote:?}");
    }
    for local in [None, Some(""), Some("stdio"), Some("htpp")] {
        assert!(!tn_http::is_remote_transport(local), "{local:?}");
    }
}

/// The remote default sends nothing in clear text: a client configured as the remote
/// default (`TN_MCP_TRANSPORT=http`, `TN_REFUSE_PLAINTEXT` unset) never connects to a
/// plaintext portal. Process environment cannot be set from a test, so the decision is
/// computed from the two values and fed to the field it defaults.
#[tokio::test]
async fn the_remote_default_sends_nothing_in_the_clear() {
    let (portal, contacted) = plaintext_portal().await;
    let refuse = tn_http::plaintext_policy(None, Some("http"));
    assert!(refuse);
    match client(&portal, refuse).get_bytes(&portal).await {
        Err(HttpError::PlaintextRefused { .. }) => {}
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(contacted.load(Ordering::SeqCst), 0);

    // The operator's `0` brings the old behaviour back, and it is reached.
    let allow = tn_http::plaintext_policy(Some("0"), Some("http"));
    assert!(!allow);
    client(&portal, allow)
        .get_bytes(&portal)
        .await
        .expect("allowed by the operator");
    assert_eq!(contacted.load(Ordering::SeqCst), 1);

    // Over stdio the default is unchanged.
    assert!(!tn_http::plaintext_policy(None, None));
}

/// A plaintext URL to a host that serves HTTPS is refused as one, by the family's own rule,
/// before the operator's switch is consulted: saying "refused by this deployment" there
/// would hide that no deployment may fetch it in the clear (M10 review).
#[tokio::test]
async fn a_plaintext_url_to_a_tls_host_is_refused_by_the_family_rule_first() {
    let client = PortalClient::for_host(
        "catalog.data.gov.tn",
        HostAllowlist::portal_family(),
        PortalClientConfig {
            refuse_plaintext: true,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let url = Url::parse("http://catalog.data.gov.tn/api/3/action/status_show").expect("url");
    match client.get_bytes(&url).await {
        Err(HttpError::PlaintextNotPermitted { host }) => assert_eq!(host, "catalog.data.gov.tn"),
        other => panic!("expected the family's own refusal, got {other:?}"),
    }
}

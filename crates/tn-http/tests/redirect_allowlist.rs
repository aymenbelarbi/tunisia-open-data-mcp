//! A portal must not be able to redirect this client off the allowlist.
//!
//! # The defect this file exists for
//!
//! `build_client` set `reqwest::redirect::Policy::limited(5)` under a comment reading
//! *"Portal metadata is untrusted and redirects could leave the allowlisted host."* The
//! comment names the threat precisely. `limited(5)` caps the hop **count** and nothing
//! else, and `HostAllowlist::check` ran once, on the URL a caller supplied.
//!
//! So the allowlist — the control this crate exists to enforce — governed only the first
//! request in a chain the portal chooses. Any portal able to answer `302` could send the
//! client to loopback, to a private range, or to a cloud metadata endpoint, and the body
//! came back as portal data. `catalog.industrie.gov.tn` is recorded *in this repository*
//! as redirecting every URL to itself, so redirect-answering portals are not hypothetical
//! here. The reach was `read_tabular_resource` and `read_pdf_resource`, whose URLs come
//! from portal metadata to begin with.
//!
//! # Why a real socket
//!
//! `reqwest::redirect::Attempt` cannot be constructed outside `reqwest`, so a policy
//! cannot be unit-tested by calling it. Driving a real client at a real listener is the
//! only way to check the behaviour rather than the source text — and it needs no network:
//! everything here is `127.0.0.1`.
//!
//! Raw TCP rather than a server framework, so the test adds no dependency and the bytes
//! being served are visible in one place.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::time::Duration;

use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig, TlsProfile};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// Serve one request, answer with `response`, and report the path that was asked for.
///
/// Returning the path is what turns "the client refused" into "the client never asked" —
/// the distinction the whole fix rests on.
async fn serve_once(response: String) -> (Url, tokio::sync::oneshot::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (tx, rx) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        let mut asked = Vec::new();
        // Two accepts: the first is the request under test, the second would be the
        // followed redirect. Recording both is how the test can say whether the second
        // ever happened.
        for _ in 0..2 {
            let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_secs(2), listener.accept()).await
            else {
                break;
            };
            let mut buf = [0_u8; 1024];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            asked.push(request.lines().next().unwrap_or_default().to_owned());
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.flush().await;
        }
        let _ = tx.send(asked.join(" | "));
    });

    (
        Url::parse(&format!("http://{addr}/start")).expect("url"),
        rx,
    )
}

/// The `host:port` entry that permits the loopback server behind `url`, and no other port.
fn address(url: &Url) -> String {
    format!(
        "{}:{}",
        url.host_str().expect("host"),
        url.port().expect("a loopback test URL names its port")
    )
}

fn client(allowlist: HostAllowlist) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        allowlist,
        PortalClientConfig {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(5),
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

/// The defect, reproduced: a 302 pointing off the allowlist.
///
/// `169.254.169.254` is the cloud-metadata address, chosen because it is the target that
/// makes this a security bug rather than a tidiness one. Nothing connects to it — the
/// point of the assertion is that no second request is made at all.
#[tokio::test]
async fn a_redirect_off_the_allowlist_is_refused_before_the_request_is_sent() {
    let (start, asked) = serve_once(
        "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data\r\n\
         Content-Length: 0\r\n\r\n"
            .to_owned(),
    )
    .await;

    let allowlist = HostAllowlist::from_hosts([address(&start)]);
    let result = client(allowlist).get_bytes(&start).await;

    match result {
        Err(HttpError::RedirectedOffAllowlist { to, .. }) => {
            assert_eq!(
                to, "169.254.169.254",
                "the refusal should name where the portal tried to send us"
            );
        }
        Err(other) => panic!(
            "expected the redirect to be refused as such, got: {other}. Reporting it as a \
             transport failure would blame the portal for our own decision, and it would \
             be retried."
        ),
        Ok(body) => panic!(
            "the redirect was FOLLOWED off the allowlist and returned {} bytes. This is \
             the defect: the allowlist governed only the first request in a chain the \
             portal chooses.",
            body.len()
        ),
    }

    // The assertion that actually matters. A refusal after the fact is not a fix: for
    // SSRF the request *is* the damage, so the second hop must never be attempted.
    let seen = tokio::time::timeout(Duration::from_secs(3), asked)
        .await
        .expect("the server reports what it was asked for")
        .expect("channel");
    assert!(
        !seen.contains("meta-data"),
        "the client asked for the redirect target: {seen}"
    );
}

/// And a redirect that stays on the allowlist is still followed.
///
/// Without this the fix could be "refuse every redirect", which would break any portal
/// that legitimately moves a resource — and `catalog.industrie.gov.tn` redirects every
/// URL to itself, so same-host redirects are the normal case here, not the exotic one.
#[tokio::test]
async fn a_redirect_that_stays_on_the_allowlist_is_still_followed() {
    // Answers every request with a redirect to itself; the hop cap ends it. What is being
    // checked is that the client *keeps going*, which the refusal above would prevent.
    let (start, asked) =
        serve_once("HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\n\r\n".to_owned())
            .await;

    let allowlist = HostAllowlist::from_hosts([address(&start)]);
    let result = client(allowlist).get_bytes(&start).await;

    if let Err(HttpError::RedirectedOffAllowlist { to, .. }) = &result {
        panic!(
            "a same-host redirect was refused as off-allowlist (`{to}`). The policy is \
             rejecting the hosts it is supposed to permit."
        );
    }

    let seen = tokio::time::timeout(Duration::from_secs(3), asked)
        .await
        .expect("the server reports what it was asked for")
        .expect("channel");
    assert!(
        seen.contains("/next"),
        "the same-host redirect was not followed; the server only ever saw: {seen}"
    );
}

// The redirect *downgrade* rule is unit-tested in `src/tls.rs`
// (`a_redirect_into_plaintext_is_a_downgrade_for_every_tls_host`) rather than here.
//
// Not for convenience: the hosts it governs are the ones the family knows, and none of
// them can be served from a loopback listener — which has no certificate, so an
// `https://127.0.0.1` start is impossible, and an `http://` start with a TLS-profile
// client is refused by the gate before any redirect happens. What can be driven over a
// socket is driven over a socket; what cannot is checked against the real host table and
// says so.

/// The plaintext gate must ask the URL's host, not the client's profile.
///
/// `PortalClient::for_host("dataportal.ins.tn", HostAllowlist::portal_family(), …)` — the
/// construction `tn-ins-client` actually uses — yields a `PlaintextHttp` client carrying
/// an allowlist that spans the whole family. The gate asked `self.tls_profile`, so that
/// client was permitted to fetch **any** family host in the clear, including the one
/// behind a pinned certificate. `TlsProfile::for_host` is the single table that decides
/// which hosts serve no TLS; this makes the gate agree with it.
#[tokio::test]
async fn a_plaintext_client_may_not_fetch_a_tls_host_in_the_clear() {
    let ins = PortalClient::for_host(
        "dataportal.ins.tn",
        HostAllowlist::portal_family(),
        PortalClientConfig::default(),
    )
    .expect("the INS client builds");

    // No request is made: the refusal happens before anything leaves the process.
    let target = Url::parse("http://catalog.data.gov.tn/api/3/action/status_show").expect("url");
    match ins.get_bytes(&target).await {
        Err(HttpError::PlaintextNotPermitted { host }) => {
            assert_eq!(host, "catalog.data.gov.tn");
        }
        other => panic!(
            "a plaintext-profile client fetched a TLS-only host over http: {other:?}. The \
             gate is reading the client's profile instead of the URL's host."
        ),
    }

    // The converse — that the two hosts serving no TLS stay reachable over `http` — is
    // asserted in `src/tls.rs`, against the host table itself. It cannot be asserted here
    // without actually contacting `dataportal.ins.tn`, and an offline suite that reaches a
    // portal is a live test wearing the wrong gate.
}

/// A listener that answers `200 OK` to whatever connects, and counts the connections.
///
/// The count is the evidence: a refusal reported after the request was sent would still
/// show one here.
async fn counting_listener() -> (
    std::net::SocketAddr,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let contacted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&contacted);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .await;
            let _ = socket.shutdown().await;
        }
    });
    (addr, contacted)
}

/// SEC-22: a redirect that stays on the host and moves to another port is refused before
/// the other port is contacted. The host is on the list, so a check of the host alone —
/// all there was until 2026-12-08 — followed it.
#[tokio::test]
async fn a_redirect_to_another_port_on_the_same_host_is_refused_before_it_is_sent() {
    let (other, contacted) = counting_listener().await;
    let (start, asked) = serve_once(format!(
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{}/elsewhere\r\n\
         Content-Length: 0\r\n\r\n",
        other.port()
    ))
    .await;

    let result = client(HostAllowlist::from_hosts([address(&start)]))
        .get_bytes(&start)
        .await;

    // Refused for its port, and said so: the host is on the list, and a model told the
    // redirect left the family would be told something false.
    match result {
        Err(HttpError::PortNotAllowed { host, port }) => {
            assert_eq!(host, "127.0.0.1");
            assert_eq!(
                port,
                other.port(),
                "the refusal should name the port it refused"
            );
        }
        other => panic!("expected the redirect to another port to be refused, got {other:?}"),
    }
    let seen = tokio::time::timeout(Duration::from_secs(3), asked)
        .await
        .expect("the server reports what it was asked for")
        .expect("channel");
    assert!(!seen.contains("elsewhere"), "followed: {seen}");
    assert_eq!(
        contacted.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the other port was contacted"
    );
}

/// SEC-22: a name on the allowlist whose answer is loopback is not connected to.
/// `localhost` stands in for a family name with a poisoned answer: every machine resolves
/// it to loopback, with no network. The control beside it reaches the same server by its
/// address, which shows the refusal is the resolver's and not a dead server.
#[tokio::test]
async fn a_permitted_name_that_resolves_to_loopback_is_never_contacted() {
    let (server, contacted) = counting_listener().await;

    let by_name = Url::parse(&format!("http://localhost:{}/x", server.port())).expect("url");
    let result = client(HostAllowlist::from_hosts([format!(
        "localhost:{}",
        server.port()
    )]))
    .get_bytes(&by_name)
    .await;
    match result {
        Err(HttpError::AddressNotPublic { host, addresses }) => {
            assert_eq!(host, "localhost");
            assert!(
                addresses.contains("127.0.0.1") || addresses.contains("::1"),
                "{addresses}"
            );
        }
        other => panic!("expected the loopback answer to be refused, got {other:?}"),
    }
    assert_eq!(
        contacted.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "the server was contacted through a name that resolves to loopback"
    );

    let by_address = Url::parse(&format!("http://{server}/x")).expect("url");
    let body = client(HostAllowlist::from_hosts([server.to_string()]))
        .get_bytes(&by_address)
        .await
        .expect("the same server, named by its address, answers");
    assert_eq!(body, b"ok");
    assert_eq!(contacted.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// A listener that answers every connection with `response` and closes, counting them.
async fn answering_every_request(
    response: &'static str,
) -> (Url, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let served = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&served);
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut buf = [0_u8; 1024];
            let _ = socket.read(&mut buf).await;
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    (
        Url::parse(&format!("http://{addr}/start")).expect("url"),
        served,
    )
}

/// #210: a chain stopped at the hop cap is an error, not the last 3xx page as data.
///
/// The server redirects every request to itself, which is the parked-portal case the
/// known-limitations record describes. `get_bytes` used to return the redirect's own body.
#[tokio::test]
async fn a_redirect_chain_stopped_at_the_hop_cap_is_an_error_not_a_body() {
    let (start, served) = answering_every_request(
        "HTTP/1.1 302 Found\r\nLocation: /start\r\nContent-Length: 11\r\n\
         Connection: close\r\n\r\nredirecting",
    )
    .await;

    let result = client(HostAllowlist::from_hosts([address(&start)]))
        .get_bytes(&start)
        .await;

    match result {
        Err(HttpError::TooManyRedirects { limit, .. }) => assert_eq!(limit, 5),
        other => panic!("expected the capped chain to be an error, got {other:?}"),
    }
    assert_eq!(
        served.load(std::sync::atomic::Ordering::SeqCst),
        5,
        "the chain stops when the sixth request would be made, and no more are sent"
    );
}

/// #210: a 3xx that reaches the response handler is an error whatever it says, because
/// there is nothing there to read: no `Location`, a 300, or a 304 nobody asked for.
#[tokio::test]
async fn a_3xx_that_is_not_followed_is_an_error_not_a_body() {
    for (status_line, status) in [
        ("302 Found", 302_u16),
        ("300 Multiple Choices", 300),
        ("304 Not Modified", 304),
        ("301 Moved Permanently", 301),
    ] {
        let response: &'static str = Box::leak(
            format!(
                "HTTP/1.1 {status_line}\r\nContent-Length: 11\r\nConnection: close\r\n\r\nredirecting"
            )
            .into_boxed_str(),
        );
        let (start, served) = answering_every_request(response).await;

        let result = client(HostAllowlist::from_hosts([address(&start)]))
            .get_bytes(&start)
            .await;

        match result {
            Err(HttpError::UnexpectedRedirectStatus { status: got, .. }) => {
                assert_eq!(got, status);
            }
            other => panic!("a bare {status} returned {other:?}, not an error"),
        }
        assert_eq!(
            served.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "an error that is not transient is not retried"
        );
    }
}

/// #210, boundary: a chain that ends in a resource within the hop cap is still followed, and
/// a `get_json` on a capped chain is the same error as `get_bytes`, not a parse failure.
#[tokio::test]
async fn a_chain_that_reaches_a_resource_within_the_cap_is_followed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = [0_u8; 1024];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = request
                .split_whitespace()
                .nth(1)
                .unwrap_or("/0")
                .trim_start_matches('/')
                .to_owned();
            let step: usize = path.parse().unwrap_or(0);
            let response = if step >= 4 {
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_owned()
            } else {
                format!(
                    "HTTP/1.1 302 Found\r\nLocation: /{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    step + 1
                )
            };
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    let start = Url::parse(&format!("http://{addr}/0")).expect("url");
    let body = client(HostAllowlist::from_hosts([address(&start)]))
        .get_bytes(&start)
        .await
        .expect("four redirects then a resource is within the cap");
    assert_eq!(body, b"ok");

    let (loop_start, _) = answering_every_request(
        "HTTP/1.1 302 Found\r\nLocation: /start\r\nContent-Length: 11\r\n\
         Connection: close\r\n\r\nredirecting",
    )
    .await;
    let json = client(HostAllowlist::from_hosts([address(&loop_start)]))
        .get_json::<serde_json::Value>(&loop_start)
        .await;
    assert!(
        matches!(json, Err(HttpError::TooManyRedirects { .. })),
        "{json:?}"
    );
}

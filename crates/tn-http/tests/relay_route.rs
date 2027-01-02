//! Which way a request goes when a relay is configured, and what the reader is told.
//!
//! A stand-in site and a stand-in relay, both real sockets on `127.0.0.1`. The relay here only
//! speaks the exchange of `tn_http::relay`; the program that runs in Tunisia has tests of its
//! own in `crates/tn-relay`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tn_http::relay::{
    IN_THE_CLEAR_HEADER, PROTOCOL_HEADER, REFUSAL_HEADER, RelayRequest, STATUS_HEADER,
};
use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, Relay, RelaySettings, RetryPolicy,
    TlsProfile, TransportObserver,
};
use tn_observability::{Metrics, Route, route};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// The requests a stand-in was sent, each as its head and its body.
type Requests = Arc<Mutex<Vec<(String, String)>>>;

/// How a stand-in treats a connection.
#[derive(Clone)]
enum Does {
    /// Answers with this head and this body.
    Answers(String, &'static str),
    /// Closes the connection without a word, as the barrier does to a TLS handshake.
    HangsUp,
    /// Keeps the connection and says nothing.
    SaysNothing,
}

fn answer(status: &str, body: &'static str) -> Does {
    Does::Answers(format!("HTTP/1.1 {status}"), body)
}

/// What a relay writes around a site's answer.
fn brought(status: u16, body: &'static str) -> Does {
    Does::Answers(
        format!(
            "HTTP/1.1 200 OK\r\n{PROTOCOL_HEADER}: 1\r\n{STATUS_HEADER}: {status}\r\n\
             tn-origin-content-type: application/json\r\ntn-origin-etag: \"e1\""
        ),
        body,
    )
}

fn refused(status: &str, code: &str) -> Does {
    Does::Answers(
        format!("HTTP/1.1 {status}\r\n{PROTOCOL_HEADER}: 1\r\n{REFUSAL_HEADER}: {code}"),
        "",
    )
}

/// A stand-in whose manner can be changed while it runs.
struct StandIn {
    address: String,
    requests: Requests,
    does: Arc<Mutex<Does>>,
    /// Its manner once it has treated one more request.
    next: Arc<Mutex<Option<Does>>>,
}

impl StandIn {
    async fn that(does: Does) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address").to_string();
        let requests = Requests::default();
        let does = Arc::new(Mutex::new(does));
        let next = Arc::new(Mutex::new(None));
        let (told, manner, then) = (Arc::clone(&requests), Arc::clone(&does), Arc::clone(&next));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (told, manner, then) =
                    (Arc::clone(&told), Arc::clone(&manner), Arc::clone(&then));
                tokio::spawn(async move {
                    let request = read_request(&mut socket).await;
                    told.lock().unwrap().push(request);
                    let does = manner.lock().unwrap().clone();
                    if let Some(next) = then.lock().unwrap().take() {
                        *manner.lock().unwrap() = next;
                    }
                    match does {
                        Does::HangsUp => {}
                        Does::SaysNothing => tokio::time::sleep(Duration::from_secs(30)).await,
                        Does::Answers(head, body) => {
                            let text = format!(
                                "{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = socket.write_all(text.as_bytes()).await;
                            let _ = socket.shutdown().await;
                        }
                    }
                });
            }
        });
        Self {
            address,
            requests,
            does,
            next,
        }
    }

    fn now(&self, does: Does) {
        *self.does.lock().unwrap() = does;
    }

    fn after_one_request(&self, does: Does) {
        *self.next.lock().unwrap() = Some(does);
    }

    fn url(&self, path: &str) -> Url {
        Url::parse(&format!("http://{}{path}", self.address)).expect("url")
    }

    fn asked(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    fn last(&self) -> (String, String) {
        self.requests.lock().unwrap().last().cloned().expect("one")
    }
}

/// The head in lower case, and the body its `content-length` announces.
async fn read_request(socket: &mut tokio::net::TcpStream) -> (String, String) {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        let read = socket.read(&mut buffer).await.unwrap_or(0);
        bytes.extend_from_slice(&buffer[..read]);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let head = head.to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .and_then(|length| length.parse::<usize>().ok())
                .unwrap_or(0);
            if body.len() >= length {
                return (head, body.to_owned());
            }
        }
        if read == 0 {
            return (text, String::new());
        }
    }
}

fn relay_at(address: &str) -> Arc<Relay> {
    let settings = RelaySettings::new(&format!("http://{address}/base"), TOKEN).expect("settings");
    Arc::new(Relay::for_sites(&settings, ["127.0.0.1"]).expect("relay"))
}

struct Ways {
    client: PortalClient,
    metrics: Arc<Metrics>,
}

fn ways(site: &StandIn, relay: Option<Arc<Relay>>, retry: RetryPolicy) -> Ways {
    let metrics = Arc::new(Metrics::new());
    let client = PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([site.address.clone()]),
        PortalClientConfig {
            connect_timeout: Duration::from_millis(300),
            request_timeout: Duration::from_millis(600),
            requests_per_second: 100,
            burst: 100,
            retry,
            refuse_plaintext: false,
            observer: Some(Arc::clone(&metrics) as Arc<dyn TransportObserver>),
            relay,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds");
    Ways { client, metrics }
}

impl Ways {
    /// The body, or the failure, and the route an answer would name.
    async fn read(&self, url: &Url) -> (Result<String, HttpError>, Option<Route>) {
        let (body, trip) = route::collect(self.client.get_bytes(url)).await;
        (
            body.map(|body| String::from_utf8(body).expect("text")),
            trip.route,
        )
    }
}

#[tokio::test]
async fn a_site_that_answers_is_read_directly_and_the_relay_hears_nothing() {
    let site = StandIn::that(answer("200 OK", "of the site")).await;
    let relay = StandIn::that(brought(200, "of the relay")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());

    let (body, route) = ways.read(&site.url("/a")).await;
    assert_eq!(body.expect("read"), "of the site");
    assert_eq!(route, Some(Route::Direct));
    assert_eq!((site.asked(), relay.asked()), (1, 0));
    assert_eq!(ways.metrics.snapshot().upstream_relayed, 0);
}

/// The barrier as it was measured: the connection is cut before the first byte.
#[tokio::test]
async fn a_site_that_cuts_the_connection_is_read_through_the_relay() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(brought(200, "of the relay")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());

    let url = site.url("/files/census.xlsx?year=2024");
    let (body, route) = ways.read(&url).await;
    assert_eq!(body.expect("read"), "of the relay");
    assert_eq!(route, Some(Route::Relay));
    assert_eq!(ways.metrics.snapshot().upstream_relayed, 1);

    let (head, body) = relay.last();
    // The path, the query and the host travel in the body. The address line says nothing.
    assert!(head.starts_with("post /base/fetch http/1.1\r\n"), "{head}");
    assert!(!head.contains("census"), "{head}");
    assert!(
        head.contains(&format!("\r\nauthorization: bearer {TOKEN}")),
        "{head}"
    );
    let asked: RelayRequest = serde_json::from_str(&body).expect("a request");
    assert_eq!(asked.url, url.as_str());
    assert_eq!((asked.part, asked.feed, asked.query), (None, false, None));
}

/// For a while the site is asked through the relay first, so only one request waits.
#[tokio::test]
async fn the_silence_is_remembered_and_the_next_request_goes_to_the_relay_at_once() {
    let site = StandIn::that(Does::SaysNothing).await;
    let relay = StandIn::that(brought(200, "of the relay")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());

    let _ = ways.read(&site.url("/a")).await.0.expect("first");
    let began = Instant::now();
    let (body, route) = ways.read(&site.url("/b")).await;
    assert_eq!(body.expect("second"), "of the relay");
    assert_eq!(route, Some(Route::Relay));
    // Asking the site first would have cost its 600 ms, and would show in the count.
    assert!(began.elapsed() < Duration::from_millis(600), "it waited");
    assert_eq!((site.asked(), relay.asked()), (1, 2));
}

/// A site whose packets are dropped is given up on at the connection wait, not at the whole
/// request's. Linux drops a connection to a listener whose queue is full, which is what the
/// barrier does to some of the sites.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_site_that_drops_packets_costs_the_connection_wait_and_no_more() {
    let full = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    full.bind(
        &"127.0.0.1:0"
            .parse::<std::net::SocketAddr>()
            .unwrap()
            .into(),
    )
    .unwrap();
    full.listen(0).unwrap();
    let address = full.local_addr().unwrap().as_socket().unwrap();
    let _first = tokio::net::TcpStream::connect(address).await.unwrap();

    let relay = StandIn::that(brought(200, "of the relay")).await;
    let site = StandIn {
        address: address.to_string(),
        requests: Requests::default(),
        does: Arc::new(Mutex::new(Does::HangsUp)),
        next: Arc::default(),
    };
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let began = Instant::now();
    let (body, route) = ways.read(&site.url("/a")).await;
    let took = began.elapsed();
    assert_eq!(body.expect("read"), "of the relay");
    assert_eq!(route, Some(Route::Relay));
    assert!(
        took >= Duration::from_millis(290) && took < Duration::from_millis(590),
        "{took:?}"
    );
}

/// Whatever the site says is the answer: the relay would bring back the same words.
#[tokio::test]
async fn an_error_the_site_answers_with_is_not_asked_again_through_the_relay() {
    for (status, expected) in [("500 Internal Server Error", 500), ("404 Not Found", 404)] {
        let site = StandIn::that(answer(status, "no")).await;
        let relay = StandIn::that(brought(200, "of the relay")).await;
        let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
        let error = ways.read(&site.url("/a")).await.0.expect_err("an error");
        match error {
            HttpError::UpstreamServerError { status, .. }
            | HttpError::UpstreamClientError { status, .. } => assert_eq!(status, expected),
            other => panic!("{other:?}"),
        }
        assert_eq!(relay.asked(), 0, "{status}");
    }
}

/// An error status the relay brings back is the site's, and is read as such.
#[tokio::test]
async fn a_status_brought_by_the_relay_is_judged_as_the_sites_own() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(brought(404, "no such page")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let error = ways.read(&site.url("/a")).await.0.expect_err("an error");
    assert!(
        matches!(error, HttpError::UpstreamClientError { status: 404, .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_relay_that_is_down_is_left_alone_and_the_site_is_asked_directly() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(Does::HangsUp).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());

    let error = ways.read(&site.url("/a")).await.0.expect_err("neither");
    assert!(
        matches!(&error, HttpError::RelayFailed { reason, .. } if reason == "the relay did not answer"),
        "{error:?}"
    );
    assert!(error.is_transient() && error.is_portal_failure());
    let text = error.to_string();
    assert!(
        !text.contains(&relay.address) && !text.contains(TOKEN),
        "neither the relay's address nor the token is told: {text}"
    );
    assert_eq!((site.asked(), relay.asked()), (1, 1));

    // The site is back. It is asked directly, without a request to the relay.
    site.now(answer("200 OK", "of the site"));
    let (body, route) = ways.read(&site.url("/a")).await;
    assert_eq!(body.expect("read"), "of the site");
    assert_eq!(route, Some(Route::Direct));
    assert_eq!((site.asked(), relay.asked()), (2, 1));
}

/// Within one call, the retries go on with the way that is left. The site comes back after the
/// first request and not after a time: the waits between tries are drawn at random, and all three
/// tries can be over before any time a test would choose.
#[tokio::test]
async fn a_retry_finds_the_site_when_the_relay_is_down() {
    let site = StandIn::that(Does::HangsUp).await;
    site.after_one_request(answer("200 OK", "of the site"));
    let relay = StandIn::that(Does::HangsUp).await;
    let retry = RetryPolicy {
        max_attempts: 3,
        initial_backoff: Duration::from_millis(10),
        ..RetryPolicy::default()
    };
    let ways = ways(&site, Some(relay_at(&relay.address)), retry);
    let (body, route) = ways.read(&site.url("/a")).await;
    assert_eq!(body.expect("read"), "of the site");
    assert_eq!(route, Some(Route::Direct));
    assert_eq!((site.asked(), relay.asked()), (2, 1));
}

#[tokio::test]
async fn a_site_silent_on_both_ways_is_said_to_be() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(refused("502 Bad Gateway", "unanswered")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let error = ways.read(&site.url("/a")).await.0.expect_err("neither");
    assert!(
        matches!(error, HttpError::UnansweredOnBothWays { .. }),
        "{error:?}"
    );
    assert_eq!(ways.metrics.snapshot().upstream_failures, 1);
    // The relay itself works, so it is asked again.
    relay.now(brought(200, "of the relay"));
    assert_eq!(
        ways.read(&site.url("/a")).await.0.expect("read"),
        "of the relay"
    );
}

/// A relay that took the request and has said nothing is waited for longer than the site would
/// be, because it gives the site that time itself. It is one slow site: the relay is asked
/// again for the next one.
#[tokio::test]
async fn a_relay_that_says_nothing_is_given_up_late_and_asked_again() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(Does::SaysNothing).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let url = site.url("/a");
    let began = tokio::time::Instant::now();
    let mut reading = std::pin::pin!(ways.read(&url));
    // In real time until the relay has the request, and from then on as fast as the clock goes.
    while relay.asked() == 0 {
        tokio::select! {
            (body, _) = &mut reading => panic!("answered before the relay was asked: {body:?}"),
            () = tokio::time::sleep(Duration::from_millis(5)) => {}
        }
    }
    tokio::time::pause();
    let error = reading.await.0.expect_err("neither");
    tokio::time::resume();
    assert!(
        matches!(&error, HttpError::RelayFailed { reason, .. }
            if reason == "the relay did not answer in time"),
        "{error:?}"
    );
    let waited = began.elapsed();
    assert!(
        waited > Duration::from_secs(15) && waited < Duration::from_secs(20),
        "the site's own 600 ms and the 15 s on top: {waited:?}"
    );

    relay.now(brought(200, "of the relay"));
    assert_eq!(
        ways.read(&url).await.0.expect("read"),
        "of the relay",
        "the relay was not put to rest"
    );
}

/// What each refusal of a relay becomes, and whether the relay is asked again at once.
#[tokio::test]
async fn each_refusal_of_the_relay_is_told_in_this_programs_words() {
    for (status, code, words, asked_again) in [
        (
            "401 Unauthorized",
            "unauthorised",
            "refused this program's token",
            false,
        ),
        (
            "403 Forbidden",
            "not_allowed",
            "does not read that address",
            false,
        ),
        (
            "429 Too Many Requests",
            "too_many_requests",
            "too many requests",
            true,
        ),
        (
            "500 Internal Server Error",
            "failed",
            "the relay failed",
            false,
        ),
        (
            "400 Bad Request",
            "a word of a later version",
            "the relay failed",
            false,
        ),
    ] {
        let site = StandIn::that(Does::HangsUp).await;
        let relay = StandIn::that(refused(status, code)).await;
        let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
        let error = ways.read(&site.url("/a")).await.0.expect_err("refused");
        assert!(
            matches!(&error, HttpError::RelayFailed { reason, .. } if reason.contains(words)),
            "{code}: {error:?}"
        );
        let _ = ways.read(&site.url("/a")).await;
        assert_eq!(relay.asked(), 1 + usize::from(asked_again), "{code}");
    }

    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(refused("413 Payload Too Large", "too_large")).await;
    let client = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let error = client.read(&site.url("/a")).await.0.expect_err("refused");
    assert!(
        matches!(error, HttpError::ResponseTooLarge { .. }),
        "{error:?}"
    );
    relay.now(refused("502 Bad Gateway", "certificate"));
    let error = client.read(&site.url("/a")).await.0.expect_err("refused");
    assert!(
        matches!(error, HttpError::CertificateRejected { .. }) && !error.is_transient(),
        "{error:?}"
    );
}

/// Something else at the relay's address, a proxy's own page for one, is not taken for data.
#[tokio::test]
async fn an_answer_that_no_relay_wrote_is_not_read() {
    for stranger in [
        answer("200 OK", "{\"success\": true}"),
        answer("302 Found\r\nLocation: http://127.0.0.1:9/", ""),
        answer("200 OK\r\ntn-relay: 2\r\ntn-relay-status: 200", "{}"),
        answer("200 OK\r\ntn-relay: 1", "{}"),
    ] {
        let site = StandIn::that(Does::HangsUp).await;
        let relay = StandIn::that(stranger).await;
        let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
        let error = ways.read(&site.url("/a")).await.0.expect_err("refused");
        assert!(matches!(error, HttpError::RelayFailed { .. }), "{error:?}");
        assert_eq!(relay.asked(), 1, "no redirect is followed with the token");
    }
}

/// The lists are checked before either way is tried.
#[tokio::test]
async fn a_host_off_the_lists_reaches_neither_the_site_nor_the_relay() {
    let site = StandIn::that(answer("200 OK", "of the site")).await;
    let other = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(brought(200, "of the relay")).await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    for url in [
        other.url("/a"),
        Url::parse("http://example.org/a").expect("url"),
        Url::parse("http://169.254.169.254/latest/meta-data/").expect("url"),
    ] {
        let error = ways.read(&url).await.0.expect_err("refused");
        assert!(
            matches!(
                error,
                HttpError::HostNotAllowed { .. } | HttpError::PortNotAllowed { .. }
            ),
            "{error:?}"
        );
    }
    assert_eq!((other.asked(), relay.asked()), (0, 0));
}

/// A site that is not on the relay's list fails as it does without a relay.
#[tokio::test]
async fn a_site_the_relay_is_not_for_is_never_asked_for_through_it() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(brought(200, "of the relay")).await;
    let settings = RelaySettings::new(&format!("http://{}", relay.address), TOKEN).unwrap();
    let elsewhere = Arc::new(Relay::new(&settings).unwrap());
    let ways = ways(&site, Some(elsewhere), RetryPolicy::none());
    let error = ways.read(&site.url("/a")).await.0.expect_err("silent");
    assert!(matches!(error, HttpError::Transport { .. }), "{error:?}");
    assert_eq!(relay.asked(), 0);
}

/// The size cap holds for what the relay brings.
#[tokio::test]
async fn an_oversized_answer_of_the_relay_is_abandoned() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(brought(200, "more than eight bytes")).await;
    let client = PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([site.address.clone()]),
        PortalClientConfig {
            max_response_bytes: 8,
            retry: RetryPolicy::none(),
            refuse_plaintext: false,
            relay: Some(relay_at(&relay.address)),
            ..PortalClientConfig::default()
        },
    )
    .unwrap();
    let error = client.get_bytes(&site.url("/a")).await.expect_err("large");
    assert!(
        matches!(error, HttpError::ResponseTooLarge { limit_bytes: 8, .. }),
        "{error:?}"
    );
}

/// Part of a file and its edition come through the relay as they come from the site.
#[tokio::test]
async fn a_part_of_a_file_comes_through_the_relay_with_its_edition() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(Does::Answers(
        format!(
            "HTTP/1.1 200 OK\r\n{PROTOCOL_HEADER}: 1\r\n{STATUS_HEADER}: 206\r\n\
             tn-origin-content-range: bytes 2-5/40\r\ntn-origin-etag: \"e7\""
        ),
        "cdef",
    ))
    .await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let part = ways
        .client
        .get_part(&site.url("/grid.tif"), 2, 4)
        .await
        .expect("the part");
    assert_eq!(part.bytes, b"cdef");
    assert_eq!(part.file_bytes, Some(40));
    assert_eq!(part.edition.as_deref(), Some("\"e7\""));
    let asked: RelayRequest = serde_json::from_str(&relay.last().1).unwrap();
    let part = asked.part.expect("a part was asked for");
    assert_eq!((part.first, part.last), (2, 5));
}

/// Without a relay nothing is said about routes, and a silent site fails as it always did.
#[tokio::test]
async fn without_a_relay_nothing_changes() {
    let site = StandIn::that(answer("200 OK", "of the site")).await;
    let ways = ways(&site, None, RetryPolicy::none());
    let (body, route) = ways.read(&site.url("/a")).await;
    assert_eq!(body.expect("read"), "of the site");
    assert_eq!(route, None);
    site.now(Does::HangsUp);
    let error = ways.read(&site.url("/a")).await.0.expect_err("silent");
    assert!(matches!(error, HttpError::Transport { .. }), "{error:?}");
}

/// The relay stands beside a site that serves no HTTPS and read it so. The answer has to say
/// it as if this program had, and a program that refuses plain HTTP refuses this too (#691).
#[tokio::test]
async fn a_site_the_relay_read_in_the_clear_is_noted_or_refused() {
    let site = StandIn::that(Does::HangsUp).await;
    let relay = StandIn::that(Does::Answers(
        format!(
            "HTTP/1.1 200 OK\r\n{PROTOCOL_HEADER}: 1\r\n{STATUS_HEADER}: 200\r\n\
             {IN_THE_CLEAR_HEADER}: 1"
        ),
        "of the relay",
    ))
    .await;
    let ways = ways(&site, Some(relay_at(&relay.address)), RetryPolicy::none());
    let (body, trip) = route::collect(ways.client.get_bytes(&site.url("/a"))).await;
    assert_eq!(body.expect("read"), b"of the relay");
    assert_eq!(trip.route, Some(Route::Relay));
    assert!(trip.in_the_clear.contains("127.0.0.1"));

    let refusing = PortalClient::with_profile(
        TlsProfile::Standard,
        HostAllowlist::from_hosts([site.address.clone()]),
        PortalClientConfig {
            connect_timeout: Duration::from_millis(300),
            request_timeout: Duration::from_millis(600),
            retry: RetryPolicy::none(),
            refuse_plaintext: true,
            relay: Some(relay_at(&relay.address)),
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds");
    let encrypted = Url::parse(&format!("https://{}/a", site.address)).expect("an address");
    let (body, trip) = route::collect(refusing.get_bytes(&encrypted)).await;
    assert!(
        matches!(body, Err(HttpError::PlaintextRefused { .. })),
        "{body:?}"
    );
    assert!(trip.in_the_clear.is_empty());
}

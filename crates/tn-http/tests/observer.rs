//! A client tells its observer about every retry, answer and failure that stood.
//!
//! # The defect this file exists for
//!
//! Until 2026-12-07 a retry was a `debug` line and nothing else. The process-wide
//! `upstream_retries` counter, published in the shutdown snapshot and on `/readyz`,
//! had no caller outside its own unit test, so it read zero against portals that
//! retry constantly (CODE-09).
//!
//! Real sockets on `127.0.0.1`, for the reason `redirect_allowlist.rs` gives: the retry
//! loop is only exercised by a real client against a real listener.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tn_http::{
    HostAllowlist, HttpError, Observers, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
    TransportObserver,
};
use tn_observability::Metrics;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// Answer each connection with the next response in turn, then stop accepting.
async fn serve(responses: Vec<&'static str>) -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        for response in responses {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut buffer = [0_u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    Url::parse(&format!("http://{address}/api")).expect("url")
}

const UNAVAILABLE: &str =
    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\
                  Connection: close\r\n\r\n{}";

/// Everything an observer was told, in order.
#[derive(Debug, Default)]
struct Told(Mutex<Vec<String>>);

impl TransportObserver for Told {
    fn retrying(&self, host: &str, attempt: u32, _error: &HttpError) {
        self.0
            .lock()
            .unwrap()
            .push(format!("retrying {host} after {attempt}"));
    }
    fn answered(&self, host: &str) {
        self.0.lock().unwrap().push(format!("answered {host}"));
    }
    fn gave_up(&self, host: &str, _error: &HttpError) {
        self.0.lock().unwrap().push(format!("gave up on {host}"));
    }
}

/// A client for the loopback portal at `portal`, permitted that address and port only.
fn client(observer: Arc<dyn TransportObserver>, attempts: u32, portal: &Url) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            portal.host_str().expect("host"),
            portal.port().expect("port")
        )]),
        PortalClientConfig {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(5),
            retry: RetryPolicy {
                max_attempts: attempts,
                initial_backoff: Duration::from_millis(10),
                max_backoff: Duration::from_millis(20),
                ..RetryPolicy::default()
            },
            observer: Some(observer),
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

#[tokio::test]
async fn a_retry_is_told_and_counted() {
    let url = serve(vec![UNAVAILABLE, OK]).await;
    let told = Arc::new(Told::default());
    let metrics = Arc::new(Metrics::new());
    let observers = Observers::new()
        .with(told.clone())
        .with(metrics.clone() as Arc<dyn TransportObserver>);

    let body = client(Arc::new(observers), 3, &url).get_bytes(&url).await;
    assert!(body.is_ok(), "{body:?}");

    assert_eq!(
        *told.0.lock().unwrap(),
        ["retrying 127.0.0.1 after 1", "answered 127.0.0.1"]
    );
    assert_eq!(metrics.snapshot().upstream_retries, 1);
}

#[tokio::test]
async fn a_failure_that_stands_is_told_once() {
    let url = serve(vec![UNAVAILABLE, UNAVAILABLE]).await;
    let told = Arc::new(Told::default());
    let metrics = Arc::new(Metrics::new());
    let observers = Observers::new()
        .with(told.clone())
        .with(metrics.clone() as Arc<dyn TransportObserver>);

    let result = client(Arc::new(observers), 2, &url).get_bytes(&url).await;
    assert!(
        matches!(result, Err(HttpError::UpstreamServerError { .. })),
        "{result:?}"
    );
    assert_eq!(
        *told.0.lock().unwrap(),
        ["retrying 127.0.0.1 after 1", "gave up on 127.0.0.1"]
    );
    let counted = metrics.snapshot();
    assert_eq!(
        (counted.upstream_retries, counted.upstream_failures),
        (1, 1)
    );
}

#[tokio::test]
async fn the_clients_own_refusal_is_not_blamed_on_the_portal() {
    // Off the allowlist: nothing was asked of any portal, so there is nothing to tell.
    let told = Arc::new(Told::default());
    let elsewhere = Url::parse("http://192.0.2.1/api").expect("url");
    let portal = Url::parse("http://127.0.0.1:9/api").expect("url");
    let result = client(told.clone(), 2, &portal).get_bytes(&elsewhere).await;
    assert!(
        matches!(result, Err(HttpError::HostNotAllowed { .. })),
        "{result:?}"
    );
    assert!(told.0.lock().unwrap().is_empty());
}

const NOT_FOUND: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

#[tokio::test]
async fn an_answer_the_caller_was_wrong_to_ask_for_is_not_a_portal_failure() {
    // A review finding on CODE-09: every request that gave up was counted in
    // `upstream_failures`, so a model guessing dataset ids made a healthy portal read on
    // `/readyz` as one failing. The observer is still told — the portal answered, and a
    // watcher for silence needs to know that — but the counter is not moved.
    let url = serve(vec![NOT_FOUND]).await;
    let told = Arc::new(Told::default());
    let metrics = Arc::new(Metrics::new());
    let observers = Observers::new()
        .with(told.clone())
        .with(metrics.clone() as Arc<dyn TransportObserver>);

    let result = client(Arc::new(observers), 3, &url).get_bytes(&url).await;
    assert!(
        matches!(
            result,
            Err(HttpError::UpstreamClientError { status: 404, .. })
        ),
        "{result:?}"
    );
    assert_eq!(*told.0.lock().unwrap(), ["gave up on 127.0.0.1"]);
    let counted = metrics.snapshot();
    assert_eq!(
        (counted.upstream_retries, counted.upstream_failures),
        (0, 0)
    );
}

#[tokio::test]
async fn a_refused_redirect_is_not_retried_or_counted_as_a_failing_portal() {
    // The portal answered, with a redirect this client will not follow. Retrying asks
    // the same question and gets the same redirect.
    let url = serve(vec![
        "HTTP/1.1 302 Found\r\nLocation: http://192.0.2.1/elsewhere\r\nContent-Length: 0\r\n\
         Connection: close\r\n\r\n",
    ])
    .await;
    let told = Arc::new(Told::default());
    let metrics = Arc::new(Metrics::new());
    let observers = Observers::new()
        .with(told.clone())
        .with(metrics.clone() as Arc<dyn TransportObserver>);

    let result = client(Arc::new(observers), 3, &url).get_bytes(&url).await;
    assert!(
        matches!(result, Err(HttpError::RedirectedOffAllowlist { .. })),
        "{result:?}"
    );
    assert_eq!(*told.0.lock().unwrap(), ["gave up on 127.0.0.1"]);
    assert_eq!(metrics.snapshot().upstream_failures, 0);
}

//! One upstream request has an overall time budget, retries and waits included (#149).
//!
//! # The defect this file exists for
//!
//! `send_with_retry` bounded the number of attempts and the length of one attempt, never
//! the whole. A portal that accepts a connection and never answers cost five attempts at
//! the per-request timeout: about five minutes for a CKAN host and fifteen for the INS
//! host, whose 180-second timeout exceeds the 600-second tool deadline over five attempts.
//!
//! Real sockets on `127.0.0.1`, as in `observer.rs`. The budget is shortened for the test;
//! the per-request timeouts are the real profile values, so a budget that did not cut an
//! attempt short would leave the call running for 60 or 180 seconds and fail the bound.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::time::{Duration, Instant};

use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, RateProfile, RetryPolicy,
    TlsProfile,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use url::Url;

/// A portal that accepts every connection and never answers.
async fn silent() -> Url {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((socket, _)) = listener.accept().await {
            held.push(socket);
        }
    });
    Url::parse(&format!("http://{address}/api")).expect("url")
}

/// Answer each connection with the next response in turn.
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
const RATE_LIMITED: &str = "HTTP/1.1 429 Too Many Requests\r\nRetry-After: 20\r\n\
                            Content-Length: 0\r\nConnection: close\r\n\r\n";
const OK: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\
                  Connection: close\r\n\r\n{}";

fn client(portal: &Url, request_timeout: Duration, retry: RetryPolicy) -> PortalClient {
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            portal.host_str().expect("host"),
            portal.port().expect("port")
        )]),
        PortalClientConfig {
            request_timeout,
            retry,
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds")
}

fn budgeted(budget: Duration) -> RetryPolicy {
    RetryPolicy {
        initial_backoff: Duration::from_millis(10),
        max_backoff: Duration::from_millis(20),
        total_budget: budget,
        ..RetryPolicy::default()
    }
}

#[tokio::test]
async fn a_ckan_portal_that_never_answers_fails_within_the_budget() {
    let portal = silent().await;
    let timeout = RateProfile::for_host("catalog.data.gov.tn").request_timeout;
    assert_eq!(timeout, Duration::from_secs(60));
    let client = client(&portal, timeout, budgeted(Duration::from_millis(600)));

    let started = Instant::now();
    let error = client.get_bytes(&portal).await.expect_err("never answers");

    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}, the 60 s attempt was not cut at the budget",
        started.elapsed()
    );
    assert!(
        matches!(error, HttpError::RetryBudgetExhausted { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn the_ins_portal_that_never_answers_fails_within_the_budget() {
    let portal = silent().await;
    let timeout = RateProfile::for_host("dataportal.ins.tn").request_timeout;
    assert_eq!(timeout, Duration::from_secs(180));
    let client = client(&portal, timeout, budgeted(Duration::from_millis(600)));

    let started = Instant::now();
    let error = client.get_bytes(&portal).await.expect_err("never answers");

    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}, the 180 s attempt was not cut at the budget",
        started.elapsed()
    );
    assert!(
        matches!(error, HttpError::RetryBudgetExhausted { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn the_error_says_the_time_budget_and_not_the_attempt_limit_ended_the_request() {
    let portal = silent().await;
    let client = client(
        &portal,
        Duration::from_secs(60),
        budgeted(Duration::from_millis(300)),
    );

    let error = client.get_bytes(&portal).await.expect_err("never answers");

    let message = error.to_string();
    assert!(message.contains("time budget"), "{message}");
    assert!(!message.contains("attempt limit reached"), "{message}");
    assert!(error.is_transient(), "a later call may succeed");
    assert!(error.is_portal_failure());
}

#[tokio::test]
async fn a_portal_that_answers_on_the_third_attempt_within_the_budget_still_succeeds() {
    let portal = serve(vec![UNAVAILABLE, UNAVAILABLE, OK]).await;
    let client = client(
        &portal,
        Duration::from_secs(5),
        budgeted(Duration::from_secs(30)),
    );

    let body = client.get_bytes(&portal).await.expect("third attempt");

    assert_eq!(body, b"{}");
}

#[tokio::test]
async fn a_retry_delay_longer_than_the_remaining_budget_is_not_waited_for() {
    let portal = serve(vec![RATE_LIMITED, OK]).await;
    // The portal asks for 20 s, which the retry policy would honour (30 s ceiling), but
    // the budget has 2 s left.
    let client = client(
        &portal,
        Duration::from_secs(5),
        budgeted(Duration::from_secs(2)),
    );

    let started = Instant::now();
    let error = client.get_bytes(&portal).await.expect_err("not waited for");

    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert!(matches!(error, HttpError::RateLimited { .. }), "{error:?}");
}

#[cfg(feature = "mcp")]
const RATE_LIMITED_WITHOUT_DELAY: &str =
    "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// #155: the delay a portal stated reaches the tool error as a number; a delay this client
/// chose itself because the portal stated none is not reported. The tool error exists only
/// with the `mcp` feature.
#[cfg(feature = "mcp")]
#[tokio::test]
async fn a_rate_limited_answer_gives_the_delay_the_portal_stated_and_only_that() {
    let portal = serve(vec![RATE_LIMITED]).await;
    let stated = client(
        &portal,
        Duration::from_secs(5),
        budgeted(Duration::from_secs(2)),
    );
    let error = stated.get_bytes(&portal).await.expect_err("rate limited");
    let failure = tn_mcp_common::ToolFailure::from(&error);
    assert_eq!(failure.retry_after_seconds(), Some(20));

    let portal = serve(vec![RATE_LIMITED_WITHOUT_DELAY]).await;
    let unstated = client(&portal, Duration::from_secs(5), RetryPolicy::none());
    let error = unstated.get_bytes(&portal).await.expect_err("rate limited");
    let failure = tn_mcp_common::ToolFailure::from(&error);
    assert_eq!(failure.retry_after_seconds(), None, "{error:?}");
}

#[test]
fn every_host_has_a_budget_that_two_sequential_requests_fit_in_the_tool_deadline() {
    // 600 s is `tn_mcp_common::TOOL_DEADLINE`; the conformance suite pins that the two are
    // consistent (`tests/conformance/tests/retry_budget.rs`).
    for host in tn_http::api_hosts() {
        let budget = RetryPolicy::for_host(host).total_budget;
        assert_eq!(budget, Duration::from_secs(270), "{host}");
    }
    assert_eq!(
        RetryPolicy::default().total_budget,
        Duration::from_secs(270)
    );
}

#[tokio::test]
async fn a_backoff_longer_than_the_remaining_budget_is_not_slept() {
    // The first answer is a 503 and its backoff (jittered up to 1000 s) all but surely exceeds the whole budget, so the
    // request must end at once as budget-spent, not sleep and then find nothing left.
    let portal = serve(vec![UNAVAILABLE, OK]).await;
    let client = client(
        &portal,
        Duration::from_secs(5),
        RetryPolicy {
            initial_backoff: Duration::from_secs(1_000),
            max_backoff: Duration::from_secs(1_000),
            total_budget: Duration::from_millis(100),
            ..RetryPolicy::default()
        },
    );

    let started = Instant::now();
    let error = client.get_bytes(&portal).await.expect_err("not slept");

    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    assert!(
        matches!(error, HttpError::RetryBudgetExhausted { attempts: 1, .. }),
        "{error:?}"
    );
}

/// A request that waits for the rate limiter gives up after `max_queue_wait`, not after the
/// whole budget (#161): the first request spends the one token and hangs on a silent portal,
/// the second queues for the next token, which at one request a minute is far off.
#[tokio::test]
async fn a_request_queued_for_the_rate_limiter_fails_fast() {
    let portal = silent().await;
    let client = PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([format!(
            "{}:{}",
            portal.host_str().expect("host"),
            portal.port().expect("port")
        )]),
        PortalClientConfig {
            requests_per_second: 1,
            burst: 1,
            max_queue_wait: Duration::from_millis(300),
            retry: budgeted(Duration::from_secs(60)),
            ..PortalClientConfig::default()
        },
    )
    .expect("client builds");
    // Spends the burst; abandoned, as a caller that went away.
    let first = tokio::time::timeout(Duration::from_millis(100), client.get_bytes(&portal)).await;
    assert!(first.is_err(), "the silent portal never answers");
    // Two more tokens are needed than the limiter will give within the wait.
    let _ = tokio::time::timeout(Duration::from_millis(50), client.get_bytes(&portal)).await;

    let started = Instant::now();
    let error = client
        .get_bytes(&portal)
        .await
        .expect_err("queued too long");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "waited {:?} for the limiter",
        started.elapsed()
    );
    assert!(
        matches!(error, HttpError::QueueWaitExceeded { .. }),
        "{error:?}"
    );
}

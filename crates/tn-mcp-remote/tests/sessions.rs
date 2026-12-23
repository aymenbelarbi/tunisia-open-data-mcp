//! HTTP sessions for clients of revisions before `2026-07-28` (#542, ADR-0022).
//!
//! `initialize` opens a session and the answer names it in `Mcp-Session-Id`; every later
//! request of an earlier revision carries that header. Each point of ADR-0022 has a test
//! here, over a real socket. What a request of `2026-07-28` gets, and what the server does
//! with `TN_MCP_LEGACY_SESSIONS=0`, is pinned in `wire.rs`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, NumberOrString,
    ProgressNotificationParam, ProgressToken, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use serde_json::{Value, json};
use tn_mcp_remote::{PortalReporter, RemoteConfig, RemoteError, serve_until};
use tn_observability::Metrics;
use tokio::net::TcpListener;
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";
const SESSION: &str = "mcp-session-id";
const PATIENCE: Duration = Duration::from_secs(5);

/// A server with an `echo` tool, a `wait` tool that runs until it is released or cancelled and
/// records which, and an `announce` tool that sends the progress of a request nobody made and
/// then that the tools have changed, neither of which belongs to a request the SDK knows.
#[derive(Debug, Clone, Default)]
struct Fixture {
    started: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    release: Arc<Notify>,
}

impl ServerHandler for Fixture {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        let Value::Object(schema) = json!({"type": "object", "properties": {}}) else {
            unreachable!("built as an object")
        };
        matches!(name, "echo" | "wait" | "announce")
            .then(|| Tool::new(name.to_owned(), "A fixture.", Arc::new(schema)))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if request.name == "wait" {
            self.started.store(true, Ordering::SeqCst);
            tokio::select! {
                () = self.release.notified() => {}
                () = context.ct.cancelled() => self.cancelled.store(true, Ordering::SeqCst),
            }
        }
        if request.name == "announce" {
            let token = ProgressToken(NumberOrString::String("nobody".into()));
            let progress = ProgressNotificationParam::new(token, 1.0);
            context.peer.notify_progress(progress).await.expect("sent");
            context.peer.notify_tool_list_changed().await.expect("sent");
        }
        Ok(CallToolResponse::Complete(CallToolResult::success(vec![])))
    }
}

struct Running {
    url: String,
    fixture: Fixture,
    metrics: Arc<Metrics>,
    stop: oneshot::Sender<()>,
    served: JoinHandle<Result<(), RemoteError>>,
}

/// A configuration for two callers, `alice` with [`TOKEN`] and `bob` with [`OTHER`].
fn config(pairs: &[(&str, &str)]) -> RemoteConfig {
    let tokens = format!("alice={TOKEN},bob={OTHER}");
    let mut all = pairs.to_vec();
    all.extend([
        ("TN_MCP_TOKEN", tokens.as_str()),
        ("TN_MCP_BIND", "127.0.0.1:0"),
        ("TN_MCP_RPS", "1000"),
        ("TN_MCP_BURST", "1000"),
    ]);
    RemoteConfig::resolve(|key| {
        all.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| (*v).to_owned())
    })
    .expect("valid configuration")
}

async fn start(config: RemoteConfig) -> Running {
    let listener = TcpListener::bind(config.bind).await.expect("bind");
    let address = listener.local_addr().expect("addr");
    let fixture = Fixture::default();
    let metrics = Arc::new(Metrics::new());
    let (stop, stopped) = oneshot::channel::<()>();
    let (served_by, counted) = (fixture.clone(), Arc::clone(&metrics));
    let served = tokio::spawn(async move {
        serve_until(
            listener,
            "tn-opendata-mcp",
            &config,
            counted,
            PortalReporter::none(),
            move || Ok(served_by.clone()),
            async move {
                let _ = stopped.await;
            },
        )
        .await
    });
    Running {
        url: format!("http://{address}/mcp"),
        fixture,
        metrics,
        stop,
        served,
    }
}

fn request(method: reqwest::Method, url: &str, token: &str) -> reqwest::RequestBuilder {
    reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("client")
        .request(method, url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/json, text/event-stream")
}

/// A POST of `body` in `session`, at revision `2025-11-25`.
fn post(url: &str, token: &str, session: &str, body: &Value) -> reqwest::RequestBuilder {
    request(reqwest::Method::POST, url, token)
        .header("MCP-Protocol-Version", "2025-11-25")
        .header(SESSION, session)
        .json(body)
}

fn initialize(url: &str, token: &str) -> reqwest::RequestBuilder {
    request(reqwest::Method::POST, url, token).json(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "session-test", "version": "0"}
        }
    }))
}

/// The handshake, as a client does it; the session's id.
async fn open(url: &str, token: &str) -> String {
    let response = initialize(url, token).send().await.expect("initialize");
    assert_eq!(response.status(), 200);
    let session = response
        .headers()
        .get(SESSION)
        .and_then(|v| v.to_str().ok())
        .expect("a session id")
        .to_owned();
    let text = response.text().await.expect("body");
    assert!(
        text.contains("\"protocolVersion\":\"2025-11-25\""),
        "{text}"
    );
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let status = status(post(url, token, &session, &initialized)).await;
    assert_eq!(status, 202);
    session
}

fn call(id: u32, tool: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": tool, "arguments": {}}})
}

async fn status(request: reqwest::RequestBuilder) -> u16 {
    request.send().await.expect("answered").status().as_u16()
}

/// The answer is a JSON-RPC error with `status`; its body.
async fn refused(request: reqwest::RequestBuilder, status: u16) -> Value {
    let response = request.send().await.expect("answered");
    let got = response.status().as_u16();
    let text = response.text().await.expect("body");
    assert_eq!(got, status, "{text}");
    let body: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    assert!(body["error"]["code"].is_i64(), "{text}");
    body
}

/// `message` as a notification: without its id.
fn without_id(message: &Value) -> Value {
    let mut message = message.clone();
    message.as_object_mut().expect("an object").remove("id");
    message
}

#[tokio::test]
async fn a_refusal_for_a_session_names_the_request_and_no_other_message() {
    let server = start(config(&[("TN_MCP_SESSION_MAX", "1")])).await;
    let session = open(&server.url, TOKEN).await;
    let call = call(7, "echo");
    let headerless = |body: &Value| {
        request(reqwest::Method::POST, &server.url, TOKEN)
            .header("MCP-Protocol-Version", "2025-11-25")
            .json(body)
    };
    let unknown = |body: &Value| post(&server.url, TOKEN, "no-such-session", body);
    let foreign = |body: &Value| post(&server.url, OTHER, &session, body);
    let answered = json!({"jsonrpc": "2.0", "id": "ping-1", "result": {}});
    for body in [&call, &without_id(&call), &answered] {
        let id = if *body == call {
            Some(&call["id"])
        } else {
            None
        };
        assert_eq!(refused(headerless(body), 400).await.get("id"), id);
        assert_eq!(refused(unknown(body), 404).await.get("id"), id);
        assert_eq!(refused(foreign(body), 404).await.get("id"), id);
    }
    let mut full = json!({"jsonrpc": "2.0", "id": "seven", "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                   "clientInfo": {"name": "session-test", "version": "0"}}});
    for id in [json!("seven"), json!(7)] {
        full["id"] = id.clone();
        assert_eq!(refused(headerless(&full), 503).await["id"], id);
    }
    let delete = request(reqwest::Method::DELETE, &server.url, TOKEN).header(SESSION, &session);
    assert_eq!(status(delete).await, 202);
    let ended = post(&server.url, TOKEN, &session, &call);
    assert_eq!(refused(ended, 404).await["id"], 7);
    // No request body, so no id, whatever is sent as one.
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        for (named, status) in [(None, 400), (Some("no-such-session"), 404)] {
            let mut asked = request(method.clone(), &server.url, TOKEN).json(&call);
            if let Some(named) = named {
                asked = asked.header(SESSION, named);
            }
            assert_eq!(refused(asked, status).await.get("id"), None, "{method}");
        }
    }
}

/// Whether `true_now` becomes true within [`PATIENCE`].
async fn eventually(true_now: impl Fn() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < PATIENCE {
        if true_now() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

/// Read `response` until it holds `wanted`, or fail.
async fn read_until(response: &mut reqwest::Response, wanted: &str) -> String {
    let mut text = String::new();
    while !text.contains(wanted) {
        let chunk = tokio::time::timeout(PATIENCE, response.chunk())
            .await
            .unwrap_or_else(|_| panic!("no `{wanted}` in time: {text:?}"))
            .expect("readable")
            .unwrap_or_else(|| panic!("the stream ended without `{wanted}`: {text:?}"));
        text.push_str(&String::from_utf8_lossy(&chunk));
    }
    text
}

/// The first event of a stream, as its lines.
fn first_event(text: &str) -> Vec<&str> {
    text.split("\n\n")
        .next()
        .unwrap_or_default()
        .lines()
        .collect()
}

/// The first event has an event id and empty data; the id.
fn assert_primed(text: &str) -> String {
    let event = first_event(text);
    assert!(
        event.iter().any(|line| line.trim_end() == "data:"),
        "the first event carries data: {text:?}"
    );
    let id = event
        .iter()
        .find_map(|line| line.strip_prefix("id:"))
        .unwrap_or_else(|| panic!("the first event has no id: {text:?}"))
        .trim()
        .to_owned();
    assert!(!id.is_empty(), "{text:?}");
    id
}

#[tokio::test]
async fn initialize_opens_a_session_whose_id_is_long_and_random() {
    let server = start(config(&[])).await;
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..20 {
        let id = open(&server.url, TOKEN).await;
        // A version 4 UUID: 122 bits from the operating system's generator.
        assert_eq!(id.len(), 36, "{id}");
        assert_eq!(id.as_bytes()[14], b'4', "not a random UUID: {id}");
        assert!(id.bytes().all(|b| (0x21..=0x7e).contains(&b)), "{id}");
        assert!(ids.insert(id), "an id was given twice");
    }
    let session = ids.first().expect("one");
    let answer = post(&server.url, TOKEN, session, &call(2, "echo"))
        .send()
        .await
        .expect("answered");
    assert_eq!(answer.status(), 200);
    assert!(answer.text().await.expect("body").contains("\"result\""));
    let counted = server.metrics.snapshot();
    assert_eq!((counted.sessions_opened, counted.sessions_open), (20, 20));
}

#[tokio::test]
async fn a_request_without_the_session_header_is_400() {
    let server = start(config(&[])).await;
    for version in [None, Some("2025-06-18"), Some("2025-11-25")] {
        let mut post = request(reqwest::Method::POST, &server.url, TOKEN).json(&call(2, "echo"));
        if let Some(version) = version {
            post = post.header("MCP-Protocol-Version", version);
        }
        refused(post, 400).await;
    }
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        refused(request(method, &server.url, TOKEN), 400).await;
    }
}

#[tokio::test]
async fn a_request_that_names_an_unknown_session_is_404() {
    let server = start(config(&[])).await;
    refused(
        post(&server.url, TOKEN, "no-such-session", &call(2, "echo")),
        404,
    )
    .await;
    refused(
        initialize(&server.url, TOKEN).header(SESSION, "no-such-session"),
        404,
    )
    .await;
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        let named = request(method, &server.url, TOKEN).header(SESSION, "no-such-session");
        refused(named, 404).await;
    }
}

#[tokio::test]
async fn delete_ends_the_session() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let kept = open(&server.url, TOKEN).await;
    let delete = || request(reqwest::Method::DELETE, &server.url, TOKEN).header(SESSION, &session);
    assert_eq!(status(delete()).await, 202);
    refused(post(&server.url, TOKEN, &session, &call(2, "echo")), 404).await;
    refused(delete(), 404).await;
    assert_eq!(
        status(post(&server.url, TOKEN, &kept, &call(2, "echo"))).await,
        200,
        "another session was ended too"
    );
    let counted = server.metrics.snapshot();
    assert_eq!((counted.sessions_open, counted.sessions_ended_idle), (1, 0));
}

#[tokio::test]
async fn a_session_with_no_request_is_ended_when_its_idle_time_is_over() {
    let mut config = config(&[("TN_MCP_SESSION_MAX", "1")]);
    config.session_idle = Duration::from_millis(600);
    let server = start(config).await;
    let session = open(&server.url, TOKEN).await;
    // Requests less than the idle time apart keep it, for longer than the idle time.
    for id in 2..6 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert_eq!(
            status(post(&server.url, TOKEN, &session, &call(id, "echo"))).await,
            200
        );
    }
    let quiet = Instant::now();
    assert!(
        eventually(|| server.metrics.snapshot().sessions_open == 0).await,
        "the idle session is still open"
    );
    assert!(
        quiet.elapsed() >= Duration::from_millis(500),
        "ended after {:?}",
        quiet.elapsed()
    );
    refused(post(&server.url, TOKEN, &session, &call(9, "echo")), 404).await;
    assert_eq!(server.metrics.snapshot().sessions_ended_idle, 1);
    // Its slot is free again.
    open(&server.url, TOKEN).await;
}

#[tokio::test]
async fn an_open_stream_keeps_an_idle_session() {
    let mut config = config(&[]);
    config.session_idle = Duration::from_millis(300);
    let server = start(config).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .send()
        .await
        .expect("a stream");
    read_until(&mut stream, "\n\n").await;
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(
        server.metrics.snapshot().sessions_open,
        1,
        "a session with a client connected to its stream was ended"
    );
    drop(stream);
    assert!(
        eventually(|| server.metrics.snapshot().sessions_ended_idle == 1).await,
        "the session outlived its last stream"
    );
}

#[tokio::test]
async fn an_initialize_past_the_cap_is_503_and_an_ended_session_frees_its_slot() {
    let server = start(config(&[("TN_MCP_SESSION_MAX", "2")])).await;
    let first = open(&server.url, TOKEN).await;
    open(&server.url, OTHER).await;

    let past = initialize(&server.url, TOKEN)
        .send()
        .await
        .expect("answered");
    assert_eq!(past.status(), 503);
    let wait: u64 = past
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .expect("Retry-After in seconds");
    assert!(wait >= 1);
    assert!(past.headers().get(SESSION).is_none());
    let body: Value = serde_json::from_str(&past.text().await.expect("body")).expect("JSON");
    assert_eq!(body["jsonrpc"], "2.0", "{body}");
    assert_eq!(body["error"]["code"], -32603, "{body}");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("TN_MCP_SESSION_MAX")),
        "{body}"
    );

    let delete = request(reqwest::Method::DELETE, &server.url, TOKEN).header(SESSION, &first);
    assert_eq!(status(delete).await, 202);
    open(&server.url, TOKEN).await;
    let counted = server.metrics.snapshot();
    assert_eq!(
        (counted.sessions_refused_full, counted.sessions_open),
        (1, 2)
    );
}

#[tokio::test]
async fn many_initialize_requests_at_once_do_not_pass_the_cap() {
    let server = start(config(&[("TN_MCP_SESSION_MAX", "3")])).await;
    let asked: Vec<_> = (0..20)
        .map(|_| tokio::spawn(status(initialize(&server.url, TOKEN))))
        .collect();
    let mut statuses = Vec::new();
    for one in asked {
        statuses.push(one.await.expect("task"));
    }
    let count = |wanted| statuses.iter().filter(|s| **s == wanted).count();
    assert_eq!((count(200), count(503)), (3, 17), "{statuses:?}");
}

#[tokio::test]
async fn a_session_answers_only_the_credential_that_opened_it() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let theft = refused(post(&server.url, OTHER, &session, &call(2, "echo")), 404).await;
    let unknown = refused(post(&server.url, OTHER, "unknown", &call(2, "echo")), 404).await;
    assert_eq!(theft, unknown, "the answer says the session exists");
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        refused(
            request(method, &server.url, OTHER).header(SESSION, &session),
            404,
        )
        .await;
    }
    refused(
        initialize(&server.url, OTHER).header(SESSION, &session),
        404,
    )
    .await;
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &call(3, "echo"))).await,
        200,
        "the owner lost its session"
    );
    let counted = server.metrics.snapshot();
    assert_eq!(counted.sessions_refused_credential, 4);
}

/// A writer the test can read back.
#[derive(Clone, Default)]
struct Captured(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_cancelled_notification_stops_the_call_and_sends_no_answer() {
    let log = Captured::default();
    let writer = log.clone();
    let _ = tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_max_level(tracing::Level::INFO)
            .with_ansi(false)
            .finish(),
    );
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let mut listening = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .send()
        .await
        .expect("a stream");
    read_until(&mut listening, "\n\n").await;
    let running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);

    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": 7, "reason": "the reader changed the question"}});
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &cancel)).await,
        202
    );
    assert!(
        eventually(|| server.fixture.cancelled.load(Ordering::SeqCst)).await,
        "the call is still running"
    );
    let answer = tokio::time::timeout(PATIENCE, running.text())
        .await
        .expect("the call's stream ends")
        .expect("body");
    assert!(!answer.contains("jsonrpc"), "it was answered: {answer}");
    let elsewhere = tokio::time::timeout(Duration::from_millis(300), listening.chunk()).await;
    assert!(
        elsewhere.is_err(),
        "something was sent for it on the other stream: {elsewhere:?}"
    );
    let text = String::from_utf8_lossy(&log.0.lock().expect("lock")).into_owned();
    assert!(
        text.lines()
            .any(|line| line.contains("INFO") && line.contains("the reader changed the question")),
        "the reason is not in the log: {text}"
    );
    // The session goes on.
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &call(8, "echo"))).await,
        200
    );
}

#[tokio::test]
async fn a_dropped_connection_does_not_cancel_the_call_and_the_answer_can_be_fetched() {
    // The idle time is shorter than the call: a call that is running keeps its session.
    let mut config = config(&[]);
    config.session_idle = Duration::from_millis(300);
    let server = start(config).await;
    let session = open(&server.url, TOKEN).await;
    let mut running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    let last = assert_primed(&read_until(&mut running, "\n\n").await);
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);
    drop(running);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(
        !server.fixture.cancelled.load(Ordering::SeqCst),
        "closing the connection cancelled the call"
    );

    let mut resumed = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .header("Last-Event-ID", last)
        .send()
        .await
        .expect("a stream");
    assert_eq!(resumed.status(), 200);
    server.fixture.release.notify_one();
    let text = read_until(&mut resumed, "\"result\"").await;
    assert!(text.contains("\"id\":7"), "{text}");
}

#[tokio::test]
async fn an_event_stream_starts_with_an_event_id_and_empty_data() {
    let server = start(config(&[])).await;
    let opened = initialize(&server.url, TOKEN)
        .send()
        .await
        .expect("answered");
    let session = opened.headers()[SESSION].to_str().expect("text").to_owned();
    assert_primed(&opened.text().await.expect("body"));

    let called = post(&server.url, TOKEN, &session, &call(2, "echo"));
    assert_primed(
        &called
            .send()
            .await
            .expect("answered")
            .text()
            .await
            .expect("body"),
    );

    let mut listening = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .send()
        .await
        .expect("a stream");
    assert_eq!(listening.headers()["content-type"], "text/event-stream");
    assert_primed(&read_until(&mut listening, "\n\n").await);
}

/// The `initialize` of a new session: its id, and the whole of its stream.
async fn opened(server: &Running) -> (String, String) {
    let answer = initialize(&server.url, TOKEN)
        .send()
        .await
        .expect("answered");
    let session = answer.headers()[SESSION].to_str().expect("text").to_owned();
    let stream = answer.text().await.expect("body");
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let accepted = post(&server.url, TOKEN, &session, &initialized);
    assert_eq!(status(accepted).await, 202);
    (session, stream)
}

/// The text of `request`'s answer.
async fn text(request: reqwest::RequestBuilder) -> String {
    let answer = request.send().await.expect("answered");
    assert_eq!(answer.status(), 200);
    answer.text().await.expect("body")
}

#[tokio::test]
async fn the_streams_of_a_session_start_with_different_event_ids() {
    let server = start(config(&[])).await;
    let (session, stream) = opened(&server).await;
    let mut ids = vec![assert_primed(&stream)];
    for id in [2, 3] {
        ids.push(assert_primed(
            &text(post(&server.url, TOKEN, &session, &call(id, "echo"))).await,
        ));
    }
    let mut listening = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .send()
        .await
        .expect("a stream");
    ids.push(assert_primed(&read_until(&mut listening, "\n\n").await));
    drop(listening);
    // A second one, and a third while the second is open.
    let mut open = Vec::new();
    for _ in 0..2 {
        let mut again = request(reqwest::Method::GET, &server.url, TOKEN)
            .header(SESSION, &session)
            .send()
            .await
            .expect("a stream");
        ids.push(assert_primed(&read_until(&mut again, "\n\n").await));
        open.push(again);
    }
    let different: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(different.len(), ids.len(), "{ids:?}");
}

#[tokio::test]
async fn resuming_with_the_first_id_of_a_standalone_stream_is_resuming_from_its_start() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let mut firsts = Vec::new();
    for _ in 0..2 {
        let mut stream = Listening::open(&server, TOKEN, &session, None).await;
        firsts.push(assert_primed(
            &read_until(&mut stream.response, "\n\n").await,
        ));
    }
    assert_eq!(firsts, ["get-1", "get-2"]);
    // Kept for whoever takes the standalone stream up again.
    text(post(&server.url, TOKEN, &session, &call(2, "announce"))).await;
    let mut brought = Vec::new();
    for last in ["0", "get-1", "get-2"] {
        // Until the server has seen the stream before this one close.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let mut resumed = Listening::open(&server, TOKEN, &session, Some(last)).await;
        brought.push(read_until(&mut resumed.response, "list_changed\"}").await);
    }
    assert!(
        brought.iter().all(|text| *text == brought[0]),
        "{brought:?}"
    );
}

#[tokio::test]
async fn resuming_with_a_standalone_id_that_was_never_given_brings_an_empty_stream() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    read_until(&mut stream.response, "id: get-1\n").await;
    drop(stream);
    // Another session's count is its own.
    let other = open(&server.url, TOKEN).await;
    for (session, last) in [
        (&session, "get-2"),
        (&session, "get-0"),
        (&session, "get-01"),
        (&session, "get-+1"),
        (&session, "get-"),
        (&session, "get-1/0"),
        (&session, "get-99999999999999999999999"),
        (&other, "get-1"),
    ] {
        // Something is kept that must not come.
        text(post(&server.url, TOKEN, session, &call(2, "announce"))).await;
        let resumed = request(reqwest::Method::GET, &server.url, TOKEN)
            .header(SESSION, session)
            .header("Last-Event-ID", last);
        let resumed = tokio::time::timeout(PATIENCE, text(resumed))
            .await
            .unwrap_or_else(|_| panic!("the stream after `{last}` stays open"));
        assert_eq!(resumed, "", "{last}");
    }
}

#[tokio::test]
async fn resuming_the_stream_of_initialize_brings_nothing_of_another_stream() {
    let server = start(config(&[])).await;
    let (session, stream) = opened(&server).await;
    let last = assert_primed(&stream);
    // Kept for the standalone stream, which nobody has opened yet.
    text(post(&server.url, TOKEN, &session, &call(2, "announce"))).await;
    let resumed = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .header("Last-Event-ID", last);
    let resumed = tokio::time::timeout(PATIENCE, text(resumed))
        .await
        .expect("the stream stays open, though nothing can come on it");
    assert_eq!(resumed, "");
    let mut standalone = Listening::open(&server, TOKEN, &session, None).await;
    let kept = standalone.message(PATIENCE).await.expect("what was kept");
    assert_eq!(kept["method"], "notifications/tools/list_changed", "{kept}");
    // To another caller there is no such session, whatever the event id.
    let foreign = request(reqwest::Method::GET, &server.url, OTHER)
        .header(SESSION, &session)
        .header("Last-Event-ID", assert_primed(&stream));
    refused(foreign, 404).await;
}

#[tokio::test]
async fn a_late_progress_notification_is_not_sent_on_the_standalone_stream() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    let announce = |id| text(post(&server.url, TOKEN, &session, &call(id, "announce")));
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    // Once as it happens, and once from what the session kept for the next stream.
    announce(2).await;
    let message = stream.message(PATIENCE).await.expect("the announcement");
    assert_eq!(message["method"], "notifications/tools/list_changed");
    drop(stream);
    tokio::time::sleep(Duration::from_millis(100)).await;
    announce(3).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    for _ in 0..2 {
        let message = stream.message(PATIENCE).await.expect("the announcement");
        assert_eq!(message["method"], "notifications/tools/list_changed");
    }
}

#[tokio::test]
async fn a_request_in_a_session_meets_the_same_checks_as_any_other() {
    let server = start(config(&[("TN_MCP_RPS", "1"), ("TN_MCP_BURST", "3")])).await;
    // Two of the three.
    let session = open(&server.url, TOKEN).await;
    let echo = || post(&server.url, TOKEN, &session, &call(2, "echo"));
    let foreign = post(&server.url, "wrong", &session, &call(2, "echo"));
    assert_eq!(status(foreign).await, 401);
    let page = post(&server.url, "wrong", &session, &call(2, "echo"));
    let page = page.header("Origin", "https://elsewhere.example");
    assert_eq!(status(page).await, 403, "Origin comes before the token");
    let host = echo().header("Host", "elsewhere.example");
    assert_eq!(status(host).await, 403);
    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(status(echo()).await);
    }
    assert!(statuses.contains(&429), "{statuses:?}");
}

#[tokio::test]
async fn shutdown_answers_a_running_call_then_ends_every_session() {
    let server = start(config(&[])).await;
    let session = open(&server.url, TOKEN).await;
    open(&server.url, OTHER).await;
    let mut listening = request(reqwest::Method::GET, &server.url, TOKEN)
        .header(SESSION, &session)
        .send()
        .await
        .expect("a stream");
    read_until(&mut listening, "\n\n").await;
    let running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);

    let began = Instant::now();
    server.stop.send(()).expect("running");
    tokio::time::sleep(Duration::from_millis(200)).await;
    server.fixture.release.notify_one();
    let answer = running.text().await.expect("body");
    assert!(answer.contains("\"result\""), "cut off: {answer}");
    tokio::time::timeout(PATIENCE, server.served)
        .await
        .expect("an open stream held the shutdown for its whole drain window")
        .expect("task")
        .expect("served");
    assert!(began.elapsed() < PATIENCE);
    assert_eq!(server.metrics.snapshot().sessions_open, 0);
}

/// A session's standalone stream, read event by event.
struct Listening {
    response: reqwest::Response,
    unread: String,
}

impl Listening {
    /// Open the stream of `session`, or take it up again after the event `last`.
    async fn open(server: &Running, token: &str, session: &str, last: Option<&str>) -> Self {
        let mut get = request(reqwest::Method::GET, &server.url, token).header(SESSION, session);
        if let Some(last) = last {
            get = get.header("Last-Event-ID", last);
        }
        let response = get.send().await.expect("a stream");
        assert_eq!(response.status(), 200);
        Self {
            response,
            unread: String::new(),
        }
    }

    /// The next message that arrives within `patience`. Events without one are passed over.
    async fn message(&mut self, patience: Duration) -> Option<Value> {
        let deadline = tokio::time::Instant::now() + patience;
        loop {
            while let Some((event, rest)) = self.unread.split_once("\n\n") {
                let data = event.lines().find_map(|line| line.strip_prefix("data:"));
                let message = data.and_then(|data| serde_json::from_str(data.trim()).ok());
                self.unread = rest.to_owned();
                if message.is_some() {
                    return message;
                }
            }
            let chunk = tokio::time::timeout_at(deadline, self.response.chunk());
            let chunk = chunk.await.ok()?.expect("readable")?;
            self.unread.push_str(&String::from_utf8_lossy(&chunk));
        }
    }

    /// The id of the ping that arrives within [`PATIENCE`]. The cancellation of an earlier one
    /// may come first.
    async fn ping(&mut self) -> Value {
        let mut ping = self.message(PATIENCE).await.expect("no ping in time");
        if ping["method"] == "notifications/cancelled" {
            ping = self.message(PATIENCE).await.expect("no ping in time");
        }
        let id = ping["id"].clone();
        assert!(id.is_string() || id.is_number(), "{ping}");
        assert_eq!(ping, json!({"jsonrpc": "2.0", "id": id, "method": "ping"}));
        id
    }
}

/// The configuration of [`config`] with a ping every `interval`.
fn pinging(interval: Duration) -> RemoteConfig {
    let mut config = config(&[]);
    config.ping_interval = interval;
    config
}

/// As [`pinging`], ending a session after `misses` unanswered pings.
fn pinging_up_to(interval: Duration, misses: &str) -> RemoteConfig {
    let mut config = config(&[("TN_MCP_PING_MISSES", misses)]);
    config.ping_interval = interval;
    config
}

fn answer(id: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {}})
}

/// What follows a ping that was given up. The reason is the one the SDK gives over stdio.
fn cancellation(id: &Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
           "params": {"requestId": id, "reason": "request timeout"}})
}

fn unanswered(server: &Running) -> u64 {
    server.metrics.snapshot().session_pings_unanswered
}

#[tokio::test]
async fn an_open_stream_is_pinged_an_interval_after_it_opened_and_after_each_answer() {
    let interval = Duration::from_millis(800);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let mut since = Instant::now();
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let mut ids = Vec::new();
    // A result and an error are both an answer.
    for answered_with in ["result", "error"] {
        let id = stream.ping().await;
        assert!(since.elapsed() >= interval, "after {:?}", since.elapsed());
        assert!(!ids.contains(&id), "{id} was sent twice");
        // Late, and still in time: the next interval starts with the answer.
        tokio::time::sleep(Duration::from_millis(400)).await;
        let answer = match answered_with {
            "result" => answer(&id),
            _ => json!({"jsonrpc": "2.0", "id": id,
                        "error": {"code": -32601, "message": "Method not found"}}),
        };
        since = Instant::now();
        assert_eq!(
            status(post(&server.url, TOKEN, &session, &answer)).await,
            202
        );
        ids.push(id);
    }
    stream.ping().await;
    assert!(since.elapsed() >= interval, "after {:?}", since.elapsed());
    assert_eq!(unanswered(&server), 0);
}

fn ended_unanswered(server: &Running) -> u64 {
    server.metrics.snapshot().sessions_ended_unanswered_pings
}

#[tokio::test]
async fn three_unanswered_pings_in_a_row_end_the_session_by_default() {
    let server = start(pinging(Duration::from_millis(400))).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    // A call that is running does not keep it: nobody is there to read the answer.
    let running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    for _ in 0..3 {
        stream.ping().await;
    }
    assert_eq!((unanswered(&server), ended_unanswered(&server)), (2, 0));
    // The stream brings the cancellation of the last one, and ends rather than bring a fourth.
    let last = stream.message(PATIENCE).await.expect("its cancellation");
    assert_eq!(last, cancellation(&json!("ping-3")));
    let ended = tokio::time::timeout(PATIENCE, stream.response.chunk());
    let ended = ended.await.expect("the stream is still open");
    assert_eq!(ended.expect("a clean end"), None);
    refused(post(&server.url, TOKEN, &session, &call(2, "echo")), 404).await;
    let _ = tokio::time::timeout(PATIENCE, running.text())
        .await
        .expect("the stream of the call is still open");
    assert!(
        eventually(|| server.metrics.snapshot().sessions_open == 0).await,
        "its slot is still taken"
    );
    let counted = server.metrics.snapshot();
    assert_eq!((unanswered(&server), ended_unanswered(&server)), (3, 1));
    assert_eq!(counted.sessions_ended_idle, 0, "counted twice");
}

#[tokio::test]
async fn an_answered_ping_starts_the_count_of_unanswered_ones_again() {
    let server = start(pinging_up_to(Duration::from_millis(400), "2")).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    stream.ping().await;
    let second = stream.ping().await;
    let answered = post(&server.url, TOKEN, &session, &answer(&second));
    assert_eq!(status(answered).await, 202);
    // The first of these is the second without an answer, and not the second in a row.
    for _ in 0..2 {
        stream.ping().await;
    }
    assert_eq!((unanswered(&server), ended_unanswered(&server)), (2, 0));
    assert!(eventually(|| ended_unanswered(&server) == 1).await);
    assert_eq!(unanswered(&server), 3);
    refused(post(&server.url, TOKEN, &session, &call(2, "echo")), 404).await;
}

/// The client was told that the ping is given up, so what it answers afterwards is ignored.
#[tokio::test]
async fn a_late_answer_does_not_save_the_session() {
    let server = start(pinging_up_to(Duration::from_millis(400), "2")).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let first = stream.ping().await;
    // The second goes out only when the first has been given up.
    stream.ping().await;
    let late = post(&server.url, TOKEN, &session, &answer(&first));
    assert_eq!(status(late).await, 202);
    assert!(eventually(|| ended_unanswered(&server) == 1).await);
    assert_eq!(unanswered(&server), 2);
    refused(post(&server.url, TOKEN, &session, &call(2, "echo")), 404).await;
}

#[tokio::test]
async fn a_ping_that_is_given_up_is_cancelled_on_its_stream_and_an_answered_one_is_not() {
    let server = start(pinging(Duration::from_millis(500))).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let first = stream.ping().await;
    let next = stream.message(PATIENCE).await.expect("its cancellation");
    assert_eq!(next, cancellation(&first));
    let second = stream.message(PATIENCE).await.expect("the next ping");
    assert_eq!(second["method"], "ping", "{second}");
    let answered = post(&server.url, TOKEN, &session, &answer(&second["id"]));
    assert_eq!(status(answered).await, 202);
    let third = stream.message(PATIENCE).await.expect("the next ping");
    assert_eq!(third["method"], "ping", "{third}");
    // Given up on a stream that has closed, it is cancelled nowhere.
    drop(stream);
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let fourth = stream.message(PATIENCE).await.expect("the next ping");
    assert_eq!(fourth["method"], "ping", "{fourth}");
    assert_eq!(unanswered(&server), 1);
}

/// It is written into the stream and is no message of the session, so nothing repeats it.
#[tokio::test]
async fn a_stream_that_is_opened_again_gets_no_old_cancellation() {
    let server = start(pinging(Duration::from_millis(500))).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let first = stream.ping().await;
    let text = read_until(&mut stream.response, "\n\n").await;
    let data = format!("data: {}\n\n", cancellation(&first));
    assert!(text.contains("notifications/cancelled"), "{text}");
    assert_eq!(text.len(), data.len(), "an event id or more: {text:?}");
    drop(stream);
    for last in [None, Some("0")] {
        let mut stream = Listening::open(&server, TOKEN, &session, last).await;
        let message = stream.message(PATIENCE).await.expect("a ping");
        assert_eq!(message["method"], "ping", "{last:?}: {message}");
    }
}

/// With `TN_MCP_PING_MISSES=0`, however many there are.
#[tokio::test]
async fn unanswered_pings_are_counted_and_leave_the_session_as_it_is() {
    let interval = Duration::from_millis(300);
    let mut config = pinging_up_to(interval, "0");
    config.session_idle = Duration::from_millis(400);
    let server = start(config).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    // One more than would end it by default.
    for before in 0..4 {
        stream.ping().await;
        assert!(
            unanswered(&server) >= before,
            "a second ping was sent while one was outstanding"
        );
    }
    assert!(eventually(|| unanswered(&server) >= 4).await);
    assert_eq!(server.metrics.snapshot().sessions_open, 1);
    assert_eq!(ended_unanswered(&server), 0);
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &call(2, "echo"))).await,
        200
    );
    // The connected client is what kept it. Once that goes the idle rule ends the session,
    // and no ping is sent or given up any more.
    drop(stream);
    assert!(
        eventually(|| server.metrics.snapshot().sessions_ended_idle == 1).await,
        "the pings kept a session nobody uses"
    );
    let counted = unanswered(&server);
    tokio::time::sleep(interval * 3).await;
    assert_eq!(unanswered(&server), counted);
}

#[tokio::test]
async fn no_ping_is_sent_when_the_interval_is_zero() {
    let server = start(pinging(Duration::ZERO)).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    assert_eq!(stream.message(Duration::from_millis(1000)).await, None);
    assert_eq!(unanswered(&server), 0);
}

#[tokio::test]
async fn no_ping_is_sent_without_an_open_stream() {
    let interval = Duration::from_millis(500);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    tokio::time::sleep(interval * 3).await;
    assert_eq!(unanswered(&server), 0);
    // None was kept for the stream either: its first comes an interval after it opened.
    let opened = Instant::now();
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    stream.ping().await;
    assert!(opened.elapsed() >= interval, "{:?}", opened.elapsed());
}

#[tokio::test]
async fn a_stream_that_is_opened_again_is_pinged_again_and_gets_no_old_ping() {
    let interval = Duration::from_millis(500);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let mut old = Vec::new();
    for last in [None, Some("0"), None] {
        let opened = Instant::now();
        let mut stream = Listening::open(&server, TOKEN, &session, last).await;
        let id = stream.ping().await;
        assert!(
            opened.elapsed() >= interval,
            "{last:?}: {:?}",
            opened.elapsed()
        );
        assert!(!old.contains(&id), "{last:?}: {id} was sent again");
        old.push(id);
        drop(stream);
        // Long enough for the server to see it closed.
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn of_two_open_streams_one_gets_the_ping() {
    let interval = Duration::from_millis(500);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let mut first = Listening::open(&server, TOKEN, &session, None).await;
    let mut second = Listening::open(&server, TOKEN, &session, None).await;
    let id = second.ping().await;
    assert_eq!(first.message(Duration::from_millis(200)).await, None);
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &answer(&id))).await,
        202
    );
    drop(second);
    first.ping().await;
}

#[tokio::test]
async fn a_response_to_a_request_never_sent_is_accepted_and_changes_nothing() {
    let interval = Duration::from_millis(600);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let opened = Instant::now();
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    let mut strangers = vec![
        json!(0),
        json!(7),
        json!("ping-1"),
        json!("ping-99"),
        json!("?"),
    ];
    for id in &strangers {
        assert_eq!(
            status(post(&server.url, TOKEN, &session, &answer(id))).await,
            202
        );
    }
    let id = stream.ping().await;
    assert!(opened.elapsed() >= interval);
    strangers.retain(|stranger| *stranger != id);
    for stranger in &strangers {
        status(post(&server.url, TOKEN, &session, &answer(stranger))).await;
    }
    assert!(
        eventually(|| unanswered(&server) == 1).await,
        "another id was taken for the answer"
    );
    // Too late, and harmless.
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &answer(&id))).await,
        202
    );
    assert_eq!(
        status(post(&server.url, TOKEN, &session, &call(2, "echo"))).await,
        200
    );
}

#[tokio::test]
async fn a_request_of_2026_07_28_is_sent_no_ping() {
    let interval = Duration::from_millis(200);
    let server = start(pinging(interval)).await;
    let running = request(reqwest::Method::POST, &server.url, TOKEN)
        .header("MCP-Protocol-Version", "2026-07-28")
        .header("Mcp-Method", "tools/call")
        .header("Mcp-Name", "wait")
        .json(&json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": {
                "name": "wait", "arguments": {},
                "_meta": {
                    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                    "io.modelcontextprotocol/clientInfo": {"name": "session-test", "version": "0"},
                    "io.modelcontextprotocol/clientCapabilities": {}
                }
            }
        }));
    let running = tokio::spawn(async move {
        let response = running.send().await.expect("answered");
        response.text().await.expect("body")
    });
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);
    tokio::time::sleep(interval * 4).await;
    server.fixture.release.notify_one();
    let text = running.await.expect("task");
    assert!(text.contains("\"resultType\""), "{text}");
    assert!(!text.contains("\"ping\""), "{text}");
    assert_eq!(unanswered(&server), 0);
}

#[tokio::test]
async fn no_ping_is_sent_once_the_server_has_begun_to_stop() {
    let interval = Duration::from_millis(500);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let mut stream = Listening::open(&server, TOKEN, &session, None).await;
    // Holds the drain open past the time of the first ping.
    let running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);
    server.stop.send(()).expect("running");
    assert_eq!(stream.message(interval * 3).await, None);
    server.fixture.release.notify_one();
    assert!(running.text().await.expect("body").contains("\"result\""));
    assert_eq!(server.metrics.snapshot().session_pings_unanswered, 0);
}

/// Only the standalone stream carries pings, not the rest of a call's answer.
#[tokio::test]
async fn the_resumed_stream_of_a_call_is_sent_no_ping() {
    let interval = Duration::from_millis(200);
    let server = start(pinging(interval)).await;
    let session = open(&server.url, TOKEN).await;
    let mut running = post(&server.url, TOKEN, &session, &call(7, "wait"))
        .send()
        .await
        .expect("a stream");
    let last = assert_primed(&read_until(&mut running, "\n\n").await);
    assert!(eventually(|| server.fixture.started.load(Ordering::SeqCst)).await);
    drop(running);
    let mut resumed = Listening::open(&server, TOKEN, &session, Some(&last)).await;
    assert_eq!(resumed.message(interval * 4).await, None);
    server.fixture.release.notify_one();
    let answer = resumed.message(PATIENCE).await.expect("the answer");
    assert_eq!(answer["id"], 7, "{answer}");
    assert_eq!(unanswered(&server), 0);
}

#[tokio::test]
async fn an_answer_counts_in_its_own_session_only() {
    let server = start(pinging(Duration::from_millis(1000))).await;
    let answering = open(&server.url, TOKEN).await;
    let silent = open(&server.url, TOKEN).await;
    let mut streams = [
        Listening::open(&server, TOKEN, &answering, None).await,
        Listening::open(&server, TOKEN, &silent, None).await,
    ];
    for stream in &mut streams {
        assert_eq!(stream.ping().await, "ping-1");
    }
    // The ids are the same in both, and both answers come in the one.
    for _ in 0..2 {
        let answer = post(&server.url, TOKEN, &answering, &answer(&json!("ping-1")));
        assert_eq!(status(answer).await, 202);
    }
    assert!(eventually(|| unanswered(&server) > 0).await);
    assert_eq!(unanswered(&server), 1);
}

/// Each session is sent its own pings, and once the sessions have ended no task of theirs is
/// left. How many pings go unanswered while the sessions are opened one by one depends on the
/// machine, so here they end none.
#[tokio::test]
async fn many_pinged_sessions_leave_nothing_behind() {
    const SESSIONS: usize = 30;
    let server = start(pinging_up_to(Duration::from_millis(300), "0")).await;
    let alive = || {
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks()
    };
    let before = alive();
    let mut sessions = Vec::new();
    for _ in 0..SESSIONS {
        let session = open(&server.url, TOKEN).await;
        let stream = Listening::open(&server, TOKEN, &session, None).await;
        sessions.push((session, stream));
    }
    for (_, stream) in &mut sessions {
        // A ping written to the stream of another session would make a number come twice.
        assert_eq!(stream.ping().await, "ping-1");
        assert_eq!(stream.ping().await, "ping-2");
    }
    for (session, stream) in sessions {
        drop(stream);
        let delete = request(reqwest::Method::DELETE, &server.url, TOKEN).header(SESSION, session);
        assert_eq!(status(delete).await, 202);
    }
    assert!(
        eventually(|| alive() <= before).await,
        "{} tasks are left, there were {before}",
        alive()
    );
    assert_eq!(server.metrics.snapshot().sessions_open, 0);
}

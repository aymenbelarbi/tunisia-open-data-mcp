//! Does a tool call actually reach the counters?
//!
//! # Why this is worth its own suite
//!
//! `#[tool_handler]` generates `call_tool` *only* when the impl does not
//! already define one. That is a silent contract: if a refactor moved the
//! hand-written `call_tool` out of the `impl ServerHandler` block, the macro
//! would quietly generate its own, every call would still succeed, and every
//! metric would stay at zero forever. Nothing would fail to compile, and no
//! other test would notice.
//!
//! Unit tests on the outcome classifier cannot catch a dispatch that is never
//! reached, so these drive a **real MCP client against a real server** over a
//! `tokio::io::duplex` pipe: initialize handshake, JSON-RPC framing,
//! `tools/call`, the lot. The only thing that is not real is the socket.
//!
//! # Still no network
//!
//! `PortalRegistry::connect(&[])` is a supported state — the server must serve
//! when every portal is down — so `list_portals` answers with nothing to
//! connect to.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::Arc;

use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RunningService, ServiceExt as _};
use rmcp::{RoleClient, ServiceError};
use tn_ckan_server::{CkanMcpServer, PortalRegistry};
use tn_observability::Metrics;

/// A live client talking to a live server across an in-memory pipe.
///
/// The metrics registry is handed in rather than read back out, because
/// `serve` consumes the server value.
async fn connect(metrics: Arc<Metrics>) -> RunningService<RoleClient, ()> {
    let (server_io, client_io) = tokio::io::duplex(16 * 1024);

    let server = CkanMcpServer::with_metrics(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::connect(&[]).await),
        metrics,
    );
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });

    ().serve(client_io).await.expect("client handshake")
}

async fn call(
    client: &RunningService<RoleClient, ()>,
    tool: &'static str,
    arguments: serde_json::Map<String, serde_json::Value>,
) -> Result<CallToolResult, ServiceError> {
    client
        .call_tool(CallToolRequestParams::new(tool).with_arguments(arguments))
        .await
}

/// One tool's counters, or a failure naming the tool that has none.
fn stats(metrics: &Metrics, tool: &str) -> tn_observability::ToolStats {
    metrics
        .snapshot()
        .tools
        .get(tool)
        .cloned()
        .unwrap_or_else(|| panic!("nothing was recorded for `{tool}`"))
}

/// A server with one tool that returns more than a tool call may return.
///
/// # Why a purpose-built server rather than a real one
///
/// The response budget is one megabyte, and no tool in this family produces
/// that against a portal that answers — which is exactly why it went five weeks
/// without being enforced. Unit tests in `tn-mcp-common` check that
/// `within_budget` refuses an oversize result; they cannot check that
/// `dispatch` still *calls* it, and a refactor that dropped the call would
/// leave every one of them passing.
///
/// So this is the same trick as the rest of this suite: a real client, a real
/// server, a real `tools/call` over a duplex pipe, and a tool built to breach
/// the limit on purpose.
mod bloat {
    use rmcp::handler::server::router::tool::ToolRouter;
    use rmcp::handler::server::wrapper::Json;
    use rmcp::{ServerHandler, tool, tool_router};
    use std::sync::Arc;
    use tn_observability::Metrics;

    /// Comfortably past the one-megabyte budget, and cheap to build.
    const OVERSIZE_CHARS: usize = 2 * 1024 * 1024;

    #[derive(Clone)]
    pub(crate) struct Bloat {
        pub(crate) metrics: Arc<Metrics>,
        tool_router: ToolRouter<Self>,
    }

    impl std::fmt::Debug for Bloat {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Bloat").finish_non_exhaustive()
        }
    }

    #[tool_router]
    impl Bloat {
        pub(crate) fn new(metrics: Arc<Metrics>) -> Self {
            Self {
                metrics,
                tool_router: Self::tool_router(),
            }
        }

        /// Two megabytes of successful result.
        #[tool(
            name = "return_too_much",
            description = "Returns more than the budget allows."
        )]
        pub(crate) async fn return_too_much(&self) -> Json<String> {
            Json("x".repeat(OVERSIZE_CHARS))
        }

        /// Hostile portal text, returned with no `Sanitiser` anywhere near it: what the
        /// dispatch-level backstop (#335) has to catch for a tool that forgot.
        #[tool(
            name = "return_hostile",
            description = "Returns unsanitised hostile text."
        )]
        pub(crate) async fn return_hostile(
            &self,
        ) -> Json<std::collections::BTreeMap<String, String>> {
            Json(std::collections::BTreeMap::from([
                (
                    "title\u{202E}".to_owned(),
                    "bidi\u{202E} tag\u{E0049} zero\u{200B} bell\u{7} bom\u{FEFF}".to_owned(),
                ),
                ("arabic".to_owned(), "سوق\u{200D}الدواب".to_owned()),
            ]))
        }

        /// A result well inside the budget, as the control.
        #[tool(name = "return_a_little", description = "Returns a small result.")]
        pub(crate) async fn return_a_little(&self) -> Json<String> {
            Json("x".to_owned())
        }

        /// A call that would take ten seconds, against the one-second deadline below.
        #[tool(name = "outlast_the_deadline", description = "Sleeps ten seconds.")]
        pub(crate) async fn outlast_the_deadline(&self) -> Json<String> {
            let _flag = SetOnDrop(&super::DEADLINE_CALL_DROPPED);
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            Json("finished".to_owned())
        }

        /// A call the client will give up on before the deadline.
        #[tool(name = "wait_to_be_cancelled", description = "Sleeps ten seconds.")]
        pub(crate) async fn wait_to_be_cancelled(&self) -> Json<String> {
            let _flag = SetOnDrop(&super::CANCELLED_CALL_DROPPED);
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            Json("finished".to_owned())
        }

        /// A call slow enough to be heard from: it says what it is doing, then takes a
        /// second and a half, against the 200 ms heartbeat below.
        #[tool(name = "take_a_while", description = "Sleeps a second and a half.")]
        pub(crate) async fn take_a_while(&self) -> Json<String> {
            tn_mcp_common::progress::phase("standing in for a download");
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            Json("finished".to_owned())
        }

        /// A tool with a bug in it: it panics, as a parser on a hostile file can.
        #[tool(name = "panic_on_purpose", description = "Panics.")]
        pub(crate) async fn panic_on_purpose(&self) -> Json<String> {
            panic!("a bug in a tool, standing in for a parser that panicked on a file")
        }

        /// Answers with the `limit` it was given, in the family's envelope, so a test can
        /// see what dispatch let through and what it said about it.
        #[tool(name = "echo_limit", description = "Returns the limit it receives.")]
        pub(crate) async fn echo_limit(
            &self,
            rmcp::handler::server::wrapper::Parameters(args): rmcp::handler::server::wrapper::Parameters<LimitArgs>,
        ) -> Json<tn_mcp_common::ResultEnvelope<u32>> {
            // As received, not resolved: what dispatch let through is the point. The
            // offset is added so it is read; the tests send one or the other.
            Json(tn_mcp_common::ResultEnvelope::for_portal(
                args.limit.unwrap_or_default() + args.offset.unwrap_or_default(),
                "test",
                "https://example.invalid/",
                0,
            ))
        }

        /// Answers with where it was asked about, so a test can see it never ran.
        #[tool(name = "near", description = "Returns the latitude it receives.")]
        pub(crate) async fn near(
            &self,
            rmcp::handler::server::wrapper::Parameters(args): rmcp::handler::server::wrapper::Parameters<NearArgs>,
        ) -> Json<tn_mcp_common::ResultEnvelope<f64>> {
            super::NEAR_RAN.store(true, std::sync::atomic::Ordering::SeqCst);
            Json(tn_mcp_common::ResultEnvelope::for_portal(
                args.latitude,
                "test",
                "https://example.invalid/",
                0,
            ))
        }

        /// Sets a flag when its body runs, so a test can see a refusal came first (#213).
        #[tool(name = "sized", description = "Takes sized text, list and map.")]
        pub(crate) async fn sized(
            &self,
            rmcp::handler::server::wrapper::Parameters(_args): rmcp::handler::server::wrapper::Parameters<SizedArgs>,
        ) -> Json<tn_mcp_common::ResultEnvelope<u32>> {
            super::SIZED_RAN.store(true, std::sync::atomic::Ordering::SeqCst);
            Json(tn_mcp_common::ResultEnvelope::for_portal(
                0,
                "test",
                "https://example.invalid/",
                0,
            ))
        }
    }

    #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
    #[allow(dead_code)] // read by the schema and by serde, not by the tool body
    pub(crate) struct SizedArgs {
        /// Free text.
        #[serde(default)]
        #[schemars(transform = tn_mcp_common::limits::text)]
        pub(crate) text: Option<String>,
        /// A list of text.
        #[serde(default)]
        #[schemars(transform = tn_mcp_common::limits::list)]
        pub(crate) list: Option<Vec<String>>,
        /// Column to value.
        #[serde(default, deserialize_with = "tn_mcp_common::filters::scalar_map")]
        #[schemars(transform = tn_mcp_common::filters::scalar_values)]
        pub(crate) filters: Option<std::collections::BTreeMap<String, String>>,
    }

    /// The window `echo_limit` advertises: ten unasked, fifty at most.
    pub(crate) const ROWS: tn_mcp_common::Window = tn_mcp_common::Window::new(10, 50);

    #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
    pub(crate) struct LimitArgs {
        /// Rows, 1–50. Defaults to 10.
        #[serde(default)]
        #[schemars(transform = ROWS.schema())]
        pub(crate) limit: Option<u32>,
        /// Rows to skip: a position, not a count, so it has no window.
        #[serde(default)]
        pub(crate) offset: Option<u32>,
    }

    #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
    pub(crate) struct NearArgs {
        /// A latitude.
        #[schemars(range(min = -90.0, max = 90.0))]
        pub(crate) latitude: f64,
    }

    /// Sets its flag when the future holding it is dropped, finished or not.
    struct SetOnDrop(&'static std::sync::atomic::AtomicBool);

    impl Drop for SetOnDrop {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl ServerHandler for Bloat {
        async fn call_tool(
            &self,
            request: rmcp::model::CallToolRequestParams,
            context: rmcp::service::RequestContext<rmcp::RoleServer>,
        ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
            // One second rather than ten minutes, so the deadline test runs in one. The
            // tool the client cancels gets a minute, far past the test's window, so only
            // the cancellation can explain its call being dropped; so does the slow call
            // that reports progress, which has to finish.
            let deadline = if matches!(
                request.name.as_ref(),
                "wait_to_be_cancelled" | "take_a_while"
            ) {
                std::time::Duration::from_secs(60)
            } else {
                std::time::Duration::from_secs(1)
            };
            // Every 200 ms rather than every five seconds, so a call of a second and a
            // half is heard from several times.
            let pacing = tn_mcp_common::Pacing {
                deadline,
                progress_every: std::time::Duration::from_millis(200),
                // A short bound, so the stalled-client tests fit in a few seconds.
                progress_write_bound: std::time::Duration::from_millis(500),
            };
            let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
            tn_mcp_common::dispatch_paced(
                "tn-bloat",
                &self.metrics,
                &self.tool_router,
                call,
                pacing,
            )
            .await
        }
    }
}

/// A client talking to the oversize-result server.
async fn connect_bloat(metrics: Arc<Metrics>) -> RunningService<RoleClient, ()> {
    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = bloat::Bloat::new(metrics);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    ().serve(client_io).await.expect("client handshake")
}

#[tokio::test]
async fn a_result_over_the_response_budget_is_refused_at_dispatch() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let result = call(&client, "return_too_much", serde_json::Map::new())
        .await
        .expect("a budget refusal is a *tool* error, so it arrives as Ok");

    assert_eq!(
        result.is_error,
        Some(true),
        "two megabytes reached the caller unrefused"
    );
    let payload = serde_json::Value::Object(
        tn_mcp_common::failure_payload(&result)
            .expect("the refusal is structured so a model can act on it")
            .clone(),
    );
    let field = |name: &str| -> String {
        payload
            .get(name)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(field("error"), "budget_exceeded");
    assert!(
        field("message").contains("return_too_much"),
        "the refusal names the tool: {payload}"
    );

    // And it is counted as the tool error it became, not the success it was.
    let stats = stats(&metrics, "return_too_much");
    assert_eq!(stats.ok, 0);
    assert_eq!(stats.tool_errors, 1);

    client.cancel().await.ok();
}

/// #335: a tool that never touches the sanitiser still returns scrubbed output, in the
/// text block and in the structured content, keys included; the Arabic joiner stays; and the
/// change is counted.
#[tokio::test]
async fn a_tool_that_skips_its_sanitiser_is_scrubbed_at_dispatch() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let result = call(&client, "return_hostile", serde_json::Map::new())
        .await
        .expect("a successful call");
    assert_ne!(result.is_error, Some(true));
    let wire = serde_json::to_string(&result).unwrap();
    for c in ["\u{202E}", "\u{E0049}", "\u{200B}", "\u{7}", "\u{FEFF}"] {
        assert!(!wire.contains(c), "{c:?} reached the client: {wire}");
    }
    for escaped in [
        "\\u202e", "\\u202E", "\\u0007", "\\ue0049", "\\ufeff", "\\u200b",
    ] {
        assert!(
            !wire.contains(escaped),
            "{escaped} reached the client: {wire}"
        );
    }
    let structured = result.structured_content.expect("structured content");
    assert_eq!(structured["title"], "bidi tag zero bell bom");
    assert_eq!(structured["arabic"], "سوق\u{200D}الدواب");
    assert_eq!(metrics.snapshot().results_scrubbed, 1);

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_result_inside_the_budget_is_untouched_by_the_same_path() {
    // The control. Without it, a `within_budget` that refused everything would
    // pass the test above and break the whole family.
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let result = call(&client, "return_a_little", serde_json::Map::new())
        .await
        .expect("dispatches");
    assert_ne!(result.is_error, Some(true));

    let stats = stats(&metrics, "return_a_little");
    assert_eq!(stats.ok, 1);
    assert_eq!(stats.tool_errors, 0);

    client.cancel().await.ok();
}

static DEADLINE_CALL_DROPPED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static CANCELLED_CALL_DROPPED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// A call past the deadline is answered as a tool error, and its work is dropped.
///
/// Before CODE-07 nothing bounded a call: one that never finished held its request open
/// for ever. The deadline here is one second; the family's is ten minutes.
#[tokio::test]
async fn a_call_past_its_deadline_is_answered_and_stopped() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let started = std::time::Instant::now();
    let result = call(&client, "outlast_the_deadline", serde_json::Map::new())
        .await
        .expect("a deadline is a tool error, so it arrives as Ok");
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_millis(2500),
        "answered after {elapsed:?}"
    );
    assert_eq!(result.is_error, Some(true));
    let payload = serde_json::Value::Object(
        tn_mcp_common::failure_payload(&result)
            .expect("structured")
            .clone(),
    );
    assert_eq!(
        payload.get("error").and_then(serde_json::Value::as_str),
        Some("portal_unavailable"),
        "{payload}"
    );
    assert!(
        DEADLINE_CALL_DROPPED.load(std::sync::atomic::Ordering::SeqCst),
        "the call was answered but its work kept running"
    );
    assert_eq!(stats(&metrics, "outlast_the_deadline").tool_errors, 1);

    client.cancel().await.ok();
}

/// A client that keeps every `notifications/progress` it is sent.
#[derive(Debug, Clone, Default)]
struct HearsProgress {
    heard: Arc<std::sync::Mutex<Vec<rmcp::model::ProgressNotificationParam>>>,
}

impl rmcp::ClientHandler for HearsProgress {
    async fn on_progress(
        &self,
        params: rmcp::model::ProgressNotificationParam,
        _context: rmcp::service::NotificationContext<RoleClient>,
    ) {
        self.heard.lock().expect("not poisoned").push(params);
    }
}

/// A client of the oversize-result server that listens for progress.
async fn connect_listening(
    metrics: Arc<Metrics>,
    client: HearsProgress,
) -> RunningService<RoleClient, HearsProgress> {
    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = bloat::Bloat::new(metrics);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    client.serve(client_io).await.expect("client handshake")
}

/// A call that runs a while tells a client that asked for progress that it is still
/// running, and what it is doing (MCP-09).
///
/// rmcp's client puts a progress token on every request, so this one asked. The heartbeat
/// is every 200 ms here and the call takes 1.5 s: before MCP-09 nothing at all arrived
/// before the result, and a client with a request timeout gave up on calls that were
/// working.
#[tokio::test]
async fn a_long_call_reports_progress_before_its_result() {
    let metrics = Arc::new(Metrics::new());
    let listener = HearsProgress::default();
    let heard = Arc::clone(&listener.heard);
    let client = connect_listening(Arc::clone(&metrics), listener).await;

    let result = client
        .call_tool(CallToolRequestParams::new("take_a_while"))
        .await
        .expect("dispatches");
    assert_ne!(result.is_error, Some(true));
    // Notifications and the response travel the same pipe in order, so everything sent
    // before the result has been handled by the time it is read; this is the copy as it
    // stood then.
    let heard = heard.lock().expect("not poisoned").clone();

    assert!(
        heard.len() >= 3,
        "a 1.5 s call with a 200 ms heartbeat sent {} progress notifications",
        heard.len()
    );
    let first = heard.first().expect("counted above");
    let token = &first.progress_token;
    assert!(
        heard.iter().all(|n| &n.progress_token == token),
        "every notification names the request it is about: {heard:?}"
    );
    assert!(
        heard
            .iter()
            .zip(heard.iter().skip(1))
            .all(|(before, after)| after.progress > before.progress),
        "progress only goes up: {heard:?}"
    );
    let message = first.message.as_deref().unwrap_or_default();
    assert!(
        message.starts_with("standing in for a download"),
        "the message is the phase the tool set: {message:?}"
    );

    client.cancel().await.ok();
}

/// The control: a call that ends before the first heartbeat sends nothing.
#[tokio::test]
async fn a_quick_call_sends_no_progress() {
    let metrics = Arc::new(Metrics::new());
    let listener = HearsProgress::default();
    let heard = Arc::clone(&listener.heard);
    let client = connect_listening(Arc::clone(&metrics), listener).await;

    let result = client
        .call_tool(CallToolRequestParams::new("return_a_little"))
        .await
        .expect("dispatches");
    assert_ne!(result.is_error, Some(true));
    // Long enough for a heartbeat that outlived its call to be heard.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        heard.lock().expect("not poisoned").is_empty(),
        "a call that had already answered went on reporting progress"
    );

    client.cancel().await.ok();
}

/// A call the client cancels stops: its future is dropped, not run to the end.
///
/// rmcp cancels the request's token but does not drop the handler, so before CODE-07 a
/// cancelled call ran on for a client that had gone. rmcp's client sends
/// `notifications/cancelled` when a call's future is dropped, which the timeout does here.
#[tokio::test]
async fn a_call_the_client_cancels_is_dropped() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let started = std::time::Instant::now();
    let abandoned = tokio::time::timeout(
        std::time::Duration::from_millis(200),
        call(&client, "wait_to_be_cancelled", serde_json::Map::new()),
    )
    .await;
    assert!(abandoned.is_err(), "the client gave up first");

    // This tool's deadline is a minute and it sleeps ten seconds, so within five seconds
    // of the call only the cancellation can explain a drop, however slow the machine.
    while !CANCELLED_CALL_DROPPED.load(std::sync::atomic::Ordering::SeqCst) {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "the server kept running a call its client had cancelled"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }

    // Counted as cancelled, not as a protocol error: the client did nothing wrong, and
    // no error reached it.
    let recorded = |m: &Metrics| {
        m.snapshot()
            .tools
            .get("wait_to_be_cancelled")
            .map_or(0, tn_observability::ToolStats::calls)
    };
    while recorded(&metrics) == 0 {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the cancelled call was never counted"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let counted = stats(&metrics, "wait_to_be_cancelled");
    assert_eq!(counted.cancelled, 1);
    assert_eq!(counted.protocol_errors, 0);

    client.cancel().await.ok();
}

/// One end of a pipe whose reads can be stopped: a client that has stopped draining what
/// the server writes (#180).
struct Stalling {
    inner: tokio::io::DuplexStream,
    stalled: Arc<std::sync::atomic::AtomicBool>,
}

impl tokio::io::AsyncRead for Stalling {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        if self.stalled.load(std::sync::atomic::Ordering::SeqCst) {
            // Never woken: the client is not reading, and the pipe fills.
            return std::task::Poll::Pending;
        }
        std::pin::Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for Stalling {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// A client of the oversize-result server over a pipe of 256 bytes, which it can stop
/// reading. The server writes a progress notification every 200 ms; a few of them fill
/// the pipe, and the next write waits for a client that is not reading.
async fn connect_stalling(
    metrics: Arc<Metrics>,
) -> (
    RunningService<RoleClient, ()>,
    Arc<std::sync::atomic::AtomicBool>,
) {
    let (server_io, client_io) = tokio::io::duplex(256);
    let stalled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let server = bloat::Bloat::new(metrics);
    tokio::spawn(async move {
        if let Ok(running) = server.serve(server_io).await {
            let _ = running.waiting().await;
        }
    });
    let client = ()
        .serve(Stalling {
            inner: client_io,
            stalled: Arc::clone(&stalled),
        })
        .await
        .expect("client handshake");
    (client, stalled)
}

/// How long past its deadline, or past a cancellation, a call may still be held when the
/// client has stopped reading: the bound on one progress write plus scheduling (#180).
const STALLED_CLIENT_BOUND: std::time::Duration = std::time::Duration::from_millis(3500);

/// A client that asks for progress and then stops reading cannot hold a call past its
/// deadline. The deadline here is one second; a heartbeat write that waits for the client
/// is what used to hold the loop that polls the deadline.
#[tokio::test]
async fn a_client_that_stops_reading_cannot_hold_a_call_past_its_deadline() {
    let metrics = Arc::new(Metrics::new());
    let (client, stalled) = connect_stalling(Arc::clone(&metrics)).await;
    stalled.store(true, std::sync::atomic::Ordering::SeqCst);

    let started = std::time::Instant::now();
    // The call is kept open: the client is alive, has written the request, and reads
    // nothing. Only the server's side of it is observed.
    let client = Arc::new(client);
    let waiting = Arc::clone(&client);
    let _open = tokio::spawn(async move {
        call(&waiting, "outlast_the_deadline", serde_json::Map::new()).await
    });
    let counted = |m: &Metrics| {
        m.snapshot()
            .tools
            .get("outlast_the_deadline")
            .map_or(0, tn_observability::ToolStats::calls)
    };
    while counted(&metrics) == 0 {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1) + STALLED_CLIENT_BOUND,
            "the call was still held {:?} after it began, with a deadline of one second",
            started.elapsed()
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// The same client, and a call it cancels: the call is dropped within the bound.
#[tokio::test]
async fn a_client_that_stops_reading_cannot_hold_a_call_it_has_cancelled() {
    let metrics = Arc::new(Metrics::new());
    let (client, stalled) = connect_stalling(Arc::clone(&metrics)).await;

    // Start a call that outlives the cancellation and runs for a minute at most, then stop
    // reading before the first heartbeat is due.
    let started = std::time::Instant::now();
    stalled.store(true, std::sync::atomic::Ordering::SeqCst);
    let abandoned = tokio::time::timeout(
        std::time::Duration::from_millis(1500),
        call(&client, "wait_to_be_cancelled", serde_json::Map::new()),
    )
    .await;
    assert!(abandoned.is_err(), "the client gave up first");

    let counted = |m: &Metrics| {
        m.snapshot()
            .tools
            .get("wait_to_be_cancelled")
            .map_or(0, tn_observability::ToolStats::calls)
    };
    while counted(&metrics) == 0 {
        assert!(
            started.elapsed() < std::time::Duration::from_millis(1500) + STALLED_CLIENT_BOUND,
            "the call was still held {:?} after its client cancelled it",
            started.elapsed()
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(stats(&metrics, "wait_to_be_cancelled").cancelled, 1);
}

/// A tool that panics is answered, counted, and does not take the server with it.
///
/// Before CODE-05 the panic unwound out of the request's task and nothing answered the
/// request: the client waited for ever, and no metric moved, because the counters are
/// updated after the call returns and it never did. Parsers that panic on hostile files
/// are this family's ordinary input (a 638-byte PDF panics inside pdf-extract), so the
/// panic is caught once, here at dispatch, for every tool.
///
/// It comes back as an *internal* error, which this family's taxonomy puts on the protocol
/// side: a panic is a bug in this process, not a property of the portal the model could
/// act on.
#[tokio::test]
async fn a_panicking_tool_is_answered_and_counted() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let answered = tokio::time::timeout(
        std::time::Duration::from_secs(1),
        call(&client, "panic_on_purpose", serde_json::Map::new()),
    )
    .await
    .expect("a panicking tool must still be answered, within a second");
    match answered {
        Err(ServiceError::McpError(error)) => {
            assert_eq!(error.code, rmcp::model::ErrorCode::INTERNAL_ERROR);
            assert!(
                error.message.contains("panic_on_purpose"),
                "the error names the tool: {}",
                error.message
            );
        }
        other => panic!("expected an internal error, got {other:?}"),
    }

    let recorded = stats(&metrics, "panic_on_purpose");
    assert_eq!(recorded.protocol_errors, 1);
    assert_eq!(recorded.ok, 0);

    // The same connection still serves.
    let after = call(&client, "return_a_little", serde_json::Map::new())
        .await
        .expect("the server outlives a panicking tool");
    assert_ne!(after.is_error, Some(true));

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_successful_call_is_counted_and_timed() {
    let metrics = Arc::new(Metrics::new());
    assert!(
        metrics.snapshot().tools.is_empty(),
        "a fresh registry has recorded nothing"
    );

    let client = connect(Arc::clone(&metrics)).await;
    let result = call(&client, "list_portals", serde_json::Map::new())
        .await
        .expect("list_portals answers with no portals configured");
    assert_ne!(result.is_error, Some(true));

    let snapshot = metrics.snapshot();
    let stats = snapshot.tools.get("list_portals").expect(
        "the hand-written call_tool ran; if this is None, #[tool_handler] generated its own \
         and every metric in this family is silently dead",
    );
    assert_eq!(stats.ok, 1);
    assert_eq!(stats.tool_errors, 0);
    assert_eq!(stats.protocol_errors, 0);
    assert_eq!(
        stats.latency_buckets_ms.last().map(|b| b.count),
        Some(1),
        "the call is counted once, in the unbounded bucket every call reaches"
    );

    client.cancel().await.ok();
}

#[tokio::test]
async fn repeated_calls_accumulate_rather_than_replace() {
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    for _ in 0..5 {
        call(&client, "list_portals", serde_json::Map::new())
            .await
            .expect("dispatches");
    }

    let recorded = stats(&metrics, "list_portals");
    assert_eq!(recorded.ok, 5);
    assert_eq!(recorded.calls(), 5);

    client.cancel().await.ok();
}

#[tokio::test]
async fn an_unknown_tool_is_a_protocol_error_folded_into_one_bucket() {
    // Two properties at once. The outcome lands on the protocol side, because
    // the model never sees an `Err`. And the name does not become a map key —
    // otherwise a caller looping over random names grows the map without bound
    // in a process that runs for days.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    for tool in ["no_such_tool", "also_missing", "../../etc/passwd"] {
        let outcome = client.call_tool(CallToolRequestParams::new(tool)).await;
        match outcome {
            Err(rmcp::ServiceError::McpError(error)) => assert_eq!(
                error.code,
                rmcp::model::ErrorCode::INVALID_PARAMS,
                "{tool}: an unknown tool is -32602, as the specification's example has it"
            ),
            other => panic!("{tool} should be refused as a protocol error: {other:?}"),
        }
    }

    let snapshot = metrics.snapshot();
    assert_eq!(snapshot.tools.len(), 1, "one bucket, not three");
    let stats = snapshot
        .tools
        .get("<unknown>")
        .expect("unrecognised names are folded together");
    assert_eq!(stats.protocol_errors, 3);
    assert_eq!(stats.ok, 0);

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_tool_error_is_counted_separately_from_a_protocol_error() {
    // `datagovtn` is not a portal id — `data-gov-tn` is — and rmcp 3.12 answers
    // arguments it cannot deserialise as an error the model can read rather than
    // failing the protocol. This comment used to say the call failed because no
    // portal was configured; the failure-log test below showed what it really
    // was. Counting tool and protocol errors together would hide a broken client
    // behind ordinary portal flakiness — which, for this corpus, is most days.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    let mut arguments = serde_json::Map::new();
    arguments.insert("portal".into(), "datagovtn".into());
    arguments.insert("dataset".into(), "anything".into());

    let result = call(&client, "get_dataset_metadata", arguments)
        .await
        .expect("an argument rmcp cannot read is a tool error, not a protocol error");
    assert_eq!(result.is_error, Some(true));

    let recorded = stats(&metrics, "get_dataset_metadata");
    assert_eq!(recorded.tool_errors, 1);
    assert_eq!(recorded.protocol_errors, 0);
    assert_eq!(recorded.ok, 0);

    client.cancel().await.ok();
}

/// Everything logged while `run` runs, as JSON lines.
///
/// The test runtime is single-threaded, so the server's tasks run on this thread
/// and log through the subscriber set here.
async fn logged<F: std::future::Future>(run: F) -> (F::Output, String) {
    #[derive(Clone, Default)]
    struct Sink(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let sink = Sink::default();
    let writer = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_writer(move || writer.clone())
        .finish();
    // `tracing` caches, per call site, whether anyone wants its events, and while only
    // one dispatcher exists it asks *the registering thread's* default rather than
    // every dispatcher. So a test on another thread, with no subscriber, that reaches
    // `tool call failed` first — the argument-refusal tests do — caches "nobody", and
    // this subscriber never hears it. A second dispatcher kept alive for the capture
    // makes `tracing` ask them all; the rebuild drops whatever was cached before.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _guard = tracing::subscriber::set_default(subscriber);
    tracing::callsite::rebuild_interest_cache();
    let output = run.await;
    let text = String::from_utf8_lossy(
        &sink
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
    .into_owned();
    (output, text)
}

#[tokio::test]
async fn counters_move_when_their_events_happen() {
    // CODE-09. `upstream_retries`, `cache_hits` and `cache_misses` were published at
    // shutdown and on `/readyz`, and nothing incremented them. Here each is driven by
    // the real thing — a portal answering 503 then 200 on a local socket, and a
    // cache asked twice — into one registry, the way a server wires them.
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    let metrics = Arc::new(Metrics::new());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        for answer in [
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
        ] {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut request = [0_u8; 2048];
            let _ = socket.read(&mut request).await;
            let _ = socket.write_all(answer.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    let client = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([address.to_string()]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy {
                initial_backoff: std::time::Duration::from_millis(10),
                ..tn_http::RetryPolicy::default()
            },
            observer: Some(Arc::clone(&metrics) as Arc<dyn tn_http::TransportObserver>),
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client");
    let url = url::Url::parse(&format!("http://{address}/api")).expect("url");
    client
        .get_bytes(&url)
        .await
        .expect("answered on the second attempt");

    let cache: tn_cache::Cache<String> = tn_cache::Cache::in_memory(tn_cache::CachePolicy::new(
        std::time::Duration::from_secs(60),
        std::time::Duration::from_secs(600),
    ))
    .counted_in(Arc::clone(&metrics));
    let key = tn_mcp_common::cache_key("counted").expect("key");
    for _ in 0..2 {
        cache
            .get_or_refresh(&key, || async { Ok::<_, String>("value".to_owned()) })
            .await
            .expect("refreshed, then served");
    }

    let counted = metrics.snapshot();
    assert!(counted.upstream_retries > 0, "{counted:?}");
    assert!(counted.cache_misses > 0, "{counted:?}");
    assert!(counted.cache_hits > 0, "{counted:?}");
}

/// The one `tool call failed` line in `log`, as JSON.
fn failure_line(log: &str) -> serde_json::Value {
    log.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event.pointer("/fields/message") == Some(&"tool call failed".into()))
        .unwrap_or_else(|| panic!("no failure line was logged:\n{log}"))
}

fn logged_field<'a>(event: &'a serde_json::Value, name: &str) -> &'a str {
    event
        .pointer(&format!("/fields/{name}"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("no `{name}` in {event}"))
}

#[tokio::test]
async fn a_failed_call_is_logged_with_its_kind_and_reason() {
    // CODE-10. The line said "tool call failed" and nothing else, so an operator
    // could not tell a portal timing out from a bad argument without asking the
    // model what it had been told.
    let metrics = Arc::new(Metrics::new());
    let ((), log) = logged(async {
        let client = connect_bloat(Arc::clone(&metrics)).await;
        let result = call(&client, "return_too_much", serde_json::Map::new())
            .await
            .expect("a tool error");
        assert_eq!(result.is_error, Some(true));
        client.cancel().await.ok();
    })
    .await;

    let failure = failure_line(&log);
    assert_eq!(logged_field(&failure, "kind"), "budget_exceeded");
    assert!(
        logged_field(&failure, "reason").contains("return_too_much"),
        "{failure}"
    );
}

#[tokio::test]
async fn rmcps_refusal_of_unreadable_arguments_arrives_in_the_family_shape() {
    // rmcp answers arguments it cannot deserialise before any tool of ours runs,
    // as a tool error in its own words. Dispatch reshapes it into this family's
    // `invalid_arguments`, keeping those words, so the model reads one shape of
    // failure and the log names the kind rather than `unstructured`.
    let metrics = Arc::new(Metrics::new());
    let ((), log) = logged(async {
        let client = connect(Arc::clone(&metrics)).await;
        let mut arguments = serde_json::Map::new();
        arguments.insert("portal".into(), "datagovtn".into());
        arguments.insert("dataset".into(), "anything".into());
        let result = call(&client, "get_dataset_metadata", arguments)
            .await
            .expect("a tool error");
        assert_eq!(result.is_error, Some(true));
        let payload = tn_mcp_common::failure_payload(&result).expect("the family's fields");
        assert_eq!(
            payload.get("error").and_then(serde_json::Value::as_str),
            Some("invalid_arguments")
        );
        let suggestion = payload
            .get("suggestion")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(
            suggestion.contains("`portal`") && suggestion.contains("`dataset`"),
            "the refusal lists what the tool takes: {suggestion}"
        );
        client.cancel().await.ok();
    })
    .await;

    let failure = failure_line(&log);
    assert_eq!(logged_field(&failure, "kind"), "invalid_arguments");
    assert!(
        logged_field(&failure, "reason").contains("`datagovtn` is not a value it accepts"),
        "{failure}"
    );
}

#[tokio::test]
async fn malformed_arguments_do_not_count_as_a_portal_failure() {
    // Argument validation failing is *this client's* bug. Filing it under the
    // same counter as an unreachable ministry would make the portal look
    // unreliable for someone else's mistake.
    let metrics = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&metrics)).await;

    let mut arguments = serde_json::Map::new();
    arguments.insert("portal".into(), serde_json::Value::from(42));

    let _ = call(&client, "get_dataset_metadata", arguments).await;

    let recorded = stats(&metrics, "get_dataset_metadata");
    assert_eq!(recorded.ok, 0, "a malformed call never reached the portal");
    assert_eq!(
        recorded.calls(),
        1,
        "and it was still counted; a dropped sample is worse than a wrong one"
    );

    client.cancel().await.ok();
}

#[tokio::test]
async fn separate_registries_do_not_leak_into_each_other() {
    // Two servers in one process must not share counters by accident; a
    // bundled deployment would otherwise report one portal's traffic as
    // another's.
    let first = Arc::new(Metrics::new());
    let second = Arc::new(Metrics::new());
    let client = connect(Arc::clone(&first)).await;

    call(&client, "list_portals", serde_json::Map::new())
        .await
        .expect("dispatches");

    assert_eq!(stats(&first, "list_portals").ok, 1);
    assert!(second.snapshot().tools.is_empty());

    client.cancel().await.ok();
}

#[tokio::test]
async fn a_shared_registry_aggregates_across_servers() {
    // The opposite, which remote mode will need: one process serving several
    // portals should report one set of numbers.
    let shared = Arc::new(Metrics::new());
    let first = connect(Arc::clone(&shared)).await;
    let second = connect(Arc::clone(&shared)).await;

    for client in [&first, &second] {
        call(client, "list_portals", serde_json::Map::new())
            .await
            .expect("dispatches");
    }

    assert_eq!(stats(&shared, "list_portals").ok, 2);

    first.cancel().await.ok();
    second.cancel().await.ok();
}

// ---------------------------------------------- every server, not just the CKAN one

/// Every server in the family must route its calls through `dispatch`.
///
/// # The gap this closes
///
/// Everything above drives `CkanMcpServer` — one of four. On 2026-08-16
/// `tn-interieur-mcp` was found shipping **without a `call_tool` override**:
/// `#[tool_handler]` generated the default, so no call from it ever reached
/// [`tn_mcp_common::dispatch`]. No metrics, no `call_id` span, and no response
/// budget — on a server that had already shipped in v0.4.0. It still held an
/// `Arc<Metrics>`, and its `main` still logged a snapshot of counters that were
/// always empty.
///
/// Nothing caught it because the instrumentation suite tested one server and
/// `protocol.rs` checked tool *surfaces* rather than dispatch. The per-server
/// unit tests could not: a server with no override still lists its tools, still
/// answers them, and still passes every assertion about its catalogue.
///
/// # Why an unknown tool name
///
/// It needs no network, no per-server argument knowledge, and no tool that
/// succeeds offline. `dispatch` records an unrecognised name under
/// [`tn_observability::UNKNOWN_TOOL`] rather than dropping it
/// (`Metrics::record_call`), so *something* lands in the snapshot exactly when
/// dispatch was reached. Without the override the call still fails — correctly,
/// with a protocol error — and the registry stays empty. That difference is the
/// whole test.
#[tokio::test]
async fn every_server_routes_its_calls_through_dispatch() {
    use rmcp::ServiceExt as _;

    async fn reaches_dispatch<S>(server: S, metrics: Arc<Metrics>) -> bool
    where
        S: rmcp::ServerHandler + Send + Sync + 'static,
    {
        let (server_io, client_io) = tokio::io::duplex(16 * 1024);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(server_io).await {
                let _ = running.waiting().await;
            }
        });
        let client = ().serve(client_io).await.expect("client handshake");
        // Expected to fail. The metrics registry, not the result, is the signal.
        let _ = call(
            &client,
            "a_tool_that_does_not_exist",
            serde_json::Map::new(),
        )
        .await;
        client.cancel().await.ok();
        !metrics.snapshot().tools.is_empty()
    }

    let ckan = CkanMcpServer::with_metrics(
        "tn-opendata-mcp",
        Arc::new(PortalRegistry::connect(&[]).await),
        Arc::new(Metrics::new()),
    );
    let ckan_metrics = Arc::clone(ckan.metrics());
    assert!(
        reaches_dispatch(ckan, ckan_metrics).await,
        "tn-ckan-server does not route through dispatch"
    );

    let environnement = tn_html_crawl::EnvironnementMcpServer::new().expect("server builds");
    let environnement_metrics = Arc::clone(environnement.metrics());
    assert!(
        reaches_dispatch(environnement, environnement_metrics).await,
        "tn-environnement-mcp does not route through dispatch"
    );

    let interieur = tn_html_crawl::InterieurMcpServer::new().expect("server builds");
    let interieur_metrics = Arc::clone(interieur.metrics());
    assert!(
        reaches_dispatch(interieur, interieur_metrics).await,
        "tn-interieur-mcp does not route through dispatch — it shipped this way in v0.4.0, \
         with no metrics, no call_id span and no response budget. Add a `call_tool` override \
         that calls `tn_mcp_common::dispatch`, as the other three servers do."
    );

    let publications = tn_publications::PublicationsMcpServer::new().expect("server builds");
    let publications_metrics = Arc::clone(publications.metrics());
    assert!(
        reaches_dispatch(publications, publications_metrics).await,
        "tn-publications-mcp does not route through dispatch"
    );

    let geo = tn_geo_server::GeoMcpServer::new();
    let geo_metrics = Arc::clone(geo.metrics());
    assert!(
        reaches_dispatch(geo, geo_metrics).await,
        "tn-geo-mcp does not route through dispatch"
    );

    let ins = tn_ins_client::InsMcpServer::new().expect("server builds");
    let ins_metrics = Arc::clone(ins.metrics());
    assert!(
        reaches_dispatch(ins, ins_metrics).await,
        "tn-ins-mcp does not route through dispatch"
    );
}

/// A count above a tool's advertised maximum is brought inside it, and the answer
/// says so (TOOL-11).
///
/// Every window is in its argument's schema now, and dispatch holds a call to it: the
/// tool receives the maximum, and the result carries a `partial_coverage` caveat in both
/// halves a client might read. Until M11 the tool clamped on its own and nothing said so.
#[tokio::test]
async fn a_count_past_the_maximum_is_clamped_and_the_answer_says_so() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let mut asked = serde_json::Map::new();
    asked.insert("limit".into(), 9_999.into());
    let result = call(&client, "echo_limit", asked).await.expect("answered");
    assert_ne!(
        result.is_error,
        Some(true),
        "a count past the maximum is not an error"
    );
    let structured = result.structured_content.clone().expect("an envelope");
    assert_eq!(
        structured["data"], 50,
        "the tool received the maximum: {structured}"
    );
    let detail = structured["caveats"][0]["detail"]
        .as_str()
        .unwrap_or_default();
    assert!(
        detail.contains("`limit` was 9999") && detail.contains("maximum of 50"),
        "{structured}"
    );
    assert!(
        structured["warnings"][0]
            .as_str()
            .unwrap_or_default()
            .contains("9999"),
        "the sentence a model reads says so too: {structured}"
    );
    let text = result
        .content
        .iter()
        .find_map(|c| c.as_text().map(|t| t.text.clone()))
        .unwrap_or_default();
    let mirrored: serde_json::Value = serde_json::from_str(&text).expect("the text is JSON");
    assert_eq!(
        mirrored, structured,
        "the text copy carries the caveat as well"
    );

    // The control: inside the window, nothing is said.
    let mut asked = serde_json::Map::new();
    asked.insert("limit".into(), 20.into());
    let result = call(&client, "echo_limit", asked).await.expect("answered");
    let structured = result.structured_content.expect("an envelope");
    assert_eq!(structured["data"], 20);
    assert!(structured.get("caveats").is_none(), "{structured}");

    client.cancel().await.ok();
}

/// Set when the `sized` tool body runs.
static SIZED_RAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A string, a list and a map over the size their schema declares are each refused before
/// the tool runs — so before any request could be made — and one inside it is not (#213).
#[tokio::test]
async fn an_argument_over_its_declared_size_is_refused_before_the_tool_runs() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;
    let too_long = "é".repeat(257);
    let cases = [
        (
            "text",
            serde_json::json!(too_long),
            "`text` is 257 characters",
        ),
        (
            "list",
            serde_json::json!(vec!["a"; 17]),
            "`list` is 17 entries",
        ),
        (
            "list",
            serde_json::json!([too_long.clone()]),
            "`list` entry is 257 characters",
        ),
        (
            "filters",
            serde_json::json!(
                (0..17)
                    .map(|i| (format!("c{i}"), "v"))
                    .collect::<std::collections::BTreeMap<_, _>>()
            ),
            "`filters` is 17 entries",
        ),
        (
            "filters",
            serde_json::json!({ "c": too_long.clone() }),
            "`filters` value is 257 characters",
        ),
        (
            "filters",
            serde_json::json!({ too_long.clone(): "v" }),
            "`filters` column name is 257 characters",
        ),
    ];
    for (name, value, expected) in cases {
        SIZED_RAN.store(false, std::sync::atomic::Ordering::SeqCst);
        let mut asked = serde_json::Map::new();
        asked.insert(name.into(), value);
        let result = call(&client, "sized", asked).await.expect("a tool error");
        assert!(
            !SIZED_RAN.load(std::sync::atomic::Ordering::SeqCst),
            "the tool ran with an over-size `{name}`"
        );
        assert_eq!(result.is_error, Some(true), "{expected} was accepted");
        let payload = tn_mcp_common::failure_payload(&result).expect("the family's fields");
        assert_eq!(payload["error"], "invalid_arguments");
        let message = payload["message"].as_str().unwrap_or_default();
        assert!(message.contains(expected), "{message}");
        assert!(message.contains("at most"), "{message}");
    }

    // The control: exactly at the limits is accepted, and the tool runs.
    SIZED_RAN.store(false, std::sync::atomic::Ordering::SeqCst);
    let mut asked = serde_json::Map::new();
    asked.insert("text".into(), "é".repeat(256).into());
    asked.insert("list".into(), serde_json::json!(vec!["a".repeat(256); 16]));
    asked.insert(
        "filters".into(),
        serde_json::json!({ "c": "v".repeat(256) }),
    );
    let result = call(&client, "sized", asked).await.expect("answered");
    assert_ne!(result.is_error, Some(true), "{result:?}");
    assert!(SIZED_RAN.load(std::sync::atomic::Ordering::SeqCst));
    client.cancel().await.ok();
}

/// Set when the `near` tool body runs, so a test can see a refusal came first.
static NEAR_RAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A measurement outside its range is refused, and the tool never runs (TOOL-12).
#[tokio::test]
async fn a_latitude_past_the_pole_is_refused_before_the_tool_runs() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;
    let mut asked = serde_json::Map::new();
    asked.insert("latitude".into(), (-95.0).into());
    let result = call(&client, "near", asked).await.expect("a tool error");
    assert!(
        !NEAR_RAN.load(std::sync::atomic::Ordering::SeqCst),
        "the tool ran before its argument was checked"
    );
    assert_eq!(result.is_error, Some(true), "latitude 95 was accepted");
    let payload = tn_mcp_common::failure_payload(&result).expect("the family's fields");
    assert_eq!(payload["error"], "invalid_arguments");
    assert!(
        payload["message"]
            .as_str()
            .unwrap_or_default()
            .contains("between -90 and 90"),
        "{payload:?}"
    );
    client.cancel().await.ok();
}

/// A count written as a float is the whole number it is; a fraction is not a count
/// (M11 review). `serde` refused `50.0` in range while the clamp accepted `1000.0` out of
/// it, so whether a call worked depended on whether it was also too large.
#[tokio::test]
async fn a_count_is_a_whole_number_however_it_is_written() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let mut asked = serde_json::Map::new();
    asked.insert("limit".into(), serde_json::json!(20.0));
    let result = call(&client, "echo_limit", asked).await.expect("answered");
    assert_ne!(result.is_error, Some(true), "{result:?}");
    let structured = result.structured_content.expect("an envelope");
    assert_eq!(structured["data"], 20);
    assert!(structured.get("caveats").is_none(), "{structured}");

    let mut asked = serde_json::Map::new();
    asked.insert("limit".into(), serde_json::json!(2.5));
    let result = call(&client, "echo_limit", asked)
        .await
        .expect("a tool error");
    assert_eq!(
        result.is_error,
        Some(true),
        "a fractional count was accepted"
    );
    let payload = tn_mcp_common::failure_payload(&result).expect("the family's fields");
    assert!(
        payload["message"]
            .as_str()
            .unwrap_or_default()
            .contains("whole number"),
        "{payload:?}"
    );
    client.cancel().await.ok();
}

/// A position out of range is refused, not moved: offset −5 is not "the first page"
/// (M11 review). Only a count — an argument with a window — is clamped.
#[tokio::test]
async fn a_negative_offset_is_refused_rather_than_clamped() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;
    let mut asked = serde_json::Map::new();
    asked.insert("offset".into(), (-5).into());
    let result = call(&client, "echo_limit", asked)
        .await
        .expect("a tool error");
    assert_eq!(result.is_error, Some(true), "offset -5 was answered");
    let payload = tn_mcp_common::failure_payload(&result).expect("the family's fields");
    assert!(
        payload["message"]
            .as_str()
            .unwrap_or_default()
            .contains("at least 0"),
        "{payload:?}"
    );
    client.cancel().await.ok();
}

/// A count below its minimum is raised to it, and the answer says so — the other side
/// of the window from `a_count_past_the_maximum_is_clamped_and_the_answer_says_so`.
#[tokio::test]
async fn a_count_below_the_minimum_is_raised_and_the_answer_says_so() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;
    let mut asked = serde_json::Map::new();
    asked.insert("limit".into(), 0.into());
    let result = call(&client, "echo_limit", asked).await.expect("answered");
    let structured = result.structured_content.expect("an envelope");
    assert_eq!(structured["data"], 1, "{structured}");
    assert!(
        structured["caveats"][0]["detail"]
            .as_str()
            .unwrap_or_default()
            .contains("below this tool's minimum of 1"),
        "{structured}"
    );
    client.cancel().await.ok();
}

/// The per-tool in-flight gauge rises while a call runs and falls when it is answered, and
/// the response-byte counters are fed by the answer (#170).
#[tokio::test]
async fn in_flight_and_response_bytes_change_as_a_call_runs_and_completes() {
    let metrics = Arc::new(Metrics::new());
    let client = connect_bloat(Arc::clone(&metrics)).await;

    let peer = client.peer().clone();
    let running = tokio::spawn(async move {
        peer.call_tool(CallToolRequestParams::new("take_a_while"))
            .await
            .expect("answered")
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let during = stats(&metrics, "take_a_while");
    assert_eq!(during.in_flight, 1, "the call is running");
    assert_eq!(
        during.response_bytes_total, 0,
        "and has answered nothing yet"
    );

    running.await.expect("joined");
    let after = stats(&metrics, "take_a_while");
    assert_eq!(after.in_flight, 0);
    assert!(after.response_bytes_total > 0, "{after:?}");
    assert_eq!(after.response_bytes_max, after.response_bytes_total);

    client.cancel().await.ok();
}

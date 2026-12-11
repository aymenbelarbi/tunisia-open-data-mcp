//! The HTTP server: routing, guards, graceful shutdown.
//!
//! # Division of labour with rmcp
//!
//! rmcp's `StreamableHttpService` already enforces several things it would be a
//! mistake to reimplement here, because a second implementation is a second
//! thing to get out of step:
//!
//! - **Payload cap.** Enforced while streaming the body, so a lying
//!   `Content-Length` or a chunked encoding does not get past it. `413`.
//! - **DNS-rebinding protection.** `Host` must be on the allowlist, which
//!   defaults to loopback.
//! - **`Origin` validation**, always: a request carrying an `Origin` that is not
//!   listed is refused with `403`, so with none listed every browser page is.
//! - **Statelessness.** Per SEP-2567, `2026-07-28` requests are always served
//!   without a session.
//!
//! What is added here is what rmcp cannot know: who is allowed to call, how
//! fast anyone may call, and whether the process is alive.
//!
//! # Guard order: authenticate, then rate limit
//!
//! Deliberately this way round. The resource being protected is not this
//! process — it is four fragile ministry websites downstream, and only an
//! authenticated request ever reaches them. Rate limiting first would let an
//! unauthenticated flood consume the quota that legitimate clients need, which
//! converts a nuisance into an outage.
//!
//! Authentication costs a few constant-time byte comparisons, so doing it first
//! is affordable. A flood of unauthenticated requests still costs connections;
//! that is a job for the firewall or reverse proxy in front, which is the layer
//! that can actually drop packets.
//!
//! **In public mode the order is unchanged and matters more, not less.** The
//! authentication step passes for everyone, so the rate limiter is the only
//! thing left between the internet and the portals — which is exactly why it is
//! not skipped, moved, or relaxed there, and why an end-to-end test floods a
//! public server and insists on a `429`.

use std::convert::Infallible;
use std::num::NonZeroU32;
use std::sync::Arc;

use bytes::Bytes;
use governor::clock::Clock as _;
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use http::{Method, Request, Response, StatusCode};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as ConnectionBuilder;
use hyper_util::server::graceful::GracefulShutdown;
use rmcp::ServerHandler;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tn_observability::Metrics;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tower_service::Service as _;

use crate::auth::Authenticator;
use crate::config::RemoteConfig;
use crate::health::{HealthReport, PortalReporter};

/// The body type rmcp's service returns, which everything here must match.
type ServedBody = BoxBody<Bytes, Infallible>;

/// Remote mode failed to start or to run.
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    /// The listener could not be opened.
    #[error("cannot listen on {address}: {source}")]
    Bind {
        /// The address that was tried.
        address: std::net::SocketAddr,
        /// Why it failed.
        #[source]
        source: std::io::Error,
    },
}

/// The MCP endpoint path.
///
/// One path, not a family. The specification puts every method — POST, GET for
/// the stream, DELETE for session teardown — on a single endpoint, and a
/// server that invented `/mcp/v1` would be one clients have to be told about.
pub const MCP_PATH: &str = "/mcp";
/// Liveness probe path.
pub const HEALTH_PATH: &str = "/healthz";
/// Readiness probe path.
pub const READY_PATH: &str = "/readyz";

/// Everything a request needs to be routed.
///
/// Not generic over the factory: `StreamableHttpService` already holds it
/// behind an `Arc<dyn Fn>`, so threading the concrete type through here would
/// buy nothing and infect every signature.
struct Edge<S> {
    server: String,
    authenticator: Authenticator,
    limiter: Arc<DefaultDirectRateLimiter>,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
    mcp: StreamableHttpService<S, LocalSessionManager>,
    /// How long a request body may go without a frame arriving.
    slow_client_timeout: std::time::Duration,
    /// Whether `/readyz` shows its full report to anyone. See `RemoteConfig::readyz_detail`.
    readyz_detail: bool,
}

/// Derived `Clone` would demand `S: Clone`, which no server type needs to be —
/// every field here is cheap to clone on its own.
impl<S> Clone for Edge<S> {
    fn clone(&self) -> Self {
        Self {
            server: self.server.clone(),
            authenticator: self.authenticator.clone(),
            limiter: Arc::clone(&self.limiter),
            metrics: Arc::clone(&self.metrics),
            portals: self.portals.clone(),
            mcp: self.mcp.clone(),
            slow_client_timeout: self.slow_client_timeout,
            readyz_detail: self.readyz_detail,
        }
    }
}

/// Serve MCP over Streamable HTTP until a shutdown signal arrives.
///
/// `factory` builds one server value per session. It returns a `Result` because
/// that is rmcp's contract; a server that cannot be built yields `500` for that
/// request rather than taking the process down.
///
/// # Errors
///
/// [`RemoteError::Bind`] if the address is unavailable. Individual connection
/// failures are logged and dropped: one client hanging up mid-request is not a
/// reason to stop serving the others.
pub async fn serve_http<S, F>(
    name: &str,
    config: &RemoteConfig,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
    factory: F,
) -> Result<(), RemoteError>
where
    S: ServerHandler + Send + 'static,
    F: Fn() -> Result<S, std::io::Error> + Send + Sync + 'static,
{
    let listener = TcpListener::bind(config.bind)
        .await
        .map_err(|source| RemoteError::Bind {
            address: config.bind,
            source,
        })?;
    serve_on(listener, name, config, metrics, portals, factory).await
}

/// As [`serve_http`], on a listener the caller already opened.
///
/// Two reasons this is public rather than an implementation detail. A
/// deployment can hand over a socket it opened itself — socket activation, or a
/// privileged port dropped to an unprivileged process. And binding to port `0`
/// becomes usable: the caller can read the real port back before serving, which
/// a function that binds internally can never offer.
///
/// # Errors
///
/// As [`serve_http`], minus the bind failure that has already happened.
pub async fn serve_on<S, F>(
    listener: TcpListener,
    name: &str,
    config: &RemoteConfig,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
    factory: F,
) -> Result<(), RemoteError>
where
    S: ServerHandler + Send + 'static,
    F: Fn() -> Result<S, std::io::Error> + Send + Sync + 'static,
{
    let cancellation = CancellationToken::new();

    // `StreamableHttpServerConfig` is `#[non_exhaustive]`, so it is built by
    // mutation rather than by a struct literal. That is the point of the
    // attribute: a field added by a future rmcp keeps its own default here
    // instead of failing to compile or, worse, being silently zeroed.
    let mut http = StreamableHttpServerConfig::default();
    // Sessions off. The 2026-07-28 core is stateless, and the legacy session
    // mode exists only for older clients — enabling it would give this server
    // per-connection state the specification says it should not have.
    http.legacy_session_mode = false;
    // Simple request/response tools get `application/json` rather than an SSE
    // stream, falling back automatically when a tool emits a notification
    // before its result.
    http.json_response = true;
    http.cancellation_token = cancellation.clone();
    http.allowed_hosts = config.allowed_hosts.clone();
    http.allowed_origins = config.allowed_origins.clone();
    // Origin is validated always, against an empty list when none is configured. The
    // transport specification says a server MUST validate it and MUST answer an invalid
    // one with 403; rmcp skips the check for an empty list unless told otherwise, and
    // until 2026-12-08 an unset TN_MCP_ALLOWED_ORIGINS left every Origin accepted
    // (SEC-18, MCP-08). A request without an Origin — every client that is not a browser
    // page — is unaffected.
    let mut http = http.enforce_origin_validation();
    http.max_request_body_bytes = config.max_body_bytes;

    let mcp = StreamableHttpService::new(factory, Arc::new(LocalSessionManager::default()), http);

    let edge = Edge {
        server: name.to_owned(),
        // `RemoteConfig::resolve` has already refused every combination but
        // these two, so this is a choice between agreed states rather than a
        // precedence rule.
        authenticator: if config.public {
            Authenticator::public()
        } else {
            Authenticator::new(&config.tokens)
        },
        limiter: Arc::new(RateLimiter::direct(
            Quota::per_second(positive(config.requests_per_second))
                .allow_burst(positive(config.burst)),
        )),
        metrics: Arc::clone(&metrics),
        portals,
        mcp,
        slow_client_timeout: config.slow_client_timeout,
        readyz_detail: config.readyz_detail,
    };

    // The listener's own address, not the configured one: they differ whenever
    // port 0 was requested, and logging the configured value would print `:0`.
    let bound = listener.local_addr().unwrap_or(config.bind);

    tracing::info!(
        server = name,
        bind = %bound,
        auth = edge.authenticator.mode(),
        tokens = edge.authenticator.len(),
        rps = config.requests_per_second,
        endpoint = MCP_PATH,
        // The effective policy, so an operator who forgot the variable sees it here
        // rather than in a browser's console.
        origins = %origin_policy(&config.allowed_origins),
        "remote mode listening"
    );
    if config.public {
        // Every startup, not only the first. A line an operator greps for is
        // worth more than one they scrolled past on Tuesday — and this is the
        // one deployment state where a forgotten decision has no other symptom,
        // because everything keeps working perfectly for everybody.
        tracing::warn!(
            rps = config.requests_per_second,
            burst = config.burst,
            "SERVING WITHOUT AUTHENTICATION: every request is answered with no credential. \
             The rate limit above is now the only thing between the internet and four \
             ministry websites. Unset TN_MCP_AUTH and TN_MCP_PUBLIC_ACK, and set \
             TN_MCP_TOKEN, to close it."
        );
    }
    if config.is_publicly_bound() {
        // Not an error — plenty of deployments should. Logged because "I did
        // not realise it was reachable" is how this goes wrong.
        //
        // The reassurance is conditional now that it can be false. A line that
        // says "every request is authenticated" beside a server that
        // authenticates nothing is worse than no line: it is the sentence an
        // operator would quote back while looking for the problem elsewhere.
        if config.public {
            tracing::warn!(
                bind = %config.bind,
                "bound beyond loopback AND serving without authentication; anything that can \
                 route here can spend the portals' capacity"
            );
        } else {
            tracing::warn!(
                bind = %config.bind,
                "bound beyond loopback; every request is authenticated, but check what can route here"
            );
        }
    }

    let mut builder = ConnectionBuilder::new(TokioExecutor::new());
    // A request's headers must arrive within the slow-client timeout. hyper applies
    // `header_read_timeout` only with a timer, and none was set, so a client sending its
    // headers a byte at a time held its connection for ever (SEC-17).
    // The same timer also closes an HTTP/1 keep-alive connection that stays idle that
    // long between requests: hyper starts it whenever it waits for a request's head.
    builder
        .http1()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(config.slow_client_timeout);
    // HTTP/2 has no header timer to lean on once its first frame has arrived, so a peer
    // that went quiet, or away, held its connection (and a permit) for ever. A ping after
    // two timeouts of quiet, unanswered within one more, closes it. A live client answers
    // pings and is kept, as it should be: the connection limit bounds those.
    builder
        .http2()
        .timer(hyper_util::rt::TokioTimer::new())
        .keep_alive_interval(Some(config.slow_client_timeout.saturating_mul(2)))
        .keep_alive_timeout(config.slow_client_timeout);
    // At most this many connections at once, each holding a permit until it closes.
    let open = Arc::new(tokio::sync::Semaphore::new(config.max_connections));
    let graceful = GracefulShutdown::new();
    let mut shutdown = std::pin::pin!(shutdown_signal());

    loop {
        let (stream, peer) = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(pair) => pair,
                Err(e) => {
                    // A failed accept is usually one client, not the listener.
                    tracing::warn!(error = %e, "accept failed; continuing");
                    continue;
                }
            },
            () = &mut shutdown => break,
        };

        // Past the limit, the connection is closed as soon as it is accepted: refusing one
        // client beats letting it spend what every other client needs.
        let Ok(permit) = Arc::clone(&open).try_acquire_owned() else {
            tracing::warn!(
                %peer,
                limit = config.max_connections,
                "connection limit reached; closing a new connection"
            );
            drop(stream);
            continue;
        };
        let edge = edge.clone();
        let builder = builder.clone();
        let watcher = graceful.watcher();
        let silence = config.slow_client_timeout;
        tokio::spawn(async move {
            // Held for the life of the connection.
            let _permit = permit;
            // Set by the first request this connection makes.
            let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let marker = Arc::clone(&asked);
            // Writes that make no progress for the slow-client timeout fail: a client that
            // stopped reading its response is let go (M10 review).
            let io = crate::slow::WriteDeadline::new(stream, silence);
            let connection = builder.serve_connection_with_upgrades(
                TokioIo::new(io),
                hyper::service::service_fn(move |request| {
                    marker.store(true, std::sync::atomic::Ordering::Relaxed);
                    let edge = edge.clone();
                    async move { Ok::<_, Infallible>(route(edge, request).await) }
                }),
            );
            // Watched from the start, so a shutdown closes it at once rather than after
            // its silence runs out.
            let watched = watcher.watch(connection.into_owned());
            let mut watched = std::pin::pin!(watched);
            // A connection that has made no request within the slow-client timeout is
            // closed, whatever it sent. The first version of this waited for one byte;
            // hyper then waits for as many as 24 to tell HTTP/1 from HTTP/2, with no timer
            // of its own, so a client that sent `P` — the start of the HTTP/2 preface —
            // held its connection for ever (M10 review). This covers that, a client that
            // sends nothing, and an HTTP/2 connection that never opens a stream.
            tokio::select! {
                ended = &mut watched => {
                    if let Err(e) = ended {
                        tracing::debug!(%peer, error = %e, "connection ended");
                    }
                    return;
                }
                () = tokio::time::sleep(silence) => {}
            }
            if !asked.load(std::sync::atomic::Ordering::Relaxed) {
                tracing::debug!(%peer, "connection made no request in time; closed");
                return;
            }
            if let Err(e) = watched.await {
                tracing::debug!(%peer, error = %e, "connection ended");
            }
        });
    }

    tracing::info!("shutdown signal received; draining");
    // Cancel first so rmcp stops accepting new work and closes open streams,
    // then give in-flight requests their window. Without the cancellation an
    // open SSE stream would keep the drain waiting for the full timeout every
    // time.
    cancellation.cancel();

    tokio::select! {
        () = graceful.shutdown() => tracing::info!("all connections closed"),
        () = tokio::time::sleep(config.drain_timeout) => {
            tracing::warn!(
                seconds = config.drain_timeout.as_secs(),
                "drain timed out; closing anyway"
            );
        }
    }

    metrics.log_snapshot();
    Ok(())
}

/// Route one request.
async fn route<S>(mut edge: Edge<S>, request: Request<Incoming>) -> Response<ServedBody>
where
    S: ServerHandler + Send + 'static,
{
    let path = request.uri().path();

    // Probes are unauthenticated and unthrottled, deliberately. An orchestrator
    // does not carry a bearer token, and a liveness probe that can be rate
    // limited will eventually restart a healthy process under load.
    //
    // The full readiness report goes to whoever may call `/mcp`, and the status alone to
    // anyone else. The report names the exact version, the auth mode and the traffic
    // counters, and served to anyone who could reach the port it said which advisories
    // apply (SEC-25). A token holder may call `/mcp`, where `serverInfo` gives the version
    // anyway; in public mode everyone may, so a monitor can still see that authentication
    // is off. `TN_MCP_READYZ_DETAIL=1` opens it to everyone in bearer mode too.
    match (request.method(), path) {
        (&Method::GET, HEALTH_PATH) => {
            return json(StatusCode::OK, r#"{"status":"ok"}"#);
        }
        (&Method::GET, READY_PATH) => {
            let report = HealthReport::build(
                &edge.server,
                edge.authenticator.mode(),
                &edge.metrics,
                edge.portals.read(),
            );
            let presented = request
                .headers()
                .get(http::header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok());
            let may_call = edge.authenticator.check(presented).is_ok();
            if edge.readyz_detail || may_call {
                return json(StatusCode::OK, &report.to_json());
            }
            return json(
                StatusCode::OK,
                &serde_json::json!({ "status": report.status }).to_string(),
            );
        }
        _ => {}
    }

    if path != MCP_PATH {
        return json(
            StatusCode::NOT_FOUND,
            r#"{"error":"not_found","endpoint":"/mcp"}"#,
        );
    }

    let presented = request
        .headers()
        .get(http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());

    if let Err(failure) = edge.authenticator.check(presented) {
        // The reason is logged, not returned: distinguishing "missing" from
        // "wrong" in the response would be a free oracle.
        tracing::warn!(reason = failure.as_str(), "request refused");
        return unauthorized();
    }

    if let Err(denied) = edge.limiter.check() {
        let after = denied
            .wait_time_from(governor::clock::DefaultClock::default().now())
            .as_secs()
            .max(1);
        tracing::warn!(retry_after_seconds = after, "rate limited");
        return retry_after(after);
    }

    // The body is timed from here: headers arrived in time, which is all hyper checks,
    // and a client that then sends nothing held its connection for ever (M10 review).
    let limit = edge.slow_client_timeout;
    edge.mcp
        .call(request.map(|body| crate::slow::TimedBody::new(body, limit)))
        .await
        .unwrap_or_else(|never| match never {})
}

/// A JSON response with the given status.
fn json(status: StatusCode, body: &str) -> Response<ServedBody> {
    Response::builder()
        .status(status)
        .header(http::header::CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(body.to_owned())).boxed())
        .unwrap_or_else(|_| {
            // Unreachable: the status and header are constants. Building an
            // empty response is still better than panicking inside a request.
            Response::new(Full::new(Bytes::new()).boxed())
        })
}

/// `401`, with the challenge the specification expects.
fn unauthorized() -> Response<ServedBody> {
    let mut response = json(
        StatusCode::UNAUTHORIZED,
        r#"{"error":"unauthorized","detail":"Bearer token required"}"#,
    );
    if let Ok(challenge) = http::HeaderValue::from_str(r#"Bearer realm="mcp""#) {
        response
            .headers_mut()
            .insert(http::header::WWW_AUTHENTICATE, challenge);
    }
    response
}

/// `429`, telling the client when to come back.
fn retry_after(seconds: u64) -> Response<ServedBody> {
    let mut response = json(
        StatusCode::TOO_MANY_REQUESTS,
        r#"{"error":"rate_limited","detail":"Too many requests; see Retry-After"}"#,
    );
    if let Ok(value) = http::HeaderValue::from_str(&seconds.to_string()) {
        response
            .headers_mut()
            .insert(http::header::RETRY_AFTER, value);
    }
    response
}

/// The `Origin` policy in force, as the startup line prints it.
fn origin_policy(allowed: &[String]) -> String {
    if allowed.is_empty() {
        "every browser Origin refused (none listed)".to_owned()
    } else {
        format!("only {} served", allowed.join(", "))
    }
}

/// A rate of at least one.
///
/// Zero would mean "serve nothing", which nobody configures on purpose and
/// which `governor` cannot express anyway.
fn positive(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}

/// Resolve when the process is asked to stop.
///
/// `SIGTERM` as well as `SIGINT`, because an orchestrator sends the first and
/// a terminal sends the second — a server that only handled Ctrl-C would be
/// killed hard by every rolling deploy.
async fn shutdown_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(e) => {
                tracing::warn!(error = %e, "cannot listen for SIGTERM; Ctrl-C only");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => tracing::info!(signal = "SIGINT", "stopping"),
        () = terminate => tracing::info!(signal = "SIGTERM", "stopping"),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_zero_rate_becomes_one_rather_than_nothing() {
        assert_eq!(positive(0), NonZeroU32::MIN);
        assert_eq!(positive(7).get(), 7);
    }

    #[test]
    fn the_startup_line_says_which_origins_are_served() {
        assert_eq!(
            origin_policy(&[]),
            "every browser Origin refused (none listed)"
        );
        assert_eq!(
            origin_policy(&[
                "https://a.example".to_owned(),
                "https://b.example".to_owned()
            ]),
            "only https://a.example, https://b.example served"
        );
    }

    #[test]
    fn the_unauthorized_response_carries_a_challenge() {
        // Without `WWW-Authenticate` a client cannot tell that a credential is
        // what is wanted, and the specification asks for it.
        let response = unauthorized();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response
                .headers()
                .get(http::header::WWW_AUTHENTICATE)
                .and_then(|v| v.to_str().ok()),
            Some(r#"Bearer realm="mcp""#)
        );
    }

    #[test]
    fn the_rate_limited_response_says_when_to_return() {
        let response = retry_after(3);
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            response
                .headers()
                .get(http::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok()),
            Some("3")
        );
    }

    #[test]
    fn every_response_this_module_builds_is_json() {
        for response in [
            unauthorized(),
            retry_after(1),
            json(StatusCode::NOT_FOUND, "{}"),
        ] {
            assert_eq!(
                response
                    .headers()
                    .get(http::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok()),
                Some("application/json")
            );
        }
    }

    #[test]
    fn the_endpoint_paths_are_the_conventional_ones() {
        // Clients and orchestrators both guess these; inventing our own would
        // be a thing every deployment has to be told.
        assert_eq!(MCP_PATH, "/mcp");
        assert_eq!(HEALTH_PATH, "/healthz");
        assert_eq!(READY_PATH, "/readyz");
    }
}

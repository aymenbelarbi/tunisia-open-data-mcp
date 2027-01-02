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
//!   listed is refused with `403`, so with none listed every page on another site
//!   is. The one `Origin` served without being listed is this server's own
//!   loopback address, which the edge recognises before rmcp is asked (see
//!   `origin` and ADR-0019). The edge refuses the same values itself, ahead of the
//!   token (see the guard order below); rmcp's check still runs behind it.
//! - **Statelessness.** Per SEP-2567, `2026-07-28` requests are always served
//!   without a session. Clients of earlier revisions get one from `initialize`; rmcp runs
//!   it, and `sessions` decides how many there are, whose each is and how long it lasts.
//!
//! What is added here is what rmcp cannot know: who is allowed to call, how
//! fast anyone may call, and whether the process is alive. rmcp writes several of its
//! refusals as plain text; they leave this edge as JSON-RPC errors (`answers`) that name the
//! request they answer (`request_id`).
//!
//! # Guard order: `Origin`, then authenticate, then rate limit
//!
//! 1. More than one `Origin`: `403`.
//! 2. An `Origin` that is not allowed, unless it is this server's own loopback address:
//!    `403`. The transport specification requires this status for an invalid `Origin`,
//!    so it is not left to the token check to answer first (#527). It costs no rate
//!    limit and says nothing a listed origin could not find out.
//! 3. The bearer token: `401`, or `400` for a header that holds none and `403` for one
//!    without a required scope. Then the rate limit: `429`.
//! 4. More than one `Host`: `400`.
//! 5. An `MCP-Protocol-Version` this server does not serve: `400`, after rmcp's own check
//!    of `Host` (#543). It is `-32020` when the body names another revision and `-32022`
//!    otherwise (#547).
//! 6. rmcp, which checks `Host` and `Origin` itself.
//!
//! Authentication comes before the rate limit, deliberately. The resource being protected is not this
//! process — it is four fragile ministry websites downstream, and only an
//! authenticated request ever reaches them. Rate limiting first would let an
//! unauthenticated flood consume the quota that legitimate clients need, which
//! converts a nuisance into an outage.
//!
//! In OAuth mode the protected resource metadata document is served without a token, after
//! the same `Origin` and `Host` checks.
//!
//! Authentication costs a few constant-time byte comparisons, or one signature check in
//! OAuth mode, so doing it first is affordable. A flood of unauthenticated requests still costs connections;
//! that is a job for the firewall or reverse proxy in front, which is the layer
//! that can actually drop packets.

use std::convert::Infallible;
use std::sync::Arc;

use bytes::Bytes;
use http::{Method, Request, Response, StatusCode};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Empty, Full, Limited};
use hyper::body::Incoming;
use hyper_util::rt::{TokioExecutor, TokioIo};
use hyper_util::server::conn::auto::Builder as ConnectionBuilder;
use hyper_util::server::graceful::GracefulShutdown;
use rmcp::ServerHandler;
use rmcp::model::{ErrorData, ProtocolVersion, RequestId};
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tn_observability::Metrics;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tower_service::Service as _;

use crate::auth::{AuthFailure, Authenticator};
use crate::config::RemoteConfig;
use crate::health::{HealthReport, PortalReporter};
use crate::limits::Limits;
use crate::oauth::ResourceServer;
use crate::origin::OriginRefusal;
use crate::refusals::{Decision, Kind, RefusalLog};
use crate::sessions::{Asking, Refused, Sessions, StreamBody};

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
    /// OAuth mode was asked for and the issuer's keys could not be had, so no token could be
    /// checked.
    #[error("OAuth mode could not start")]
    Oauth(#[from] crate::oauth::KeyFetchError),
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

/// The challenge of the static-token mode.
const STATIC_CHALLENGE: &str = r#"Bearer realm="mcp""#;

/// Everything a request needs to be routed.
///
/// Not generic over the factory: `StreamableHttpService` already holds it
/// behind an `Arc<dyn Fn>`, so threading the concrete type through here would
/// buy nothing and infect every signature.
struct Edge<S> {
    server: String,
    authenticator: Authenticator,
    /// OAuth mode, when it is on: it decides instead of `authenticator`, which then holds
    /// no token.
    oauth: Option<Arc<ResourceServer>>,
    /// The `Host` allowlist, which rmcp holds too.
    allowed_hosts: Arc<[String]>,
    limits: Arc<Limits>,
    refusals: Arc<RefusalLog>,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
    mcp: StreamableHttpService<S, Sessions>,
    /// How long a request body may go without a frame arriving.
    slow_client_timeout: std::time::Duration,
    /// How long a request body may take to arrive whole.
    body_timeout: std::time::Duration,
    /// The `Origin` allowlist, which rmcp holds too.
    allowed_origins: Arc<[String]>,
    /// The most of a request body that is read.
    max_body_bytes: usize,
    /// How long a session may serve nothing, which is when a taken slot may come free.
    session_idle: std::time::Duration,
    /// Cancelled when the server begins to stop, before the drain.
    stopping: CancellationToken,
    /// The revisions the server serves.
    supported_versions: Arc<dyn Fn() -> Vec<ProtocolVersion> + Send + Sync>,
    /// Whether `/readyz` shows its full report to anyone. See `RemoteConfig::readyz_detail`.
    readyz_detail: bool,
    /// Whether a request from this server's own loopback address is served without its
    /// origin being listed (ADR-0019). Off when no Host allowlist is in force: the rule
    /// leans on rmcp refusing a `Host` that is not allowed.
    own_origin_served: bool,
}

/// Derived `Clone` would demand `S: Clone`, which no server type needs to be —
/// every field here is cheap to clone on its own.
impl<S> Clone for Edge<S> {
    fn clone(&self) -> Self {
        Self {
            server: self.server.clone(),
            authenticator: self.authenticator.clone(),
            oauth: self.oauth.clone(),
            allowed_hosts: Arc::clone(&self.allowed_hosts),
            limits: Arc::clone(&self.limits),
            refusals: Arc::clone(&self.refusals),
            metrics: Arc::clone(&self.metrics),
            portals: self.portals.clone(),
            mcp: self.mcp.clone(),
            slow_client_timeout: self.slow_client_timeout,
            body_timeout: self.body_timeout,
            allowed_origins: Arc::clone(&self.allowed_origins),
            max_body_bytes: self.max_body_bytes,
            session_idle: self.session_idle,
            stopping: self.stopping.clone(),
            supported_versions: Arc::clone(&self.supported_versions),
            readyz_detail: self.readyz_detail,
            own_origin_served: self.own_origin_served,
        }
    }
}

impl<S> Edge<S> {
    /// The authentication mode, for a log field and the readiness body.
    fn mode(&self) -> &'static str {
        if self.oauth.is_some() {
            "oauth"
        } else {
            self.authenticator.mode()
        }
    }

    /// Check the request's credential, and name the caller it belongs to. The query string
    /// is never read: a token there is no credential.
    async fn authenticate(&self, headers: &http::HeaderMap) -> Result<Arc<str>, AuthFailure> {
        let header = crate::auth::authorization(headers)?;
        match &self.oauth {
            Some(oauth) => oauth.check(crate::auth::bearer_token(header)?).await,
            None => self.authenticator.check(Some(header)),
        }
    }

    /// The `WWW-Authenticate` value for a refusal.
    fn challenge(&self, failure: AuthFailure) -> String {
        if let Some(oauth) = &self.oauth {
            return oauth.challenge(failure);
        }
        failure.error_code().map_or_else(
            || STATIC_CHALLENGE.to_owned(),
            |error| format!("{STATIC_CHALLENGE}, error=\"{error}\""),
        )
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
    serve_until(
        listener,
        name,
        config,
        metrics,
        portals,
        factory,
        shutdown_signal(),
    )
    .await
}

/// As [`serve_on`], stopping when `shutdown` resolves instead of on `SIGINT` or `SIGTERM`.
///
/// The seam the drain tests use (#299): a test cannot send the test process a signal, and
/// a drain that no test drives is a drain nobody notices breaking. Shutdown first waits
/// for the open connections or `config.drain_timeout`, whichever is first, and cancels
/// rmcp only after that, so a running call is answered; both are asserted in
/// `tests/drain.rs`.
///
/// # Errors
///
/// As [`serve_on`].
pub async fn serve_until<S, F>(
    listener: TcpListener,
    name: &str,
    config: &RemoteConfig,
    metrics: Arc<Metrics>,
    portals: PortalReporter,
    factory: F,
    shutdown: impl std::future::Future<Output = ()> + Send,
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
    // Sessions for revisions before 2026-07-28, whose clients cancel a call with a
    // notification and pick up an answer after a lost connection: both need the server to
    // know which requests are one client's. The 2026-07-28 core is stateless, and rmcp
    // serves its requests without a session whatever this says (ADR-0022).
    http.legacy_session_mode = config.legacy_sessions;
    // A comment line on a quiet stream, so that nothing between here and the client takes
    // it for dead.
    http.sse_keep_alive = Some(SSE_KEEP_ALIVE);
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

    let factory = Arc::new(factory);
    // What rmcp lists for a revision it does not serve is the server's own list, so it is
    // asked of a server built the same way rmcp builds one.
    let supported_versions: Arc<dyn Fn() -> Vec<ProtocolVersion> + Send + Sync> = {
        let factory = Arc::clone(&factory);
        // Every request that names its revision is checked against the list, so it is
        // asked for once.
        let served = std::sync::OnceLock::new();
        Arc::new(move || {
            if let Some(versions) = served.get() {
                return Vec::clone(versions);
            }
            factory().map_or_else(
                |_| ProtocolVersion::KNOWN_VERSIONS.to_vec(),
                |server| {
                    served
                        .get_or_init(|| server.supported_protocol_versions().into_owned())
                        .clone()
                },
            )
        })
    };
    let sessions = Arc::new(Sessions::new(
        config.session_max,
        config.session_idle,
        config.ping_interval,
        config.ping_misses,
        Arc::clone(&metrics),
    ));
    let mcp = StreamableHttpService::new(move || factory(), Arc::clone(&sessions), http);
    let stopping = CancellationToken::new();

    // Before any request is served: a server that could check no token does not start.
    let oauth = match &config.oauth {
        Some(settings) => Some(Arc::new(
            ResourceServer::start(name, settings, Arc::clone(&metrics)).await?,
        )),
        None => None,
    };

    let edge = Edge {
        server: name.to_owned(),
        limits: Arc::new(Limits::new(
            config.requests_per_second,
            config.burst,
            if oauth.is_some() {
                crate::oauth::CALLERS_SIZED_FOR
            } else {
                config.tokens.len()
            },
        )),
        oauth,
        allowed_hosts: config.allowed_hosts.clone().into(),
        authenticator: Authenticator::with_labels(&config.token_entries()),
        refusals: Arc::new(RefusalLog::new()),
        metrics: Arc::clone(&metrics),
        portals,
        mcp,
        slow_client_timeout: config.slow_client_timeout,
        body_timeout: config.body_timeout,
        allowed_origins: config.allowed_origins.clone().into(),
        max_body_bytes: config.max_body_bytes,
        session_idle: config.session_idle,
        stopping: stopping.clone(),
        supported_versions,
        readyz_detail: config.readyz_detail,
        // On only when the Host allowlist names the loopback interface. A server that
        // refuses every loopback `Host` has no loopback address of its own to serve, and
        // against an empty list rmcp checks no `Host` at all.
        own_origin_served: crate::origin::allowlist_names_loopback(&config.allowed_hosts),
    };

    // Tokens read from a file are read again when it changes; those from the environment
    // are not (ADR-0007, #219). Stops with the server.
    if let Some(path) = &config.token_file {
        tokio::spawn(crate::reload::watch(
            edge.authenticator.clone(),
            path.clone(),
            config.token_reload_interval,
            cancellation.clone(),
        ));
    }

    if let Some(oauth) = &edge.oauth {
        tokio::spawn(Arc::clone(oauth).keep_keys_fresh(cancellation.clone()));
    }

    // The listener's own address, not the configured one: they differ whenever
    // port 0 was requested, and logging the configured value would print `:0`.
    let bound = listener.local_addr().unwrap_or(config.bind);

    // The start-up security event is this line: the boot identifier every later event
    // carries first appears here (ADR-0007 item 7).
    tracing::info!(
        event = "startup",
        boot = tn_observability::boot_id(),
        server = name,
        bind = %bound,
        auth = edge.mode(),
        tokens = edge.authenticator.len(),
        rps = config.requests_per_second,
        endpoint = MCP_PATH,
        // The effective policy, so an operator who forgot the variable sees it here
        // rather than in a browser's console.
        origins = %origin_policy(&config.allowed_origins, edge.own_origin_served),
        "remote mode listening"
    );
    if config.oauth.is_some() && config.tls_at_proxy {
        tracing::info!(
            "TN_MCP_TLS_AT_PROXY=1: the operator states that a proxy ends TLS in front of this \
             listener and that the hop between the two is private"
        );
    }
    if config.is_publicly_bound() {
        // Not an error — plenty of deployments should. Logged because "I did
        // not realise it was reachable" is how this goes wrong.
        tracing::warn!(
            bind = %config.bind,
            "bound beyond loopback; every request is authenticated, but check what can route here"
        );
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
    let mut shutdown = std::pin::pin!(shutdown);
    let mut pause = AcceptPause::new();

    loop {
        let (stream, peer) = tokio::select! {
            accepted = accept_with_pause(|| listener.accept(), &mut pause) => accepted,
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
                    async move { Ok::<_, Infallible>(route(edge, request, peer.ip()).await) }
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
    // Drain first, cancel after. The connections are told to finish (no new request is
    // taken on any of them) and are given the drain window. rmcp's cancellation token is
    // fired only when that wait ends: fired first, as this once did, it aborted a tool call
    // already running — a 500 for the client — so the window drained nothing (#299). A
    // session's own stream would keep the wait going for as long as its client listens, so
    // those end first; the stream of a running call stays until the call is answered.
    stopping.cancel();
    tokio::select! {
        () = graceful.shutdown() => tracing::info!("all connections closed"),
        () = tokio::time::sleep(config.drain_timeout) => {
            tracing::warn!(
                seconds = config.drain_timeout.as_secs(),
                "drain timed out; closing anyway"
            );
        }
    }
    cancellation.cancel();
    sessions.end_all().await;

    metrics.log_snapshot();
    Ok(())
}

/// Route one request.
async fn route<S>(
    mut edge: Edge<S>,
    request: Request<Incoming>,
    peer: std::net::IpAddr,
) -> Response<ServedBody>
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
    // anyway. `TN_MCP_READYZ_DETAIL=1` opens it to everyone.
    match (request.method(), path) {
        (&Method::GET, HEALTH_PATH) => {
            return json(StatusCode::OK, r#"{"status":"ok"}"#);
        }
        (&Method::GET, READY_PATH) => {
            let may_call = edge.authenticate(request.headers()).await.is_ok();
            // Built only for a caller who may see it: the counters and the portal list
            // cost a lock and a read each, and an anonymous probe does not get them.
            if edge.readyz_detail || may_call {
                let report = HealthReport::build(
                    &edge.server,
                    edge.mode(),
                    &edge.metrics,
                    edge.portals.read(),
                );
                return json(StatusCode::OK, &report.to_json());
            }
            return json(StatusCode::OK, r#"{"status":"ok"}"#);
        }
        _ => {}
    }

    let metadata = edge
        .oauth
        .as_ref()
        .filter(|oauth| request.method() == Method::GET && oauth.serves_metadata_at(path))
        .map(Arc::clone);
    if path != MCP_PATH && metadata.is_none() {
        return json(
            StatusCode::NOT_FOUND,
            r#"{"error":"not_found","endpoint":"/mcp"}"#,
        );
    }

    // A request from this server's own loopback address is not a request from another
    // site (ADR-0019).
    let own_origin = edge.own_origin_served
        && crate::origin::is_own_loopback_origin(request.uri(), request.headers());
    // Before the token: an invalid `Origin` is `403` whoever sends it (#527). Such a
    // request costs no rate limit and never reaches rmcp.
    if let Some(refused) =
        crate::origin::refusal(request.headers(), &edge.allowed_origins, own_origin)
    {
        return refuse_origin(&edge, refused, peer);
    }

    // How a client learns which authorization server to ask, so it needs no token.
    if let Some(oauth) = metadata {
        if let Some((status, reason)) =
            crate::origin::host_refusal(request.uri(), request.headers(), &edge.allowed_hosts)
        {
            let error = if status == StatusCode::FORBIDDEN {
                "forbidden"
            } else {
                "bad_request"
            };
            return json(
                status,
                &serde_json::json!({"error": error, "reason": reason}).to_string(),
            );
        }
        return json(StatusCode::OK, oauth.metadata());
    }

    let label = match edge.authenticate(request.headers()).await {
        Ok(label) => label,
        Err(failure) => {
            edge.metrics.record_auth_failure();
            edge.metrics.record_auth_refusal_reason(failure.as_str());
            if let Decision::Log {
                in_window,
                suppressed,
            } = edge
                .refusals
                .observe(Kind::AuthFailure, peer, std::time::Instant::now())
            {
                tracing::warn!(
                    event = "auth_refused",
                    boot = tn_observability::boot_id(),
                    status = failure.status(),
                    reason = failure.as_str(),
                    %peer,
                    refused_from_peer_this_minute = in_window,
                    lines_left_out = suppressed,
                    "request refused"
                );
            }
            return refuse_credential(failure, &edge.challenge(failure));
        }
    };
    // The label, never the token: it says which holder this was.
    tracing::debug!(token = %label, "request authenticated");

    if let Err(denied) = edge.limits.check(&label, &edge.authenticator) {
        let after = denied.retry_after;
        edge.metrics.record_rate_limited();
        if let Decision::Log {
            in_window,
            suppressed,
        } = edge
            .refusals
            .observe(Kind::RateLimited, peer, std::time::Instant::now())
        {
            tracing::warn!(
                event = "rate_limited",
                boot = tn_observability::boot_id(),
                status = 429_u16,
                reason = "over_limit",
                retry_after_seconds = after,
                token = %label,
                bucket = denied.scope.as_str(),
                refused_for_token_total = denied.caller_total,
                %peer,
                refused_to_peer_this_minute = in_window,
                lines_left_out = suppressed,
                "rate limited"
            );
        }
        return retry_after(after);
    }

    // The body is timed from here: headers arrived in time, which is all hyper checks,
    // and a client that then sends nothing held its connection for ever (M10 review).
    // The body also has a total deadline, so a client sending a byte just inside the idle
    // limit cannot hold its connection for the whole of a large body (#297).
    let limit = edge.slow_client_timeout;
    let total = edge.body_timeout;
    // rmcp refuses every `Origin` that is not listed, so the header of the server's own
    // loopback address comes off this one request before rmcp reads it. `Host` stays, and
    // rmcp still checks it against the allowlist: a rebinding request is refused there.
    let mut request = request;
    let response = if let Some(repeated) = crate::origin::repeated(request.headers()) {
        // rmcp reads the first `Host` and no other, so a second one would pass unread.
        // Such a request is answered here and never reaches it. A second `Origin` was
        // refused above.
        tracing::debug!(%peer, ?repeated, "request with a header sent more than once");
        json(
            StatusCode::BAD_REQUEST,
            r#"{"error":"bad_request","reason":"more than one Host header"}"#,
        )
    } else if let Some(requested) = unserved_version(&edge, request.headers()) {
        refuse_version(&mut edge, request, own_origin, requested).await
    } else {
        if own_origin {
            request.headers_mut().remove(http::header::ORIGIN);
            tracing::debug!(%peer, "request from this server's own loopback address");
        }
        let asking = Asking::new(Arc::clone(&label));
        let posted = request.method() == Method::POST;
        let (parts, body) = request.into_parts();
        let body = crate::slow::TimedBody::new(body, limit, total);
        let (body, reading) = crate::request_id::watch(body, edge.max_body_bytes);
        let handling = edge.mcp.call(Request::from_parts(parts, body));
        let answer = asking
            .during(handling)
            .await
            .unwrap_or_else(|never| match never {});
        // For a refusal that names its request. A `GET` or a `DELETE` has no request body.
        let id = || async { if posted { reading.id().await } else { None } };
        let answer = if let Some(refused) = asking.refused() {
            refuse_session(&edge, refused, id().await, &label, peer)
        } else if let Some(stream) = asking.take_stream() {
            let stopping = edge.stopping.clone();
            answer.map(|body| StreamBody::new(body, stream, stopping).boxed())
        } else if asking.opened_session() {
            answer.map(|body| {
                body.map_frame(|frame| {
                    frame.map_data(|event| {
                        crate::events::name_first_event(event, crate::events::INITIALIZE_EVENT)
                    })
                })
                .boxed()
            })
        } else {
            answer
        };
        crate::answers::as_json_rpc(answer, id(), || (edge.supported_versions)()).await
    };
    // The one event for a request that got past authentication and the rate limit: who,
    // from where, and how it was answered. Never the tool, its arguments or a target:
    // the tool-call line says which tool, and nothing here can be linked to a portal
    // payload. Refusals above carry the same field names.
    tracing::info!(
        event = "request",
        boot = tn_observability::boot_id(),
        token = %label,
        %peer,
        status = response.status().as_u16(),
        reason = "authenticated",
        "security event"
    );
    response
}

/// How often a quiet event stream carries a comment line.
const SSE_KEEP_ALIVE: std::time::Duration = std::time::Duration::from_secs(15);
/// The longest `Retry-After` for a session slot: a client may end its session at any time.
const LONGEST_SESSION_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// The revision the request's one `MCP-Protocol-Version` header names, if this server does
/// not serve it. A repeated header and one that is not text name no revision; rmcp refuses
/// both.
fn unserved_version<S>(edge: &Edge<S>, headers: &http::HeaderMap) -> Option<ProtocolVersion> {
    let mut named = headers.get_all("mcp-protocol-version").iter();
    let (Some(only), None) = (named.next(), named.next()) else {
        return None;
    };
    let only = only.to_str().ok()?;
    if (edge.supported_versions)()
        .iter()
        .any(|served| served.as_str() == only)
    {
        return None;
    }
    serde_json::from_value(only.into()).ok()
}

/// `400` for a request whose header names the revision `requested`, which this server does
/// not serve, whatever its method (#543). rmcp negotiates an `initialize` without reading the
/// header in some of its modes. A body that names another revision makes it a mismatch, which
/// is judged before whether either is served (#547); rmcp does the same for a header that
/// names a served one.
async fn refuse_version<S>(
    edge: &mut Edge<S>,
    request: Request<Incoming>,
    own_origin: bool,
    requested: ProtocolVersion,
) -> Response<ServedBody>
where
    S: ServerHandler + Send + 'static,
{
    let (parts, body) = request.into_parts();
    // A `Host` that is not allowed is refused before anything is said about revisions.
    // rmcp owns that check and makes it before it looks at the method, so it is asked with
    // a method it never serves: `405` means the `Host` was allowed.
    let mut probe = Request::new(Empty::<Bytes>::new());
    *probe.method_mut() = Method::PUT;
    *probe.uri_mut() = parts.uri;
    *probe.headers_mut() = parts.headers;
    if own_origin {
        probe.headers_mut().remove(http::header::ORIGIN);
    }
    let verdict = edge
        .mcp
        .call(probe)
        .await
        .unwrap_or_else(|never| match never {});
    if verdict.status() != StatusCode::METHOD_NOT_ALLOWED {
        let unread = std::future::ready(None);
        return crate::answers::as_json_rpc(verdict, unread, || (edge.supported_versions)()).await;
    }
    // For the revision it names, and for its id: a client drops an error that names no request.
    // rmcp reads a body of a `POST` only.
    let body = if parts.method == Method::POST {
        let body = crate::slow::TimedBody::new(body, edge.slow_client_timeout, edge.body_timeout);
        Limited::new(body, edge.max_body_bytes)
            .collect()
            .await
            .map(http_body_util::Collected::to_bytes)
            .unwrap_or_default()
    } else {
        Bytes::new()
    };
    let mismatch = crate::answers::version_in(&body).is_some_and(|named| named != requested);
    let error = if mismatch {
        ErrorData::header_mismatch(
            "MCP-Protocol-Version header does not match the revision the request's body names",
            None,
        )
    } else {
        ErrorData::unsupported_protocol_version(requested, &(edge.supported_versions)())
    };
    crate::answers::error_response_to(crate::answers::id_in(&body), StatusCode::BAD_REQUEST, error)
}

/// The answer to the request `id`, which got no session: `503` when every slot is taken, `404` when
/// the session is not one this caller can use. The `404` says the same for a session that
/// never was, one that ended and one that is another caller's.
fn refuse_session<S>(
    edge: &Edge<S>,
    refused: Refused,
    id: Option<RequestId>,
    label: &str,
    peer: std::net::IpAddr,
) -> Response<ServedBody> {
    let (kind, status, reason) = match refused {
        Refused::Full => (
            Some(Kind::SessionsFull),
            StatusCode::SERVICE_UNAVAILABLE,
            "every_slot_taken",
        ),
        Refused::Foreign => {
            edge.metrics.record_session_refused_credential();
            (
                Some(Kind::SessionCredential),
                StatusCode::NOT_FOUND,
                "another_credential",
            )
        }
        Refused::Gone => (None, StatusCode::NOT_FOUND, "ended"),
    };
    if let Some(kind) = kind
        && let Decision::Log {
            in_window,
            suppressed,
        } = edge.refusals.observe(kind, peer, std::time::Instant::now())
    {
        tracing::warn!(
            event = "session_refused",
            boot = tn_observability::boot_id(),
            status = status.as_u16(),
            reason,
            token = %label,
            %peer,
            refused_from_peer_this_minute = in_window,
            lines_left_out = suppressed,
            "session refused"
        );
    }
    if refused != Refused::Full {
        return crate::answers::error_response_to(
            id,
            status,
            ErrorData::invalid_request("Not Found: Session not found", None),
        );
    }
    let mut response = crate::answers::error_response_to(
        id,
        status,
        ErrorData::internal_error(
            "Every session slot is taken (TN_MCP_SESSION_MAX); try again later, or use \
             revision 2026-07-28, which needs no session",
            None,
        ),
    );
    let wait = edge.session_idle.min(LONGEST_SESSION_WAIT).as_secs().max(1);
    response
        .headers_mut()
        .insert(http::header::RETRY_AFTER, http::HeaderValue::from(wait));
    response
}

/// `403` for a request whose `Origin` is refused: counted, and logged as the other
/// refusals are. The header's value is the caller's text and is not logged.
fn refuse_origin<S>(
    edge: &Edge<S>,
    refused: OriginRefusal,
    peer: std::net::IpAddr,
) -> Response<ServedBody> {
    edge.metrics.record_origin_refused();
    if let Decision::Log {
        in_window,
        suppressed,
    } = edge
        .refusals
        .observe(Kind::OriginRefused, peer, std::time::Instant::now())
    {
        tracing::warn!(
            event = "origin_refused",
            boot = tn_observability::boot_id(),
            status = 403_u16,
            reason = refused.as_str(),
            %peer,
            refused_from_peer_this_minute = in_window,
            lines_left_out = suppressed,
            "origin refused"
        );
    }
    let message = match refused {
        OriginRefusal::Repeated => {
            return json(
                StatusCode::FORBIDDEN,
                r#"{"error":"forbidden","reason":"more than one Origin header"}"#,
            );
        }
        OriginRefusal::Malformed => "Forbidden: Invalid Origin header",
        OriginRefusal::NotAllowed => "Forbidden: Origin header is not allowed",
    };
    crate::answers::error_response(
        StatusCode::FORBIDDEN,
        ErrorData::invalid_request(message, None),
    )
}

/// How long to wait after the first failed accept, doubling to [`ACCEPT_PAUSE_MAX`].
const ACCEPT_PAUSE_MIN: std::time::Duration = std::time::Duration::from_millis(50);
/// The longest wait between two accepts that keep failing.
const ACCEPT_PAUSE_MAX: std::time::Duration = std::time::Duration::from_secs(1);
/// One failed accept in this many is logged once the first has been (#298).
const ACCEPT_LOG_EVERY: u32 = 20;

/// The pause after failed accepts. An error such as descriptor exhaustion repeats for as
/// long as the cause does; retrying at once spun a core and filled the log (#298). The
/// pause starts short, so one client's reset costs next to nothing, and grows to a second.
#[derive(Debug, Default)]
pub struct AcceptPause {
    failures: u32,
}

impl AcceptPause {
    /// No failure yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { failures: 0 }
    }

    /// An accept succeeded: the next failure starts from the short pause again.
    fn reset(&mut self) {
        self.failures = 0;
    }

    /// Count one failure; the pause to take, and whether to log it (the first, then one in
    /// [`ACCEPT_LOG_EVERY`]).
    fn failed(&mut self) -> (std::time::Duration, bool) {
        self.failures = self.failures.saturating_add(1);
        let doublings = self.failures.saturating_sub(1).min(8);
        let pause = ACCEPT_PAUSE_MIN
            .saturating_mul(1_u32 << doublings)
            .min(ACCEPT_PAUSE_MAX);
        let log = self.failures == 1 || self.failures.is_multiple_of(ACCEPT_LOG_EVERY);
        (pause, log)
    }
}

/// `accept` until it yields, pausing after each failure. Cancel-safe: the pause is an
/// ordinary await, so a shutdown signal ends it.
pub async fn accept_with_pause<T, Fut>(
    mut accept: impl FnMut() -> Fut,
    pause: &mut AcceptPause,
) -> T
where
    Fut: std::future::Future<Output = std::io::Result<T>>,
{
    loop {
        match accept().await {
            Ok(accepted) => {
                pause.reset();
                return accepted;
            }
            Err(e) => {
                // A failed accept is usually one client, not the listener; a repeating one
                // is the listener's trouble, and gets a pause.
                let (wait, log) = pause.failed();
                if log {
                    tracing::warn!(
                        error = %e,
                        consecutive_failures = pause.failures,
                        pause_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX),
                        "accept failed; pausing before the next try"
                    );
                }
                tokio::time::sleep(wait).await;
            }
        }
    }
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

/// The answer to a refused credential: its status, with the challenge the specification
/// expects. A missing credential and a wrong one have the same body.
fn refuse_credential(failure: AuthFailure, challenge: &str) -> Response<ServedBody> {
    let (status, body) = match failure {
        AuthFailure::Malformed => (
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_request","detail":"The Authorization header must be sent once, as Bearer and one token"}"#,
        ),
        AuthFailure::InsufficientScope => (
            StatusCode::FORBIDDEN,
            r#"{"error":"insufficient_scope","detail":"The token does not hold a required scope"}"#,
        ),
        AuthFailure::Missing | AuthFailure::Rejected | AuthFailure::Token(_) => (
            StatusCode::UNAUTHORIZED,
            r#"{"error":"unauthorized","detail":"Bearer token required"}"#,
        ),
    };
    let mut response = json(status, body);
    if let Ok(challenge) = http::HeaderValue::from_str(challenge) {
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
///
/// `own_served` says whether this server's own loopback address is served without being
/// listed (ADR-0019); it is the one origin an operator never has to name.
fn origin_policy(allowed: &[String], own_served: bool) -> String {
    let listed = if allowed.is_empty() {
        "no browser Origin listed".to_owned()
    } else {
        format!("{} listed", allowed.join(", "))
    };
    if own_served {
        format!("{listed}; this server's own loopback address served, every other Origin refused")
    } else {
        format!("{listed}; every other Origin refused")
    }
}

/// Resolve when the process is asked to stop.
///
/// `SIGTERM` as well as `SIGINT`, because an orchestrator sends the first and
/// a terminal sends the second — a server that only handled Ctrl-C would be
/// killed hard by every rolling deploy.
pub async fn shutdown_signal() {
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

    /// #298: a listener that fails for good is retried with a growing pause, not in a
    /// loop: in ten seconds it is asked about a dozen times, not thousands.
    #[tokio::test(start_paused = true)]
    async fn an_accept_that_keeps_failing_is_retried_with_a_pause() {
        let attempts = std::cell::Cell::new(0_u32);
        let mut pause = AcceptPause::new();
        let outcome = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            accept_with_pause(
                || {
                    attempts.set(attempts.get() + 1);
                    std::future::ready(Err::<(), _>(std::io::Error::other("too many open files")))
                },
                &mut pause,
            ),
        )
        .await;
        assert!(outcome.is_err(), "it never yields");
        assert!(
            (5..=20).contains(&attempts.get()),
            "{} attempts in ten seconds",
            attempts.get()
        );
    }

    /// A success ends the run of failures: the next one pauses briefly again.
    #[tokio::test(start_paused = true)]
    async fn a_successful_accept_resets_the_pause() {
        let calls = std::cell::Cell::new(0_u32);
        let mut pause = AcceptPause::new();
        let got = accept_with_pause(
            || {
                calls.set(calls.get() + 1);
                std::future::ready(if calls.get() < 4 {
                    Err(std::io::Error::other("reset"))
                } else {
                    Ok(calls.get())
                })
            },
            &mut pause,
        )
        .await;
        assert_eq!(got, 4);
        assert_eq!(pause.failed().0, ACCEPT_PAUSE_MIN);
    }

    /// The log line for a repeating failure is sampled: the first, then one in twenty.
    #[test]
    fn a_repeating_accept_failure_is_logged_sparingly() {
        let mut pause = AcceptPause::new();
        let logged = (0..100).filter(|_| pause.failed().1).count();
        assert_eq!(logged, 1 + 100 / ACCEPT_LOG_EVERY as usize);
        let (longest, _) = pause.failed();
        assert_eq!(longest, ACCEPT_PAUSE_MAX);
    }

    #[test]
    fn the_startup_line_says_which_origins_are_served() {
        assert_eq!(
            origin_policy(&[], true),
            "no browser Origin listed; this server's own loopback address served, \
             every other Origin refused"
        );
        assert_eq!(
            origin_policy(
                &[
                    "https://a.example".to_owned(),
                    "https://b.example".to_owned()
                ],
                true
            ),
            "https://a.example, https://b.example listed; this server's own loopback \
             address served, every other Origin refused"
        );
        // With no Host allowlist in force the own-address rule is off, and the line says so
        // by leaving it out.
        assert_eq!(
            origin_policy(&[], false),
            "no browser Origin listed; every other Origin refused"
        );
    }

    #[test]
    fn the_unauthorized_response_carries_a_challenge() {
        // Without `WWW-Authenticate` a client cannot tell that a credential is
        // what is wanted, and the specification asks for it.
        let response = refuse_credential(AuthFailure::Missing, STATIC_CHALLENGE);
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
            refuse_credential(AuthFailure::Missing, STATIC_CHALLENGE),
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

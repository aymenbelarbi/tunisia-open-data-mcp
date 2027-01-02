//! Answers the programs that ask.
//!
//! Two addresses: `POST /fetch`, which reads a page of a site, and `GET /healthz`, which says
//! that the service runs and asks no site.
//!
//! A request passes these checks in order, and the first that fails answers it. No site has
//! been asked by then.
//!
//! 1. The bearer token is one of the relay's.
//! 2. The method is POST.
//! 3. The token has not used up its requests, nor have all tokens together.
//! 4. The body is a [`RelayRequest`](tn_http::relay::RelayRequest) of at most 256 KiB, and
//!    arrives within ten seconds.
//! 5. Its address is on a site of the list, and the site's robots rules leave it open.
//! 6. Fewer than [`MOST_AT_ONCE`] answers are being fetched.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue, RETRY_AFTER, WWW_AUTHENTICATE};
use http::{HeaderName, Method, Request, Response, StatusCode};
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::body::Incoming;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use tn_http::Fetched;
use tn_http::relay::{
    FETCH_PATH, IN_THE_CLEAR_HEADER, MAX_REQUEST_BYTES, PROTOCOL, PROTOCOL_HEADER, REFUSAL_HEADER,
    Refusal, STATUS_HEADER, origin_headers,
};
use tn_mcp_remote::Authenticator;
use tn_mcp_remote::limits::Limits;
use tn_mcp_remote::serve::{AcceptPause, accept_with_pause};
use tn_mcp_remote::slow::WriteDeadline;
use tn_mcp_remote::tokens::TokenEntry;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::sites::{Sites, read_request};

/// The address that says the service runs.
pub const HEALTH_PATH: &str = "/healthz";

/// How many answers are fetched at once. Each is held whole until it is handed on, and may be
/// 32 MiB, so this bounds the memory as well as the load.
pub const MOST_AT_ONCE: usize = 8;

/// How many connections are open at once.
const MOST_CONNECTIONS: usize = 64;

/// How many times its requests a second a token may send at once after a quiet moment.
const BURST_SECONDS: u32 = 15;

/// How long a caller may take to send its request, or to take any part of the answer.
const SLOW_CALLER: Duration = Duration::from_secs(10);

/// How long requests being answered are waited for when the service stops.
const LONGEST_DRAIN: Duration = Duration::from_secs(60);

/// How many seconds a caller is told to wait when every place is taken.
const BUSY_RETRY_SECONDS: u64 = 2;

/// What every connection shares.
#[derive(Debug, Clone)]
pub struct Service(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    sites: Sites,
    callers: Authenticator,
    limits: Limits,
    places: Semaphore,
}

/// An answer, and what the log says of it.
struct Answered {
    response: Response<Full<Bytes>>,
    /// The token's label, once it is known.
    caller: Option<Arc<str>>,
    /// The site, once it is known to be one of the list. A host off the list is the caller's
    /// text and is not logged.
    site: Option<String>,
    bytes: usize,
}

impl Service {
    /// A relay to `sites` for the holders of `tokens`, each with `requests_per_second`.
    #[must_use]
    pub fn new(sites: Sites, tokens: &[TokenEntry], requests_per_second: u32) -> Self {
        Self(Arc::new(Shared {
            sites,
            callers: Authenticator::with_labels(tokens),
            limits: Limits::new(
                requests_per_second,
                requests_per_second.saturating_mul(BURST_SECONDS),
                tokens.len(),
            ),
            places: Semaphore::new(MOST_AT_ONCE),
        }))
    }

    /// The tokens, for the watcher of their file.
    #[must_use]
    pub fn callers(&self) -> Authenticator {
        self.0.callers.clone()
    }

    /// Answer one request and log it.
    pub async fn answer<B>(&self, request: Request<B>) -> Response<Full<Bytes>>
    where
        B: hyper::body::Body<Data = Bytes> + Send,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        if request.uri().path() == HEALTH_PATH && request.method() == Method::GET {
            return plain(StatusCode::OK, r#"{"status":"ok"}"#);
        }
        if request.uri().path().strip_prefix('/') != Some(FETCH_PATH) {
            return plain(StatusCode::NOT_FOUND, r#"{"error":"not_found"}"#);
        }
        let began = Instant::now();
        let answered = self.fetch(request).await;
        let header = |name: &str| {
            answered
                .response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
        };
        tracing::info!(
            caller = answered.caller.as_deref().unwrap_or("-"),
            site = answered.site.as_deref().unwrap_or("-"),
            answer = header(REFUSAL_HEADER).or_else(|| header(STATUS_HEADER)),
            bytes = answered.bytes,
            duration_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
            "asked"
        );
        answered.response
    }

    async fn fetch<B>(&self, request: Request<B>) -> Answered
    where
        B: hyper::body::Body<Data = Bytes> + Send,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let mut caller = None;
        let mut site = None;
        let outcome = self.read(request, &mut caller, &mut site).await;
        let (response, bytes) = match outcome {
            Ok(fetched) => {
                let bytes = fetched.body.len();
                (hand_on(fetched), bytes)
            }
            Err((refusal, retry_after)) => (refuse(refusal, retry_after), 0),
        };
        Answered {
            response,
            caller,
            site,
            bytes,
        }
    }

    async fn read<B>(
        &self,
        request: Request<B>,
        caller: &mut Option<Arc<str>>,
        site: &mut Option<String>,
    ) -> Result<Fetched, (Refusal, Option<u64>)>
    where
        B: hyper::body::Body<Data = Bytes> + Send,
        B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    {
        let shared = &self.0;
        let token = request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok());
        let label = shared
            .callers
            .check(token)
            .map_err(|_| (Refusal::Unauthorised, None))?;
        *caller = Some(Arc::clone(&label));
        if request.method() != Method::POST {
            return Err((Refusal::BadRequest, None));
        }
        shared
            .limits
            .check(&label, &shared.callers)
            .map_err(|refused| (Refusal::TooManyRequests, Some(refused.retry_after)))?;

        let body = tokio::time::timeout(
            SLOW_CALLER,
            Limited::new(request.into_body(), MAX_REQUEST_BYTES).collect(),
        )
        .await;
        let Ok(Ok(body)) = body else {
            return Err((Refusal::BadRequest, None));
        };
        let (asked, url) = read_request(&body.to_bytes()).map_err(|refusal| (refusal, None))?;
        let (host, place) = shared
            .sites
            .admit(&url)
            .map_err(|refusal| (refusal, None))?;
        *site = Some(host.to_owned());

        let _place = shared
            .places
            .try_acquire()
            .map_err(|_| (Refusal::TooManyRequests, Some(BUSY_RETRY_SECONDS)))?;
        place.read(&asked).await.map_err(|refusal| {
            let wait = (refusal == Refusal::TooManyRequests).then_some(BUSY_RETRY_SECONDS);
            (refusal, wait)
        })
    }
}

/// The site's answer, with its status and headers under the relay's names.
fn hand_on(fetched: Fetched) -> Response<Full<Bytes>> {
    let headers = origin_headers(&fetched.headers);
    let mut response = Response::new(Full::new(Bytes::from(fetched.body)));
    let sent = response.headers_mut();
    sent.extend(headers);
    sent.insert(
        HeaderName::from_static(STATUS_HEADER),
        HeaderValue::from(fetched.status),
    );
    if fetched.in_the_clear {
        sent.insert(
            HeaderName::from_static(IN_THE_CLEAR_HEADER),
            HeaderValue::from_static("1"),
        );
    }
    sent.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    under_the_protocol(response)
}

fn refuse(refusal: Refusal, retry_after: Option<u64>) -> Response<Full<Bytes>> {
    let status = StatusCode::from_u16(refusal.status()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut response = plain(
        status,
        &serde_json::json!({ "error": refusal.code() }).to_string(),
    );
    let sent = response.headers_mut();
    sent.insert(
        HeaderName::from_static(REFUSAL_HEADER),
        HeaderValue::from_static(refusal.code()),
    );
    if let Some(seconds) = retry_after {
        sent.insert(RETRY_AFTER, HeaderValue::from(seconds));
    }
    if refusal == Refusal::Unauthorised {
        sent.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    under_the_protocol(response)
}

fn plain(status: StatusCode, body: &str) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(body.to_owned())));
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

fn under_the_protocol(mut response: Response<Full<Bytes>>) -> Response<Full<Bytes>> {
    let sent = response.headers_mut();
    sent.insert(
        HeaderName::from_static(PROTOCOL_HEADER),
        HeaderValue::from_static(PROTOCOL),
    );
    // Nothing on the way may keep an answer and give it to another caller.
    sent.insert(
        http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    response
}

/// Answer callers on `listener` until `stop` resolves, then finish what was begun.
pub async fn serve_until(
    listener: TcpListener,
    service: Service,
    stop: impl std::future::Future<Output = ()> + Send,
) {
    let mut builder = hyper::server::conn::http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(SLOW_CALLER);
    let open = Arc::new(Semaphore::new(MOST_CONNECTIONS));
    let graceful = GracefulShutdown::new();
    let mut pause = AcceptPause::new();
    let mut stop = std::pin::pin!(stop);
    loop {
        let (stream, _) = tokio::select! {
            accepted = accept_with_pause(|| listener.accept(), &mut pause) => accepted,
            () = &mut stop => break,
        };
        let Ok(permit) = Arc::clone(&open).try_acquire_owned() else {
            tracing::warn!(
                limit = MOST_CONNECTIONS,
                "every connection is taken; closing a new one"
            );
            continue;
        };
        let service = service.clone();
        let connection = builder.serve_connection(
            TokioIo::new(WriteDeadline::new(stream, SLOW_CALLER)),
            hyper::service::service_fn(move |request: Request<Incoming>| {
                let service = service.clone();
                async move { Ok::<_, Infallible>(service.answer(request).await) }
            }),
        );
        let connection = graceful.watch(connection);
        tokio::spawn(async move {
            let _permit = permit;
            if let Err(error) = connection.await {
                tracing::debug!(%error, "connection ended");
            }
        });
    }
    drop(listener);
    tokio::select! {
        () = graceful.shutdown() => {}
        () = tokio::time::sleep(LONGEST_DRAIN) => {
            tracing::warn!("requests were still being answered when the service stopped");
        }
    }
}

//! HTTP sessions for clients of revisions before `2026-07-28` (#542, ADR-0022).
//!
//! The SDK runs a session: its worker, its streams, the replay after a dropped connection.
//! [`Sessions`] stands between the SDK and that, and decides what the SDK cannot know:
//!
//! - **How many.** A session holds one of a fixed number of slots, taken before the session
//!   exists and given back when its record goes. The SDK creates every session through
//!   [`SessionManager::create_session`], so there is no way round it.
//! - **Whose.** A session belongs to the caller that opened it: the label its credential is
//!   known by, the same identity the per-caller limits use. To any other caller the session
//!   does not exist. The SDK asks [`SessionManager::has_session`] about every request that
//!   names one, whatever its method.
//! - **How long.** A session that serves nothing for the idle time is ended. Serving means a
//!   request arrived, a call is running, or a client is connected to a stream. The SDK's own
//!   timer does not count a running call whose client has gone, and would stop it. So is one
//!   whose client leaves too many pings in a row unanswered, whatever it serves.
//!
//! It also sends each client a `ping` now and then on the stream it holds open
//! (`session_pings`), and corrects two things in the streams the SDK writes (`events`).
//!
//! The SDK's interface names a session and nothing about the request that asks, so the edge
//! puts the request in [`Asking`] for the time the SDK handles it, and reads back from there
//! why something was refused.

use std::collections::HashMap;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::combinators::BoxBody;
use hyper::body::{Body, Frame, SizeHint};
use rmcp::RoleServer;
use rmcp::model::{
    ClientJsonRpcMessage, ClientNotification, JsonRpcMessage, RequestId, ServerJsonRpcMessage,
};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::transport::streamable_http_server::SessionManager;
use rmcp::transport::streamable_http_server::session::local::{
    LocalSessionManager, LocalSessionManagerError, SessionError, SessionTransport,
};
use rmcp::transport::streamable_http_server::session::{EventStream, SessionId};
use tn_observability::Metrics;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::events::{
    INITIALIZE_EVENT, STANDALONE_START, belongs_to_a_request, is_standalone_event,
    name_first_event, standalone_event,
};
use crate::session_pings::{Pinger, Pings};

/// The longest a request without an answer keeps its session. A tool call ends within ten
/// minutes (`TOOL_DEADLINE` in `tn-mcp-common`); past this one, its answer is not coming.
const LONGEST_REQUEST: Duration = Duration::from_secs(11 * 60);
/// The longest shutdown waits for the sessions to end.
const END_ALL_WITHIN: Duration = Duration::from_secs(1);

tokio::task_local! {
    /// The HTTP request the SDK is handling in this task.
    static ASKING: Arc<Asking>;
}

/// A lock whose holder panicked is still a lock: what is inside is valid after every step.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One HTTP request, as far as sessions are concerned.
#[derive(Debug)]
pub(crate) struct Asking {
    caller: Arc<str>,
    full: AtomicBool,
    foreign: AtomicBool,
    gone: AtomicBool,
    opened: AtomicBool,
    stream: Mutex<Option<Attached>>,
}

/// Why a request got no session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refused {
    /// Every slot is taken.
    Full,
    /// The session belongs to another caller.
    Foreign,
    /// The session ended while the request was on its way to it.
    Gone,
}

/// The stream a request was given.
#[derive(Debug)]
pub(crate) struct Attached {
    listener: Listener,
    /// Whether it is a stream of its own, not the rest of a call's answer.
    standalone: bool,
    /// The id for its first event, if that would have the SDK's `0`.
    first_event: Option<String>,
    pinger: Option<Pinger>,
}

impl Asking {
    /// A request from `caller`.
    pub(crate) fn new(caller: Arc<str>) -> Arc<Self> {
        Arc::new(Self {
            caller,
            full: AtomicBool::new(false),
            foreign: AtomicBool::new(false),
            gone: AtomicBool::new(false),
            opened: AtomicBool::new(false),
            stream: Mutex::new(None),
        })
    }

    /// Run `handling`, the SDK's handling of this request.
    pub(crate) async fn during<F: Future>(self: &Arc<Self>, handling: F) -> F::Output {
        ASKING.scope(Arc::clone(self), handling).await
    }

    /// Why the request got no session, if that is what happened.
    pub(crate) fn refused(&self) -> Option<Refused> {
        [
            (&self.full, Refused::Full),
            (&self.foreign, Refused::Foreign),
            (&self.gone, Refused::Gone),
        ]
        .into_iter()
        .find_map(|(flag, why)| flag.load(Ordering::Acquire).then_some(why))
    }

    /// Whether the request opened a session, so that its answer is the `initialize` stream.
    pub(crate) fn opened_session(&self) -> bool {
        self.opened.load(Ordering::Acquire)
    }

    /// The stream the request was given, once.
    pub(crate) fn take_stream(&self) -> Option<Attached> {
        lock(&self.stream).take()
    }

    fn attach(&self, activity: &Arc<Activity>, standalone: bool, first_event: Option<String>) {
        *lock(&self.stream) = Some(Attached {
            listener: Listener::new(activity),
            standalone,
            first_event,
            pinger: standalone.then(|| Pinger::new(&activity.pings)).flatten(),
        });
    }
}

/// What a session is serving, which is what its idle time is measured from.
#[derive(Debug)]
struct Activity {
    last: Mutex<Instant>,
    unanswered: Mutex<HashMap<RequestId, Instant>>,
    listeners: AtomicUsize,
    /// How many standalone streams were opened, not counting those taken up again.
    standalone_opened: AtomicU64,
    pings: Arc<Pings>,
}

impl Activity {
    fn new(pings: Arc<Pings>) -> Self {
        Self {
            last: Mutex::new(Instant::now()),
            unanswered: Mutex::new(HashMap::new()),
            listeners: AtomicUsize::new(0),
            standalone_opened: AtomicU64::new(0),
            pings,
        }
    }

    /// The id for the first event of a standalone stream that opens now.
    fn next_standalone_event(&self) -> String {
        standalone_event(self.standalone_opened.fetch_add(1, Ordering::AcqRel) + 1)
    }

    fn touch(&self) {
        *lock(&self.last) = Instant::now();
    }

    fn is_serving(&self) -> bool {
        self.listeners.load(Ordering::Acquire) > 0
            || lock(&self.unanswered)
                .values()
                .any(|since| since.elapsed() < LONGEST_REQUEST)
    }

    /// How much longer the session may stay quiet, or `None` when its time is over. While it
    /// serves something this is the whole idle time: what it serves touches it when it ends,
    /// so the next look is never late.
    fn time_left(&self, idle: Duration) -> Option<Duration> {
        if self.is_serving() {
            return Some(idle);
        }
        idle.checked_sub(lock(&self.last).elapsed())
            .filter(|left| !left.is_zero())
    }

    fn received(&self, message: &ClientJsonRpcMessage) {
        match message {
            JsonRpcMessage::Request(request) => {
                lock(&self.unanswered).insert(request.id.clone(), Instant::now());
            }
            JsonRpcMessage::Notification(notification) => {
                if let ClientNotification::CancelledNotification(cancelled) =
                    &notification.notification
                    && let Some(id) = &cancelled.params.request_id
                {
                    lock(&self.unanswered).remove(id);
                }
            }
            JsonRpcMessage::Response(_) | JsonRpcMessage::Error(_) => {}
        }
        self.touch();
    }

    fn answered(&self, id: &RequestId) {
        self.touch();
        lock(&self.unanswered).remove(id);
    }
}

/// A client connected to one of a session's streams, until this is dropped.
#[derive(Debug)]
struct Listener(Arc<Activity>);

impl Listener {
    fn new(activity: &Arc<Activity>) -> Self {
        activity.listeners.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(activity))
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.touch();
        self.0.listeners.fetch_sub(1, Ordering::AcqRel);
    }
}

/// One of the slots, given back when this is dropped.
#[derive(Debug)]
struct Slot {
    _permit: OwnedSemaphorePermit,
    metrics: Arc<Metrics>,
}

impl Slot {
    fn take(slots: &Arc<Semaphore>, metrics: &Arc<Metrics>) -> Option<Self> {
        let permit = Arc::clone(slots).try_acquire_owned().ok()?;
        metrics.session_slot_taken();
        Some(Self {
            _permit: permit,
            metrics: Arc::clone(metrics),
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.metrics.session_slot_freed();
    }
}

/// One session.
#[derive(Debug)]
struct Record {
    caller: Arc<str>,
    activity: Arc<Activity>,
    /// Set when it is being ended. The record stays until the session has gone, so that its
    /// slot is not given away while it still holds memory.
    ending: bool,
    _slot: Slot,
}

/// Why the SDK did not get what it asked of a session.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SessionsError {
    /// Every slot is taken.
    #[error("no session slot is free")]
    Full,
    /// A session was asked for outside a request. The edge never does.
    #[error("a session was asked for outside a request")]
    NoRequest,
    /// The session ended while the request was on its way to it. The SDK's own error for
    /// this holds the session's id, and the SDK logs what it is given.
    #[error("the session has ended")]
    Gone,
    /// The stream of `initialize` was asked for again. The SDK answers with an empty stream
    /// that ends at once, and logs this.
    #[error("nothing follows the answer to `initialize` on its stream")]
    Delivered,
    /// The SDK's own error.
    #[error(transparent)]
    Sdk(LocalSessionManagerError),
}

impl From<LocalSessionManagerError> for SessionsError {
    fn from(error: LocalSessionManagerError) -> Self {
        match error {
            LocalSessionManagerError::SessionNotFound(_)
            | LocalSessionManagerError::SessionError(SessionError::SessionServiceTerminated) => {
                Self::Gone
            }
            other => Self::Sdk(other),
        }
    }
}

/// The sessions of one server. See the module's documentation.
#[derive(Debug)]
pub(crate) struct Sessions {
    sdk: LocalSessionManager,
    records: Mutex<HashMap<SessionId, Record>>,
    slots: Arc<Semaphore>,
    idle: Duration,
    ping_interval: Duration,
    ping_misses: u32,
    metrics: Arc<Metrics>,
}

impl Sessions {
    /// At most `most` sessions at once, each ended after `idle` without serving anything. A
    /// client connected to its stream is sent a ping every `ping_interval`, or none when that
    /// is zero, and its session is ended when `ping_misses` in a row go unanswered, or never
    /// when that is zero.
    pub(crate) fn new(
        most: usize,
        idle: Duration,
        ping_interval: Duration,
        ping_misses: u32,
        metrics: Arc<Metrics>,
    ) -> Self {
        let mut sdk = LocalSessionManager::default();
        // `Tracked` ends an idle session; the SDK's timer would end one whose call is
        // still running for a client that lost its connection.
        sdk.session_config.keep_alive = None;
        Self {
            sdk,
            records: Mutex::new(HashMap::new()),
            slots: Arc::new(Semaphore::new(most.min(Semaphore::MAX_PERMITS))),
            idle,
            ping_interval,
            ping_misses,
            metrics,
        }
    }

    /// The activity of session `id`, if it exists, is not ending, and is the asker's.
    fn known(&self, id: &SessionId) -> Option<Arc<Activity>> {
        let asking = ASKING.try_with(Arc::clone).ok()?;
        let records = lock(&self.records);
        let record = records
            .get(id)
            .filter(|record| !record.ending && !record.activity.pings.have_failed())?;
        if record.caller != asking.caller {
            asking.foreign.store(true, Ordering::Release);
            return None;
        }
        Some(Arc::clone(&record.activity))
    }

    /// [`Self::known`], for a request that was let in to the session: without it the session has
    /// ended since, which is noted for the edge.
    fn still_known(&self, id: &SessionId) -> Result<Arc<Activity>, SessionsError> {
        self.known(id).ok_or_else(|| {
            let _ = ASKING.try_with(|asking| asking.gone.store(true, Ordering::Release));
            SessionsError::Gone
        })
    }

    /// `result`, noting for the edge when the session ended under the request.
    fn noting_gone<T>(result: Result<T, LocalSessionManagerError>) -> Result<T, SessionsError> {
        let result = result.map_err(SessionsError::from);
        if matches!(result, Err(SessionsError::Gone)) {
            let _ = ASKING.try_with(|asking| asking.gone.store(true, Ordering::Release));
        }
        result
    }

    /// End every session, for shutdown.
    pub(crate) async fn end_all(&self) {
        let ids: Vec<SessionId> = lock(&self.records).keys().cloned().collect();
        let ending = async {
            for id in ids {
                let _ = self.close_session(&id).await;
            }
        };
        if tokio::time::timeout(END_ALL_WITHIN, ending).await.is_err() {
            tracing::warn!("some sessions had not ended when the server stopped");
        }
    }
}

// The SDK's trait promises some stream; this returns the SDK's boxed one, because naming the
// stream trait would take a dependency this crate has no other use for.
#[allow(refining_impl_trait)]
impl SessionManager for Sessions {
    type Error = SessionsError;
    type Transport = Tracked<SessionTransport>;

    async fn create_session(&self) -> Result<(SessionId, Self::Transport), Self::Error> {
        let asking = ASKING
            .try_with(Arc::clone)
            .map_err(|_| SessionsError::NoRequest)?;
        let Some(slot) = Slot::take(&self.slots, &self.metrics) else {
            self.metrics.record_session_refused_full();
            asking.full.store(true, Ordering::Release);
            return Err(SessionsError::Full);
        };
        let (id, transport) = self.sdk.create_session().await?;
        // Nothing is awaited from here until the SDK holds the transport, so a client that
        // goes away cannot leave a session behind that nobody ends.
        let activity = Arc::new(Activity::new(Pings::new(
            self.ping_interval,
            self.ping_misses,
            Arc::clone(&asking.caller),
            Arc::clone(&self.metrics),
        )));
        lock(&self.records).insert(
            Arc::clone(&id),
            Record {
                caller: Arc::clone(&asking.caller),
                activity: Arc::clone(&activity),
                ending: false,
                _slot: slot,
            },
        );
        self.metrics.record_session_opened();
        asking.opened.store(true, Ordering::Release);
        let transport = Tracked {
            inner: transport,
            activity,
            idle: self.idle,
            metrics: Arc::clone(&self.metrics),
            ended: false,
        };
        Ok((id, transport))
    }

    async fn initialize_session(
        &self,
        id: &SessionId,
        message: ClientJsonRpcMessage,
    ) -> Result<ServerJsonRpcMessage, Self::Error> {
        Ok(self.sdk.initialize_session(id, message).await?)
    }

    async fn has_session(&self, id: &SessionId) -> Result<bool, Self::Error> {
        let Some(activity) = self.known(id) else {
            return Ok(false);
        };
        activity.touch();
        Ok(self.sdk.has_session(id).await?)
    }

    async fn close_session(&self, id: &SessionId) -> Result<(), Self::Error> {
        // Unknown to every request from here on. The SDK calls this for a `DELETE` and again
        // when the session's own task ends, so if the first is abandoned the second still
        // removes the record.
        if let Some(record) = lock(&self.records).get_mut(id) {
            record.ending = true;
        }
        let closed = self.sdk.close_session(id).await;
        lock(&self.records).remove(id);
        Ok(closed?)
    }

    async fn create_stream(
        &self,
        id: &SessionId,
        message: ClientJsonRpcMessage,
    ) -> Result<EventStream, Self::Error> {
        let stream = Self::noting_gone(self.sdk.create_stream(id, message).await)?;
        Ok(Box::pin(stream))
    }

    async fn accept_message(
        &self,
        id: &SessionId,
        message: ClientJsonRpcMessage,
    ) -> Result<(), Self::Error> {
        Self::noting_gone(self.sdk.accept_message(id, message).await)
    }

    async fn create_standalone_stream(&self, id: &SessionId) -> Result<EventStream, Self::Error> {
        let stream = Self::noting_gone(self.sdk.create_standalone_stream(id).await)?;
        // A standalone stream the edge cannot wrap is not sent: it may hold a late response.
        let activity = self.still_known(id)?;
        let first_event = Some(activity.next_standalone_event());
        let _ = ASKING.try_with(|asking| asking.attach(&activity, true, first_event));
        Ok(Box::pin(stream))
    }

    async fn resume(
        &self,
        id: &SessionId,
        last_event_id: String,
    ) -> Result<EventStream, Self::Error> {
        if last_event_id == INITIALIZE_EVENT {
            return Err(SessionsError::Delivered);
        }
        // One the edge never gave goes on as it is. The SDK cannot read it, and answers with an
        // empty stream that ends at once.
        let opened = self
            .still_known(id)?
            .standalone_opened
            .load(Ordering::Acquire);
        let last_event_id = if is_standalone_event(&last_event_id, opened) {
            STANDALONE_START.to_owned()
        } else {
            last_event_id
        };
        // The SDK's event ids are `<index>` on the standalone stream and `<index>/<request>`
        // on the stream of a call.
        let standalone = !last_event_id.contains('/');
        let stream = Self::noting_gone(self.sdk.resume(id, last_event_id).await)?;
        let activity = self.still_known(id)?;
        let _ = ASKING.try_with(|asking| asking.attach(&activity, standalone, None));
        Ok(Box::pin(stream))
    }
}

/// A session's transport, which notes what the session is serving and reports the end of its
/// input when it has served nothing for the idle time, or its client has answered none of its
/// last pings. The SDK then ends the session.
pub(crate) struct Tracked<T> {
    inner: T,
    activity: Arc<Activity>,
    idle: Duration,
    metrics: Arc<Metrics>,
    ended: bool,
}

impl<T: Transport<RoleServer>> Transport<RoleServer> for Tracked<T> {
    type Error = T::Error;

    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
        let answers = match &item {
            JsonRpcMessage::Response(response) => Some(response.id.clone()),
            JsonRpcMessage::Error(error) => error.id.clone(),
            JsonRpcMessage::Request(_) | JsonRpcMessage::Notification(_) => None,
        };
        let sending = self.inner.send(item);
        let activity = Arc::clone(&self.activity);
        async move {
            let sent = sending.await;
            if let Some(id) = &answers {
                activity.answered(id);
            }
            sent
        }
    }

    // The SDK asks from inside a `select!`, so this future is dropped and made again whenever
    // another branch is ready. The time left is read from the activity each time.
    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        while !self.ended {
            if self.activity.pings.have_failed() {
                self.ended = true;
                break;
            }
            let Some(left) = self.activity.time_left(self.idle) else {
                self.ended = true;
                self.metrics.record_session_ended_idle();
                break;
            };
            tokio::select! {
                message = self.inner.receive() => {
                    if let Some(message) = &message {
                        self.activity.received(message);
                        if self.activity.pings.takes(message) {
                            continue;
                        }
                    }
                    return message;
                }
                () = self.activity.pings.failure() => {}
                () = tokio::time::sleep(left) => {}
            }
        }
        None
    }

    async fn close(&mut self) -> Result<(), Self::Error> {
        self.inner.close().await
    }
}

/// The body of a stream a client is connected to: the session is in use while it exists. A
/// standalone stream also ends when the server begins to stop, because nothing would ever
/// come on it again and it would hold the drain for its whole window. Until then it carries the
/// session's pings, and nothing that belongs to a request: the SDK puts a response there when
/// the call was cancelled as it ended, and nobody is owed that one.
pub(crate) struct StreamBody {
    inner: BoxBody<Bytes, Infallible>,
    stopping: Option<Pin<Box<dyn Future<Output = ()> + Send + Sync>>>,
    pinger: Option<Pinger>,
    standalone: bool,
    first_event: Option<String>,
    /// How many events were left out.
    dropped: u64,
    _listener: Listener,
}

impl StreamBody {
    /// Wrap `inner`, the body of the stream `attached`.
    pub(crate) fn new(
        inner: BoxBody<Bytes, Infallible>,
        attached: Attached,
        stopping: CancellationToken,
    ) -> Self {
        Self {
            inner,
            stopping: attached
                .standalone
                .then(|| Box::pin(stopping.cancelled_owned()) as Pin<Box<_>>),
            pinger: attached.pinger,
            standalone: attached.standalone,
            first_event: attached.first_event,
            dropped: 0,
            _listener: attached.listener,
        }
    }
}

impl Body for StreamBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let this = self.get_mut();
        if let Some(stopping) = &mut this.stopping
            && stopping.as_mut().poll(cx).is_ready()
        {
            // Not polled again once ready.
            this.stopping = None;
            this.pinger = None;
            this.inner = BoxBody::default();
            return Poll::Ready(None);
        }
        // Each frame of the SDK's is whole events, so a ping between two of them is an event
        // of its own.
        let polled = loop {
            let polled = Pin::new(&mut this.inner).poll_frame(cx);
            if this.standalone
                && let Poll::Ready(Some(Ok(frame))) = &polled
                && frame
                    .data_ref()
                    .is_some_and(|event| belongs_to_a_request(event))
            {
                this.dropped += 1;
                tracing::debug!(
                    dropped = this.dropped,
                    "left out of a standalone stream what belongs to a request"
                );
                continue;
            }
            break polled;
        };
        if polled.is_pending()
            && let Some(pinger) = &mut this.pinger
        {
            return pinger.poll(cx).map(|ping| Some(Ok(Frame::data(ping))));
        }
        match &this.first_event {
            Some(id) => polled.map(|next| {
                next.map(|frame| {
                    frame.map(|frame| frame.map_data(|event| name_first_event(event, id)))
                })
            }),
            None => polled,
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use http_body_util::BodyExt as _;

    use super::*;

    const IDLE: Duration = Duration::from_secs(300);

    fn sessions(most: usize) -> (Sessions, Arc<Metrics>) {
        let metrics = Arc::new(Metrics::new());
        let sessions = Sessions::new(most, IDLE, Duration::ZERO, 0, Arc::clone(&metrics));
        (sessions, metrics)
    }

    #[tokio::test]
    async fn a_session_is_not_created_outside_a_request() {
        let (sessions, metrics) = sessions(1);
        assert!(matches!(
            sessions.create_session().await,
            Err(SessionsError::NoRequest)
        ));
        assert_eq!(metrics.snapshot().sessions_open, 0);
    }

    #[tokio::test]
    async fn a_creation_that_is_abandoned_gives_its_slot_back() {
        let (sessions, metrics) = sessions(1);
        let asking = Asking::new(Arc::from("alice"));
        {
            // Held, so that the creation has to wait after it has taken its slot.
            let _held = sessions.sdk.sessions.write().await;
            let creating = asking.during(sessions.create_session());
            let waited = tokio::time::timeout(Duration::from_millis(20), creating).await;
            assert!(waited.is_err(), "the creation did not wait");
        }
        assert_eq!(metrics.snapshot().sessions_open, 0);
        assert!(asking.during(sessions.create_session()).await.is_ok());
    }

    #[tokio::test]
    async fn a_close_that_is_abandoned_leaves_the_record_for_the_next_close() {
        let (sessions, metrics) = sessions(1);
        let asking = Asking::new(Arc::from("alice"));
        let (id, _transport) = asking.during(sessions.create_session()).await.expect("one");
        {
            let _held = sessions.sdk.sessions.write().await;
            let closing = asking.during(sessions.close_session(&id));
            let waited = tokio::time::timeout(Duration::from_millis(20), closing).await;
            assert!(waited.is_err(), "the close did not wait");
        }
        assert!(
            !asking
                .during(sessions.has_session(&id))
                .await
                .expect("asked")
        );
        assert_eq!(metrics.snapshot().sessions_open, 1, "its slot went early");
        sessions.close_session(&id).await.expect("closed");
        assert_eq!(metrics.snapshot().sessions_open, 0);
    }

    #[tokio::test]
    async fn a_session_that_ends_under_a_request_is_gone_and_its_id_is_not_in_the_error() {
        let (sessions, _) = sessions(1);
        let id: SessionId = Arc::from("the-id");
        let asking = Asking::new(Arc::from("alice"));
        let resumed = asking.during(sessions.resume(&id, "0".to_owned())).await;
        let error = resumed.err().expect("no such session").to_string();
        assert!(!error.contains("the-id"), "{error}");
        assert_eq!(asking.refused(), Some(Refused::Gone));
    }

    /// A session past its handshake, whose SDK holds a response that nobody waits for.
    async fn with_a_late_response(
        sessions: &Sessions,
        asking: &Arc<Asking>,
    ) -> (SessionId, Tracked<SessionTransport>) {
        let (id, mut transport) = asking.during(sessions.create_session()).await.expect("one");
        let initialize = serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                       "clientInfo": {"name": "unit-test", "version": "0"}}
        });
        let initialize = serde_json::from_value(initialize).expect("a request");
        let response = |id: u32| -> ServerJsonRpcMessage {
            serde_json::from_value(serde_json::json!({"jsonrpc": "2.0", "id": id, "result": {}}))
                .expect("a response")
        };
        let (answered, ()) = tokio::join!(sessions.initialize_session(&id, initialize), async {
            transport.receive().await.expect("the request");
            transport.send(response(1)).await.expect("sent");
        });
        answered.expect("initialized");
        transport.send(response(99)).await.expect("sent");
        (id, transport)
    }

    #[tokio::test]
    async fn a_standalone_stream_opened_as_its_session_ends_is_refused_and_brings_nothing() {
        for last in [None, Some("0"), Some("get-1")] {
            let (sessions, _) = sessions(1);
            let asking = Asking::new(Arc::from("alice"));
            let (id, _transport) = with_a_late_response(&sessions, &asking).await;
            // The SDK's own stream does hold the response.
            let mut kept = asking
                .during(sessions.create_standalone_stream(&id))
                .await
                .expect("a stream");
            let first = std::future::poll_fn(|cx| kept.as_mut().poll_next(cx)).await;
            assert!(
                first.is_some_and(|event| matches!(
                    event.message.as_deref(),
                    Some(JsonRpcMessage::Response(_))
                )),
                "nothing was kept"
            );
            drop(kept);

            let asking = Asking::new(Arc::from("alice"));
            assert!(
                asking
                    .during(sessions.has_session(&id))
                    .await
                    .expect("asked")
            );
            let opening = async {
                match last {
                    None => sessions.create_standalone_stream(&id).await,
                    Some(last) => sessions.resume(&id, last.to_owned()).await,
                }
            };
            let mut opening = std::pin::pin!(asking.during(opening));
            {
                // Held, so that the session ends while the SDK is opening the stream.
                let _held = sessions.sdk.sessions.write().await;
                let waited = tokio::time::timeout(Duration::from_millis(20), &mut opening).await;
                assert!(waited.is_err(), "the opening did not wait");
                lock(&sessions.records).get_mut(&id).expect("one").ending = true;
            }
            assert!(
                matches!(opening.await, Err(SessionsError::Gone)),
                "{last:?}"
            );
            assert_eq!(asking.refused(), Some(Refused::Gone), "{last:?}");
            assert!(asking.take_stream().is_none(), "{last:?}");
        }
    }

    /// The bytes of a stream given `events`, one frame each.
    async fn carried(standalone: bool, events: &[&'static str]) -> Bytes {
        let pings = Pings::new(
            Duration::ZERO,
            0,
            Arc::from("alice"),
            Arc::new(Metrics::new()),
        );
        let attached = Attached {
            listener: Listener::new(&Arc::new(Activity::new(pings))),
            standalone,
            first_event: None,
            pinger: None,
        };
        let events: std::collections::VecDeque<Bytes> =
            events.iter().map(|event| Bytes::from(*event)).collect();
        let body = StreamBody::new(Frames(events).boxed(), attached, CancellationToken::new());
        body.collect().await.expect("infallible").to_bytes()
    }

    /// A body of the frames it holds.
    struct Frames(std::collections::VecDeque<Bytes>);

    impl Body for Frames {
        type Data = Bytes;
        type Error = Infallible;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            Poll::Ready(self.0.pop_front().map(|event| Ok(Frame::data(event))))
        }
    }

    #[tokio::test]
    async fn a_late_response_is_left_out_of_a_standalone_stream_and_of_no_other() {
        let response = "data: {\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{}}\nid: 1\n\n";
        let error = "data: {\"jsonrpc\":\"2.0\",\"id\":8,\"error\":{\"code\":-32603,\
                     \"message\":\"m\"}}\nid: 2\n\n";
        let other = "data: {\"jsonrpc\":\"2.0\",\"method\":\
                     \"notifications/tools/list_changed\"}\nid: 3\n\n";
        let events = [
            "data: \nid: 0\n\n",
            response,
            error,
            ":\n\n",
            other,
            response,
        ];
        let kept = format!("data: \nid: 0\n\n:\n\n{other}");
        assert_eq!(carried(true, &events).await, kept);
        assert_eq!(carried(false, &events).await, events.concat());
    }

    #[tokio::test(start_paused = true)]
    async fn a_session_whose_pings_failed_is_unknown_before_the_sdk_has_ended_it() {
        let metrics = Arc::new(Metrics::new());
        let sessions = Sessions::new(1, IDLE, Duration::from_secs(60), 1, Arc::clone(&metrics));
        let asking = Asking::new(Arc::from("alice"));
        let (id, _transport) = asking.during(sessions.create_session()).await.expect("one");
        let known = || async {
            asking
                .during(sessions.has_session(&id))
                .await
                .expect("asked")
        };
        assert!(known().await);
        let activity = asking.during(async { sessions.known(&id) }).await;
        let pings = Arc::clone(&activity.expect("known").pings);
        let mut pinger = Pinger::new(&pings).expect("pings are on");
        // The ping, and its cancellation.
        for _ in 0..2 {
            let sent = std::future::poll_fn(|cx| pinger.poll(cx));
            let sent = tokio::time::timeout(IDLE, sent).await;
            assert!(sent.is_ok(), "nothing was sent");
        }
        assert!(pings.have_failed());
        assert!(!known().await);
        assert_eq!(metrics.snapshot().sessions_open, 1, "its slot went early");
    }

    #[tokio::test(start_paused = true)]
    async fn what_a_session_serves_keeps_it_and_a_lost_answer_does_not_for_ever() {
        let pings = Pings::new(
            Duration::ZERO,
            0,
            Arc::from("alice"),
            Arc::new(Metrics::new()),
        );
        let activity = Arc::new(Activity::new(pings));
        let listener = Listener::new(&activity);
        tokio::time::advance(IDLE * 3).await;
        assert_eq!(activity.time_left(IDLE), Some(IDLE));
        drop(listener);
        tokio::time::advance(IDLE - Duration::from_secs(1)).await;
        assert_eq!(activity.time_left(IDLE), Some(Duration::from_secs(1)));
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(activity.time_left(IDLE), None);

        lock(&activity.unanswered).insert(RequestId::Number(7), Instant::now());
        tokio::time::advance(Duration::from_secs(600)).await;
        assert_eq!(activity.time_left(IDLE), Some(IDLE), "a call is running");
        tokio::time::advance(LONGEST_REQUEST).await;
        assert_eq!(activity.time_left(IDLE), None, "its answer never came");
    }
}

//! The pings an HTTP session sends its client (#546).
//!
//! While a client holds its session's standalone stream open (the one it opened with `GET`),
//! a `ping` goes out on that stream: the first one interval after the stream opened, the next
//! one interval after the last was answered or given up. A ping that is not answered in time
//! is given up: counted, logged and cancelled on the same stream. So many of them in a row, and
//! the client is taken for gone ([`Pings::have_failed`]): `sessions` then ends the session as it
//! ends an idle one (#547).
//!
//! The ping is written into the stream the client is connected to, not handed to the SDK as a
//! message of the session. The SDK keeps the messages of a session and repeats the last of
//! them on each new stream, so a client that opened its stream again would be sent pings it
//! had answered. A ping carries no event id for the same reason: there is nothing to resume.
//! Its cancellation is written the same way. Its answer arrives as a message of the session,
//! and [`Pings::takes`] keeps it from the SDK. One that comes after the ping was given up is
//! ignored: the client had been told.
//!
//! The timer is part of the stream's body, so it exists for as long as the stream does.

use std::future::Future as _;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use bytes::Bytes;
use rmcp::RoleServer;
use rmcp::model::{ClientJsonRpcMessage, JsonRpcMessage, RequestId};
use rmcp::service::RequestHandle;
use tn_observability::Metrics;
use tokio::time::{Instant, Sleep};
use tokio_util::sync::CancellationToken;

/// The longest a ping waits for its answer. A shorter interval makes the wait as short.
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// What the id of a ping starts with; its number in the session follows. The SDK numbers the
/// requests it sends, so none of its ids is text.
const ID_PREFIX: &str = "ping-";
/// Why a ping is cancelled: what the SDK says of one it gives up over stdio.
const GIVEN_UP: &str = RequestHandle::<RoleServer>::REQUEST_TIMEOUT_REASON;

/// The pings of one session.
#[derive(Debug)]
pub(crate) struct Pings {
    /// Zero sends none.
    interval: Duration,
    /// How many in a row may go unanswered. Zero sets no limit.
    most_missed: u32,
    /// Cancelled when that many have.
    failed: CancellationToken,
    /// The label of the caller whose session it is, for the log.
    caller: Arc<str>,
    metrics: Arc<Metrics>,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    /// The standalone streams that are open, oldest first.
    streams: Vec<u64>,
    /// How many have been opened, which numbers them.
    opened: u64,
    /// How many pings have been sent, which numbers them.
    sent: u64,
    /// When the next may go.
    due: Instant,
    outstanding: Option<Outstanding>,
    /// How many in a row had no answer.
    missed: u32,
}

/// A ping that waits for its answer.
#[derive(Debug)]
struct Outstanding {
    number: u64,
    stream: u64,
    until: Instant,
}

/// What a stream does when its timer runs out.
enum Next {
    /// Write this event, and look again then.
    Send(Bytes, Instant),
    Wait(Instant),
}

impl Pings {
    pub(crate) fn new(
        interval: Duration,
        most_missed: u32,
        caller: Arc<str>,
        metrics: Arc<Metrics>,
    ) -> Arc<Self> {
        Arc::new(Self {
            interval,
            most_missed,
            failed: CancellationToken::new(),
            caller,
            metrics,
            state: Mutex::new(State {
                streams: Vec::new(),
                opened: 0,
                sent: 0,
                due: Instant::now(),
                outstanding: None,
                missed: 0,
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether so many pings in a row went unanswered that the session is over.
    pub(crate) fn have_failed(&self) -> bool {
        self.failed.is_cancelled()
    }

    /// Resolves once [`Self::have_failed`] is true.
    pub(crate) async fn failure(&self) {
        self.failed.cancelled().await;
    }

    /// Whether `message` answers a ping of this session, whichever and whenever it was sent.
    /// It counts only if it answers the one that is waited for. An error is an answer:
    /// something is there and reads.
    pub(crate) fn takes(&self, message: &ClientJsonRpcMessage) -> bool {
        let id = match message {
            JsonRpcMessage::Response(response) => Some(&response.id),
            JsonRpcMessage::Error(error) => error.id.as_ref(),
            JsonRpcMessage::Request(_) | JsonRpcMessage::Notification(_) => None,
        };
        let Some(RequestId::String(id)) = id else {
            return false;
        };
        let ours = id
            .strip_prefix(ID_PREFIX)
            .is_some_and(|number| number.parse::<u64>().is_ok());
        if !ours {
            return false;
        }
        let mut state = self.lock();
        if state
            .outstanding
            .as_ref()
            .is_some_and(|ping| **id == *format!("{ID_PREFIX}{}", ping.number))
        {
            state.outstanding = None;
            state.due = Instant::now() + self.interval;
            let missed = std::mem::take(&mut state.missed);
            if missed > 0 {
                tracing::info!(token = %self.caller, missed, "the client answers pings again");
            }
        }
        true
    }

    /// What `stream` does now that its timer has run out.
    fn next(&self, stream: u64) -> Next {
        let now = Instant::now();
        let wait = self.interval.min(LONGEST_WAIT);
        let mut state = self.lock();
        if self.have_failed() {
            return Next::Wait(now + self.interval);
        }
        if let Some(ping) = &state.outstanding {
            if now < ping.until {
                return Next::Wait(ping.until);
            }
            // The stream that carried it writes its cancellation. Once that has closed the ping
            // is forgotten.
            if ping.stream != stream {
                return Next::Wait(now + self.interval);
            }
            let given_up = event(&format!(
                "\"method\":\"notifications/cancelled\",\"params\":\
                 {{\"requestId\":\"{ID_PREFIX}{}\",\"reason\":\"{GIVEN_UP}\"}}",
                ping.number
            ));
            state.outstanding = None;
            state.due = now + self.interval;
            state.missed += 1;
            self.metrics.record_session_ping_unanswered();
            if state.missed == self.most_missed {
                self.metrics.record_session_ended_unanswered_pings();
                tracing::warn!(
                    token = %self.caller,
                    missed = state.missed,
                    "the client left its last pings unanswered; the session is ended \
                     (TN_MCP_PING_MISSES)"
                );
                self.failed.cancel();
            } else if state.missed == 1 {
                tracing::warn!(
                    token = %self.caller,
                    waited_seconds = wait.as_secs(),
                    "the client did not answer a ping; the session goes on"
                );
            }
            return Next::Send(given_up, state.due);
        }
        if now < state.due {
            return Next::Wait(state.due);
        }
        // The newest stream is the one most likely to have a client at its other end. An
        // older one looks again later, in case the newest has closed by then.
        if state.streams.last() != Some(&stream) {
            return Next::Wait(now + self.interval);
        }
        state.sent += 1;
        let number = state.sent;
        let until = now + wait;
        state.outstanding = Some(Outstanding {
            number,
            stream,
            until,
        });
        let ping = event(&format!(
            "\"id\":\"{ID_PREFIX}{number}\",\"method\":\"ping\""
        ));
        Next::Send(ping, until)
    }
}

/// The JSON-RPC message with these `members`, as an event without an id.
fn event(members: &str) -> Bytes {
    format!("data: {{\"jsonrpc\":\"2.0\",{members}}}\n\n").into()
}

/// The part of an open standalone stream that says when a ping goes out on it.
#[derive(Debug)]
pub(crate) struct Pinger {
    pings: Arc<Pings>,
    stream: u64,
    timer: Pin<Box<Sleep>>,
}

impl Pinger {
    /// For a stream that opens now, or `None` when no ping is to be sent.
    pub(crate) fn new(pings: &Arc<Pings>) -> Option<Self> {
        if pings.interval.is_zero() {
            return None;
        }
        let first = Instant::now() + pings.interval;
        let mut state = pings.lock();
        state.opened += 1;
        let stream = state.opened;
        state.streams.push(stream);
        state.due = first;
        drop(state);
        Some(Self {
            pings: Arc::clone(pings),
            stream,
            timer: Box::pin(tokio::time::sleep_until(first)),
        })
    }

    /// The next ping, or the cancellation of the last, as an event of the stream, once it is
    /// due.
    ///
    /// An answer does not have to wake the stream: a ping waits no longer than an interval,
    /// so the timer runs out before the ping that follows the answer is due.
    pub(crate) fn poll(&mut self, cx: &mut Context<'_>) -> Poll<Bytes> {
        loop {
            ready!(self.timer.as_mut().poll(cx));
            match self.pings.next(self.stream) {
                Next::Wait(until) => self.timer.as_mut().reset(until),
                Next::Send(event, until) => {
                    self.timer.as_mut().reset(until);
                    return Poll::Ready(event);
                }
            }
        }
    }
}

impl Drop for Pinger {
    /// A ping whose stream has closed is forgotten. The client may never have been sent it,
    /// so its silence says nothing.
    fn drop(&mut self) {
        let mut state = self.pings.lock();
        state.streams.retain(|open| *open != self.stream);
        if state
            .outstanding
            .as_ref()
            .is_some_and(|ping| ping.stream == self.stream)
        {
            state.outstanding = None;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::future::poll_fn;

    use super::*;

    const INTERVAL: Duration = Duration::from_secs(60);

    fn pings(interval: Duration) -> (Arc<Pings>, Arc<Metrics>) {
        pings_of("alice", interval)
    }

    fn pings_of(caller: &str, interval: Duration) -> (Arc<Pings>, Arc<Metrics>) {
        log();
        let metrics = Arc::new(Metrics::new());
        let pings = Pings::new(interval, 0, Arc::from(caller), Arc::clone(&metrics));
        (pings, metrics)
    }

    /// What `pinger` sends next.
    async fn event_of(pinger: &mut Pinger) -> serde_json::Value {
        // Without a limit, a session ended too early would keep a test waiting for ever.
        let event = tokio::time::timeout(INTERVAL * 10, poll_fn(|cx| pinger.poll(cx)));
        let event = event.await.expect("nothing was sent");
        let text = std::str::from_utf8(&event).expect("text");
        let json = text.strip_prefix("data: ").expect("an event");
        serde_json::from_str(json).expect("JSON")
    }

    /// How long until `pinger` sends a ping, and the number in its id. The cancellation of the
    /// last one may come first.
    async fn sent(pinger: &mut Pinger) -> (Duration, u64) {
        let began = Instant::now();
        let mut json = event_of(pinger).await;
        if json.get("id").is_none() {
            json = event_of(pinger).await;
        }
        let id = json.get("id").and_then(|id| id.as_str()).expect("an id");
        let number = id.strip_prefix(ID_PREFIX).expect("ours");
        (began.elapsed(), number.parse().expect("a number"))
    }

    fn answer(number: u64) -> ClientJsonRpcMessage {
        let answer = serde_json::json!({
            "jsonrpc": "2.0", "id": format!("{ID_PREFIX}{number}"), "result": {}
        });
        serde_json::from_value(answer).expect("a response")
    }

    #[tokio::test(start_paused = true)]
    async fn a_ping_waits_thirty_seconds_or_one_interval_when_that_is_shorter() {
        for (interval, wait) in [(60, 30), (30, 30), (5, 5)] {
            let interval = Duration::from_secs(interval);
            let (pings, metrics) = pings(interval);
            let mut pinger = Pinger::new(&pings).expect("pings are on");
            let close = |waited: Duration, wanted: Duration| {
                waited >= wanted && waited < wanted + Duration::from_millis(20)
            };
            let (waited, _) = sent(&mut pinger).await;
            assert!(close(waited, interval), "{waited:?}");
            // The next goes an interval after the first was given up.
            let (waited, _) = sent(&mut pinger).await;
            assert!(
                close(waited, interval + Duration::from_secs(wait)),
                "{waited:?}"
            );
            assert_eq!(metrics.snapshot().session_pings_unanswered, 1);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_ping_whose_stream_closed_is_not_counted() {
        let (pings, metrics) = pings(INTERVAL);
        let mut first = Pinger::new(&pings).expect("pings are on");
        sent(&mut first).await;
        drop(first);
        let mut second = Pinger::new(&pings).expect("pings are on");
        let (_, number) = sent(&mut second).await;
        assert_eq!(number, 2);
        assert_eq!(metrics.snapshot().session_pings_unanswered, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn the_answer_to_another_ping_is_not_the_answer_to_this_one() {
        let (pings, metrics) = pings(INTERVAL);
        let mut pinger = Pinger::new(&pings).expect("pings are on");
        let (_, number) = sent(&mut pinger).await;
        assert!(pings.takes(&answer(number + 98)));
        // The same number, and not the same id.
        for id in ["ping-01", "ping-+1"] {
            let other = serde_json::json!({"jsonrpc": "2.0", "id": id, "result": {}});
            assert!(pings.takes(&serde_json::from_value(other).expect("a response")));
        }
        sent(&mut pinger).await;
        assert_eq!(metrics.snapshot().session_pings_unanswered, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn only_an_answer_in_time_starts_the_count_again() {
        let metrics = Arc::new(Metrics::new());
        let pings = Pings::new(INTERVAL, 2, Arc::from("alice"), Arc::clone(&metrics));
        let mut pinger = Pinger::new(&pings).expect("pings are on");
        // Given up, and the second answered in time.
        sent(&mut pinger).await;
        let (_, second) = sent(&mut pinger).await;
        assert!(pings.takes(&answer(second)));
        let (_, third) = sent(&mut pinger).await;
        let cancelled = event_of(&mut pinger).await;
        assert_eq!(
            cancelled,
            serde_json::json!({
                "jsonrpc": "2.0", "method": "notifications/cancelled",
                "params": {"requestId": format!("{ID_PREFIX}{third}"), "reason": "request timeout"}
            })
        );
        assert!(!pings.have_failed(), "one in a row was taken for two");
        // Late, before the next is sent and while it waits. It is still kept from the SDK.
        assert!(pings.takes(&answer(third)));
        sent(&mut pinger).await;
        assert!(pings.takes(&answer(third)));
        // The last is cancelled too, and the session is over.
        let last = event_of(&mut pinger).await;
        assert_eq!(
            last.pointer("/params/requestId"),
            Some(&serde_json::json!("ping-4"))
        );
        assert!(pings.have_failed(), "a late answer was counted");
        assert_eq!(metrics.snapshot().session_pings_unanswered, 3);
        assert_eq!(metrics.snapshot().sessions_ended_unanswered_pings, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_ping_whose_stream_closed_is_not_one_of_those_in_a_row() {
        let pings = Pings::new(INTERVAL, 1, Arc::from("alice"), Arc::new(Metrics::new()));
        for _ in 0..3 {
            let mut pinger = Pinger::new(&pings).expect("pings are on");
            sent(&mut pinger).await;
        }
        assert!(!pings.have_failed());
    }

    #[tokio::test(start_paused = true)]
    async fn the_newest_stream_gets_the_ping_and_the_older_one_once_that_has_closed() {
        let (pings, _) = pings(INTERVAL);
        let old = Pinger::new(&pings).expect("pings are on");
        let new = Pinger::new(&pings).expect("pings are on");
        tokio::time::advance(INTERVAL).await;
        assert!(matches!(pings.next(old.stream), Next::Wait(_)));
        assert!(matches!(pings.next(new.stream), Next::Send(..)));
        assert!(matches!(pings.next(old.stream), Next::Wait(_)));
        // It leaves the ping to the stream that has to cancel it, however late it looks.
        tokio::time::advance(INTERVAL).await;
        assert!(matches!(pings.next(old.stream), Next::Wait(_)));
        assert!(matches!(pings.next(new.stream), Next::Send(..)));
        tokio::time::advance(INTERVAL).await;
        drop(new);
        assert!(matches!(pings.next(old.stream), Next::Send(..)));
    }

    #[test]
    fn only_a_response_with_an_id_of_ours_is_kept_from_the_sdk() {
        let (pings, _) = pings(INTERVAL);
        assert!(pings.takes(&answer(9)));
        for other in [
            serde_json::json!({"jsonrpc": "2.0", "id": 9, "result": {}}),
            serde_json::json!({"jsonrpc": "2.0", "id": "9", "result": {}}),
            serde_json::json!({"jsonrpc": "2.0", "id": "ping-nine", "result": {}}),
            serde_json::json!({"jsonrpc": "2.0", "id": "ping-9", "method": "ping"}),
        ] {
            let message = serde_json::from_value(other.clone()).expect("a message");
            assert!(!pings.takes(&message), "{other}");
        }
    }

    /// Lines written by the code a test runs.
    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What this process logs. One subscriber for every test here, set before the first line:
    /// a line first reached without one stays off for the subscribers that come later.
    fn log() -> &'static Captured {
        static LOG: std::sync::OnceLock<Captured> = std::sync::OnceLock::new();
        LOG.get_or_init(|| {
            let log = Captured::default();
            let writer = log.clone();
            tracing_subscriber::fmt()
                .with_writer(move || writer.clone())
                .with_max_level(tracing::Level::TRACE)
                .with_ansi(false)
                .init();
            log
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_falls_silent_is_logged_once_and_once_when_it_is_back() {
        let (pings, _) = pings_of("the-silent-one", INTERVAL);
        let mut pinger = Pinger::new(&pings).expect("pings are on");
        for _ in 0..4 {
            sent(&mut pinger).await;
        }
        for _ in 0..2 {
            let (_, number) = sent(&mut pinger).await;
            assert!(pings.takes(&answer(number)));
        }

        let text = String::from_utf8(log().0.lock().expect("lock").clone()).expect("text");
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("token=the-silent-one"))
            .collect();
        let [silent, back] = lines.as_slice() else {
            panic!("two lines: {text}");
        };
        assert!(silent.contains("WARN") && silent.contains("did not answer a ping"));
        assert!(back.contains("INFO") && back.contains("missed=4"), "{back}");
    }
}

//! The answers a program still owes when its input ends.
//!
//! The MCP library stops a session five seconds after its input ends, whatever is still
//! in flight. A call that needed longer lost its answer, and an answer the client read
//! slowly was cut in the middle of its line (#520). An MCP client has its answers before
//! it ends the input, so it never met this. A shell pipeline does:
//! `printf … | tn-opendata-mcp | less` ends the input before the first answer exists.
//!
//! [`hold`] wraps the transport and keeps the end of input from the library while a
//! request the library was handed is unanswered or a message is being written. From then
//! on the program behaves as a filter does: it finishes what it was given, writes it at
//! the pace its reader takes it, and stops when its reader has gone.
//!
//! # When the wait ends
//!
//! | What happened | The library is told |
//! |---|---|
//! | Every request read has had its answer written, and nothing is being written | at once |
//! | A write failed, or the reader of standard output closed its end | at once |
//! | A request has had no answer for [`NO_ANSWER_FOR`], and nothing is being written | then |
//!
//! In the last two cases something is still owed, and the library gives it the five
//! seconds it always gave.
//!
//! A reader that keeps its end open and takes nothing is waited for, however long. A
//! pager does exactly that while its user reads a screen, and no clock can tell the two
//! apart.
//!
//! # What is owed
//!
//! A request is owed from the moment the library is handed it until its response or its
//! error has been written, or has failed to be written. A request the client cancels is
//! no longer owed. A message the library has started to write is waited for whether or
//! not a request is owed for it.
//!
//! "Written" means that the operating system took the bytes. What sits in a pipe or a
//! socket when the program exits is still there for the client to read.
//!
//! # What a message costs
//!
//! One lock and one set operation for a request, the same again for its answer, and two
//! atomic operations for each message written. Nothing is parsed: the library hands over
//! typed messages. Standard output is watched only once the input has ended.

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{ClientNotification, JsonRpcMessage, RequestId};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::transport::async_rw::AsyncRwTransport;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Notify;
use tokio::time::Instant;

/// How long a request may go unanswered once the input has ended.
///
/// A tool call has ten minutes (`tn_http::TOTAL_BUDGET` is derived from that deadline),
/// so a request still unanswered after eleven will not be. Without this, one handler that
/// never returned would keep the program alive for ever. The clock starts again whenever
/// a request is answered, and it never interrupts a message that is being written.
pub(crate) const NO_ANSWER_FOR: Duration = Duration::from_secs(11 * 60);

/// What the transport knows about the requests it has handed to the library.
#[derive(Debug, Default)]
struct Ledger {
    /// The requests handed over and not yet answered.
    owed: Mutex<HashSet<RequestId>>,
    /// How many messages the library has started to write and not finished.
    writing: AtomicUsize,
    /// Whether the client can no longer be written to.
    gone: AtomicBool,
    /// Signalled when any of the three above changes in the direction the wait wants.
    changed: Notify,
}

impl Ledger {
    /// The set of owed requests. A poisoned lock still holds a usable set.
    fn owed(&self) -> MutexGuard<'_, HashSet<RequestId>> {
        self.owed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Record a message the library is about to be handed.
    fn handed_over(&self, message: &RxJsonRpcMessage<RoleServer>) {
        match message {
            JsonRpcMessage::Request(request) => {
                self.owed().insert(request.id.clone());
            }
            JsonRpcMessage::Notification(notification) => {
                let ClientNotification::CancelledNotification(cancelled) =
                    &notification.notification
                else {
                    return;
                };
                if let Some(id) = &cancelled.params.request_id {
                    self.no_longer_owed(id);
                }
            }
            JsonRpcMessage::Response(_) | JsonRpcMessage::Error(_) => {}
        }
    }

    /// Record that `id` has been answered, or never will be.
    fn no_longer_owed(&self, id: &RequestId) {
        if self.owed().remove(id) {
            self.changed.notify_one();
        }
    }

    /// Record that the client can no longer be written to.
    fn client_has_gone(&self) {
        self.gone.store(true, Ordering::Release);
        self.changed.notify_one();
    }

    /// Wait until the end of input may be passed on. See the module's table.
    ///
    /// `ended` lives in the transport, so the wait can be dropped and started again
    /// without losing what it has seen.
    async fn until_nothing_is_owed(&self, ended: &mut Ended) {
        loop {
            let owed = self.owed().len();
            let writing = self.writing.load(Ordering::Acquire);
            if (owed == 0 && writing == 0) || self.gone.load(Ordering::Acquire) {
                return;
            }
            let now = Instant::now();
            if owed != ended.owed {
                ended.owed = owed;
                ended.last_answer = now;
            }
            // A message being written is never abandoned: its reader sets the pace.
            let give_up_at = (writing == 0).then(|| ended.last_answer + NO_ANSWER_FOR);
            if give_up_at.is_some_and(|at| now >= at) {
                tracing::warn!(
                    owed,
                    minutes = NO_ANSWER_FOR.as_secs() / 60,
                    "input ended and a request is still unanswered; stopping"
                );
                return;
            }
            tokio::select! {
                () = self.changed.notified() => {}
                () = reader::gone(ended.reader.as_ref()) => self.client_has_gone(),
                () = until(give_up_at) => {}
            }
        }
    }
}

/// Wait for `at`, or for ever when there is no such instant.
async fn until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// What the wait keeps from the moment the input ended.
#[derive(Debug)]
struct Ended {
    /// When a request was last answered, or the input ended if none has been since.
    last_answer: Instant,
    /// The requests owed when `last_answer` was set.
    owed: usize,
    /// Standard output, watched for its reader going away, where that can be watched.
    reader: Option<reader::Watched>,
}

/// One message being written, counted for as long as this value lives.
struct Writing(Arc<Ledger>);

impl Writing {
    /// Count one more message being written.
    fn begin(ledger: &Arc<Ledger>) -> Self {
        ledger.writing.fetch_add(1, Ordering::AcqRel);
        Self(Arc::clone(ledger))
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        self.0.writing.fetch_sub(1, Ordering::AcqRel);
        self.0.changed.notify_one();
    }
}

/// Whether the reader of this program's output is still there.
///
/// A program learns that its reader has gone when a write fails. With a call still
/// running there is nothing to write, and the program would work on for a reader that
/// will never see the answer. The operating system knows sooner, and says so to whoever
/// asks about the stream: this asks, through a second handle that is never written to.
mod reader {
    #[cfg(not(unix))]
    pub(super) use elsewhere::Watched;
    #[cfg(unix)]
    pub(super) use on_unix::Watched;

    /// Wait until the reader that `watched` watches has gone. With nothing to watch, wait
    /// for ever: a failed write will say it instead.
    pub(super) async fn gone(watched: Option<&Watched>) {
        match watched {
            Some(watched) => watched.has_gone().await,
            None => std::future::pending().await,
        }
    }

    #[cfg(unix)]
    mod on_unix {
        use std::io;
        use std::os::fd::AsFd;

        use tokio::io::Interest;
        use tokio::net::unix::pipe::Sender;

        /// A second handle on an output stream, kept only to be asked about its reader.
        ///
        /// `Sender` is the runtime's safe way to watch a descriptor it did not open. It
        /// is named for pipes, and asks the same question of a socket or a terminal.
        /// Nothing is ever written through it.
        #[derive(Debug)]
        pub(in super::super) struct Watched(Sender);

        impl Watched {
            /// Watch standard output. `None` where it cannot be watched: a file has no
            /// reader to lose.
            pub(in super::super) fn standard_output() -> Option<Self> {
                Self::over(io::stdout())
            }

            /// Watch `output`. `None` when it cannot be copied or cannot be watched.
            pub(in super::super) fn over(output: impl AsFd) -> Option<Self> {
                let copy = output.as_fd().try_clone_to_owned().ok()?;
                // Not the checked constructor: it takes only a pipe and makes it
                // non-blocking, and the copy shares that mode with the handle the
                // answers are written through.
                Sender::from_owned_fd_unchecked(copy).ok().map(Self)
            }

            /// Wait until the reader has closed its end.
            ///
            /// A reader that only ends what it sends, as a client does when it ends this
            /// program's input over one socket, has not gone.
            pub(in super::super) async fn has_gone(&self) {
                loop {
                    let Ok(now) = self.0.ready(Interest::WRITABLE).await else {
                        return std::future::pending().await;
                    };
                    if now.is_write_closed() {
                        return;
                    }
                    // Room to write is not news. Forget it, and wait for the next change.
                    let forgotten: io::Result<()> =
                        self.0.try_io(|| Err(io::ErrorKind::WouldBlock.into()));
                    drop(forgotten);
                }
            }
        }
    }

    #[cfg(not(unix))]
    mod elsewhere {
        /// Nothing: on this system a reader that has gone is learnt of by a failed write.
        #[derive(Debug)]
        pub(in super::super) struct Watched(std::convert::Infallible);

        impl Watched {
            /// Always `None`.
            pub(in super::super) fn standard_output() -> Option<Self> {
                None
            }

            /// Never called: no value of this type exists.
            pub(in super::super) async fn has_gone(&self) {
                match self.0 {}
            }
        }
    }
}

/// Where the transport finds the reader to watch when the input ends.
#[derive(Debug)]
enum Reader {
    /// Whoever reads this process's standard output.
    OfStandardOutput,
    /// The one a test supplies, or none.
    #[cfg(test)]
    Given(Option<reader::Watched>),
}

impl Reader {
    /// The reader to watch, if it can be watched.
    fn watched(&mut self) -> Option<reader::Watched> {
        match self {
            Self::OfStandardOutput => reader::Watched::standard_output(),
            #[cfg(test)]
            Self::Given(given) => given.take(),
        }
    }
}

/// A transport that keeps the end of input back while an answer is owed.
#[derive(Debug)]
pub(crate) struct Held<T> {
    /// The transport that reads and writes.
    inner: T,
    /// What is owed.
    ledger: Arc<Ledger>,
    /// Where the reader to watch is found.
    reader: Reader,
    /// Set when the input ended. From then on `inner` is not asked again.
    ended: Option<Ended>,
    /// Whether the library has been told that the input ended.
    told: bool,
}

/// The library's transport over `reader` and `writer`, with the end of input held back
/// while an answer is owed. `writer` must write to this process's standard output: that
/// is the stream watched for its reader going away.
pub(crate) fn hold<R, W>(reader: R, writer: W) -> Held<AsyncRwTransport<RoleServer, R, W>>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    Held::over(
        AsyncRwTransport::new_server(reader, writer),
        Arc::new(Ledger::default()),
        Reader::OfStandardOutput,
    )
}

impl<T> Held<T> {
    /// Hold back the end of `inner`'s input for what `ledger` says is owed.
    fn over(inner: T, ledger: Arc<Ledger>, reader: Reader) -> Self {
        Self {
            inner,
            ledger,
            reader,
            ended: None,
            told: false,
        }
    }
}

impl<T> Transport<RoleServer> for Held<T>
where
    T: Transport<RoleServer>,
{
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
        // Counted from here and not from the first poll: the library runs this future as
        // a task of its own, and the message is in flight from the moment it exists.
        let writing = Writing::begin(&self.ledger);
        let sending = self.inner.send(item);
        let ledger = Arc::clone(&self.ledger);
        async move {
            let sent = sending.await;
            if sent.is_err() {
                ledger.client_has_gone();
            }
            if let Some(id) = &answers {
                ledger.no_longer_owed(id);
            }
            drop(writing);
            sent
        }
    }

    // The library asks from inside a `select!`, so this future is dropped and made again
    // whenever another branch is ready. What must survive that is in `self`.
    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        if self.told {
            return None;
        }
        if self.ended.is_none() {
            if let Some(message) = self.inner.receive().await {
                self.ledger.handed_over(&message);
                return Some(message);
            }
            self.ended = Some(Ended {
                last_answer: Instant::now(),
                owed: self.ledger.owed().len(),
                reader: self.reader.watched(),
            });
        }
        if let Some(ended) = self.ended.as_mut() {
            self.ledger.until_nothing_is_owed(ended).await;
        }
        self.told = true;
        None
    }

    fn close(&mut self) -> impl Future<Output = Result<(), Self::Error>> + Send {
        self.inner.close()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::collections::VecDeque;
    use std::io;

    use rmcp::service::RequestContext;
    use rmcp::{ErrorData, ServerHandler, ServiceExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::sync::Semaphore;

    use super::*;

    const PING_7: &str = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
    const PING_8: &str = r#"{"jsonrpc":"2.0","id":8,"method":"ping"}"#;
    const RESULT_7: &str = r#"{"jsonrpc":"2.0","id":7,"result":{}}"#;
    const RESULT_8: &str = r#"{"jsonrpc":"2.0","id":8,"result":{}}"#;
    const ERROR_7: &str =
        r#"{"jsonrpc":"2.0","id":7,"error":{"code":-32603,"message":"it failed"}}"#;
    const PROGRESS: &str = r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":1,"progress":1}}"#;
    const CANCEL_7: &str =
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}}"#;

    fn from_client(text: &str) -> RxJsonRpcMessage<RoleServer> {
        serde_json::from_str(text).expect("a message a client sends")
    }

    fn from_server(text: &str) -> TxJsonRpcMessage<RoleServer> {
        serde_json::from_str(text).expect("a message a server sends")
    }

    /// How the stand-in transport's writes go.
    #[derive(Debug)]
    struct Writes {
        /// One permit lets one write finish.
        may_finish: Semaphore,
        /// Whether a write that finishes has failed.
        fail: AtomicBool,
    }

    /// A transport that hands over a script and then ends.
    struct Scripted {
        incoming: VecDeque<RxJsonRpcMessage<RoleServer>>,
        ended: bool,
        asked_after_the_end: Arc<AtomicUsize>,
        writes: Arc<Writes>,
    }

    impl Transport<RoleServer> for Scripted {
        type Error = io::Error;

        fn send(
            &mut self,
            _item: TxJsonRpcMessage<RoleServer>,
        ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
            let writes = Arc::clone(&self.writes);
            async move {
                if let Ok(permit) = writes.may_finish.acquire().await {
                    permit.forget();
                }
                if writes.fail.load(Ordering::Acquire) {
                    Err(io::Error::from(io::ErrorKind::BrokenPipe))
                } else {
                    Ok(())
                }
            }
        }

        async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
            if let Some(message) = self.incoming.pop_front() {
                return Some(message);
            }
            if self.ended {
                self.asked_after_the_end.fetch_add(1, Ordering::AcqRel);
            }
            self.ended = true;
            None
        }

        async fn close(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    /// A held transport over `script`, with what a test needs to steer and observe it.
    struct Rig {
        held: Held<Scripted>,
        ledger: Arc<Ledger>,
        writes: Arc<Writes>,
        asked_after_the_end: Arc<AtomicUsize>,
    }

    fn rig(script: &[&str]) -> Rig {
        rig_watching(script, None)
    }

    /// As [`rig`], with the reader that the transport watches once the input has ended.
    fn rig_watching(script: &[&str], reader: Option<reader::Watched>) -> Rig {
        let ledger = Arc::new(Ledger::default());
        let writes = Arc::new(Writes {
            may_finish: Semaphore::new(0),
            fail: AtomicBool::new(false),
        });
        let asked_after_the_end = Arc::new(AtomicUsize::new(0));
        let scripted = Scripted {
            incoming: script.iter().map(|text| from_client(text)).collect(),
            ended: false,
            asked_after_the_end: Arc::clone(&asked_after_the_end),
            writes: Arc::clone(&writes),
        };
        Rig {
            held: Held::over(scripted, Arc::clone(&ledger), Reader::Given(reader)),
            ledger,
            writes,
            asked_after_the_end,
        }
    }

    impl Rig {
        /// Hand over the script's messages, so that only the end of input is left.
        async fn read_the_script(&mut self, messages: usize) {
            for _ in 0..messages {
                assert!(self.held.receive().await.is_some(), "a scripted message");
            }
        }

        /// Whether the end of input is passed on within `within`.
        async fn ends_within(&mut self, within: Duration) -> bool {
            tokio::time::timeout(within, self.held.receive())
                .await
                .is_ok_and(|message| message.is_none())
        }

        /// Write `answer` and let the write finish.
        async fn write(&mut self, answer: &str) -> io::Result<()> {
            self.writes.may_finish.add_permits(1);
            self.held.send(from_server(answer)).await
        }

        /// Start writing `answer` and leave the write unfinished.
        fn start_writing(&mut self, answer: &str) -> tokio::task::JoinHandle<io::Result<()>> {
            tokio::spawn(self.held.send(from_server(answer)))
        }
    }

    const A_MOMENT: Duration = Duration::from_millis(50);

    #[tokio::test(start_paused = true)]
    async fn with_nothing_owed_the_end_of_input_is_passed_on_at_once() {
        let mut empty = rig(&[]);
        assert!(empty.ends_within(Duration::ZERO).await);

        let mut answered = rig(&[PING_7]);
        answered.read_the_script(1).await;
        answered.write(RESULT_7).await.expect("written");
        assert!(answered.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_holds_the_end_of_input_until_its_answer_is_written() {
        let mut rig = rig(&[PING_7, PING_8]);
        rig.read_the_script(2).await;
        // Longer than the library's five seconds, which is the point.
        assert!(!rig.ends_within(Duration::from_secs(20)).await);

        rig.write(RESULT_8).await.expect("written");
        assert!(!rig.ends_within(A_MOMENT).await, "one is still owed");

        rig.write(RESULT_7).await.expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn an_error_answers_a_request_as_a_result_does() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ends_within(A_MOMENT).await);

        rig.write(ERROR_7).await.expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_the_client_cancelled_is_not_waited_for() {
        let mut rig = rig(&[PING_7, CANCEL_7]);
        rig.read_the_script(2).await;
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_started_and_not_finished_is_still_owed() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        let write = rig.start_writing(RESULT_7);
        assert!(
            !rig.ends_within(A_MOMENT).await,
            "the write has not finished"
        );

        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_write_that_fails_ends_the_wait_with_requests_still_owed() {
        let mut rig = rig(&[PING_7, PING_8]);
        rig.read_the_script(2).await;
        rig.writes.fail.store(true, Ordering::Release);

        assert!(rig.write(RESULT_7).await.is_err());
        assert!(rig.ends_within(Duration::ZERO).await, "the client has gone");
        assert_eq!(rig.ledger.owed().len(), 1, "request 8 was never answered");
    }

    #[tokio::test(start_paused = true)]
    async fn a_reader_that_takes_nothing_is_waited_for() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        let write = rig.start_writing(RESULT_7);

        // A pager whose user is reading. Far past every limit this module has.
        assert!(!rig.ends_within(10 * NO_ANSWER_FOR).await);

        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_being_written_is_waited_for_though_its_request_was_cancelled() {
        let mut rig = rig(&[PING_7, CANCEL_7]);
        rig.read_the_script(1).await;
        let write = rig.start_writing(RESULT_7);
        rig.read_the_script(1).await;
        assert!(rig.ledger.owed().is_empty(), "the cancelled request");

        assert!(
            !rig.ends_within(Duration::from_secs(20)).await,
            "the write is still in progress"
        );

        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_message_that_answers_nothing_is_written_before_the_end_is_passed_on() {
        let mut rig = rig(&[]);
        let write = rig.start_writing(PROGRESS);
        assert!(!rig.ends_within(A_MOMENT).await);

        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_write_dropped_before_it_finishes_is_no_longer_counted() {
        let mut rig = rig(&[]);
        let write = rig.start_writing(RESULT_7);
        assert!(!rig.ends_within(A_MOMENT).await);

        write.abort();
        assert!(write.await.is_err(), "aborted");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_never_answered_is_waited_for_eleven_minutes() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;

        assert!(!rig.ends_within(NO_ANSWER_FOR - A_MOMENT).await);
        assert!(rig.ends_within(2 * A_MOMENT).await);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_starts_the_eleven_minutes_again() {
        let mut rig = rig(&[PING_7, PING_8]);
        rig.read_the_script(2).await;
        assert!(!rig.ends_within(NO_ANSWER_FOR - A_MOMENT).await);

        rig.write(RESULT_7).await.expect("written");
        assert!(
            !rig.ends_within(NO_ANSWER_FOR - A_MOMENT).await,
            "request 8 has its own eleven minutes from here"
        );
        assert!(rig.ends_within(2 * A_MOMENT).await);
    }

    #[tokio::test(start_paused = true)]
    async fn the_eleven_minutes_do_not_interrupt_a_write() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        let write = rig.start_writing(PROGRESS);

        assert!(
            !rig.ends_within(2 * NO_ANSWER_FOR).await,
            "request 7 is long overdue, and a message is still being written"
        );

        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
        assert!(
            rig.ends_within(A_MOMENT).await,
            "with nothing being written, the overdue request is given up"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_wait_can_be_dropped_and_asked_again() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        for _ in 0..5 {
            assert!(!rig.ends_within(A_MOMENT).await);
        }
        assert_eq!(
            rig.asked_after_the_end.load(Ordering::Acquire),
            0,
            "a stream that has ended is not read again"
        );

        rig.write(RESULT_7).await.expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
        assert!(rig.ends_within(Duration::ZERO).await, "and it stays ended");
    }

    /// A server whose `ping` takes eight seconds: longer than the library waits.
    #[derive(Clone)]
    struct Slow;

    impl ServerHandler for Slow {
        async fn ping(&self, _context: RequestContext<RoleServer>) -> Result<(), ErrorData> {
            tokio::time::sleep(Duration::from_secs(8)).await;
            Ok(())
        }
    }

    const SESSION: &str = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
        "\n",
    );

    /// What a client reads back when it sends [`SESSION`] and ends its input at once.
    async fn answers_to_a_session_that_ends_at_once(held: bool) -> String {
        let (client, server) = tokio::io::duplex(1 << 16);
        let (server_reads, server_writes) = tokio::io::split(server);
        let (mut client_reads, mut client_writes) = tokio::io::split(client);
        client_writes
            .write_all(SESSION.as_bytes())
            .await
            .expect("sent");
        client_writes.shutdown().await.expect("input ended");

        let stopped = if held {
            // As `hold` builds it, without this test process's own standard output.
            let transport = Held::over(
                AsyncRwTransport::new_server(server_reads, server_writes),
                Arc::new(Ledger::default()),
                Reader::Given(None),
            );
            let service = Slow.serve(transport).await;
            service.expect("served").waiting().await
        } else {
            let service = Slow.serve((server_reads, server_writes)).await;
            service.expect("served").waiting().await
        };
        stopped.expect("stopped");

        let mut answers = String::new();
        client_reads
            .read_to_string(&mut answers)
            .await
            .expect("read");
        answers
    }

    #[tokio::test(start_paused = true)]
    async fn a_call_that_outlasts_the_library_is_answered() {
        let answers = answers_to_a_session_that_ends_at_once(true).await;
        let lines: Vec<&str> = answers.lines().collect();
        assert_eq!(lines.len(), 2, "initialize and ping: {answers}");
        assert!(
            lines.get(1).is_some_and(|line| line.contains(r#""id":2"#)),
            "{answers}"
        );
    }

    /// Why this module exists. When this fails the library has changed, and the module
    /// may no longer be needed.
    #[tokio::test(start_paused = true)]
    async fn the_library_alone_drops_a_call_that_outlasts_its_five_seconds() {
        let answers = answers_to_a_session_that_ends_at_once(false).await;
        assert_eq!(answers.lines().count(), 1, "only initialize: {answers}");
    }

    /// Long enough for a reader's closing to be seen, and short enough to wait out when
    /// nothing is expected.
    #[cfg(unix)]
    const SEEN_WITHIN: Duration = Duration::from_secs(10);

    #[cfg(unix)]
    async fn has_gone_within(watched: &reader::Watched, within: Duration) -> bool {
        tokio::time::timeout(within, watched.has_gone())
            .await
            .is_ok()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_reader_of_a_pipe_has_gone_when_it_closes_its_end() {
        let (reads, writes) = io::pipe().expect("a pipe");
        let watched = reader::Watched::over(&writes).expect("a pipe can be watched");
        assert!(
            !has_gone_within(&watched, 4 * A_MOMENT).await,
            "it is still there"
        );

        drop(reads);
        assert!(has_gone_within(&watched, SEEN_WITHIN).await);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_reader_that_had_gone_before_the_watch_began_is_seen_at_once() {
        let (reads, writes) = io::pipe().expect("a pipe");
        drop(reads);
        let watched = reader::Watched::over(&writes).expect("a pipe can be watched");
        assert!(has_gone_within(&watched, SEEN_WITHIN).await);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn the_reader_of_a_socket_has_gone_when_it_closes_and_not_when_it_ends_its_input() {
        use std::net::Shutdown;
        use std::os::unix::net::UnixStream;

        let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");
        let watched = reader::Watched::over(&ours).expect("a socket can be watched");
        assert!(!has_gone_within(&watched, 4 * A_MOMENT).await);

        // A client that has sent everything and still reads: the end of our input.
        theirs.shutdown(Shutdown::Write).expect("half closed");
        assert!(
            !has_gone_within(&watched, 4 * A_MOMENT).await,
            "it still reads"
        );

        drop(theirs);
        assert!(has_gone_within(&watched, SEEN_WITHIN).await);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_reader_that_reads_is_not_taken_for_one_that_has_gone() {
        use std::io::{Read, Write};

        let (mut reads, mut writes) = io::pipe().expect("a pipe");
        let watched = reader::Watched::over(&writes).expect("a pipe can be watched");
        // Each read makes room, and room is the change the watch is woken by.
        for _ in 0..8 {
            writes.write_all(&[0; 4096]).expect("written");
            let mut taken = [0; 4096];
            reads.read_exact(&mut taken).expect("read");
            assert!(!has_gone_within(&watched, A_MOMENT).await);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_file_has_no_reader_to_watch() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _entered = runtime.enter();
        let nowhere = std::fs::File::create("/dev/null").expect("/dev/null");
        assert!(reader::Watched::over(&nowhere).is_none());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_reader_that_has_gone_ends_the_wait_with_a_call_still_running() {
        let (reads, writes) = io::pipe().expect("a pipe");
        let watched = reader::Watched::over(&writes).expect("a pipe can be watched");
        let mut rig = rig_watching(&[PING_7], Some(watched));
        rig.read_the_script(1).await;
        assert!(
            !rig.ends_within(4 * A_MOMENT).await,
            "the call runs and its reader waits"
        );

        drop(reads);
        assert!(rig.ends_within(SEEN_WITHIN).await);
        assert_eq!(rig.ledger.owed().len(), 1, "the call was never answered");
    }
}

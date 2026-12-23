//! The answers a program still owes when its input ends.
//!
//! The MCP library stops a session five seconds after its input ends, whatever is still
//! in flight. A call that needed longer lost its answer, and an answer the client read
//! slowly was cut in the middle of its line (#520). An MCP client has its answers before
//! it ends the input, so it never met this. A shell pipeline does:
//! `printf … | tn-opendata-mcp | less` ends the input before the first answer exists.
//!
//! [`Held`] wraps the transport and keeps the end of input from the library while a
//! request the library was handed is unanswered or a message is being written. From then
//! on the program finishes what it was given, writes it at the pace its reader takes it, and
//! stops when nothing is left, when its reader has gone, or when its time is up.
//!
//! # When the wait ends
//!
//! | What happened | What follows |
//! |---|---|
//! | Every request read has had its answer written, and nothing is being written | the library is told that the input ended, and stops at once |
//! | A write failed, or the reader of standard output closed its end | the library is told, and gives what is still owed the five seconds it always gave |
//! | Too many pings in a row had no answer (`pings.rs`, #547) | the same, though the input is still open; [`AFTER_A_FAILURE`] bounds it |
//! | The input ended [`TN_MCP_STDIO_EOF_GRACE_SECS`](GRACE_SETTING) ago | the program exits, whatever is unfinished (#536) |
//!
//! The last line is not this transport's to carry out: a reader that takes nothing can hold
//! the library in a write. [`Ledger::time_is_up`] says when, and `stdio_session.rs` stops then.
//!
//! # What is owed
//!
//! A request is owed from the moment the library is handed it until its response or its
//! error has been written, or has failed to be written. A request the client cancels is
//! no longer owed. A message the library has started to write is waited for whether or
//! not a request is owed for it, and so is the answer to a faulty line (`lines.rs`).
//!
//! A ping is neither (#537). It is not written once the input has ended, and one that was
//! being written then is given up. The cancellation of a ping is treated the same way. The
//! cancellation of a request the client sent, which ends a subscription, is part of its answer
//! (#547).
//!
//! "Written" means that the operating system took the bytes. What sits in a pipe or a
//! socket when the program exits is still there for the client to read.
//!
//! # What a message costs
//!
//! One lock and one set operation for a request, the same again for its answer, and two
//! atomic operations for each message written. Nothing is parsed here: the messages are
//! typed already. Standard output is watched only once the input has ended.

use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rmcp::RoleServer;
use rmcp::model::{
    ClientNotification, ClientRequest, JsonRpcMessage, RequestId, ServerNotification,
};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::lines::Lines;

/// The setting that bounds what happens after the input ends.
pub(crate) const GRACE_SETTING: &str = "TN_MCP_STDIO_EOF_GRACE_SECS";

/// How long the program may go on after its connection failed: the five seconds the library
/// gives what is in progress, and one to close.
const AFTER_A_FAILURE: Duration = Duration::from_secs(6);

/// What the transport knows about the requests it has handed to the library, and about the
/// session they belong to.
#[derive(Debug, Default)]
pub(crate) struct Ledger {
    /// The requests handed over and not yet answered.
    owed: Mutex<HashSet<RequestId>>,
    /// How many messages have been started and not finished, pings left out.
    writing: AtomicUsize,
    /// How many of those answer a faulty line, which no request in `owed` stands for.
    faulty: AtomicUsize,
    /// How many pings, or cancellations of one, have been started and not finished.
    pinging: AtomicUsize,
    /// Signalled when a message has been written or given up, for whoever waits on `pinging`.
    ping_written: Notify,
    /// How many pings got no answer in time.
    pub(crate) pings_unanswered: AtomicU64,
    /// Whether the client has answered a ping, in time or late, since this was last asked.
    ping_answered: AtomicBool,
    /// Whether the client can no longer be written to.
    gone: AtomicBool,
    /// Whether a write was given up part way and none has finished since. What was taken of it
    /// may still hold a thread, in a write to a client that reads nothing.
    given_up: AtomicBool,
    /// Signalled when `owed`, `writing` or `gone` changes in the direction the wait wants.
    changed: Notify,
    /// Whether the client has asked for the `initialize` handshake.
    handshake: AtomicBool,
    /// Cancelled when the client has said that the handshake is over.
    initialized: CancellationToken,
    /// Cancelled when the input has ended, or is no longer read.
    input_ended: CancellationToken,
    /// Cancelled when too many pings in a row had no answer.
    failed: CancellationToken,
    /// Set when the time after that is up. From then on no write is begun: stopping cancels
    /// the calls, and the client is not told that of answers the program dropped.
    stopping: AtomicBool,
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
                if matches!(request.request, ClientRequest::InitializeRequest(_)) {
                    self.handshake.store(true, Ordering::Release);
                }
                self.owed().insert(request.id.clone());
            }
            JsonRpcMessage::Notification(notification) => match &notification.notification {
                ClientNotification::CancelledNotification(cancelled) => {
                    if let Some(id) = &cancelled.params.request_id {
                        self.no_longer_owed(id);
                    }
                }
                // Sent before `initialize`, it ends no handshake.
                ClientNotification::InitializedNotification(_)
                    if self.handshake.load(Ordering::Acquire) =>
                {
                    self.initialized.cancel();
                }
                _ => {}
            },
            // A server's only requests are its pings.
            JsonRpcMessage::Response(_) => self.ping_answered.store(true, Ordering::Release),
            JsonRpcMessage::Error(error) => {
                if error.id.is_some() {
                    self.ping_answered.store(true, Ordering::Release);
                }
            }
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

    /// Treat the connection as failed: nothing more is read, and the client is taken to have
    /// gone.
    pub(crate) fn connection_has_failed(&self) {
        self.failed.cancel();
        self.client_has_gone();
        self.input_ended.cancel();
    }

    /// Whether [`Self::connection_has_failed`] was called.
    pub(crate) fn has_failed(&self) -> bool {
        self.failed.is_cancelled()
    }

    /// Whether the client has answered a ping since the last call.
    pub(crate) fn take_ping_answered(&self) -> bool {
        self.ping_answered.swap(false, Ordering::AcqRel)
    }

    /// Wait until the end of input may be passed on. See the module's table.
    ///
    /// `reader` is what the wait keeps from the moment the input ended. It lives in the
    /// transport, so the wait can be dropped and started again.
    async fn until_nothing_is_owed(&self, reader: Option<&reader::Watched>) {
        loop {
            let owed = self.owed().len();
            let writing = self.writing.load(Ordering::Acquire);
            if (owed == 0 && writing == 0) || self.gone.load(Ordering::Acquire) {
                return;
            }
            tokio::select! {
                () = self.changed.notified() => {}
                () = reader::gone(reader) => self.client_has_gone(),
            }
        }
    }

    /// Wait until the input has ended, or is no longer read.
    pub(crate) async fn until_the_input_ends(&self) {
        self.input_ended.cancelled().await;
    }

    /// Wait until the client has asked for the handshake and said that it is over.
    pub(crate) async fn until_initialized(&self) {
        self.initialized.cancelled().await;
    }

    /// Whether a ping, or the cancellation of one, is still being written.
    fn a_ping_is_being_written(&self) -> bool {
        self.pinging.load(Ordering::Acquire) > 0
    }

    /// Wait until no ping, and no cancellation of one, is being written.
    pub(crate) async fn until_no_ping_is_being_written(&self) {
        while self.a_ping_is_being_written() {
            self.ping_written.notified().await;
        }
    }

    /// Wait until `grace` has passed since the input ended, or [`AFTER_A_FAILURE`] since the
    /// connection failed, and say how many answers are unfinished then.
    pub(crate) async fn time_is_up(&self, grace: Duration) -> usize {
        self.until_the_input_ends().await;
        let time = if self.has_failed() {
            AFTER_A_FAILURE
        } else {
            grace
        };
        tokio::time::sleep(time).await;
        self.stopping.store(true, Ordering::Release);
        self.unfinished()
    }

    /// How many answers are owed or not wholly written.
    pub(crate) fn unfinished(&self) -> usize {
        self.owed().len() + self.faulty.load(Ordering::Acquire)
    }

    /// Whether a write that was given up may still hold a thread.
    pub(crate) fn a_write_was_given_up(&self) -> bool {
        self.given_up.load(Ordering::Acquire)
    }

    /// Wait until the answer to every faulty line has been written, or the client has gone.
    pub(crate) async fn until_faulty_lines_are_answered(&self) {
        while self.faulty.load(Ordering::Acquire) > 0 && !self.gone.load(Ordering::Acquire) {
            self.changed.notified().await;
        }
    }

    /// Count the answer to a faulty line, written by `sending`, until it is written.
    pub(crate) fn answering_a_faulty_line<E>(
        self: &Arc<Self>,
        sending: impl Future<Output = Result<(), E>> + Send + 'static,
    ) -> impl Future<Output = Result<(), E>> + Send + 'static
    where
        E: Send + 'static,
    {
        let faulty = Counted::one_more(self, |ledger| &ledger.faulty);
        let writing = Counted::one_more(self, |ledger| &ledger.writing);
        let ledger = Arc::clone(self);
        async move {
            let sent = sending.await;
            if sent.is_err() {
                ledger.client_has_gone();
            }
            drop((faulty, writing));
            sent
        }
    }
}

/// One message being written, counted in one of the ledger's counters for as long as this
/// value lives.
struct Counted {
    ledger: Arc<Ledger>,
    counter: fn(&Ledger) -> &AtomicUsize,
}

impl Counted {
    /// Count one more message in `counter`.
    fn one_more(ledger: &Arc<Ledger>, counter: fn(&Ledger) -> &AtomicUsize) -> Self {
        counter(ledger).fetch_add(1, Ordering::AcqRel);
        Self {
            ledger: Arc::clone(ledger),
            counter,
        }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        (self.counter)(&self.ledger).fetch_sub(1, Ordering::AcqRel);
        self.ledger.changed.notify_one();
        self.ledger.ping_written.notify_one();
    }
}

/// One write, from its first poll. Dropped before it [ended](Self::ended), it was given up.
struct Write {
    ledger: Arc<Ledger>,
    ended: bool,
}

impl Write {
    fn begin(ledger: &Arc<Ledger>) -> Self {
        Self {
            ledger: Arc::clone(ledger),
            ended: false,
        }
    }

    /// The write ended. The writer takes one message at a time and flushes what an earlier
    /// one left, so nothing given up before is still in the way.
    fn ended(mut self) {
        self.ended = true;
        self.ledger.given_up.store(false, Ordering::Release);
    }
}

impl Drop for Write {
    fn drop(&mut self) {
        if !self.ended {
            self.ledger.given_up.store(true, Ordering::Release);
        }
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
    /// Set when the input ended: standard output, watched for its reader going away, where
    /// that can be watched. From then on `inner` is not asked again.
    ended: Option<Option<reader::Watched>>,
    /// Whether the library has been told that the input ended.
    told: bool,
}

/// The library's transport over `reader` and `writer`, with faulty lines answered and the
/// end of input held back while an answer is owed. `writer` must write to this process's
/// standard output: that is the stream watched for its reader going away.
pub(crate) fn hold<R, W>(reader: R, writer: W, ledger: &Arc<Ledger>) -> Held<Lines<R, W>>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    Held::over(
        Lines::new(reader, writer, Arc::clone(ledger)),
        Arc::clone(ledger),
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
        // A server's only requests are its pings. It cancels those, and the client's own
        // subscriptions, which are still owed then.
        let ping = match &item {
            JsonRpcMessage::Request(_) => true,
            JsonRpcMessage::Notification(notification) => match &notification.notification {
                ServerNotification::CancelledNotification(cancelled) => !cancelled
                    .params
                    .request_id
                    .as_ref()
                    .is_some_and(|id| self.ledger.owed().contains(id)),
                _ => false,
            },
            JsonRpcMessage::Response(_) | JsonRpcMessage::Error(_) => false,
        };
        let answers = match &item {
            JsonRpcMessage::Response(response) => Some(response.id.clone()),
            JsonRpcMessage::Error(error) => error.id.clone(),
            JsonRpcMessage::Request(_) | JsonRpcMessage::Notification(_) => None,
        };
        // Counted from here and not from the first poll: the library runs this future as
        // a task of its own, and the message is in flight from the moment it exists.
        let counted = Counted::one_more(
            &self.ledger,
            if ping {
                |ledger| &ledger.pinging
            } else {
                |ledger| &ledger.writing
            },
        );
        let sending = self.inner.send(item);
        let ledger = Arc::clone(&self.ledger);
        async move {
            let sent = if ledger.stopping.load(Ordering::Acquire) {
                Ok(())
            } else if ping && ledger.input_ended.is_cancelled() {
                // Not begun after the input ended.
                Ok(())
            } else if ping {
                // Given up when the input ends. What the library's writer already took of it
                // stays there, in front of the next answer.
                let write = Write::begin(&ledger);
                tokio::select! {
                    biased;
                    () = ledger.until_the_input_ends() => Ok(()),
                    sent = sending => {
                        write.ended();
                        sent
                    }
                }
            } else {
                let write = Write::begin(&ledger);
                let sent = sending.await;
                write.ended();
                sent
            };
            if sent.is_err() {
                ledger.client_has_gone();
            }
            if let Some(id) = &answers {
                ledger.no_longer_owed(id);
            }
            drop(counted);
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
            let message = tokio::select! {
                biased;
                () = self.ledger.failed.cancelled() => None,
                message = self.inner.receive() => message,
            };
            if let Some(message) = message {
                self.ledger.handed_over(&message);
                return Some(message);
            }
            self.ended = Some(self.reader.watched());
            self.ledger.input_ended.cancel();
        }
        if let Some(reader) = &self.ended {
            self.ledger.until_nothing_is_owed(reader.as_ref()).await;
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
    const CANCEL_8: &str =
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":8}}"#;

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
        /// Whether the script is followed by silence and not by the end.
        stays_open: bool,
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
            if self.stays_open {
                return std::future::pending().await;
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

    /// As [`rig`], with an input that does not end after the script.
    fn rig_with_open_input(script: &[&str]) -> Rig {
        let mut rig = rig(script);
        rig.held.inner.stays_open = true;
        rig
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
            stays_open: false,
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

        // The transport has no clock of its own: `Ledger::time_is_up` is what ends this.
        assert!(!rig.ends_within(Duration::from_secs(3600)).await);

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

    /// Ten seconds, the setting's default.
    const GRACE: Duration = Duration::from_secs(10);

    #[tokio::test(start_paused = true)]
    async fn the_time_runs_from_the_end_of_input_and_an_answer_does_not_start_it_again() {
        let mut rig = rig(&[PING_7, PING_8]);
        let ledger = Arc::clone(&rig.ledger);
        let time = tokio::spawn(async move { ledger.time_is_up(GRACE).await });
        rig.read_the_script(2).await;
        tokio::time::sleep(10 * GRACE).await;
        assert!(!time.is_finished(), "the input has not ended");

        assert!(!rig.ends_within(GRACE / 2).await);
        rig.write(RESULT_7).await.expect("written");
        assert!(!rig.ends_within(GRACE / 2 - A_MOMENT).await);
        assert!(!time.is_finished(), "a moment early");
        assert!(!rig.ends_within(2 * A_MOMENT).await);
        assert!(time.is_finished(), "a moment late");
        assert_eq!(time.await.expect("joined"), 1, "request 8 was dropped");
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_nobody_takes_is_counted_when_the_time_is_up() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        let _write = rig.start_writing(RESULT_7);
        let _faulty = tokio::spawn(
            rig.ledger
                .answering_a_faulty_line(std::future::pending::<io::Result<()>>()),
        );
        assert!(!rig.ends_within(A_MOMENT).await);
        assert_eq!(rig.ledger.time_is_up(GRACE).await, 2);
    }

    #[tokio::test(start_paused = true)]
    async fn no_answer_is_begun_once_the_time_is_up() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ends_within(A_MOMENT).await);
        assert_eq!(rig.ledger.time_is_up(GRACE).await, 1);
        // The write would wait for ever: no permit is given.
        let write = rig.start_writing(ERROR_7);
        let ended = tokio::time::timeout(A_MOMENT, write).await;
        ended
            .expect("not begun")
            .expect("joined")
            .expect("no error");
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_to_a_faulty_line_holds_the_end_of_input() {
        let mut rig = rig(&[]);
        let (written, writes) = tokio::sync::oneshot::channel::<()>();
        let answer = tokio::spawn(rig.ledger.answering_a_faulty_line(async move {
            let _ = writes.await;
            Ok::<(), io::Error>(())
        }));
        assert!(!rig.ends_within(A_MOMENT).await);
        written.send(()).expect("waiting");
        answer.await.expect("joined").expect("written");
        assert!(rig.ends_within(Duration::ZERO).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_ping_being_written_does_not_hold_the_end_of_input() {
        let mut rig = rig(&[]);
        let write = rig.start_writing(PING_7);
        tokio::time::sleep(A_MOMENT).await;
        assert!(rig.ledger.a_ping_is_being_written());
        assert!(rig.ends_within(Duration::ZERO).await);
        write.await.expect("joined").expect("given up, not failed");
        assert!(!rig.ledger.a_ping_is_being_written());
        assert!(rig.ledger.a_write_was_given_up());
        rig.write(RESULT_7).await.expect("written");
        assert!(!rig.ledger.a_write_was_given_up(), "it is out of the way");
    }

    #[tokio::test(start_paused = true)]
    async fn the_next_ping_waits_for_the_last_one_to_be_written() {
        let mut rig = rig(&[]);
        rig.ledger.until_no_ping_is_being_written().await;
        let write = rig.start_writing(CANCEL_7);
        let written = rig.ledger.until_no_ping_is_being_written();
        assert!(tokio::time::timeout(A_MOMENT, written).await.is_err());
        rig.writes.may_finish.add_permits(1);
        let written = rig.ledger.until_no_ping_is_being_written();
        let in_time = tokio::time::timeout(A_MOMENT, written).await;
        in_time.expect("told of the end of the write");
        write.await.expect("joined").expect("written");
    }

    #[tokio::test(start_paused = true)]
    async fn no_ping_is_written_after_the_end_of_input() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ends_within(A_MOMENT).await, "an answer is owed");
        // The write would wait for ever: no permit is given.
        for late in [PING_8, CANCEL_8] {
            tokio::time::timeout(A_MOMENT, rig.held.send(from_server(late)))
                .await
                .expect("not written")
                .expect("not failed");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_cancellation_of_a_client_request_is_written_after_the_end_of_input() {
        let mut rig = rig(&[PING_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ends_within(A_MOMENT).await, "an answer is owed");
        let write = rig.start_writing(CANCEL_7);
        tokio::time::sleep(A_MOMENT).await;
        assert!(!write.is_finished(), "held back as a ping's would be");
        assert!(!rig.ledger.a_ping_is_being_written());
        rig.writes.may_finish.add_permits(1);
        write.await.expect("joined").expect("written");
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_connection_ends_the_input_whatever_is_owed() {
        let mut rig = rig_with_open_input(&[PING_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ends_within(A_MOMENT).await, "the input is open");
        rig.ledger.connection_has_failed();
        assert!(rig.ends_within(Duration::ZERO).await);
        // The setting is for an input that ended, and says nothing here.
        let began = tokio::time::Instant::now();
        assert_eq!(rig.ledger.time_is_up(100 * GRACE).await, 1);
        assert_eq!(began.elapsed(), AFTER_A_FAILURE);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_from_the_client_is_noted_once() {
        let mut rig = rig(&[PING_7, RESULT_7, ERROR_7]);
        rig.read_the_script(1).await;
        assert!(!rig.ledger.take_ping_answered(), "a request is no answer");
        for _ in 0..2 {
            rig.read_the_script(1).await;
            assert!(rig.ledger.take_ping_answered());
            assert!(!rig.ledger.take_ping_answered());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_handshake_is_over_only_after_it_was_asked_for() {
        const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#;
        const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        let mut rig = rig(&[INITIALIZED, INITIALIZE, INITIALIZED]);
        rig.read_the_script(2).await;
        assert!(!rig.ledger.initialized.is_cancelled());
        rig.read_the_script(1).await;
        assert!(rig.ledger.initialized.is_cancelled());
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
            let ledger = Arc::new(Ledger::default());
            let transport = Held::over(
                Lines::new(server_reads, server_writes, Arc::clone(&ledger)),
                ledger,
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

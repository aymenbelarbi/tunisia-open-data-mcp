//! The lines a client sends over stdio, and the answers to the faulty ones (#535).
//!
//! The SDK reads a line that is not JSON and says nothing, and answers a line that is JSON
//! and not a message without the `id` the line carried. A client that waits for either
//! waits for ever. [`Lines`] judges each line before the SDK reads it:
//!
//! | The line | What happens |
//! |---|---|
//! | empty, or only spaces | nothing |
//! | a message | the SDK is handed it |
//! | not JSON | answered `-32700` "Parse error", with no `id` |
//! | JSON and not a message | answered `-32600` "Invalid request", with the line's `id` where it is one |
//! | longer than [`DEFAULT_MAX_LINE_LENGTH`] | left to the SDK, which discards it as it comes |
//!
//! Whether a line is a message is decided by reading it as the SDK's own message type, once:
//! the result is what the SDK is handed. So nothing is parsed twice, and nothing passes here
//! that the SDK would refuse.
//!
//! A faulty line never reaches the SDK. It cannot end the session, and before the handshake
//! it does not count as the first request.
//!
//! # How a line gets past the SDK's own reader
//!
//! The SDK's transport stays in use for what it writes, and for the lines that are too long.
//! It reads through a [`Sieve`], which keeps every line of ordinary length to itself and
//! leaves what it found in a slot. [`Lines::receive`] looks in the slot whenever the SDK's
//! reader says that it has nothing yet.

use std::future::{Future, poll_fn};
use std::io;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, ready};

use rmcp::RoleServer;
use rmcp::model::{ErrorData, JsonRpcMessage, RequestId};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::transport::async_rw::{AsyncRwTransport, DEFAULT_MAX_LINE_LENGTH};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::task::JoinSet;

use crate::owed::Ledger;

/// How many answers to faulty lines may be waiting to be written. At this many, nothing more
/// is read until one has been: a client that sends faulty lines and reads no answer is held
/// back by its own full pipe, and costs no more memory.
const MOST_WAITING: usize = 1024;

/// The same bound in bytes of repeated `id`: one may be as long as a line, and is held until
/// its answer is written.
const MOST_WAITING_BYTES: usize = DEFAULT_MAX_LINE_LENGTH;

/// How much is asked of the input at once.
const CHUNK: usize = 8 * 1024;

/// The largest line buffer kept from one line to the next.
const KEPT: usize = 64 * 1024;

/// A UTF-8 byte order mark, which a reader of JSON may ignore.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// What a line turned out to be.
#[derive(Debug)]
enum Found {
    /// A message for the SDK.
    Message(RxJsonRpcMessage<RoleServer>),
    /// Not a message. This is its answer.
    Faulty(TxJsonRpcMessage<RoleServer>),
}

/// What `line` is, or `None` for a blank one.
fn judge(line: &[u8]) -> Option<Found> {
    let line = line.strip_prefix(BYTE_ORDER_MARK).unwrap_or(line);
    let line = line.trim_ascii();
    if line.is_empty() {
        return None;
    }
    let refused = match serde_json::from_slice::<RxJsonRpcMessage<RoleServer>>(line) {
        Ok(message) => return Some(Found::Message(message)),
        Err(error) => error,
    };
    let answer = match serde_json::from_slice::<serde_json::Value>(line) {
        Ok(value) => {
            // An id the protocol allows and this program can repeat exactly: a string, or a
            // whole number of 64 bits. Any other value is answered as an absent one is.
            let id = value
                .get("id")
                .and_then(|id| serde_json::from_value::<RequestId>(id.clone()).ok());
            JsonRpcMessage::error(ErrorData::invalid_request("Invalid request", None), id)
        }
        Err(_) => JsonRpcMessage::error(ErrorData::parse_error("Parse error", None), None),
    };
    // What the reader said and where, never the line: it is the client's text.
    tracing::debug!(
        line = refused.line(),
        column = refused.column(),
        bytes = line.len(),
        "a line on standard input is not a message; answered with an error"
    );
    Some(Found::Faulty(answer))
}

/// Where the sieve leaves what it found, for [`Lines::receive`] to take.
type Slot = Arc<Mutex<Option<Found>>>;

/// Take what is in `slot`.
fn take(slot: &Slot) -> Option<Found> {
    slot.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The input, read a chunk at a time.
#[derive(Debug)]
struct Source<R> {
    inner: R,
    chunk: Vec<u8>,
    /// How much of `chunk` was read, and how much of that has been used.
    filled: usize,
    used: usize,
}

impl<R: AsyncRead + Unpin> Source<R> {
    /// What has been read and not used, reading more when that is nothing. Empty at the end.
    fn poll_unused(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<&[u8]>> {
        if self.used >= self.filled {
            let mut into = ReadBuf::new(&mut self.chunk);
            ready!(Pin::new(&mut self.inner).poll_read(cx, &mut into))?;
            self.filled = into.filled().len();
            self.used = 0;
        }
        Poll::Ready(Ok(self
            .chunk
            .get(self.used..self.filled)
            .unwrap_or_default()))
    }
}

/// The input as the SDK reads it: only the lines that are too long, and the end.
///
/// `poll_read` answers "nothing yet" when it has put something in the slot, without
/// arranging to be woken. Whoever polls it must look in the slot, and [`Lines`] does.
#[derive(Debug)]
struct Sieve<R> {
    source: Source<R>,
    /// The line so far.
    line: Vec<u8>,
    /// While a line that is too long passes through: how much of `line` has.
    passing: Option<usize>,
    longest: usize,
    slot: Slot,
}

impl<R: AsyncRead + Unpin> Sieve<R> {
    fn new(inner: R, longest: usize, slot: Slot) -> Self {
        Self {
            source: Source {
                inner,
                chunk: vec![0; CHUNK],
                filled: 0,
                used: 0,
            },
            line: Vec::new(),
            passing: None,
            longest,
            slot,
        }
    }

    /// Hand `buf` the next part of the line that is too long, of which `already` bytes of
    /// what had been kept were handed over before.
    fn poll_pass(
        &mut self,
        already: usize,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let room = buf.remaining();
        // First what had been kept of it.
        let kept = self.line.get(already..).unwrap_or_default();
        if !kept.is_empty() {
            let part = kept.get(..room).unwrap_or(kept);
            buf.put_slice(part);
            self.passing = Some(already + part.len());
            return Poll::Ready(Ok(()));
        }
        self.line.clear();
        self.line.shrink_to(KEPT);
        self.passing = Some(0);
        // Then the rest as it comes, up to its end and no further.
        let unused = ready!(self.source.poll_unused(cx))?;
        let end = unused.iter().position(|byte| *byte == b'\n');
        let rest = end.map_or(unused.len(), |at| at + 1);
        let taken = rest.min(room);
        buf.put_slice(unused.get(..taken).unwrap_or_default());
        self.source.used += taken;
        if end.is_some() && taken == rest {
            self.passing = None;
        }
        Poll::Ready(Ok(()))
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for Sieve<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            if let Some(already) = this.passing {
                return this.poll_pass(already, cx, buf);
            }
            let unused = ready!(this.source.poll_unused(cx))?;
            if unused.is_empty() {
                // The end. A last line with no end of its own is not a line.
                return Poll::Ready(Ok(()));
            }
            let end = unused.iter().position(|byte| *byte == b'\n');
            let taken = end.map_or(unused.len(), |at| at + 1);
            if this.line.len().saturating_add(taken) > this.longest {
                this.passing = Some(0);
                continue;
            }
            this.line
                .extend_from_slice(unused.get(..taken).unwrap_or_default());
            this.source.used += taken;
            if end.is_none() {
                continue;
            }
            let found = judge(&this.line);
            this.line.clear();
            this.line.shrink_to(KEPT);
            if found.is_some() {
                *this.slot.lock().unwrap_or_else(PoisonError::into_inner) = found;
                return Poll::Pending;
            }
        }
    }
}

/// The SDK's transport over the client's lines, with the faulty ones answered here.
pub(crate) struct Lines<R: AsyncRead + Unpin, W: AsyncWrite> {
    inner: AsyncRwTransport<RoleServer, Sieve<R>, W>,
    slot: Slot,
    /// Told of every answer written here, so that the end of input waits for it.
    ledger: Arc<Ledger>,
    /// The answers to faulty lines being written. Each gives back the length of its id.
    answering: JoinSet<usize>,
    /// The bytes of the ids in `answering`.
    waiting_bytes: usize,
}

/// The SDK drops the transport of a session it refuses to open. The answers begun by then are
/// still written, and `stdio_session.rs` waits for them.
impl<R: AsyncRead + Unpin, W: AsyncWrite> Drop for Lines<R, W> {
    fn drop(&mut self) {
        self.answering.detach_all();
    }
}

impl<R, W> Lines<R, W>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    /// The client's lines from `reader`, and what is written to it through `writer`.
    pub(crate) fn new(reader: R, writer: W, ledger: Arc<Ledger>) -> Self {
        Self::with_longest(reader, writer, ledger, DEFAULT_MAX_LINE_LENGTH)
    }

    /// [`Self::new`] with the longest line given, so that a test need not send 16 MiB.
    fn with_longest(reader: R, writer: W, ledger: Arc<Ledger>, longest: usize) -> Self {
        let slot = Slot::default();
        let sieve = Sieve::new(reader, longest, Arc::clone(&slot));
        Self {
            inner: AsyncRwTransport::new_server(sieve, writer).with_max_line_length(longest),
            slot,
            ledger,
            answering: JoinSet::new(),
            waiting_bytes: 0,
        }
    }

    /// Whether nothing more may be read until an answer has been written.
    fn full(&self) -> bool {
        self.answering.len() >= MOST_WAITING || self.waiting_bytes >= MOST_WAITING_BYTES
    }

    /// Take an answer that is no longer waiting off the count.
    fn written(&mut self, answer: Result<usize, tokio::task::JoinError>) {
        self.waiting_bytes = self
            .waiting_bytes
            .saturating_sub(answer.unwrap_or_default());
    }

    /// Start writing `answer`, on the writer every other answer goes through.
    fn answer(&mut self, answer: TxJsonRpcMessage<RoleServer>) {
        let bytes = match &answer {
            JsonRpcMessage::Error(error) => match &error.id {
                Some(RequestId::String(id)) => id.len(),
                _ => 0,
            },
            _ => 0,
        };
        self.waiting_bytes = self.waiting_bytes.saturating_add(bytes);
        let sending = self.inner.send(answer);
        let counted = self.ledger.answering_a_faulty_line(sending);
        self.answering.spawn(async move {
            // A failure is already in the ledger, which stops the program for it.
            let _ = counted.await;
            bytes
        });
    }
}

impl<R, W> Transport<RoleServer> for Lines<R, W>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    type Error = io::Error;

    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
        self.inner.send(item)
    }

    // Dropped and made again by the SDK's `select!`. Nothing is lost by that: what has been
    // read is in the sieve, and what was found is returned by the poll that found it.
    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        loop {
            while let Some(answer) = self.answering.try_join_next() {
                self.written(answer);
            }
            while self.full() {
                let Some(answer) = self.answering.join_next().await else {
                    break;
                };
                self.written(answer);
            }
            let next = {
                let mut reading = pin!(self.inner.receive());
                let slot = &self.slot;
                poll_fn(|cx| match reading.as_mut().poll(cx) {
                    Poll::Ready(message) => Poll::Ready(Err(message)),
                    Poll::Pending => take(slot).map_or(Poll::Pending, |it| Poll::Ready(Ok(it))),
                })
                .await
            };
            match next {
                Ok(Found::Message(message)) => return Some(message),
                Ok(Found::Faulty(answer)) => self.answer(answer),
                // The end, or what the SDK made of a line that was too long.
                Err(message) => return message,
            }
        }
    }

    async fn close(&mut self) -> Result<(), Self::Error> {
        // One of these may hold the writer, which the SDK's own closing waits for.
        self.answering.shutdown().await;
        self.inner.close().await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream};

    use super::*;

    const PARSE_ERROR: &str =
        r#"{"jsonrpc":"2.0","error":{"code":-32700,"message":"Parse error"}}"#;
    const INVALID: &str =
        r#"{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid request"}}"#;

    fn invalid_with(id: &Value) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "Invalid request"}})
    }

    /// The answer `line` gets, or `None` when it is blank. A message fails the test.
    fn answer_to(line: &[u8]) -> Option<String> {
        match judge(line)? {
            Found::Faulty(answer) => Some(serde_json::to_string(&answer).expect("JSON")),
            Found::Message(message) => panic!("taken for a message: {message:?}"),
        }
    }

    #[test]
    fn a_blank_line_is_nothing() {
        for blank in ["", "\n", "\r\n", "  \t \n", "\u{feff}\n"] {
            assert!(judge(blank.as_bytes()).is_none(), "{blank:?}");
        }
    }

    #[test]
    fn what_is_not_json_is_a_parse_error_with_no_id() {
        let not_utf8 = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"\xff\"}\n";
        for line in [
            b"{bad\n".as_slice(),
            b"hello\n",
            b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"\n",
            b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"} {}\n",
            not_utf8,
        ] {
            assert_eq!(
                answer_to(line).as_deref(),
                Some(PARSE_ERROR),
                "{}",
                String::from_utf8_lossy(line)
            );
        }
    }

    #[test]
    fn json_that_is_no_message_is_invalid_with_the_id_it_carried() {
        for (line, id) in [
            (r#"{"jsonrpc":"1.0","id":7,"method":"ping"}"#, json!(7)),
            (r#"{"id":7,"method":"ping"}"#, json!(7)),
            (r#"{"jsonrpc":"2.0","id":"abc"}"#, json!("abc")),
            (r#"{"jsonrpc":"2.0","id":-3,"method":5}"#, json!(-3)),
            (r#"{"jsonrpc":"2.0","id":7,"method":null}"#, json!(7)),
            (
                r#"{"jsonrpc":"2.0","id":7,"method":"ping","result":{}}"#,
                json!(7),
            ),
        ] {
            let answer = answer_to(line.as_bytes()).expect("answered");
            let answer: Value = serde_json::from_str(&answer).expect("JSON");
            assert_eq!(answer, invalid_with(&id), "{line}");
        }
    }

    #[test]
    fn an_id_that_is_none_is_not_repeated() {
        for line in [
            "[1,2]",
            "[]",
            "7",
            "null",
            r#""ping""#,
            "{}",
            r#"{"jsonrpc":"2.0"}"#,
            r#"{"jsonrpc":"1.0","method":"notifications/initialized"}"#,
            r#"[{"jsonrpc":"2.0","id":7,"method":"ping"}]"#,
            r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":{"a":1},"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":18446744073709551615,"method":"ping"}"#,
        ] {
            assert_eq!(
                answer_to(line.as_bytes()).as_deref(),
                Some(INVALID),
                "{line}"
            );
        }
    }

    #[test]
    fn a_message_is_handed_on() {
        for line in [
            r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#,
            "  {\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}  \r",
            "\u{feff}{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}",
            r#"{"jsonrpc":"2.0","id":7,"method":"no/such/method","params":{"a":1}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":7,"result":{}}"#,
            r#"{"jsonrpc":"2.0","error":{"code":-32700,"message":"Parse error"}}"#,
        ] {
            assert!(
                matches!(judge(line.as_bytes()), Some(Found::Message(_))),
                "{line}"
            );
        }
    }

    /// A client's end of a pipe and [`Lines`] over the other, with short lines the longest.
    fn over_a_pipe(longest: usize, holds: usize) -> (DuplexStream, DuplexStream, Rig) {
        let (to_program, reads) = tokio::io::duplex(1 << 16);
        let (writes, from_program) = tokio::io::duplex(holds);
        let ledger = Arc::new(Ledger::default());
        let lines = Lines::with_longest(reads, writes, ledger, longest);
        (to_program, from_program, lines)
    }

    type Rig = Lines<DuplexStream, DuplexStream>;

    const PING: &str = "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n";

    fn id_of(message: Option<RxJsonRpcMessage<RoleServer>>) -> Option<RequestId> {
        match message? {
            JsonRpcMessage::Request(request) => Some(request.id),
            other => panic!("not a request: {other:?}"),
        }
    }

    #[tokio::test]
    async fn each_faulty_line_gets_one_answer_and_the_message_between_them_is_received() {
        let (mut client, mut answers, mut lines) = over_a_pipe(1 << 20, 1 << 16);
        client
            .write_all(format!("{{bad\n\n{PING}[1,2]\n{PING}").as_bytes())
            .await
            .expect("sent");
        drop(client);
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        assert!(lines.receive().await.is_none(), "the end");
        while lines.answering.join_next().await.is_some() {}
        drop(lines);
        let mut written = String::new();
        answers.read_to_string(&mut written).await.expect("read");
        let mut written: Vec<&str> = written.lines().collect();
        written.sort_unstable();
        let mut expected = [PARSE_ERROR, INVALID];
        expected.sort_unstable();
        assert_eq!(written, expected);
    }

    #[tokio::test]
    async fn a_line_that_arrives_in_pieces_is_one_line() {
        let (mut client, _answers, mut lines) = over_a_pipe(1 << 20, 1 << 16);
        for byte in PING.trim_end().as_bytes() {
            client.write_all(&[*byte]).await.expect("sent");
            // Dropped in the middle of the line, as the SDK's loop drops it.
            let early = tokio::time::timeout(Duration::from_micros(10), lines.receive()).await;
            assert!(early.is_err(), "received before the end of the line");
        }
        client.write_all(b"\n").await.expect("sent");
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
    }

    #[tokio::test]
    async fn a_line_over_the_cap_is_left_to_the_sdk_and_the_next_one_is_read() {
        let (mut client, mut answers, mut lines) = over_a_pipe(100, 1 << 16);
        let padding = "x".repeat(CHUNK + 500);
        // The SDK finds the id of a request that is too long and answers it once; a line it
        // can make nothing of it discards.
        let long = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\",\"params\":{{\"x\":\"{padding}\"}}}}\n"
        );
        client
            .write_all(format!("{long}{padding}\n{PING}").as_bytes())
            .await
            .expect("sent");
        drop(client);
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        assert!(lines.receive().await.is_none(), "the end");
        drop(lines);
        let mut written = String::new();
        answers.read_to_string(&mut written).await.expect("read");
        let written: Vec<Value> = written
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON"))
            .collect();
        assert_eq!(written, [invalid_with(&json!(9))]);
    }

    /// Nobody reads the answers: past the bound, the input is no longer read either.
    #[tokio::test]
    async fn answers_nobody_reads_stop_the_reading() {
        let (mut client, mut answers, mut lines) = over_a_pipe(1 << 20, 64);
        let sent = 2 * MOST_WAITING;
        let flood = "{\n".repeat(sent) + PING;
        client.write_all(flood.as_bytes()).await.expect("sent");
        let stuck = tokio::time::timeout(Duration::from_millis(300), lines.receive()).await;
        assert!(stuck.is_err(), "the ping behind the flood was reached");
        assert_eq!(lines.answering.len(), MOST_WAITING);

        let reader = tokio::spawn(async move {
            let mut written = String::new();
            answers.read_to_string(&mut written).await.expect("read");
            written
        });
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        while lines.answering.join_next().await.is_some() {}
        drop(lines);
        assert_eq!(reader.await.expect("joined").lines().count(), sent);
    }

    /// The ids are held too, and one may be as long as a line.
    #[tokio::test]
    async fn long_ids_nobody_reads_stop_the_reading() {
        let (mut client, mut answers, mut lines) = over_a_pipe(DEFAULT_MAX_LINE_LENGTH, 1 << 16);
        let long = MOST_WAITING_BYTES / 4;
        let faulty = format!("{{\"id\":\"{}\"}}\n", "x".repeat(long));
        let client = tokio::spawn(async move {
            for _ in 0..8 {
                client.write_all(faulty.as_bytes()).await.expect("sent");
            }
            client.write_all(PING.as_bytes()).await.expect("sent");
        });
        let stuck = tokio::time::timeout(Duration::from_secs(3), lines.receive()).await;
        assert!(stuck.is_err(), "the ping behind the ids was reached");
        assert_eq!(lines.answering.len(), 4);

        let reader = tokio::spawn(async move {
            let mut written = Vec::new();
            answers.read_to_end(&mut written).await.expect("read");
            written.len()
        });
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        client.await.expect("joined");
        drop(lines);
        assert!(reader.await.expect("joined") > 8 * long);
    }
}

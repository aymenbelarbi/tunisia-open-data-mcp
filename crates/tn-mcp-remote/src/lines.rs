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
//! | longer than [`DEFAULT_MAX_LINE_LENGTH`] | discarded as it comes, and answered `-32600` with the limit when it ends, with the `id` its first [`START`] bytes show (#547) |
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
//! The SDK's transport stays in use for what it writes. It reads through a [`Sieve`], which
//! keeps every line to itself and leaves what it found in a slot. [`Lines::receive`] looks in
//! the slot whenever the SDK's reader says that it has nothing yet.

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
use serde::de::{Deserializer as _, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;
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

/// How much of the start of a line that is too long is read for its `id`.
const START: usize = 8 * 1024;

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
    let answer = match serde_json::from_slice::<Value>(line) {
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

/// The top-level members `id` of an object that may be cut short, as far as it was read.
#[derive(Default)]
struct Ids {
    seen: usize,
    last: Option<RequestId>,
}

impl<'de> Visitor<'de> for &mut Ids {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<(), A::Error> {
        while let Some(name) = members.next_key::<String>()? {
            if name != "id" {
                members.next_value::<IgnoredAny>()?;
                continue;
            }
            // Counted before its value is read: a second one leaves the line without an id
            // whatever its value is.
            self.seen += 1;
            self.last = match members.next_value::<Value>()? {
                Value::String(id) => Some(RequestId::String(id.into())),
                // Written as a whole number: `7.0` and `7e0` are none.
                Value::Number(id) => id.as_i64().map(RequestId::Number),
                _ => None,
            };
        }
        Ok(())
    }
}

/// The `id` of the line that begins with `start`: the value of its one top-level member of
/// that name, when it is a string or a whole number of 64 bits and is complete in `start`.
///
/// `None` as well when `start` shows two such members, or that the line is not JSON.
fn id_in(start: &[u8]) -> Option<RequestId> {
    let start = start.strip_prefix(BYTE_ORDER_MARK).unwrap_or(start);
    let mut start = start.trim_ascii_start();
    if std::str::from_utf8(start).is_err_and(|error| error.error_len().is_some()) {
        return None;
    }
    // A number at the very end may go on in what follows. Without it, the text ends where a
    // value is expected.
    while let [rest @ .., b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E'] = start {
        start = rest;
    }
    let mut ids = Ids::default();
    let mut json = serde_json::Deserializer::from_slice(start);
    match json.deserialize_map(&mut ids).and_then(|()| json.end()) {
        Err(error) if !error.is_eof() => None,
        _ => ids.last.filter(|_| ids.seen == 1),
    }
}

/// The answer to a line of more than `longest` bytes that carried `id`, as far as it was read.
fn too_long(longest: usize, id: Option<RequestId>) -> Found {
    tracing::debug!(
        longest,
        "a line on standard input is too long; discarded, and answered with an error"
    );
    let message = format!("Invalid request: a line may be at most {longest} bytes long");
    Found::Faulty(JsonRpcMessage::error(
        ErrorData::invalid_request(message, None),
        id,
    ))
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

/// The input as the SDK reads it: nothing but the end.
///
/// `poll_read` answers "nothing yet" when it has put something in the slot, without
/// arranging to be woken. Whoever polls it must look in the slot, and [`Lines`] does.
#[derive(Debug)]
struct Sieve<R> {
    source: Source<R>,
    /// The line so far.
    line: Vec<u8>,
    /// Whether the line so far was too long. The rest of it is discarded.
    discarding: bool,
    /// The id of the line being discarded: all that is kept of it.
    id: Option<RequestId>,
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
            discarding: false,
            id: None,
            longest,
            slot,
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for Sieve<R> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        _buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            let unused = ready!(this.source.poll_unused(cx))?;
            if unused.is_empty() {
                // The end. A last line with no end of its own is not a line.
                return Poll::Ready(Ok(()));
            }
            let end = unused.iter().position(|byte| *byte == b'\n');
            let taken = end.map_or(unused.len(), |at| at + 1);
            let piece = unused.get(..taken).unwrap_or_default();
            if this.discarding {
                // Nothing of it is kept.
            } else if this.line.len().saturating_add(taken) > this.longest {
                this.discarding = true;
                let missing = START.saturating_sub(this.line.len());
                this.line.extend(piece.iter().take(missing));
                this.line.truncate(START);
                this.id = id_in(&this.line);
                this.line.clear();
                this.line.shrink_to(KEPT);
            } else {
                this.line.extend_from_slice(piece);
            }
            this.source.used += taken;
            if end.is_none() {
                continue;
            }
            let found = if std::mem::take(&mut this.discarding) {
                Some(too_long(this.longest, this.id.take()))
            } else {
                judge(&this.line)
            };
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
            inner: AsyncRwTransport::new_server(sieve, writer),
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
                // The end: the SDK is given no byte to make a message of.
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

    use serde_json::json;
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

    fn number(id: i64) -> Option<RequestId> {
        Some(RequestId::Number(id))
    }

    fn string(id: &str) -> Option<RequestId> {
        Some(RequestId::String(id.into()))
    }

    /// A line cut at [`START`], as the sieve reads it.
    fn cut(line: &str) -> &[u8] {
        line.as_bytes().get(..START).expect("a longer line")
    }

    /// Each of these is the start of a longer line.
    #[test]
    fn the_start_of_a_long_line_shows_its_id() {
        for (start, id) in [
            (r#"{"id":7,"params":{"x":"xx"#, number(7)),
            (r#"{"id":7,"#, number(7)),
            (r#"{"id":7 "#, number(7)),
            (r#"{"id":-3,"method":"pi"#, number(-3)),
            (r#"{"id":9223372036854775807,"#, number(i64::MAX)),
            (r#"{"jsonrpc":"2.0","method":"ping","id":7,"par"#, number(7)),
            (
                r#"{"a":[1,{"id":1,"b":"]}\\\"}"}],"b":{"id":2},"c":"\"id\":3","id":7,"params":{"id":4,"#,
                number(7),
            ),
            (r#"{"id":"abc","params""#, string("abc")),
            (r#"{"id":"abc""#, string("abc")),
            (r#"{"id":"7""#, string("7")),
            (r#"{"id":"","#, string("")),
            (
                r#"{"id":"a\"\\\u00e9\ud83d\ude00 تونس","x":"#,
                string("a\"\\\u{e9}\u{1f600} تونس"),
            ),
            // The name of the member is read with its escapes too.
            (r#"{"\u0069d":7,"#, number(7)),
            // An object that ends, and white space after it.
            ("{\"id\":7}   \t ", number(7)),
            // White space and a byte order mark, as on every other line.
            (" \t\r{ \"id\" : 7 , ", number(7)),
            ("\u{feff} {\"id\":7,", number(7)),
        ] {
            assert_eq!(id_in(start.as_bytes()), id, "{start}");
        }
    }

    #[test]
    fn a_start_that_shows_no_one_id_shows_none() {
        for start in [
            "",
            "   ",
            "xxxx",
            "7",
            r#""id":7,"#,
            r#"[{"id":7,"#,
            r#"{"jsonrpc":"2.0","method":"ping","params":{"id":7,"#,
            r#"{"params":{"id":7},"x":[{"id":8}],"#,
            r#"{"ID":7,"#,
            // Not a string or a whole number of 64 bits.
            r#"{"id":null,"#,
            r#"{"id":true,"#,
            r#"{"id":1.5,"#,
            r#"{"id":1.0,"#,
            r#"{"id":1e3,"#,
            r#"{"id":9223372036854775808,"#,
            r#"{"id":-9223372036854775809,"#,
            r#"{"id":{"id":7},"#,
            r#"{"id":[7],"#,
            // Two of them, whatever each is.
            r#"{"id":7,"id":8,"#,
            r#"{"id":7,"id":7,"#,
            r#"{"id":null,"id":7,"#,
            r#"{"id":7,"id":nu"#,
            r#"{"id":7,"\u0069d":"#,
            // Cut inside the value, or where it may go on.
            r#"{"id":"#,
            r#"{"id":7"#,
            r#"{"id":-"#,
            r#"{"id":1."#,
            r#"{"id":1e"#,
            r#"{"id":"abc"#,
            r#"{"id":"abc\"#,
            r#"{"id":"abc\u00"#,
            // Not JSON, in plain sight.
            r#"{"id":7 8,"#,
            r#"{"id":7,xxxx"#,
            r#"{"id":07,"#,
            r#"{"id":"\ud800","#,
            r#"{"id":7} {"#,
        ] {
            assert_eq!(id_in(start.as_bytes()), None, "{start}");
        }
        assert_eq!(id_in(b"{\"id\":7,\"x\":\"\xff\","), None, "not UTF-8");
    }

    #[test]
    fn an_id_is_read_only_where_the_start_holds_all_of_it() {
        // The name and the colon take five bytes, and `7,` two more.
        let with = |before: usize, id: &str| {
            let opening = r#"{"x":"","#;
            let padding = "x".repeat(before - opening.len());
            format!(
                "{{\"x\":\"{padding}\",\"id\":{id},\"y\":\"{}",
                "y".repeat(START)
            )
        };
        assert_eq!(id_in(cut(&with(START - 7, "7"))), number(7));
        assert_eq!(id_in(cut(&with(START - 6, "7"))), None, "it may go on");
        assert_eq!(id_in(cut(&with(START - 7, "77"))), None, "cut");
        assert_eq!(id_in(cut(&with(START - 10, "\"abc\""))), string("abc"));
        assert_eq!(id_in(cut(&with(START - 9, "\"abc\""))), None, "cut");
        assert_eq!(id_in(cut(&with(START, "7"))), None, "behind the start");
        assert_eq!(id_in(cut(&with(START + 1000, "7"))), None, "far behind it");
        // Cut in the middle of a character, and in the middle of a deep value.
        let wide = format!("{{\"id\":7,\"x\":\"{}", "é".repeat(START));
        assert!(std::str::from_utf8(cut(&wide)).is_err(), "cut in two");
        assert_eq!(id_in(cut(&wide)), number(7));
        let deep = format!("{{\"id\":7,\"x\":{}", "[".repeat(START));
        assert_eq!(id_in(cut(&deep)), number(7));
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

    /// The reader looks at [`START`] bytes, however much it holds when the line is too long.
    #[tokio::test]
    async fn the_reader_looks_at_the_start_of_a_long_line_and_no_further() {
        // An object whose `"id":7,` begins after `before` bytes.
        let line = |before: usize| {
            let padding = "x".repeat(before - r#"{"x":"","#.len());
            let rest = "y".repeat(4 * CHUNK);
            format!("{{\"x\":\"{padding}\",\"id\":7,\"y\":\"{rest}\"}}\n")
        };
        // With the short limit the line is too long before its start has been read whole.
        for longest in [100, 3 * CHUNK] {
            for (before, id) in [(START - 7, Some(json!(7))), (START, None)] {
                let (mut client, mut answers, mut lines) = over_a_pipe(longest, 1 << 16);
                client
                    .write_all(line(before).as_bytes())
                    .await
                    .expect("sent");
                drop(client);
                assert!(lines.receive().await.is_none(), "the end");
                while lines.answering.join_next().await.is_some() {}
                drop(lines);
                let mut written = String::new();
                answers.read_to_string(&mut written).await.expect("read");
                let answer: Value = serde_json::from_str(&written).expect("one answer");
                assert_eq!(answer.get("id"), id.as_ref(), "{longest}, {before}");
            }
        }
    }

    #[tokio::test]
    async fn a_line_over_the_cap_is_answered_once_with_the_id_it_shows_and_the_next_one_is_read() {
        let longest = 3 * CHUNK;
        let (mut client, mut answers, mut lines) = over_a_pipe(longest, 1 << 18);
        let padding = "x".repeat(longest);
        let long = [
            format!("{{\"id\":9,\"params\":{{\"x\":\"{padding}\"}}}}"),
            // The id of the line before is not this one's.
            padding.clone(),
            format!("{{\"params\":{{\"x\":\"{padding}\"}},\"id\":9}}"),
            format!("{{\"id\":\"a\",\"params\":\"{padding}\"}}"),
        ];
        // The last one never ends, and is no line.
        let sent = format!("{}\n{PING}{}", long.join("\n"), long[0]);
        let client = tokio::spawn(async move {
            client.write_all(sent.as_bytes()).await.expect("sent");
        });
        assert_eq!(id_of(lines.receive().await), Some(RequestId::Number(7)));
        assert!(lines.receive().await.is_none(), "the end");
        client.await.expect("joined");
        while lines.answering.join_next().await.is_some() {}
        drop(lines);
        let mut written = String::new();
        answers.read_to_string(&mut written).await.expect("read");
        let mut ids: Vec<Option<Value>> = Vec::new();
        for line in written.lines() {
            let mut answer: Value = serde_json::from_str(line).expect("JSON");
            ids.push(answer.as_object_mut().expect("an object").remove("id"));
            let message = format!("Invalid request: a line may be at most {longest} bytes long");
            let expected = json!({"jsonrpc": "2.0", "error": {"code": -32600, "message": message}});
            assert_eq!(answer, expected);
        }
        // Each answer is written by its own task, so their order is not fixed.
        ids.sort_unstable_by_key(|id| id.as_ref().map(ToString::to_string));
        assert_eq!(ids, [None, None, Some(json!("a")), Some(json!(9))]);
    }

    #[tokio::test]
    async fn a_line_as_long_as_the_cap_is_read_and_one_byte_more_is_not() {
        for (longest, received) in [(PING.len(), true), (PING.len() - 1, false)] {
            let (mut client, _answers, mut lines) = over_a_pipe(longest, 1 << 16);
            client.write_all(PING.as_bytes()).await.expect("sent");
            drop(client);
            assert_eq!(lines.receive().await.is_some(), received, "{longest}");
        }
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

//! What the edge changes in the event streams of a session (#547).
//!
//! The SDK writes the streams. Two things in them do not meet the transport page of revision
//! `2025-11-25`, and both are corrected in the bytes on their way out:
//!
//! - The first event of the `initialize` stream and of every stream a `GET` opens has the id
//!   `0`. An event id is unique in its session, so [`name_first_event`] gives each its own.
//! - A response or a progress notification whose request the SDK has forgotten goes on the
//!   standalone stream, where neither may be. [`belongs_to_a_request`] finds them.
//!
//! Each frame of the SDK's body is one whole event, or a comment. The JSON in an event holds no
//! line break, so a line of a frame is a line of the event.

use std::borrow::Cow;

use bytes::Bytes;
use serde::Deserialize;
use serde::de::IgnoredAny;

/// The id of the first event of the `initialize` stream. The SDK's own ids are a number, or two
/// with a `/` between them.
pub(crate) const INITIALIZE_EVENT: &str = "initialize";
/// The id the SDK gives the first event of a standalone stream. As a `Last-Event-ID` it stands
/// for the start of that stream.
pub(crate) const STANDALONE_START: &str = "0";
/// What the id of the first event of a standalone stream starts with, before the stream's
/// number in its session. The SDK's ids start with a digit.
const STANDALONE_PREFIX: &str = "get-";
/// The line that gives the first event of a stream its id, as the SDK writes it.
const FIRST_ID: &[u8] = b"id: 0";

/// The id of the first event of the standalone stream `number` of a session, counted from 1.
pub(crate) fn standalone_event(number: u64) -> String {
    format!("{STANDALONE_PREFIX}{number}")
}

/// Whether `id` is what [`standalone_event`] gives for one of the first `opened` streams.
pub(crate) fn is_standalone_event(id: &str, opened: u64) -> bool {
    id.strip_prefix(STANDALONE_PREFIX)
        .and_then(|number| number.parse().ok())
        // Written back, because a number can be read from `01` and `+1` too.
        .is_some_and(|number| (1..=opened).contains(&number) && standalone_event(number) == id)
}

/// `event`, a frame of a stream, with `id` as its id if it is the first of the stream.
pub(crate) fn name_first_event(event: Bytes, id: &str) -> Bytes {
    let lines = || event.split(|byte| *byte == b'\n');
    if !lines().any(|line| line == FIRST_ID) {
        return event;
    }
    let named = format!("id: {id}");
    let named: Vec<&[u8]> = lines()
        .map(|line| {
            if line == FIRST_ID {
                named.as_bytes()
            } else {
                line
            }
        })
        .collect();
    named.join(&b'\n').into()
}

/// As much of a JSON-RPC message as says what kind it is.
#[derive(Deserialize)]
struct Kind<'a> {
    #[serde(borrow)]
    method: Option<Cow<'a, str>>,
    result: Option<IgnoredAny>,
    error: Option<IgnoredAny>,
}

/// Whether `event`, a frame of a stream, carries a JSON-RPC response or a progress
/// notification.
pub(crate) fn belongs_to_a_request(event: &[u8]) -> bool {
    event
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(b"data:"))
        .and_then(|data| serde_json::from_slice::<Kind<'_>>(data).ok())
        .is_some_and(|message| match message.method {
            Some(method) => method == "notifications/progress",
            None => message.result.is_some() || message.error.is_some(),
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_response_and_progress_belong_to_a_request_and_nothing_else_does() {
        for (message, belongs) in [
            (r#"{"jsonrpc":"2.0","id":7,"result":{}}"#, true),
            (
                r#"{"jsonrpc":"2.0","id":"7","error":{"code":-32603,"message":"method"}}"#,
                true,
            ),
            (
                r#"{"jsonrpc":"2.0","method":"notifications/progress","params":{"progressToken":1,"progress":2}}"#,
                true,
            ),
            (r#"{"jsonrpc":"2.0","id":"ping-1","method":"ping"}"#, false),
            (
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"ping-1"}}"#,
                false,
            ),
            (
                r#"{"jsonrpc":"2.0","method":"notifications/tools/list_changed"}"#,
                false,
            ),
            // Its text names the others.
            (
                r#"{"jsonrpc":"2.0","method":"notifications/message","params":{"level":"info","data":{"id":7,"result":"notifications/progress"}}}"#,
                false,
            ),
            // The first event of a stream.
            ("", false),
        ] {
            let event = format!("data: {message}\nid: 3\n\n");
            assert_eq!(belongs_to_a_request(event.as_bytes()), belongs, "{message}");
        }
        assert!(!belongs_to_a_request(b":\n\n"), "a comment");
    }

    #[test]
    fn only_the_first_event_of_a_stream_is_renamed() {
        assert_eq!(
            name_first_event(
                Bytes::from_static(b"data: \nid: 0\nretry: 3000\n\n"),
                INITIALIZE_EVENT
            ),
            "data: \nid: initialize\nretry: 3000\n\n"
        );
        for later in [
            "data: {\"id\":0,\"result\":\"id: 0\"}\n\n",
            "data: {}\nid: 10\n\n",
            "data: {}\nid: 0/0\n\n",
        ] {
            assert_eq!(name_first_event(Bytes::from(later), "get-1"), later);
        }
    }

    #[test]
    fn a_standalone_event_is_known_only_as_it_was_given() {
        assert!(is_standalone_event(&standalone_event(1), 2));
        assert!(is_standalone_event(&standalone_event(2), 2));
        for never in [
            "get-3",
            "get-0",
            "get-01",
            "get-+1",
            "get-",
            "get-1 ",
            "get-1/0",
            "GET-1",
            "1",
            "0",
            "initialize",
        ] {
            assert!(!is_standalone_event(never, 2), "{never}");
        }
    }

    #[test]
    fn no_id_of_the_sdk_has_the_form_the_edge_gives() {
        use rmcp::transport::streamable_http_server::session::local::EventId;

        for own in [&standalone_event(1), INITIALIZE_EVENT] {
            assert!(own.parse::<EventId>().is_err(), "{own}");
        }
        assert!(STANDALONE_START.parse::<EventId>().is_ok());
    }
}

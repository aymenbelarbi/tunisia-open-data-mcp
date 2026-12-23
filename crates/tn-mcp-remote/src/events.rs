//! What the edge changes in the event streams of a session (#547).
//!
//! The SDK writes the streams. Two things in them do not meet the transport page of revision
//! `2025-11-25`, and both are corrected in the bytes on their way out:
//!
//! - The first event of the `initialize` stream has the id `0`, which is also the first of the
//!   standalone stream. An event id names one stream, so [`name_initialize_event`] gives it
//!   another.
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
/// The line that gives the first event of that stream its id, as the SDK writes it.
const FIRST_ID: &[u8] = b"id: 0";

/// `event`, a frame of the `initialize` stream, with [`INITIALIZE_EVENT`] as its id if it is
/// the first.
pub(crate) fn name_initialize_event(event: Bytes) -> Bytes {
    let lines = || event.split(|byte| *byte == b'\n');
    if !lines().any(|line| line == FIRST_ID) {
        return event;
    }
    let named = format!("id: {INITIALIZE_EVENT}");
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
    fn only_the_first_event_of_the_initialize_stream_is_renamed() {
        assert_eq!(
            name_initialize_event(Bytes::from_static(b"data: \nid: 0\nretry: 3000\n\n")),
            "data: \nid: initialize\nretry: 3000\n\n"
        );
        let answer = "data: {\"id\":0,\"result\":\"id: 0\"}\n\n";
        assert_eq!(name_initialize_event(Bytes::from(answer)), answer);
    }
}

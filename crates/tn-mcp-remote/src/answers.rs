//! The refusals the edge answers as JSON-RPC errors (#527, #528).
//!
//! rmcp writes several refusals as plain text: a disallowed `Host`, `405`, `406`, `415`,
//! `413` and an `MCP-Protocol-Version` header it does not accept. [`as_json_rpc`] gives
//! each of them the body a client can read, with the id of the request it answers when there
//! is one, keeping the status and the other headers.
//! An answer that is JSON or an event stream already is passed on untouched, but for one: the
//! wrong version header of an `initialize`, which rmcp answers with another code than the
//! wrong version header of any other request (#547).

use std::borrow::Cow;
use std::convert::Infallible;
use std::future::Future;

use bytes::Bytes;
use http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use http::{HeaderValue, Response, StatusCode};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt as _, Full};
use rmcp::model::{
    ClientJsonRpcMessage, ClientRequest, ErrorCode, ErrorData, GetMeta as _, ProtocolVersion,
    RequestId,
};
use serde::{Deserialize, Serialize};

/// The most of a plain-text refusal that is read.
const MAX_TEXT: usize = 4 * 1024;
/// The start of rmcp's text for a revision it does not know; the revision follows.
const UNSUPPORTED: &str = "Bad Request: Unsupported MCP-Protocol-Version: ";
/// rmcp's text for a version header that is not text.
const MALFORMED: &str = "Bad Request: Invalid MCP-Protocol-Version header encoding";

/// The start of rmcp's text for the version header of an `initialize` that contradicts its body
/// or is not text; what is wrong with the header follows (#547).
const INITIALIZE_HEADER: &str = "MCP-Protocol-Version header ";

/// How rmcp's texts for a `Host` that is missing or cannot be read end.
const UNREADABLE_HOST: [&str; 2] = ["Host header", "Host header encoding"];

/// A JSON-RPC error. It has no `id` when none is known: the protocol has no null id.
#[derive(Serialize)]
struct Refusal {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<RequestId>,
    error: ErrorData,
}

/// The id in a request's body. A message without a method is no request: the id of a response
/// is the id of a request of ours.
#[derive(Deserialize)]
struct Named<'a> {
    id: RequestId,
    #[serde(borrow, rename = "method")]
    _method: Cow<'a, str>,
}

/// A JSON-RPC error that rmcp wrote.
#[derive(Deserialize)]
struct Written {
    id: Option<RequestId>,
    error: ErrorData,
}

/// The revision the JSON-RPC request in `body` names, read as rmcp reads it: an `initialize`
/// in its parameters, any other request in its `_meta`.
pub(crate) fn version_in(body: &[u8]) -> Option<ProtocolVersion> {
    let ClientJsonRpcMessage::Request(request) = serde_json::from_slice(body).ok()? else {
        return None;
    };
    match &request.request {
        ClientRequest::InitializeRequest(initialize) => {
            Some(initialize.params.protocol_version.clone())
        }
        other => other.get_meta().protocol_version(),
    }
}

/// The id of the JSON-RPC request in `body`, if that is what it holds.
pub(crate) fn id_in(body: &[u8]) -> Option<RequestId> {
    // A list would be read as the fields in their order.
    if !body.trim_ascii_start().starts_with(b"{") {
        return None;
    }
    serde_json::from_slice::<Named<'_>>(body)
        .ok()
        .map(|named| named.id)
}

/// `error`, for the request `id`, as the bytes of a response body.
fn body_of(id: Option<RequestId>, error: ErrorData) -> Bytes {
    let refusal = Refusal {
        jsonrpc: "2.0",
        id,
        error,
    };
    // Serialising strings and a number does not fail.
    Bytes::from(serde_json::to_vec(&refusal).unwrap_or_default())
}

/// A response with `status` carrying `error`, for a request whose id is not known.
pub(crate) fn error_response(
    status: StatusCode,
    error: ErrorData,
) -> Response<BoxBody<Bytes, Infallible>> {
    error_response_to(None, status, error)
}

/// A response with `status` carrying `error`, for the request `id`.
pub(crate) fn error_response_to(
    id: Option<RequestId>,
    status: StatusCode,
    error: ErrorData,
) -> Response<BoxBody<Bytes, Infallible>> {
    let mut response = Response::new(Full::new(body_of(id, error)).boxed());
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

/// Whether the answer's media type is `wanted`.
fn is_a(response: &Response<BoxBody<Bytes, Infallible>>, wanted: &str) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            let essence = value.split(';').next().unwrap_or(value).trim();
            essence.eq_ignore_ascii_case(wanted)
        })
}

/// Whether the answer is one JSON message.
fn is_json(response: &Response<BoxBody<Bytes, Infallible>>) -> bool {
    is_a(response, "application/json")
}

/// Whether the answer is already something a client reads as JSON-RPC.
fn is_readable(response: &Response<BoxBody<Bytes, Infallible>>) -> bool {
    is_json(response) || is_a(response, "text/event-stream")
}

/// The first [`MAX_TEXT`] bytes of a body.
async fn text_of(mut body: BoxBody<Bytes, Infallible>) -> String {
    let mut read = Vec::new();
    while read.len() < MAX_TEXT {
        let Some(Ok(frame)) = body.frame().await else {
            break;
        };
        if let Ok(data) = frame.into_data() {
            let room = MAX_TEXT - read.len();
            read.extend_from_slice(data.get(..room).unwrap_or(&data));
        }
    }
    String::from_utf8_lossy(&read).into_owned()
}

/// The error for a refusal rmcp wrote as `text` with `status`.
///
/// `supported` is asked only for a revision the SDK does not know, so that the list is the
/// one the SDK sends when the same revision is named in the request's `_meta`: the
/// server's own `supported_protocol_versions`.
fn error_for(
    status: StatusCode,
    text: String,
    supported: impl FnOnce() -> Vec<ProtocolVersion>,
) -> ErrorData {
    if status == StatusCode::BAD_REQUEST {
        if let Some(requested) = text
            .strip_prefix(UNSUPPORTED)
            .and_then(|requested| serde_json::from_value::<ProtocolVersion>(requested.into()).ok())
        {
            return ErrorData::unsupported_protocol_version(requested, &supported());
        }
        if text == MALFORMED {
            return ErrorData::header_mismatch(text, None);
        }
    }
    let code = if status.is_server_error() {
        ErrorCode::INTERNAL_ERROR
    } else {
        ErrorCode::INVALID_REQUEST
    };
    ErrorData::new(code, Cow::Owned(text), None)
}

/// What replaces `body`, a JSON-RPC error rmcp wrote: rmcp calls a wrong version header an
/// invalid request when it comes with an `initialize`, and a mismatch with any other request.
fn mismatch_in(body: &[u8]) -> Option<Bytes> {
    let written: Written = serde_json::from_slice(body).ok()?;
    if written.error.code != ErrorCode::INVALID_REQUEST {
        return None;
    }
    let text = written.error.message.strip_prefix("Invalid Request: ")?;
    text.starts_with(INITIALIZE_HEADER).then(|| {
        body_of(
            written.id,
            ErrorData::header_mismatch(text.to_owned(), None),
        )
    })
}

/// Whether rmcp refused the request for its `Host` or its `Origin`. It does so before it reads
/// the body, and the edge does not read one for such a request either.
fn is_for_host_or_origin(status: StatusCode, text: &str) -> bool {
    status == StatusCode::FORBIDDEN
        || (status == StatusCode::BAD_REQUEST
            && UNREADABLE_HOST.iter().any(|end| text.ends_with(end)))
}

/// `response`, with a plain-text refusal turned into a JSON-RPC error, and a wrong version
/// header given its own code. `id` is asked for the id of the request when the refusal is to
/// name it, and may read the body for it.
pub(crate) async fn as_json_rpc(
    response: Response<BoxBody<Bytes, Infallible>>,
    id: impl Future<Output = Option<RequestId>>,
    supported: impl FnOnce() -> Vec<ProtocolVersion>,
) -> Response<BoxBody<Bytes, Infallible>> {
    let status = response.status();
    if status == StatusCode::BAD_REQUEST && is_json(&response) {
        let (mut parts, body) = response.into_parts();
        let mut body = body
            .collect()
            .await
            .unwrap_or_else(|never| match never {})
            .to_bytes();
        if let Some(mismatch) = mismatch_in(&body) {
            parts.headers.remove(CONTENT_LENGTH);
            body = mismatch;
        }
        return Response::from_parts(parts, Full::new(body).boxed());
    }
    if !(status.is_client_error() || status.is_server_error()) || is_readable(&response) {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let text = text_of(body).await;
    let id = if is_for_host_or_origin(status, &text) {
        None
    } else {
        id.await
    };
    let body = body_of(id, error_for(status, text, supported));
    parts
        .headers
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    parts
        .headers
        .insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    Response::from_parts(parts, Full::new(body).boxed())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn answer(
        status: u16,
        content_type: Option<&str>,
        body: &str,
    ) -> Response<BoxBody<Bytes, Infallible>> {
        let mut builder = Response::builder().status(status).header("allow", "POST");
        if let Some(content_type) = content_type {
            builder = builder.header(CONTENT_TYPE, content_type);
        }
        builder
            .body(Full::new(Bytes::from(body.to_owned())).boxed())
            .expect("response")
    }

    fn header<'p>(parts: &'p http::response::Parts, name: &str) -> &'p str {
        parts
            .headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    }

    async fn rewritten(
        response: Response<BoxBody<Bytes, Infallible>>,
    ) -> (http::response::Parts, Bytes) {
        rewritten_for(None, response).await
    }

    async fn rewritten_for(
        id: Option<RequestId>,
        response: Response<BoxBody<Bytes, Infallible>>,
    ) -> (http::response::Parts, Bytes) {
        let id = std::future::ready(id);
        let supported = || ProtocolVersion::KNOWN_VERSIONS.to_vec();
        let response = as_json_rpc(response, id, supported).await;
        let (parts, body) = response.into_parts();
        (parts, body.collect().await.expect("body").to_bytes())
    }

    #[tokio::test]
    async fn json_an_event_stream_and_a_success_are_passed_on_untouched() {
        for (status, content_type) in [
            (400, Some("application/json")),
            (404, Some("application/json; charset=utf-8")),
            (500, Some("text/event-stream")),
            (200, Some("text/plain")),
            (202, None),
            (307, None),
        ] {
            let original = answer(status, content_type, "as written");
            let headers = original.headers().clone();
            let (parts, body) = rewritten(original).await;
            assert_eq!(parts.status.as_u16(), status);
            assert_eq!(parts.headers, headers, "{status}");
            assert_eq!(body, "as written", "{status}");
        }
    }

    #[tokio::test]
    async fn only_the_version_header_of_an_initialize_gets_another_code() {
        let error = |code: i32, message: &str| {
            format!(r#"{{"jsonrpc":"2.0","id":1,"error":{{"code":{code},"message":"{message}"}}}}"#)
        };
        let wrong = "MCP-Protocol-Version header (a) does not match";
        let written = error(-32600, &format!("Invalid Request: {wrong}"));
        let (parts, body) = rewritten(answer(400, Some("application/json"), &written)).await;
        assert_eq!(parts.status.as_u16(), 400);
        assert_eq!(body, error(-32020, wrong));
        for untouched in [
            error(-32600, "Invalid Request: something else"),
            error(-32602, &format!("Invalid Request: {wrong}")),
        ] {
            let same = answer(400, Some("application/json"), &untouched);
            assert_eq!(rewritten(same).await.1, untouched);
        }
    }

    #[tokio::test]
    async fn a_plain_refusal_keeps_its_status_and_headers_and_gets_a_code_by_its_class() {
        for (status, content_type, code) in [
            (400, Some("text/plain; charset=utf-8"), -32600),
            (405, None, -32600),
            (499, None, -32600),
            (500, None, -32603),
            (503, Some("text/html"), -32603),
        ] {
            let (parts, body) = rewritten(answer(status, content_type, "why")).await;
            assert_eq!(parts.status.as_u16(), status);
            assert_eq!(header(&parts, "allow"), "POST");
            assert_eq!(header(&parts, "content-type"), "application/json");
            assert_eq!(header(&parts, "content-length"), body.len().to_string());
            let error = format!(r#""error":{{"code":{code},"message":"why"}}}}"#);
            assert_eq!(body, format!(r#"{{"jsonrpc":"2.0",{error}"#));
            let id = Some(RequestId::Number(7));
            let (_, body) = rewritten_for(id, answer(status, content_type, "why")).await;
            assert_eq!(body, format!(r#"{{"jsonrpc":"2.0","id":7,{error}"#));
        }
    }

    #[tokio::test]
    async fn a_refusal_for_the_host_or_the_origin_does_not_ask_for_the_id() {
        for (status, text) in [
            (403, "Forbidden: Host header is not allowed"),
            (403, "Forbidden: Origin header is not allowed"),
            (400, "Bad Request: missing Host header"),
            (400, "Bad Request: Invalid Host header"),
            (400, "Bad Request: Invalid Host header encoding"),
        ] {
            let asked = async { panic!("asked for `{text}`") };
            as_json_rpc(answer(status, None, text), asked, Vec::new).await;
        }
    }

    #[test]
    fn only_a_request_with_a_usable_id_has_one() {
        for (body, id) in [
            (r#"{"id":7,"method":"x"}"#, Some(RequestId::Number(7))),
            (
                " {\"method\":\"\\u0078\",\"id\":\"a\"}",
                Some(RequestId::String("a".into())),
            ),
            (r#"{"method":"x"}"#, None),
            (r#"{"id":null,"method":"x"}"#, None),
            (r#"{"id":{"a":1},"method":"x"}"#, None),
            (r#"{"id":1.5,"method":"x"}"#, None),
            (r#"{"id":7,"id":8,"method":"x"}"#, None),
            (r#"{"id":7,"result":{}}"#, None),
            (r#"{"id":7,"method":null}"#, None),
            (r#"[7,"x"]"#, None),
            (r#"{"id":7,"method":"x""#, None),
            ("", None),
        ] {
            assert_eq!(id_in(body.as_bytes()), id, "{body}");
        }
    }

    #[tokio::test]
    async fn no_more_than_four_kibibytes_of_a_refusal_are_read() {
        let (_, body) = rewritten(answer(400, None, &"x".repeat(3 * MAX_TEXT))).await;
        let body: serde_json::Value = serde_json::from_slice(&body).expect("JSON");
        assert_eq!(
            body.pointer("/error/message")
                .and_then(serde_json::Value::as_str)
                .map(str::len),
            // Written out: compared with the constant, any limit would pass.
            Some(4096)
        );
    }
}

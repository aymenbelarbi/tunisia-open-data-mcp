//! `subscriptions/listen` over HTTP: acknowledged with nothing, cancelled, then answered
//! (#532, #541, ADR-0020).
//!
//! The specification, revision `2026-07-28`: the first message on the stream is
//! `notifications/subscriptions/acknowledged`, and a server that ends a subscription itself
//! sends `notifications/cancelled` for the request and answers it with a final result, after
//! which the stream closes. This runs the
//! real program with HTTP serving on, so it covers the stream the edge writes; the in-memory
//! check for all eight programs is `tests/conformance/tests/subscriptions.rs`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(60);

/// A proxy that accepts every connection and answers none.
fn blackhole() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            held.push(stream);
        }
    });
    format!("http://{address}")
}

/// The program, killed when the test ends.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The body of an HTTP answer, with chunked framing removed.
fn body(answer: &str) -> String {
    let (head, rest) = answer.split_once("\r\n\r\n").expect("a header block");
    if !head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        return rest.to_owned();
    }
    let mut out = String::new();
    let mut rest = rest;
    while let Some((size, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size.trim(), 16).expect("a chunk size");
        if size == 0 {
            break;
        }
        out.push_str(&after[..size]);
        rest = after[size..].trim_start_matches("\r\n");
    }
    out
}

/// The JSON-RPC messages an event stream carries, in order.
fn messages(stream: &str) -> Vec<Value> {
    stream
        .lines()
        .filter_map(|line| line.strip_prefix("data:"))
        .map(str::trim)
        .filter(|data| !data.is_empty())
        .map(|data| serde_json::from_str(data).expect("an event that is JSON"))
        .collect()
}

#[test]
fn over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes() {
    let proxy = blackhole();
    let token = "0123456789abcdef".repeat(4);
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .to_string();
    let baseline = std::env::temp_dir().join(format!(
        "tn-opendata-mcp-subscriptions-{}",
        std::process::id()
    ));
    let _program = Program(
        Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"))
            .env("HTTPS_PROXY", &proxy)
            .env("https_proxy", &proxy)
            .env("HTTP_PROXY", &proxy)
            .env("http_proxy", &proxy)
            .env("ALL_PROXY", &proxy)
            .env("all_proxy", &proxy)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env("TN_DRIFT_BASELINE", baseline)
            .env("RUST_LOG", "warn")
            .env("TN_MCP_TRANSPORT", "http")
            .env("TN_MCP_BIND", &address)
            .env("TN_MCP_TOKEN", &token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the program starts"),
    );
    let deadline = Instant::now() + PATIENCE;
    while TcpStream::connect(&address).is_err() {
        assert!(Instant::now() < deadline, "the program never listened");
        std::thread::sleep(Duration::from_millis(50));
    }

    let request = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "subscriptions/listen",
        "params": {
            "notifications": {"toolsListChanged": true, "resourcesListChanged": true},
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {},
                "io.modelcontextprotocol/clientInfo": {"name": "subscription-test", "version": "0"}
            }
        }
    })
    .to_string();
    let mut stream = TcpStream::connect(&address).expect("connect");
    // The read ends only when the server closes the stream. A subscription left open would
    // hold it until this timeout and fail the read.
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: subscriptions/listen\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{request}",
        request.len()
    )
    .expect("write");
    let started = Instant::now();
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .expect("the stream closes by itself");
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "the stream took {:?} to close",
        started.elapsed()
    );

    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(
        answer
            .to_ascii_lowercase()
            .contains("content-type: text/event-stream"),
        "{answer}"
    );
    let messages = messages(&body(&answer));
    assert_eq!(
        messages.len(),
        3,
        "an acknowledgment, a cancellation and a final result: {answer}"
    );

    let acknowledged = &messages[0];
    assert_eq!(
        acknowledged["method"], "notifications/subscriptions/acknowledged",
        "{answer}"
    );
    assert_eq!(
        acknowledged["params"]["notifications"],
        json!({}),
        "something was acknowledged that the server never sends: {answer}"
    );
    assert_eq!(
        acknowledged["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7,
        "{answer}"
    );

    let cancelled = &messages[1];
    assert_eq!(cancelled["method"], "notifications/cancelled", "{answer}");
    assert_eq!(cancelled["params"]["requestId"], 7, "{answer}");
    assert_eq!(
        cancelled["params"]["reason"],
        "The server has no notifications to send on this subscription.",
        "{answer}"
    );
    assert_eq!(
        cancelled["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7,
        "{answer}"
    );

    let last = &messages[2];
    assert_eq!(last["id"], 7, "{answer}");
    assert_eq!(last["result"]["resultType"], "complete", "{answer}");
    assert_eq!(
        last["result"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7,
        "{answer}"
    );
}

//! Tool calls over stdio have a rate limit, and HTTP mode is unchanged (#530).
//!
//! The built program is started with `TN_MCP_STDIO_CALL_RPS=1` and
//! `TN_MCP_STDIO_CALL_BURST=2`. The portals are behind a proxy that accepts every
//! connection and answers none, so no request leaves the machine and `list_portals` stays
//! in flight for its few seconds of waiting.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(60);

const RATE: [(&str, &str); 2] = [
    ("TN_MCP_STDIO_CALL_RPS", "1"),
    ("TN_MCP_STDIO_CALL_BURST", "2"),
];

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

fn command(settings: &[(&str, &str)]) -> Command {
    let proxy = blackhole();
    let baseline =
        std::env::temp_dir().join(format!("tn-opendata-mcp-call-rate-{}", std::process::id()));
    let mut command = Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"));
    command
        .env("HTTPS_PROXY", &proxy)
        .env("https_proxy", &proxy)
        .env("HTTP_PROXY", &proxy)
        .env("http_proxy", &proxy)
        .env("ALL_PROXY", &proxy)
        .env("all_proxy", &proxy)
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .env("TN_DRIFT_BASELINE", baseline)
        // Every message with an id is taken for an answer: no ping (#537).
        .env("TN_MCP_PING_INTERVAL_SECS", "0")
        .env("RUST_LOG", "warn")
        .stderr(Stdio::null());
    for (name, value) in settings {
        command.env(name, value);
    }
    command
}

/// Start over stdio, send three `list_portals` calls in one write, and return the three
/// results.
fn three_calls_over_stdio(settings: &[(&str, &str)]) -> Vec<Value> {
    let mut program = Program(
        command(settings)
            .env("TN_MCP_TRANSPORT", "stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the program starts"),
    );
    let mut stdin = program.0.stdin.take().expect("stdin");
    let stdout = program.0.stdout.take().expect("stdout");
    let (sender, lines): (_, Receiver<String>) = channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let next = || -> Value {
        let line = lines.recv_timeout(PATIENCE).expect("an answer in time");
        serde_json::from_str(&line).expect("one JSON message per line")
    };

    let initialize = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "call-rate-test", "version": "0"}}});
    writeln!(stdin, "{initialize}").expect("write");
    assert!(next().pointer("/result/serverInfo").is_some());

    let mut batch = json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string();
    batch.push('\n');
    for id in 2..5 {
        batch.push_str(&call(id).to_string());
        batch.push('\n');
    }
    stdin.write_all(batch.as_bytes()).expect("write");
    stdin.flush().expect("flush");

    let mut results = Vec::new();
    while results.len() < 3 {
        let message = next();
        if message.get("id").is_some() {
            results.push(message.get("result").expect("a result").clone());
        }
    }
    results
}

fn call(id: u32) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": "list_portals", "arguments": {}}})
}

/// The refused results among `results`.
fn refused(results: &[Value]) -> Vec<&Value> {
    results
        .iter()
        .filter(|r| r.get("isError") == Some(&Value::Bool(true)))
        .collect()
}

/// The error payload of a refused result, and the names of everything in the result.
fn shape(result: &Value) -> (Value, Vec<String>) {
    let payload = result
        .get("_meta")
        .and_then(Value::as_object)
        .and_then(|meta| {
            meta.values()
                .find(|value| value.get("error").is_some())
                .cloned()
        })
        .expect("a refusal carries its error payload");
    let mut names: Vec<String> = result
        .as_object()
        .expect("object")
        .keys()
        .cloned()
        .collect();
    names.extend(
        payload
            .as_object()
            .expect("object")
            .keys()
            .map(|k| format!("payload.{k}")),
    );
    (payload, names)
}

#[test]
fn over_stdio_a_call_over_the_rate_is_refused_like_one_over_the_cap() {
    let results = three_calls_over_stdio(&RATE);
    let rate_refusals = refused(&results);
    assert_eq!(rate_refusals.len(), 1, "{results:?}");
    let (payload, rate_names) = shape(rate_refusals[0]);
    assert_eq!(payload["error"], "budget_exceeded");
    assert_eq!(payload["retryable"], true);
    let message = payload["message"].as_str().expect("message");
    assert!(message.contains("TN_MCP_STDIO_CALL_RPS"), "{message}");
    assert!(message.contains("TN_MCP_STDIO_CALL_BURST"), "{message}");

    let results = three_calls_over_stdio(&[("TN_MCP_MAX_IN_FLIGHT", "2")]);
    let busy = refused(&results);
    assert_eq!(busy.len(), 1, "{results:?}");
    let (busy_payload, busy_names) = shape(busy[0]);
    assert_eq!(busy_payload["error"], "budget_exceeded");
    assert_eq!(rate_names, busy_names, "the two refusals differ in shape");
}

/// One message over HTTP at `2025-11-25`, in `session` once there is one, answered in full.
fn post(address: &str, token: &str, session: Option<&str>, message: &Value) -> String {
    let body = message.to_string();
    let session = session
        .map(|id| format!("Mcp-Session-Id: {id}\r\n"))
        .unwrap_or_default();
    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2025-11-25\r\n{session}Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("write");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("read");
    answer
}

#[test]
fn over_http_the_stdio_settings_change_nothing() {
    let token = "0123456789abcdef".repeat(4);
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .to_string();
    let _program = Program(
        command(&RATE)
            .env("TN_MCP_TRANSPORT", "http")
            .env("TN_MCP_BIND", &address)
            .env("TN_MCP_TOKEN", &token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .expect("the program starts"),
    );
    let deadline = Instant::now() + PATIENCE;
    while TcpStream::connect(&address).is_err() {
        assert!(Instant::now() < deadline, "the program never listened");
        std::thread::sleep(Duration::from_millis(50));
    }

    let initialize = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "call-rate-test", "version": "0"}}});
    let opened = post(&address, &token, None, &initialize);
    let session = opened
        .lines()
        .find_map(|line| {
            line.split_once(": ")
                .filter(|(name, _)| *name == "mcp-session-id")
        })
        .map(|(_, id)| id.trim().to_owned())
        .expect("a session");
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    post(&address, &token, Some(&session), &initialized);

    let answers: Vec<String> = std::thread::scope(|scope| {
        let calls: Vec<_> = (2..5)
            .map(|id| {
                let (address, token, session) = (&address, &token, &session);
                scope.spawn(move || post(address, token, Some(session), &call(id)))
            })
            .collect();
        calls
            .into_iter()
            .map(|call| call.join().expect("joined"))
            .collect()
    });
    for answer in answers {
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert!(answer.contains("\"result\""), "{answer}");
        assert!(!answer.contains("budget_exceeded"), "{answer}");
    }
}

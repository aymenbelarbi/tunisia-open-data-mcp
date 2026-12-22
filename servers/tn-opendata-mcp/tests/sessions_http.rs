//! A session of an earlier revision against the real program (#542, ADR-0022).
//!
//! `crates/tn-mcp-remote/tests/sessions.rs` pins sessions on a small server. What it cannot
//! show is that a cancelled call gives its in-flight slot back, because the slots belong to
//! the tool dispatch every program shares. This runs the program with one slot. It also reads
//! the program's own log: the reason of the cancellation is in it, and the session's id is not.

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
/// `list_portals` waits for the unanswering portals longer than this.
const STILL_RUNNING: Duration = Duration::from_secs(2);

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

/// Send one message at `2025-11-25`; the connection to read the answer from.
fn send(address: &str, token: &str, session: &str, message: &Value) -> TcpStream {
    let body = message.to_string();
    let session = if session.is_empty() {
        String::new()
    } else {
        format!("Mcp-Session-Id: {session}\r\n")
    };
    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2025-11-25\r\n{session}Connection: close\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .expect("write");
    stream
}

fn read(mut stream: TcpStream) -> String {
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("read");
    answer
}

fn list_portals(id: u32) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": "list_portals", "arguments": {}}})
}

#[test]
fn cancelling_a_call_in_a_session_frees_its_in_flight_slot() {
    let proxy = blackhole();
    let token = "0123456789abcdef".repeat(4);
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .to_string();
    let baseline =
        std::env::temp_dir().join(format!("tn-opendata-mcp-sessions-{}", std::process::id()));
    let log = std::env::temp_dir().join(format!(
        "tn-opendata-mcp-sessions-{}.log",
        std::process::id()
    ));
    let program = Program(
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
            .env("RUST_LOG", "info")
            .env("TN_MCP_TRANSPORT", "http")
            .env("TN_MCP_BIND", &address)
            .env("TN_MCP_TOKEN", &token)
            .env("TN_MCP_RPS", "1000")
            .env("TN_MCP_BURST", "1000")
            .env("TN_MCP_MAX_IN_FLIGHT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&log).expect("a log file"))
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
        "clientInfo": {"name": "sessions-test", "version": "0"}}});
    let opened = read(send(&address, &token, "", &initialize));
    let session = opened
        .lines()
        .find_map(|line| line.strip_prefix("mcp-session-id: "))
        .map(str::trim)
        .unwrap_or_else(|| panic!("no session: {opened}"))
        .to_owned();
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    read(send(&address, &token, &session, &initialized));

    let began = Instant::now();
    let mut running = send(&address, &token, &session, &list_portals(2));
    // The first event of its stream says the session has the call; the dispatch takes the
    // slot right after. Asking sooner could give the slot to the call that asks.
    let mut start = Vec::new();
    while !String::from_utf8_lossy(&start).contains("data:") {
        let mut buffer = [0_u8; 1024];
        let read = running.read(&mut buffer).expect("read");
        assert!(read > 0, "the stream ended: {start:?}");
        start.extend_from_slice(&buffer[..read]);
    }
    std::thread::sleep(Duration::from_millis(300));
    let mut id = 10;
    let busy = read(send(&address, &token, &session, &list_portals(id)));
    assert!(busy.contains("budget_exceeded"), "the slot is free: {busy}");

    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": 2, "reason": "no longer needed"}});
    let accepted = read(send(&address, &token, &session, &cancel));
    assert!(accepted.starts_with("HTTP/1.1 202"), "{accepted}");
    let silent = read(running);
    assert!(
        !silent.contains("\"result\"") && !silent.contains("\"error\""),
        "a cancelled call was answered: {silent}"
    );

    // The slot is free while the call would still have been running.
    loop {
        id += 1;
        let asked = Instant::now();
        let answer = read(send(&address, &token, &session, &list_portals(id)));
        if !answer.contains("budget_exceeded") {
            assert!(answer.contains("\"result\""), "{answer}");
            assert!(
                asked.duration_since(began) < STILL_RUNNING,
                "admitted only {:?} after the cancelled call began",
                asked.duration_since(began)
            );
            break;
        }
        assert!(began.elapsed() < STILL_RUNNING, "the slot is still taken");
        std::thread::sleep(Duration::from_millis(20));
    }

    drop(program);
    let written = std::fs::read_to_string(&log).expect("the log");
    let _ = std::fs::remove_file(&log);
    assert!(
        written.contains("no longer needed"),
        "the reason is not in the log: {written}"
    );
    assert!(!written.contains(&session), "the id is logged: {written}");
}

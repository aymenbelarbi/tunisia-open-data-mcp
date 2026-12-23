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

/// The program serving HTTP, and where its log goes.
struct Serving {
    program: Program,
    address: String,
    token: String,
    log: std::path::PathBuf,
}

impl Serving {
    /// Stop it; what it logged.
    fn stop(self) -> String {
        drop(self.program);
        let written = std::fs::read_to_string(&self.log).expect("the log");
        let _ = std::fs::remove_file(&self.log);
        written
    }
}

/// Start the program behind `proxy`, with `settings` on top of what every test needs.
fn start(proxy: &str, test: &str, settings: &[(&str, &str)]) -> Serving {
    let token = "0123456789abcdef".repeat(4);
    let address = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port")
        .to_string();
    let name = format!("tn-opendata-mcp-sessions-{test}-{}", std::process::id());
    let baseline = std::env::temp_dir().join(&name);
    let log = std::env::temp_dir().join(format!("{name}.log"));
    let program = Program(
        Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"))
            .env("HTTPS_PROXY", proxy)
            .env("https_proxy", proxy)
            .env("HTTP_PROXY", proxy)
            .env("http_proxy", proxy)
            .env("ALL_PROXY", proxy)
            .env("all_proxy", proxy)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env("TN_DRIFT_BASELINE", baseline)
            .env("RUST_LOG", "info")
            .env("TN_MCP_TRANSPORT", "http")
            .env("TN_MCP_BIND", &address)
            .env("TN_MCP_TOKEN", &token)
            .env("TN_MCP_RPS", "1000")
            .env("TN_MCP_BURST", "1000")
            .envs(settings.iter().copied())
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
    Serving {
        program,
        address,
        token,
        log,
    }
}

/// Open a session at `2025-11-25`; its id.
fn handshake(address: &str, token: &str) -> String {
    let initialize = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "sessions-test", "version": "0"}}});
    let opened = read(send(address, token, "", &initialize));
    let session = opened
        .lines()
        .find_map(|line| line.strip_prefix("mcp-session-id: "))
        .map(str::trim)
        .unwrap_or_else(|| panic!("no session: {opened}"))
        .to_owned();
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    read(send(address, token, &session, &initialized));
    session
}

/// Read `stream` until it holds `wanted`, or fail.
fn read_until(stream: &mut TcpStream, wanted: &str) -> String {
    let mut text = String::new();
    while !text.contains(wanted) {
        let mut buffer = [0_u8; 1024];
        let read = stream.read(&mut buffer).expect("read");
        assert!(read > 0, "the stream ended without `{wanted}`: {text:?}");
        text.push_str(&String::from_utf8_lossy(&buffer[..read]));
    }
    text
}

#[test]
fn cancelling_a_call_in_a_session_frees_its_in_flight_slot() {
    let proxy = blackhole();
    let serving = start(&proxy, "cancel", &[("TN_MCP_MAX_IN_FLIGHT", "1")]);
    let (address, token) = (&serving.address, &serving.token);
    let session = handshake(address, token);

    let began = Instant::now();
    let mut running = send(address, token, &session, &list_portals(2));
    // The first event of its stream says the session has the call; the dispatch takes the
    // slot right after. Asking sooner could give the slot to the call that asks.
    read_until(&mut running, "data:");
    std::thread::sleep(Duration::from_millis(300));
    let mut id = 10;
    let busy = read(send(address, token, &session, &list_portals(id)));
    assert!(busy.contains("budget_exceeded"), "the slot is free: {busy}");

    let cancel = json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": {"requestId": 2, "reason": "no longer needed"}});
    let accepted = read(send(address, token, &session, &cancel));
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
        let answer = read(send(address, token, &session, &list_portals(id)));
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

    let written = serving.stop();
    assert!(
        written.contains("no longer needed"),
        "the reason is not in the log: {written}"
    );
    assert!(!written.contains(&session), "the id is logged: {written}");
}

/// #546: the setting reaches the program, whose log says once that a client fell silent and
/// once that it is back, without the session's id.
#[test]
fn a_session_is_pinged_and_its_id_is_not_in_the_lines_about_it() {
    let proxy = blackhole();
    let serving = start(&proxy, "pings", &[("TN_MCP_PING_INTERVAL_SECS", "1")]);
    let (address, token) = (&serving.address, &serving.token);
    let session = handshake(address, token);

    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    write!(
        stream,
        "GET /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Accept: text/event-stream\r\nMCP-Protocol-Version: 2025-11-25\r\n\
         Mcp-Session-Id: {session}\r\n\r\n"
    )
    .expect("write");
    // The second goes out once the first was given up; the third once the second was answered.
    for (ping, answered) in [("ping-1", false), ("ping-2", true), ("ping-3", false)] {
        read_until(&mut stream, ping);
        if answered {
            let answer = json!({"jsonrpc": "2.0", "id": ping, "result": {}});
            let accepted = read(send(address, token, &session, &answer));
            assert!(accepted.starts_with("HTTP/1.1 202"), "{accepted}");
        }
    }

    let written = serving.stop();
    for line in [
        "the client did not answer a ping",
        "the client answers pings again",
    ] {
        assert_eq!(written.matches(line).count(), 1, "{line}: {written}");
    }
    assert!(!written.contains(&session), "the id is logged: {written}");
}

/// #547: the number of unanswered pings that ends a session reaches the program too. Its log
/// says so once, with the token's label and without the session's id.
#[test]
fn a_session_whose_pings_go_unanswered_is_ended_and_its_id_is_not_in_the_log() {
    let proxy = blackhole();
    let settings = [
        ("TN_MCP_PING_INTERVAL_SECS", "1"),
        ("TN_MCP_PING_MISSES", "1"),
    ];
    let serving = start(&proxy, "missed-pings", &settings);
    let (address, token) = (&serving.address, &serving.token);
    let session = handshake(address, token);

    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(PATIENCE)).expect("timeout");
    write!(
        stream,
        "GET /mcp HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Accept: text/event-stream\r\nMCP-Protocol-Version: 2025-11-25\r\n\
         Mcp-Session-Id: {session}\r\nConnection: close\r\n\r\n"
    )
    .expect("write");
    // To its end, which is the server's doing.
    let events = read(stream);
    assert!(events.contains("ping-1") && !events.contains("ping-2"));
    let ping = json!({"jsonrpc": "2.0", "id": 5, "method": "ping"});
    let answer = read(send(address, token, &session, &ping));
    assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");

    let written = serving.stop();
    let lines: Vec<&str> = written
        .lines()
        .filter(|line| line.contains("the session is ended"))
        .collect();
    let [line] = lines.as_slice() else {
        panic!("one line: {written}");
    };
    assert!(line.contains("WARN") && line.contains("token-1"), "{line}");
    assert!(
        !written.contains("the session goes on"),
        "it does not: {written}"
    );
    assert!(!written.contains(&session), "the id is logged: {written}");
}

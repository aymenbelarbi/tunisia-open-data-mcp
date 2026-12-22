//! The bundled server answers before any portal does.
//!
//! # The defect this file exists for
//!
//! Until 2026-12-07 `serve` awaited every portal's `status_show`, retries
//! included, before it read its first request. On 2026-11-27, with
//! `catalogue-data.transport.tn` unreachable, the README's own "check it runs"
//! pipeline printed nothing for 53 s, and an MCP client with a shorter
//! `initialize` timeout than that would have given up on a server that was
//! about to work (DOC-05, CODE-08).
//!
//! # How the portals are made unreachable
//!
//! Every portal's address is compiled in, deliberately, so there is no setting
//! that points the binary somewhere else. What the HTTP client does honour is
//! the standard proxy variables. So the binary is started behind a proxy that
//! accepts every connection and never says a word: each portal is then exactly
//! as unreachable as a blackholed host, and no packet leaves this machine.
//!
//! The real binary, not the library, because the defect was in what the binary
//! did before serving: a test that built the server in-process would have
//! passed with the `await` still in place.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the first answer may take. The audit asked for one second in
/// process and five through the binary; five leaves room for a cold start on a
/// loaded CI runner, and is still ten times shorter than the defect.
const FIRST_ANSWER: Duration = Duration::from_secs(5);

/// How long `list_portals` may take: it gives portals still on their first
/// check three seconds, then answers.
const LIST_PORTALS: Duration = Duration::from_secs(10);

/// A proxy that accepts every connection and answers none. Returns its URL and
/// how many connections it has swallowed.
fn blackhole() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = listener.local_addr().expect("address");
    let accepted = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&accepted);
    std::thread::spawn(move || {
        // Held, never read or written, so each client waits on its own timeout.
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            counter.fetch_add(1, Ordering::SeqCst);
            held.push(stream);
        }
    });
    (format!("http://{address}"), accepted)
}

/// The server process, killed if the test ends early.
struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    stderr: Arc<Mutex<String>>,
}

impl Server {
    fn start(proxy: &str) -> Self {
        let baseline = std::env::temp_dir().join(format!(
            "tn-opendata-mcp-first-response-{}.json",
            std::process::id()
        ));
        let mut child = Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"))
            .env("HTTPS_PROXY", proxy)
            .env("https_proxy", proxy)
            .env("HTTP_PROXY", proxy)
            .env("http_proxy", proxy)
            .env("ALL_PROXY", proxy)
            .env("all_proxy", proxy)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env("TN_MCP_TRANSPORT", "stdio")
            // Many calls must be served: the stdio call rate is set out of the way (#530).
            .env("TN_MCP_STDIO_CALL_RPS", "1000000")
            .env("TN_MCP_STDIO_CALL_BURST", "1000000")
            .env("TN_DRIFT_BASELINE", &baseline)
            .env("RUST_LOG", "info")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary starts");

        let (sender, lines) = channel();
        let stdout = child.stdout.take().expect("stdout");
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });

        let stderr = Arc::new(Mutex::new(String::new()));
        let mut source = child.stderr.take().expect("stderr");
        let sink = Arc::clone(&stderr);
        std::thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = source.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                sink.lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buffer[..read]));
            }
        });

        let stdin = child.stdin.take();
        Self {
            child,
            stdin,
            lines,
            stderr,
        }
    }

    fn send(&mut self, message: &str) {
        let stdin = self.stdin.as_mut().expect("stdin open");
        writeln!(stdin, "{message}").expect("write");
        stdin.flush().expect("flush");
    }

    /// The response with this id, or a failure that shows what the server
    /// logged meanwhile.
    fn answer(&self, id: u32, deadline: Instant) -> String {
        let wanted = format!("\"id\":{id}");
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains(&wanted) => return line,
                Ok(_) => {}
                Err(_) => panic!(
                    "no answer to request {id} in time. The server logged:\n{}",
                    self.stderr.lock().unwrap()
                ),
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn first_response_does_not_wait_for_the_portal_probe() {
    let (proxy, swallowed) = blackhole();
    let launched = Instant::now();
    let mut server = Server::start(&proxy);

    // The README's own check, line for line: a `2026-07-28` request, which needs no
    // handshake, only the revision and the client's capabilities in its `_meta`.
    server.send(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#,
    );
    let tools: serde_json::Value =
        serde_json::from_str(&server.answer(1, launched + FIRST_ANSWER)).expect("JSON");
    let names = tools["result"]["tools"].as_array().map_or(0, Vec::len);
    assert_eq!(names, 20, "the whole surface, not a partial one: {tools}");
    let answered_in = launched.elapsed();

    // `list_portals` must answer too, and while the portals are blackholed it
    // must say they are being connected to, not that they are down. The
    // runbook's form, `examples/cli`'s too.
    server.send(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_portals","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#,
    );
    let portals: serde_json::Value =
        serde_json::from_str(&server.answer(3, Instant::now() + LIST_PORTALS)).expect("JSON");
    let reachability: Vec<&str> = portals["result"]["structuredContent"]["data"]
        .as_array()
        .expect("a list of portals")
        .iter()
        .map(|portal| portal["reachability"].as_str().unwrap_or("absent"))
        .collect();
    assert_eq!(reachability.len(), 4, "{portals}");
    // The test proves nothing unless the portals were really behind the
    // blackhole: asked directly, healthy ones answer in under two seconds, and
    // the first answer would arrive in time even with the old wait restored. It
    // used to print a note and pass here; it now fails, so a client that stops
    // honouring the proxy variables cannot quietly turn this into a test of
    // nothing (found by review, 2026-12-08).
    assert!(
        swallowed.load(Ordering::SeqCst) > 0,
        "the blackhole proxy was never used, so the portals were not unreachable and \
         this test proved nothing"
    );
    assert_eq!(
        reachability, ["connecting"; 4],
        "every portal is behind the blackhole: {portals}"
    );

    // Closing stdin ends the session, and the process with it, without
    // waiting for the checks still running in the background.
    drop(server.stdin.take());
    let closed = Instant::now();
    let status = loop {
        if let Some(status) = server.child.try_wait().expect("wait") {
            break status;
        }
        assert!(
            closed.elapsed() < Duration::from_secs(10),
            "the process outlived its session. The server logged:\n{}",
            server.stderr.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status:?}");

    eprintln!("tools/list answered {answered_in:?} after launch");
}

#[test]
fn a_piped_check_that_closes_stdin_still_gets_its_answer() {
    // `examples/cli` asks `list_portals` this way: one line down a pipe, then
    // end of input. rmcp 3.12 then gives a call still running five seconds
    // before dropping it, so a `list_portals` that waited longer for the
    // portals would print nothing at all — which it did, with a ten-second
    // wait, before this test existed.
    let (proxy, swallowed) = blackhole();
    let mut server = Server::start(&proxy);
    server.send(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_portals","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#,
    );
    drop(server.stdin.take());

    let portals: serde_json::Value =
        serde_json::from_str(&server.answer(2, Instant::now() + LIST_PORTALS)).expect("JSON");
    let reports = portals["result"]["structuredContent"]["data"]
        .as_array()
        .map_or(0, Vec::len);
    assert_eq!(reports, 4, "{portals}");
    assert!(
        swallowed.load(Ordering::SeqCst) > 0,
        "the blackhole proxy was never used, so this test proved nothing"
    );
}

#[test]
fn a_refused_start_says_why() {
    // CODE-10. The binary flattened its startup error with `anyhow!("{e}")`, which
    // keeps the top line only: a remote start without a token said "remote mode
    // configuration" and not what was wrong with it.
    let output = Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"))
        .env("TN_MCP_TRANSPORT", "http")
        .env_remove("TN_MCP_TOKEN")
        .env_remove("TN_MCP_AUTH")
        .stdin(Stdio::null())
        .output()
        .expect("the binary runs");
    assert!(!output.status.success(), "it started without a token");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("remote mode configuration") && stderr.contains("TN_MCP_TOKEN"),
        "the cause did not reach the operator:\n{stderr}"
    );
}

#[test]
fn the_initialize_handshake_an_older_client_sends_still_answers() {
    // What `examples/cli` shows for clients on `2025-11-25` or earlier, line for
    // line: the handshake, then the same twenty tools.
    let (proxy, _swallowed) = blackhole();
    let launched = Instant::now();
    let mut server = Server::start(&proxy);
    server.send(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"cli","version":"0"}}}"#,
    );
    let initialized = server.answer(1, launched + FIRST_ANSWER);
    assert!(initialized.contains("\"2025-11-25\""), "{initialized}");
    server.send(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    server.send(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    let tools: serde_json::Value =
        serde_json::from_str(&server.answer(2, launched + FIRST_ANSWER)).expect("JSON");
    assert_eq!(
        tools["result"]["tools"].as_array().map_or(0, Vec::len),
        20,
        "{tools}"
    );
}

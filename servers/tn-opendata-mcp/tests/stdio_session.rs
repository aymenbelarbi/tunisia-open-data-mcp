//! A stdio session at its edges: lines that are no message (#535), what happens after the
//! input ends (#536), and the pings the program sends (#537).
//!
//! The real program, because each of these is about what a process reads, writes and exits
//! with. The portals are behind a proxy that accepts every connection and answers none, so
//! no request leaves the machine, and `list_portals` takes the three seconds it gives
//! portals still on their first check: the slow call these tests need.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// How long the program may take to answer or to stop. The gate runs this next to compilers.
const PATIENCE: Duration = Duration::from_secs(60);

const GRACE: &str = "TN_MCP_STDIO_EOF_GRACE_SECS";
const PING_INTERVAL: &str = "TN_MCP_PING_INTERVAL_SECS";
const PING_MISSES: &str = "TN_MCP_PING_MISSES";

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"stdio-session-test","version":"0"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const PING_2: &str = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
const PORTALS_3: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_portals","arguments":{}}}"#;
const LISTEN_5: &str = r#"{"jsonrpc":"2.0","id":5,"method":"subscriptions/listen","params":{"notifications":{"toolsListChanged":true},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#;
/// Revision `2026-07-28`: no handshake, the revision in every request.
const MODERN_LIST_4: &str = r#"{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}"#;

/// The two kinds of handles a pipe can be served on.
const HANDLES: [&str; 2] = ["auto", "blocking"];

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

/// The program, killed if the test ends early.
struct Program {
    child: Child,
    input: Option<ChildStdin>,
    output: Option<ChildStdout>,
    log: Option<JoinHandle<String>>,
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Program {
    fn start(settings: &[(&str, &str)]) -> Self {
        let proxy = blackhole();
        let mut command = Command::new(env!("CARGO_BIN_EXE_tn-opendata-mcp"));
        for name in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
            "all_proxy",
        ] {
            command.env(name, &proxy);
        }
        for name in [
            "NO_PROXY",
            "no_proxy",
            "TN_MCP_STDIO",
            GRACE,
            PING_INTERVAL,
            PING_MISSES,
        ] {
            command.env_remove(name);
        }
        command
            .env("TN_MCP_TRANSPORT", "stdio")
            .env(
                "TN_DRIFT_BASELINE",
                "/nonexistent-directory-for-the-test/baseline.json",
            )
            .env("RUST_LOG", "info")
            .env("TN_LOG_FORMAT", "json")
            .envs(settings.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().expect("the program starts");
        let mut stderr = child.stderr.take().expect("stderr");
        // Read as it is written, so that a full pipe never stalls the program.
        let log = std::thread::spawn(move || {
            let mut log = String::new();
            let _ = stderr.read_to_string(&mut log);
            log
        });
        Self {
            input: child.stdin.take(),
            output: child.stdout.take(),
            log: Some(log),
            child,
        }
    }

    fn send(&mut self, lines: &[&str]) {
        let input = self.input.as_mut().expect("the input is open");
        input
            .write_all((lines.join("\n") + "\n").as_bytes())
            .expect("write");
        input.flush().expect("flush");
    }

    fn end_the_input(&mut self) {
        drop(self.input.take());
    }

    /// The messages the program writes, as they come.
    fn messages(&mut self) -> Messages {
        let output = self.output.take().expect("the output is not yet read");
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Messages(lines)
    }

    /// Wait for the program to stop by itself: how long it took, its exit code and its log.
    fn stopped(&mut self) -> (Duration, Option<i32>, String) {
        let began = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("wait") {
                break status;
            }
            assert!(began.elapsed() < PATIENCE, "the program did not stop");
            std::thread::sleep(Duration::from_millis(10));
        };
        let took = began.elapsed();
        let log = self.log.take().expect("one log").join().expect("the log");
        (took, status.code(), log)
    }
}

struct Messages(Receiver<String>);

impl Messages {
    /// The next message, or `None` when none comes within `within`. The end of the output
    /// fails the test.
    fn within(&self, within: Duration) -> Option<Value> {
        match self.0.recv_timeout(within) {
            Ok(line) => Some(serde_json::from_str(&line).expect("one JSON message per line")),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => panic!("the output ended"),
        }
    }

    fn next(&self) -> Value {
        self.within(PATIENCE).expect("a message in time")
    }

    /// Everything to the end of the output.
    fn rest(&self) -> Vec<Value> {
        self.0
            .iter()
            .map(|line| serde_json::from_str(&line).expect("one JSON message per line"))
            .collect()
    }
}

fn parse_error() -> Value {
    json!({"jsonrpc": "2.0", "error": {"code": -32700, "message": "Parse error"}})
}

fn invalid_request(id: Option<Value>) -> Value {
    let mut answer =
        json!({"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid request"}});
    if let (Some(id), Some(answer)) = (id, answer.as_object_mut()) {
        answer.insert("id".to_owned(), id);
    }
    answer
}

/// Whether `message` answers request `id`. The program numbers its pings itself, so a ping
/// may carry the same number.
fn has_id(message: &Value, id: u64) -> bool {
    message.get("id").and_then(Value::as_u64) == Some(id) && message.get("method").is_none()
}

fn is_ping(message: &Value) -> bool {
    message.get("method").and_then(Value::as_str) == Some("ping")
}

/// Pings the program sent, among `messages`.
fn pings(messages: &[Value]) -> usize {
    messages.iter().filter(|message| is_ping(message)).count()
}

// #535

#[test]
fn a_line_that_is_not_json_is_answered_and_the_session_goes_on() {
    for handles in HANDLES {
        let mut program = Program::start(&[("TN_MCP_STDIO", handles)]);
        let messages = program.messages();
        program.send(&[INITIALIZE, INITIALIZED]);
        assert!(has_id(&messages.next(), 1), "{handles}");
        program.send(&["{bad"]);
        assert_eq!(messages.next(), parse_error(), "{handles}");
        program.send(&[PING_2]);
        let answer = messages.next();
        assert_eq!(
            answer,
            json!({"jsonrpc": "2.0", "id": 2, "result": {}}),
            "{handles}"
        );
    }
}

#[test]
fn every_faulty_line_gets_exactly_one_answer() {
    let faulty = [
        ("{bad", parse_error()),
        (
            r#"{"jsonrpc":"1.0","id":7,"method":"ping"}"#,
            invalid_request(Some(json!(7))),
        ),
        // No method and no result: the SDK's reader calls it no message at all.
        (
            r#"{"jsonrpc":"2.0","id":"abc"}"#,
            invalid_request(Some(json!("abc"))),
        ),
        ("[1,2]", invalid_request(None)),
    ];
    let mut program = Program::start(&[]);
    let messages = program.messages();
    let mut lines = vec![INITIALIZE, INITIALIZED, "", "   "];
    lines.extend(faulty.iter().map(|(line, _)| *line));
    lines.push(PING_2);
    program.send(&lines);
    program.end_the_input();

    let mut errors: Vec<String> = messages
        .rest()
        .iter()
        .filter(|message| !has_id(message, 1) && !has_id(message, 2))
        .map(Value::to_string)
        .collect();
    errors.sort_unstable();
    let mut expected: Vec<String> = faulty
        .iter()
        .map(|(_, answer)| answer.to_string())
        .collect();
    expected.sort_unstable();
    assert_eq!(errors, expected);
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
}

#[test]
fn a_faulty_line_before_the_first_request_opens_no_session() {
    let faulty = [
        "{bad",
        "[1,2]",
        r#"{"jsonrpc":"1.0","id":7,"method":"tools/list"}"#,
    ];
    for (first, id) in [(INITIALIZE, 1), (MODERN_LIST_4, 4)] {
        let mut program = Program::start(&[]);
        let messages = program.messages();
        program.send(&faulty);
        for _ in faulty {
            assert!(messages.next().get("error").is_some());
        }
        program.send(&[first]);
        let answer = messages.next();
        assert!(has_id(&answer, id), "{answer}");
        assert!(answer.get("result").is_some(), "{answer}");
    }
}

/// The message after the faulty lines makes the SDK refuse the session, and the program stops
/// at once. The answers begun by then are written first.
#[test]
fn faulty_lines_are_answered_though_the_session_is_then_refused() {
    let response = r#"{"jsonrpc":"2.0","id":7,"result":{}}"#;
    for handles in HANDLES {
        // The answers used to be lost in some runs and not in others.
        for _ in 0..10 {
            let mut program = Program::start(&[("TN_MCP_STDIO", handles)]);
            let messages = program.messages();
            program.send(&["{bad", "[1,2]", "{bad", response]);
            // Each is written by a task of its own, so in any order.
            let answers = messages.rest();
            let count = |expected: &Value| answers.iter().filter(|it| *it == expected).count();
            assert_eq!(answers.len(), 3, "{handles}: {answers:?}");
            assert_eq!(count(&parse_error()), 2, "{handles}: {answers:?}");
            assert_eq!(count(&invalid_request(None)), 1, "{handles}: {answers:?}");
            let (_, code, log) = program.stopped();
            assert_eq!(code, Some(1), "{handles}: {log}");
        }
    }
}

/// Lines over the limit, before the handshake and after it: the answer carries the id that the
/// start of the line shows (#547).
#[test]
fn a_line_over_the_limit_gets_one_answer_and_the_next_line_is_read() {
    const LIMIT: usize = 16 * 1024 * 1024;
    let padding = "x".repeat(LIMIT);
    let with_id =
        format!(r#"{{"jsonrpc":"2.0","id":7,"method":"ping","params":{{"x":"{padding}"}}}}"#);
    // Its id comes after the part that is looked into. The one in `params` is not the line's.
    let without = format!(
        r#"{{"jsonrpc":"2.0","method":"ping","params":{{"id":8,"x":"{padding}"}},"id":9}}"#
    );
    let error = json!({
        "code": -32600,
        "message": format!("Invalid request: a line may be at most {LIMIT} bytes long"),
    });
    let expected_with_id = json!({"jsonrpc": "2.0", "id": 7, "error": error});
    let expected_without = json!({"jsonrpc": "2.0", "error": error});
    let mut program = Program::start(&[]);
    let messages = program.messages();
    program.send(&[&with_id]);
    assert_eq!(messages.next(), expected_with_id);
    program.send(&[INITIALIZE, INITIALIZED]);
    assert!(has_id(&messages.next(), 1));
    program.send(&[&with_id]);
    assert_eq!(messages.next(), expected_with_id);
    program.send(&[&without]);
    assert_eq!(messages.next(), expected_without);
    program.send(&[PING_2]);
    assert_eq!(
        messages.next(),
        json!({"jsonrpc": "2.0", "id": 2, "result": {}})
    );
    program.end_the_input();
    assert!(messages.rest().is_empty(), "one answer for each line");
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
}

// #536

/// The cancellation of the client's own request is not a ping's, and is written though the
/// input has ended (#547).
#[test]
fn a_subscription_is_cancelled_and_answered_after_the_input_ended() {
    for handles in HANDLES {
        for _ in 0..5 {
            let mut program = Program::start(&[("TN_MCP_STDIO", handles)]);
            let messages = program.messages();
            program.send(&[LISTEN_5]);
            program.end_the_input();
            let written = messages.rest();
            let [acknowledged, cancelled, last] = written.as_slice() else {
                panic!("{handles}: three messages, not {written:?}");
            };
            let method = |message: &Value| {
                let method = message.get("method").and_then(Value::as_str);
                method.map(ToOwned::to_owned)
            };
            assert_eq!(
                method(acknowledged).as_deref(),
                Some("notifications/subscriptions/acknowledged"),
                "{handles}"
            );
            assert_eq!(
                method(cancelled).as_deref(),
                Some("notifications/cancelled"),
                "{handles}"
            );
            assert_eq!(
                cancelled.pointer("/params/requestId"),
                Some(&json!(5)),
                "{handles}"
            );
            assert!(has_id(last, 5), "{handles}: {last}");
            assert!(last.get("result").is_some(), "{handles}: {last}");
            let (_, code, log) = program.stopped();
            assert_eq!(code, Some(0), "{handles}: {log}");
            assert!(!log.contains(GRACE), "{handles}: {log}");
        }
    }
}

#[test]
fn with_nothing_owed_the_program_stops_without_using_its_time() {
    let mut program = Program::start(&[(GRACE, "600")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED]);
    assert!(has_id(&messages.next(), 1));
    program.end_the_input();
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert!(!log.contains(GRACE), "{log}");
}

#[test]
fn an_answer_that_finishes_in_time_is_written_and_the_program_stops_then() {
    // `list_portals` takes about three seconds; 600 would fail the test if it were used up.
    let mut program = Program::start(&[(GRACE, "600")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED, PING_2, PORTALS_3]);
    program.end_the_input();
    let answers = messages.rest();
    for id in [1, 2, 3] {
        assert!(
            answers
                .iter()
                .any(|answer| has_id(answer, id) && answer.get("result").is_some()),
            "no answer {id}: {answers:?}"
        );
    }
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert!(!log.contains(GRACE), "{log}");
}

#[test]
fn an_answer_that_would_take_longer_is_dropped_and_the_log_says_so() {
    for (grace, handles) in [("1", "auto"), ("1", "blocking"), ("0", "auto")] {
        let how = format!("{grace} s, {handles}");
        let mut program = Program::start(&[(GRACE, grace), ("TN_MCP_STDIO", handles)]);
        let messages = program.messages();
        program.send(&[INITIALIZE, INITIALIZED]);
        assert!(has_id(&messages.next(), 1), "{how}");
        program.send(&[PORTALS_3]);
        program.end_the_input();
        let answers = messages.rest();
        assert!(answers.is_empty(), "{how}: {answers:?}");
        let (_, code, log) = program.stopped();
        assert_eq!(code, Some(0), "{how}: {log}");
        let said: Vec<&str> = log.lines().filter(|line| line.contains(GRACE)).collect();
        assert_eq!(said.len(), 1, "{how}: {log}");
        assert!(
            said.iter().all(|line| line.contains("1 answer dropped")),
            "{how}: {said:?}"
        );
    }
}

#[test]
fn an_output_nobody_reads_does_not_keep_the_program() {
    // The answer repeats the id, so it is about ten times what a pipe holds.
    let id = "x".repeat(600 * 1024);
    let large = format!(r#"{{"jsonrpc":"2.0","id":"{id}","method":"ping"}}"#);
    for handles in HANDLES {
        let mut program = Program::start(&[(GRACE, "1"), ("TN_MCP_STDIO", handles)]);
        program.send(&[INITIALIZE, INITIALIZED, &large]);
        program.end_the_input();
        // The output stays open and unread until the program has gone.
        let (took, code, log) = program.stopped();
        assert_eq!(code, Some(0), "{handles}: {log}");
        assert!(took > Duration::from_millis(900), "{handles}: {took:?}");
        assert!(log.contains("1 answer dropped"), "{handles}: {log}");
    }
}

#[test]
fn a_bad_value_is_refused_at_the_start() {
    for (name, value) in [
        (GRACE, "ten"),
        (GRACE, "661"),
        (PING_INTERVAL, "-1"),
        (PING_INTERVAL, "86401"),
        (PING_MISSES, "-1"),
        (PING_MISSES, "three"),
        (PING_MISSES, "101"),
    ] {
        let mut program = Program::start(&[(name, value)]);
        let (_, code, log) = program.stopped();
        assert_ne!(code, Some(0), "{name}={value}: {log}");
        assert!(log.contains(name) && log.contains(value), "{log}");
    }
}

// #537

/// Longer than two intervals of one second.
const NO_PING_FOR: Duration = Duration::from_millis(2500);

fn answer_ping(program: &mut Program, ping: &Value) {
    let id = ping.get("id").expect("a ping is a request");
    let answer = json!({"jsonrpc": "2.0", "id": id, "result": {}});
    program.send(&[&answer.to_string()]);
}

#[test]
fn a_client_is_pinged_after_initialized_and_again_once_it_answered() {
    let mut program = Program::start(&[(PING_INTERVAL, "1")]);
    let messages = program.messages();
    program.send(&[INITIALIZE]);
    assert!(has_id(&messages.next(), 1));
    let early = messages.within(NO_PING_FOR);
    assert!(early.is_none(), "before `initialized`: {early:?}");

    program.send(&[INITIALIZED]);
    for _ in 0..3 {
        let ping = messages.next();
        assert!(is_ping(&ping), "{ping}");
        answer_ping(&mut program, &ping);
    }
    program.end_the_input();
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert!(!log.contains("did not answer a ping"), "{log}");
}

#[test]
fn zero_sends_no_ping() {
    let mut program = Program::start(&[(PING_INTERVAL, "0")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED]);
    assert!(has_id(&messages.next(), 1));
    let sent = messages.within(NO_PING_FOR);
    assert!(sent.is_none(), "{sent:?}");
}

#[test]
fn a_session_without_a_handshake_is_sent_no_ping() {
    let mut program = Program::start(&[(PING_INTERVAL, "1")]);
    let messages = program.messages();
    // The notification means nothing here, and must not start the pings either.
    program.send(&[MODERN_LIST_4, INITIALIZED]);
    assert!(has_id(&messages.next(), 4));
    let sent = messages.within(NO_PING_FOR);
    assert!(sent.is_none(), "{sent:?}");
}

/// With `TN_MCP_PING_MISSES=0`, however many there are.
#[test]
fn unanswered_pings_do_not_end_the_session() {
    let mut program = Program::start(&[(PING_INTERVAL, "1"), (PING_MISSES, "0")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED]);
    assert!(has_id(&messages.next(), 1));
    // One more than the default allows. A missed ping is followed by its cancellation, which
    // is not one.
    let mut unanswered = 0;
    while unanswered < 4 {
        unanswered += usize::from(is_ping(&messages.next()));
    }
    let ping = loop {
        let message = messages.next();
        if is_ping(&message) {
            break message;
        }
    };
    answer_ping(&mut program, &ping);
    program.send(&[PING_2]);
    while !has_id(&messages.next(), 2) {}
    // The next ping goes out only once the answer to the last one has been read.
    while !is_ping(&messages.next()) {}
    program.end_the_input();
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(log.matches("did not answer a ping").count(), 1, "{log}");
    assert_eq!(log.matches("answers pings again").count(), 1, "{log}");
}

/// The next ping the program sends.
fn next_ping(messages: &Messages) -> Value {
    loop {
        let message = messages.next();
        if is_ping(&message) {
            return message;
        }
    }
}

/// The default. The input stays open throughout: it is the program that ends the session.
#[test]
fn three_pings_in_a_row_without_an_answer_end_the_session() {
    for handles in HANDLES {
        let mut program = Program::start(&[(PING_INTERVAL, "1"), ("TN_MCP_STDIO", handles)]);
        let messages = program.messages();
        program.send(&[INITIALIZE, INITIALIZED]);
        assert!(has_id(&messages.next(), 1), "{handles}");
        // One is missed, and the answer to the second starts the count again. An error is an
        // answer.
        next_ping(&messages);
        let ping = next_ping(&messages);
        let id = ping.get("id").expect("a ping is a request");
        let error = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "no"}});
        program.send(&[&error.to_string()]);
        // Then three are missed. The client's own requests do not count as answers: one is sent
        // after the second, where starting again would let two more pings follow.
        next_ping(&messages);
        next_ping(&messages);
        program.send(&[PING_2]);
        // Not `rest`, which would never end if the session did not.
        let mut written: Vec<Value> = Vec::new();
        while let Ok(line) = messages.0.recv_timeout(PATIENCE) {
            written.push(serde_json::from_str(&line).expect("one JSON message per line"));
            assert!(pings(&written) <= 1, "{handles}: {written:?}");
        }
        assert_eq!(pings(&written), 1, "{handles}: {written:?}");
        assert!(
            written.iter().any(|message| has_id(message, 2)),
            "{handles}"
        );

        let (_, code, log) = program.stopped();
        assert_eq!(code, Some(0), "{handles}: {log}");
        let said: Vec<&str> = log.lines().filter(|it| it.contains(PING_MISSES)).collect();
        assert_eq!(said.len(), 1, "{handles}: {log}");
        assert!(said.iter().all(|it| it.contains(PING_INTERVAL)), "{said:?}");
        let stopped = log.lines().find(|it| it.contains("\"stopped"));
        let stopped = stopped.expect("the line `stopped`");
        // Five where the machine was too slow to have the answer read within its second.
        assert!(
            ["4", "5"]
                .iter()
                .any(|n| stopped.contains(&format!("\"unanswered_pings\":{n}"))),
            "{handles}: {stopped}"
        );
    }
}

/// A call still running when the pings end the session has five seconds, and the log says when
/// that was not enough.
#[test]
fn a_call_cut_off_by_missed_pings_is_logged() {
    let mut program = Program::start(&[(PING_INTERVAL, "1"), (PING_MISSES, "1")]);
    let messages = program.messages();
    // Its portals answer nothing, so it runs for longer than that.
    let search = r#"{"jsonrpc":"2.0","id":"slow","method":"tools/call","params":{"name":"search_tunisian_open_data","arguments":{"query":"eau"}}}"#;
    program.send(&[INITIALIZE, INITIALIZED, search]);
    let written = messages.rest();
    assert!(
        !written
            .iter()
            .any(|it| it.get("id") == Some(&json!("slow"))),
        "{written:?}"
    );
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(log.matches("1 answer dropped").count(), 1, "{log}");
    assert!(!log.contains(GRACE), "{log}");
}

/// The program has cancelled the ping by then, so the answer is ignored.
#[test]
fn a_late_answer_does_not_save_the_session() {
    let mut program = Program::start(&[(PING_INTERVAL, "1"), (PING_MISSES, "2")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED]);
    assert!(has_id(&messages.next(), 1));
    let first = next_ping(&messages);
    // The second goes out only when the first has been given up.
    next_ping(&messages);
    answer_ping(&mut program, &first);
    // Not `rest`, which would never end if the session did not.
    while let Ok(line) = messages.0.recv_timeout(PATIENCE) {
        let message: Value = serde_json::from_str(&line).expect("one JSON message per line");
        assert!(!is_ping(&message), "the count started again: {message}");
    }
    let (_, code, log) = program.stopped();
    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains(PING_MISSES), "{log}");
    assert!(!log.contains("answers pings again"), "{log}");
}

#[test]
fn no_ping_is_sent_after_the_input_ended() {
    let mut program = Program::start(&[(PING_INTERVAL, "1")]);
    let messages = program.messages();
    program.send(&[INITIALIZE, INITIALIZED, PORTALS_3]);
    program.end_the_input();
    // The call runs for about three intervals.
    let written = messages.rest();
    assert!(written.iter().any(|message| has_id(message, 3)));
    assert_eq!(pings(&written), 0, "{written:?}");
}

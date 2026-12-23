//! The program answers over whatever its standard streams are (#514).
//!
//! From 1.2.0, on Linux, a program reads and writes pipes and sockets on the reactor and
//! uses the plain blocking handles for everything else. Each case here starts the real
//! program and asks it the same three things, so that a client is served whichever path its
//! streams select:
//!
//! - pipes, which a shell and most launchers hand over;
//! - sockets, which a client built on Node hands over, and one socket for both directions;
//! - a socket that listens, and a named pipe whose writer has gone: both keep the plain
//!   handles, because on the reactor the program would wait for ever;
//! - a file for output, as under a redirect;
//! - pipes with `TN_MCP_STDIO=blocking`, the way back to the handles used before 1.2.0.
//!
//! And what happens once the client ends the input (#520): an answer it reads late arrives
//! whole on every path, and a client that has gone is not waited for.
//!
//! The real program and not the library: which path is taken depends on what the process
//! was handed, and only a process is handed anything.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::{BufRead as _, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const EXE: &str = env!("CARGO_BIN_EXE_tn-environnement-mcp");

/// How long the program may take to answer or to stop. Generous: the gate runs this next
/// to compilers.
const PATIENCE: Duration = Duration::from_secs(30);

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"standard-streams-test","version":"0"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const PING: &str = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
const LIST: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#;

/// The program, told to reach no portal and to say which streams it chose.
fn program() -> Command {
    let mut command = Command::new(EXE);
    command
        .env("TN_MCP_TRANSPORT", "stdio")
        // Many calls must be served: the stdio call rate is set out of the way (#530).
        .env("TN_MCP_STDIO_CALL_RPS", "1000000")
        .env("TN_MCP_STDIO_CALL_BURST", "1000000")
        .env_remove("TN_MCP_STDIO")
        .env_remove(GRACE)
        // A proxy nothing listens on: no request leaves this machine.
        .env("HTTPS_PROXY", "http://127.0.0.1:9")
        .env("HTTP_PROXY", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .env(
            "TN_DRIFT_BASELINE",
            "/nonexistent-directory-for-the-test/baseline.json",
        )
        .env("RUST_LOG", "debug")
        .env_remove("TN_LOG_FORMAT");
    command
}

/// Send the three requests and return the three answers, by request id.
fn ask(to_program: impl Write, from_program: impl Read) -> [String; 3] {
    send(to_program);
    answers_from(from_program)
}

/// Send the handshake and the two requests.
fn send(mut to_program: impl Write) {
    for line in [INITIALIZE, INITIALIZED, PING, LIST] {
        writeln!(to_program, "{line}").expect("write a request");
    }
    to_program.flush().expect("flush");
}

/// Read answers until the three asked for are there, by request id.
fn answers_from(from_program: impl Read) -> [String; 3] {
    let mut answers = [String::new(), String::new(), String::new()];
    let mut lines = BufReader::new(from_program).lines();
    while answers.iter().any(String::is_empty) {
        let line = lines
            .next()
            .expect("the program closed its output before answering")
            .expect("read an answer");
        let message: serde_json::Value = serde_json::from_str(&line).expect("one JSON per line");
        if let Some(slot) = message
            .get("id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| usize::try_from(id).ok())
            .and_then(|id| id.checked_sub(1))
            .and_then(|at| answers.get_mut(at))
        {
            *slot = line;
        }
    }
    answers
}

/// What every case must see: the handshake answered, an empty result for `ping`, and the
/// program's own tools.
fn assert_served(answers: &[String; 3], how: &str) {
    let [initialized, ping, list] = answers;
    assert!(
        initialized.contains("\"protocolVersion\":\"2025-11-25\""),
        "{how}: {initialized}"
    );
    assert!(ping.contains("\"result\":{}"), "{how}: {ping}");
    assert!(
        list.contains("\"list_environment_inventories\""),
        "{how}: the program's own tool is not in an answer of {} bytes",
        list.len()
    );
}

/// Read the program's log as it is written, so that a full pipe never stalls the program.
fn log_of(child: &mut Child) -> std::thread::JoinHandle<String> {
    let mut stderr = child.stderr.take().expect("stderr");
    std::thread::spawn(move || {
        let mut log = String::new();
        let _ = stderr.read_to_string(&mut log);
        log
    })
}

/// Wait for the program to stop by itself and return its exit code and what it logged.
fn stopped(
    mut child: Child,
    log: std::thread::JoinHandle<String>,
    how: &str,
) -> (Option<i32>, String) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(status) = child.try_wait().expect("wait") {
            return (status.code(), log.join().unwrap_or_default());
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("{how}: the program did not stop when its input ended");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Start the program on pipes with `settings`, ask, end its input, and return its log.
fn over_pipes(settings: &[(&str, &str)], how: &str) -> String {
    let mut command = program();
    for (name, value) in settings {
        command.env(name, value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let input = child.stdin.take().expect("stdin");
    let output = child.stdout.take().expect("stdout");
    send(&input);
    // Read on a thread: a program that stops answering over pipes then fails the test
    // after `PATIENCE`, where a plain read would hang the whole run.
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(answers_from(output));
    });
    let Ok(answers) = receiver.recv_timeout(PATIENCE) else {
        let _ = child.kill();
        panic!("{how}: the program did not answer over pipes");
    };
    assert_served(&answers, how);
    // The end of input is how a client tells a stdio server to stop.
    drop(input);
    let (code, log) = stopped(child, log, how);
    assert_eq!(code, Some(0), "{how}: {log}");
    log
}

#[test]
fn pipes_are_served_and_the_log_says_which_handles_are_in_use() {
    // The library says in its own log whether it opened the pipes a second time or fell
    // back to the plain handles. Its log is held at `info` unless this is set.
    let log = over_pipes(&[("TN_LOG_UNTRUSTED", "1")], "pipes");
    assert!(
        log.contains("pipes on the reactor, or the blocking handles"),
        "the choice of streams is not in the debug log:\n{log}"
    );
    // The label above is printed for either outcome, so it does not show that the pipes
    // are on the reactor. This line does: without it the fast path was silently not taken.
    #[cfg(target_os = "linux")]
    assert!(
        log.contains("stdio_pipes: using the non-blocking Linux pipe transport"),
        "the pipes were not read on the reactor:\n{log}"
    );
}

#[test]
fn the_blocking_setting_brings_the_plain_handles_back() {
    // With the library's own log shown, a run that went through its pipe transport says so.
    let log = over_pipes(
        &[("TN_MCP_STDIO", "blocking"), ("TN_LOG_UNTRUSTED", "1")],
        "TN_MCP_STDIO=blocking",
    );
    assert!(
        log.contains("the blocking handles (TN_MCP_STDIO=blocking)"),
        "the setting did not select the plain handles:\n{log}"
    );
    // The label is the choice. This is what was done with it: the pipe transport was not
    // asked, so the plain handles are in use.
    assert!(
        !log.contains("stdio_pipes:"),
        "the setting still went through the library's pipe transport:\n{log}"
    );
}

/// Start the program with a named pipe for input that `written` went into before the
/// program started, and whose writer has gone. Returns the exit code, the output and the
/// log.
#[cfg(target_os = "linux")]
fn after_a_named_pipe(name: &str, written: &'static str) -> (Option<i32>, String, String) {
    let directory = std::env::temp_dir().join(format!(
        "tn-environnement-mcp-named-pipe-{}-{name}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("a directory for the pipe");
    let path = directory.join("input");
    let _ = std::fs::remove_file(&path);
    let made = Command::new("mkfifo")
        .arg(&path)
        .status()
        .expect("run mkfifo");
    assert!(made.success(), "mkfifo failed");
    // Each opening waits for the other end, so the writer has its own thread. Once it is
    // joined the pipe holds what was written and no writer is left.
    let writer = std::thread::spawn({
        let path = path.clone();
        move || {
            let mut pipe = std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .expect("open the pipe to write");
            pipe.write_all(written.as_bytes())
                .expect("write to the pipe");
        }
    });
    let input = std::fs::File::open(&path).expect("open the pipe to read");
    writer.join().expect("the writer");

    let mut child = program()
        .stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut output = child.stdout.take().expect("stdout");
    // `stopped` fails the test if the program is still running after `PATIENCE`.
    let (code, log) = stopped(child, log, name);
    let _ = std::fs::remove_dir_all(&directory);
    let mut answered = String::new();
    output
        .read_to_string(&mut answered)
        .expect("read the output");
    (code, answered, log)
}

/// A named pipe written and closed before the program starts, as `program < fifo` after
/// `printf ... > fifo`. Read on the reactor, the program never learnt that the writer had
/// gone and ran for ever. A named pipe keeps the plain handles, which see the end of input.
#[cfg(target_os = "linux")]
#[test]
fn a_named_pipe_whose_writer_has_gone_ends_the_program() {
    // Nothing written: the program has no handshake to answer and stops with an error.
    let (code, answered, log) = after_a_named_pipe("empty", "");
    assert!(
        log.contains("the blocking handles (a named pipe)"),
        "a named pipe was not left to the plain handles:\n{log}"
    );
    assert!(
        code.is_some_and(|code| code != 0),
        "an empty input ended with {code:?}"
    );
    assert!(
        answered.is_empty(),
        "an empty input was answered: {answered}"
    );

    // The handshake written first: it is answered, and the end of input ends the program.
    // The two requests after it are not asserted on. Input ends at once, and what is still
    // being handled then has ten seconds, which a loaded machine can use up.
    let requests: &'static str =
        Box::leak(format!("{INITIALIZE}\n{INITIALIZED}\n{PING}\n{LIST}\n").into_boxed_str());
    let (code, answered, log) = after_a_named_pipe("requests", requests);
    assert!(
        log.contains("the blocking handles (a named pipe)"),
        "a named pipe was not left to the plain handles:\n{log}"
    );
    assert_eq!(code, Some(0), "requests then the end of input: {log}");
    assert!(
        answered.contains("\"protocolVersion\":\"2025-11-25\""),
        "the handshake was not answered: {answered}"
    );
}

#[test]
fn a_setting_that_is_neither_value_is_warned_about_and_the_program_still_serves() {
    let log = over_pipes(&[("TN_MCP_STDIO", "blokcing")], "a misspelt setting");
    assert!(
        log.contains("TN_MCP_STDIO is `blokcing`"),
        "the misspelt value was not named:\n{log}"
    );
}

/// Whether a stream carries the non-blocking mark.
#[cfg(target_os = "linux")]
fn marked(stream: &UnixStream) -> bool {
    socket2::SockRef::from(stream)
        .nonblocking()
        .expect("read the stream's flags")
}

/// What a client built on Node hands its child: a socket for each stream. On Linux the
/// program reads them on the reactor, which marks them non-blocking, and takes the mark off
/// again when it stops.
#[test]
fn sockets_are_served_and_left_as_they_were_found() {
    let (client_out, program_in) = UnixStream::pair().expect("pair");
    let (program_out, client_in) = UnixStream::pair().expect("pair");
    // The same two streams the program is handed, kept to look at their flags.
    let (kept_in, kept_out) = (
        program_in.try_clone().expect("duplicate"),
        program_out.try_clone().expect("duplicate"),
    );
    let mut command = program();
    command
        .stdin(Stdio::from(OwnedFd::from(program_in)))
        .stdout(Stdio::from(OwnedFd::from(program_out)))
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the program starts");
    // The command holds this process's copies of the program's ends.
    drop(command);
    let log = log_of(&mut child);

    client_in
        .set_read_timeout(Some(PATIENCE))
        .expect("read timeout");
    let answers = ask(&client_out, &client_in);
    assert_served(&answers, "sockets");
    #[cfg(target_os = "linux")]
    assert!(
        marked(&kept_in) && marked(&kept_out),
        "the sockets were not read on the reactor"
    );

    client_out
        .shutdown(std::net::Shutdown::Write)
        .expect("end of input");
    let (code, log) = stopped(child, log, "sockets");
    assert_eq!(code, Some(0), "sockets: {log}");
    #[cfg(target_os = "linux")]
    {
        assert!(
            log.contains("sockets on the reactor"),
            "the choice of streams is not in the debug log:\n{log}"
        );
        assert!(
            !marked(&kept_in) && !marked(&kept_out),
            "a socket was left non-blocking after the program stopped"
        );
    }
    drop((kept_in, kept_out));
}

/// One socket for both directions, as a launcher in the style of inetd hands over. It is
/// one stream, so it is marked once and put back once.
#[test]
fn one_socket_for_both_directions_is_served() {
    let (client, program_end) = UnixStream::pair().expect("pair");
    // The same stream the program is handed, kept to look at its flags.
    let kept = program_end.try_clone().expect("duplicate");
    let mut command = program();
    command
        .stdin(Stdio::from(OwnedFd::from(
            program_end.try_clone().expect("duplicate"),
        )))
        .stdout(Stdio::from(OwnedFd::from(program_end)))
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the program starts");
    drop(command);
    let log = log_of(&mut child);

    client
        .set_read_timeout(Some(PATIENCE))
        .expect("read timeout");
    let answers = ask(&client, &client);
    assert_served(&answers, "one socket");
    #[cfg(target_os = "linux")]
    assert!(marked(&kept), "the socket was not read on the reactor");
    client
        .shutdown(std::net::Shutdown::Write)
        .expect("end of input");
    let (code, log) = stopped(child, log, "one socket");
    assert_eq!(code, Some(0), "one socket: {log}");
    #[cfg(target_os = "linux")]
    {
        assert!(
            log.contains("sockets on the reactor"),
            "the choice of streams is not in the debug log:\n{log}"
        );
        assert!(
            !marked(&kept),
            "the socket was left non-blocking after the program stopped"
        );
    }
    drop(kept);
}

/// A socket that listens is not a connection. On the reactor a read of it would wait for
/// ever; the plain handles fail at once, as they did before 1.2.0, so it is left to them.
#[test]
fn a_listening_socket_is_refused_at_once_and_left_unmarked() {
    let directory = std::env::temp_dir().join(format!(
        "tn-environnement-mcp-listening-socket-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("a directory for the socket");
    let path = directory.join("socket");
    let _ = std::fs::remove_file(&path);
    let listener = std::os::unix::net::UnixListener::bind(&path).expect("bind");
    let kept = listener.try_clone().expect("duplicate");
    let mut command = program();
    command
        .stdin(Stdio::from(OwnedFd::from(
            listener.try_clone().expect("duplicate"),
        )))
        .stdout(Stdio::from(OwnedFd::from(listener)))
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the program starts");
    drop(command);
    let log = log_of(&mut child);
    let (code, log) = stopped(child, log, "a listening socket");
    let _ = std::fs::remove_dir_all(&directory);
    assert_ne!(code, Some(0), "a listening socket was served: {log}");
    assert!(
        !log.contains("sockets on the reactor"),
        "a listening socket was put on the reactor:\n{log}"
    );
    #[cfg(target_os = "linux")]
    assert!(
        !socket2::SockRef::from(&kept)
            .nonblocking()
            .expect("read the socket's flags"),
        "a listening socket was marked non-blocking"
    );
    drop(kept);
}

/// The setting also brings the plain handles back for sockets.
#[test]
fn the_blocking_setting_leaves_sockets_unmarked() {
    let (client_out, program_in) = UnixStream::pair().expect("pair");
    let (program_out, client_in) = UnixStream::pair().expect("pair");
    #[cfg(target_os = "linux")]
    let kept = program_in.try_clone().expect("duplicate");
    let mut command = program();
    command
        .env("TN_MCP_STDIO", "blocking")
        .stdin(Stdio::from(OwnedFd::from(program_in)))
        .stdout(Stdio::from(OwnedFd::from(program_out)))
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the program starts");
    drop(command);
    let log = log_of(&mut child);

    client_in
        .set_read_timeout(Some(PATIENCE))
        .expect("read timeout");
    let answers = ask(&client_out, &client_in);
    assert_served(&answers, "sockets, blocking");
    #[cfg(target_os = "linux")]
    assert!(
        !marked(&kept),
        "the setting did not keep the socket blocking"
    );
    client_out
        .shutdown(std::net::Shutdown::Write)
        .expect("end of input");
    let (code, log) = stopped(child, log, "sockets, blocking");
    assert_eq!(code, Some(0), "sockets, blocking: {log}");
}

/// Output redirected to a file: not a pipe, so the plain handle writes it.
#[test]
fn output_to_a_file_is_served() {
    let path = std::env::temp_dir().join(format!(
        "tn-environnement-mcp-standard-streams-{}.jsonl",
        std::process::id()
    ));
    let file = std::fs::File::create(&path).expect("create the output file");
    let mut child = program()
        .stdin(Stdio::piped())
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut input = child.stdin.take().expect("stdin");
    for line in [INITIALIZE, INITIALIZED, PING, LIST] {
        writeln!(input, "{line}").expect("write a request");
    }
    input.flush().expect("flush");

    // Answers are written as they are ready, not in the order asked, so the file is
    // complete only once it holds all three. Only then is input ended, so that no request
    // is cut off by the end of the stream.
    let deadline = Instant::now() + PATIENCE;
    let written = loop {
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        let all_three = [1, 2, 3]
            .iter()
            .all(|id| written.contains(&format!("\"id\":{id}")));
        if all_three && written.ends_with('\n') {
            break written;
        }
        assert!(
            Instant::now() < deadline,
            "the answers never reached the file: {written}"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    drop(input);
    let (code, log) = stopped(child, log, "a file for output");
    let _ = std::fs::remove_file(&path);
    assert_eq!(code, Some(0), "a file for output: {log}");

    let answers = ask(std::io::sink(), written.as_bytes());
    assert_served(&answers, "a file for output");
}

/// The setting for the time a program has after its input ends (#536), and one longer than
/// any test here waits.
const GRACE: &str = "TN_MCP_STDIO_EOF_GRACE_SECS";
const LONG_GRACE: &str = "120";

/// The bytes of the id that [`a_session_with_one_large_answer`] sends and gets back.
const LARGE: usize = 600 * 1024;

/// A session whose last request carries an id of [`LARGE`] bytes. The answer repeats the
/// id, so it is about ten times what a pipe holds and cannot be written in one go.
fn a_session_with_one_large_answer() -> String {
    let id = "x".repeat(LARGE);
    format!(
        "{INITIALIZE}\n{INITIALIZED}\n{{\"jsonrpc\":\"2.0\",\"id\":\"{id}\",\"method\":\"ping\"}}\n"
    )
}

/// End the input, read nothing for seven seconds, then read to the end.
///
/// The callers raise the time the program has after the input ends, so that what is tested
/// is the pace of the reader and not the speed of the machine. The library gives the answers
/// in flight five seconds from the end of input, so seven is past the point where 1.2.0 cut
/// the answer (#520).
fn read_late(mut from_program: impl Read + Send + 'static, how: &'static str) -> String {
    std::thread::sleep(Duration::from_secs(7));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut answers = String::new();
        let _ = from_program.read_to_string(&mut answers);
        let _ = sender.send(answers);
    });
    receiver
        .recv_timeout(PATIENCE)
        .unwrap_or_else(|_| panic!("{how}: the answers never ended"))
}

/// The answer to the large request is whole: one line, ended, holding the id.
fn assert_the_large_answer_is_whole(answers: &str, how: &str) {
    assert!(
        answers.ends_with('\n'),
        "{how}: cut after {} bytes, in the middle of a line",
        answers.len()
    );
    let last = answers.lines().last().unwrap_or_default();
    assert!(
        last.len() > LARGE && last.contains("\"result\""),
        "{how}: the last line holds {} bytes of {} read",
        last.len(),
        answers.len()
    );
}

/// Over pipes with `settings`: send the session, end the input, read late.
fn the_large_answer_read_late_over_pipes(settings: &[(&str, &str)], how: &'static str) {
    let mut command = program();
    command.env(GRACE, LONG_GRACE);
    for (name, value) in settings {
        command.env(name, value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut input = child.stdin.take().expect("stdin");
    let output = child.stdout.take().expect("stdout");
    input
        .write_all(a_session_with_one_large_answer().as_bytes())
        .expect("the session is sent");
    drop(input);

    let answers = read_late(output, how);
    assert_the_large_answer_is_whole(&answers, how);
    let (code, log) = stopped(child, log, how);
    assert_eq!(code, Some(0), "{how}: {log}");
}

/// The same over a pair of sockets.
fn the_large_answer_read_late_over_sockets() {
    let (mut client_out, program_in) = UnixStream::pair().expect("pair");
    let (program_out, client_in) = UnixStream::pair().expect("pair");
    let mut command = program();
    command
        .env(GRACE, LONG_GRACE)
        .stdin(Stdio::from(OwnedFd::from(program_in)))
        .stdout(Stdio::from(OwnedFd::from(program_out)))
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("the program starts");
    drop(command);
    let log = log_of(&mut child);
    client_out
        .write_all(a_session_with_one_large_answer().as_bytes())
        .expect("the session is sent");
    client_out
        .shutdown(std::net::Shutdown::Write)
        .expect("end of input");

    let answers = read_late(client_in, "sockets");
    assert_the_large_answer_is_whole(&answers, "sockets");
    let (code, log) = stopped(child, log, "sockets");
    assert_eq!(code, Some(0), "sockets: {log}");
}

/// A shell pipeline ends the input before it reads: `printf … | program | less`. Each kind
/// of stream runs at the same time, so the three cost seven seconds and not twenty-one.
#[test]
fn an_answer_read_late_after_the_input_ended_arrives_whole() {
    let cases: Vec<std::thread::JoinHandle<()>> = vec![
        std::thread::spawn(|| the_large_answer_read_late_over_pipes(&[], "pipes")),
        std::thread::spawn(|| {
            the_large_answer_read_late_over_pipes(
                &[("TN_MCP_STDIO", "blocking")],
                "the plain handles",
            );
        }),
        std::thread::spawn(the_large_answer_read_late_over_sockets),
    ];
    for case in cases {
        if let Err(cause) = case.join() {
            std::panic::resume_unwind(cause);
        }
    }
}

/// A client that ends the input and closes its end of the output will never read the
/// answer. The program finds out when it writes, and stops then: the time it has is set far
/// past what the test allows.
#[test]
fn a_client_that_has_gone_is_not_waited_for() {
    let mut child = program()
        .env(GRACE, LONG_GRACE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut input = child.stdin.take().expect("stdin");
    let output = child.stdout.take().expect("stdout");
    input
        .write_all(a_session_with_one_large_answer().as_bytes())
        .expect("the session is sent");
    drop(output);
    drop(input);

    let began = Instant::now();
    let (code, log) = stopped(child, log, "a client that has gone");
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "the program took {:?} to stop: {log}",
        began.elapsed()
    );
    assert_eq!(code, Some(0), "a client that has gone: {log}");
}

/// A ping its reader never took does not keep the program (#536, #537). With the plain
/// handles that write is on a thread the runtime waits for before `main` returns.
#[cfg(target_os = "linux")]
#[test]
fn a_ping_nobody_reads_does_not_keep_the_program() {
    // What the answer to `initialize` takes of the pipe.
    let mut child = program()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the program starts");
    let mut input = child.stdin.take().expect("stdin");
    writeln!(input, "{INITIALIZE}").expect("sent");
    drop(input);
    let mut answer = String::new();
    let mut output = child.stdout.take().expect("stdout");
    output.read_to_string(&mut answer).expect("read");
    child.wait().expect("stopped");

    // An answer that fits in the 64 KiB of a pipe and leaves no room for a ping.
    let around = r#"{"jsonrpc":"2.0","id":"","result":{}}"#.len() + 1;
    let id = "x".repeat((64 << 10) - answer.len() - around - 8);
    let mut child = program()
        .env(GRACE, LONG_GRACE)
        .env("TN_MCP_STDIO", "blocking")
        .env("TN_MCP_PING_INTERVAL_SECS", "1")
        // The end of the input is what stops this one, and not the pings it misses.
        .env("TN_MCP_PING_MISSES", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut input = child.stdin.take().expect("stdin");
    let _unread = child.stdout.take().expect("stdout");
    writeln!(
        input,
        "{INITIALIZE}\n{INITIALIZED}\n{{\"jsonrpc\":\"2.0\",\"id\":\"{id}\",\"method\":\"ping\"}}"
    )
    .expect("sent");
    // The first ping goes out after one second and stays in its write.
    std::thread::sleep(Duration::from_secs(3));
    drop(input);
    let began = Instant::now();
    let (code, log) = stopped(child, log, "a ping nobody reads");
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains("did not answer a ping"), "{log}");
}

/// Pings that are missed end the program though its input is open and its reader reads
/// nothing (#547). With the plain handles one thread is in a read then, and another may be in
/// a write, and the runtime waits for both before `main` returns.
#[test]
fn missed_pings_end_the_program_with_its_input_open() {
    std::thread::scope(|scope| {
        // Several at once: whether the cancellation of the last ping was given up part way is
        // decided by a race, and that alone would make the program exit.
        for _ in 0..8 {
            scope.spawn(|| stops_for_a_missed_ping("nothing owed", 1, 0));
        }
        // The answer is more than a pipe holds.
        scope.spawn(|| stops_for_a_missed_ping("an answer nobody reads", 200 << 10, 1));
    });
}

/// Start a program that allows no missed ping, ask it for one answer of `length` bytes, and
/// read nothing. It must stop, and say that `dropped` answers were dropped.
fn stops_for_a_missed_ping(what: &str, length: usize, dropped: usize) {
    let mut child = program()
        .env(GRACE, LONG_GRACE)
        .env("TN_MCP_STDIO", "blocking")
        .env("TN_MCP_PING_INTERVAL_SECS", "1")
        .env("TN_MCP_PING_MISSES", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let log = log_of(&mut child);
    let mut input = child.stdin.take().expect("stdin");
    let _unread = child.stdout.take().expect("stdout");
    let id = "x".repeat(length);
    writeln!(
        input,
        "{INITIALIZE}\n{INITIALIZED}\n{{\"jsonrpc\":\"2.0\",\"id\":\"{id}\",\"method\":\"ping\"}}"
    )
    .expect("sent");
    let (code, log) = stopped(child, log, what);
    assert_eq!(code, Some(0), "{what}: {log}");
    assert!(log.contains("TN_MCP_PING_MISSES"), "{what}: {log}");
    assert!(log.contains("unanswered_pings"), "{what}: {log}");
    let said = log.matches("1 answer dropped").count();
    assert_eq!(said, dropped, "{what}: {log}");
    drop(input);
}

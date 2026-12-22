//! The official conformance run: its pins, its baseline and its fixture (#511).
//!
//! `tests/official-conformance/run.sh` runs the official MCP conformance suite and the MCP
//! Inspector command line against the eight programs and against `tn-conformance-fixture`.
//! It needs Node and two packages from the npm registry, so it is a pre-release step and
//! not part of `cargo test`. What can be held without Node is held here:
//!
//! - the two packages are pinned to exact versions, the lock agrees, and the record
//!   (`docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md`) names the versions that are pinned;
//! - every baseline entry is one check with the reason it does not apply, no run is given
//!   a check twice, and neither finding about the programs (#512, #513) is baselined;
//! - the fixture lists exactly the suite's diagnostic tools and answers them as the suite's
//!   checks ask, over stdio, through the code the programs share;
//! - the fixture is not a program: it is not under `servers/`, not in the golden tool
//!   lists and not named by the release packaging, and the run covers exactly the programs
//!   that are.
//!
//! What these tests cannot see is what the suite reports: that is the run's own output.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::Value;
use tn_conformance::{collapse_whitespace, root};

const HARNESS: &str = "tests/official-conformance";
const RECORD: &str = "docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md";
const FIXTURE: &str = "tn-conformance-fixture";

/// The tools the fixture serves: the suite's diagnostic tools that need nothing a program
/// lacks. Sorted, as `tools/list` is compared.
const FIXTURE_TOOLS: [&str; 4] = [
    "test_error_handling",
    "test_logging_tool",
    "test_simple_text",
    "test_tool_with_progress",
];

/// The baseline files of one revision.
const SCOPES: [&str; 4] = [
    "every-subject",
    "programs",
    "with-resources",
    "without-resources",
];

/// The files each kind of run is given, as `baseline.mjs` puts them together.
const RUNS: [(&str, &[&str]); 3] = [
    (
        "a program that declares `resources`",
        &["every-subject", "programs", "with-resources"],
    ),
    (
        "a program that does not declare `resources`",
        &["every-subject", "programs", "without-resources"],
    ),
    ("the fixture", &["every-subject", "without-resources"]),
];

/// The check that fails because a program refuses a request from its own origin (#512).
const SAME_ORIGIN_FINDING: &str = "dns-rebinding-protection:localhost-host-valid-accepted";

/// The check that warns because a resource-not-found error does not name the URI (#513).
const URI_FINDING: &str = "sep-2164-resource-not-found:sep-2164-data-uri";

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

fn json(path: &str) -> Value {
    serde_json::from_str(&read(path)).unwrap_or_else(|e| panic!("{path} is not JSON: {e}"))
}

/// The names in a directory, sorted: its sub-directories, or its files.
fn names_in(path: &str, directories: bool) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join(path))
        .unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir() == directories)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// `1.2.3` and nothing around it: no range, no tag.
fn is_exact_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

#[test]
fn the_suite_and_the_inspector_are_pinned_exactly_and_the_record_names_the_pins() {
    let manifest = json(&format!("{HARNESS}/package.json"));
    let lock = json(&format!("{HARNESS}/package-lock.json"));
    let record = collapse_whitespace(&read(RECORD));

    let dependencies = manifest
        .get("dependencies")
        .and_then(Value::as_object)
        .expect("package.json has dependencies");
    let names: Vec<&str> = dependencies.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "@modelcontextprotocol/conformance",
            "@modelcontextprotocol/inspector"
        ],
        "{HARNESS}/package.json depends on the suite and the Inspector and on nothing else"
    );

    for (name, version) in dependencies {
        let version = version.as_str().expect("a version is a string");
        assert!(
            is_exact_version(version),
            "{HARNESS}/package.json pins {name} to `{version}`. Give one exact version, with no \
             range: a run is evidence about the version it names."
        );
        let locked = lock
            .get("packages")
            .and_then(|packages| packages.get(format!("node_modules/{name}")))
            .and_then(|package| package.get("version"))
            .and_then(Value::as_str);
        assert_eq!(
            locked,
            Some(version),
            "{HARNESS}/package-lock.json does not hold {name} {version}. Run \
             `npm install --ignore-scripts --no-audit --no-fund` there and commit the lock."
        );
        let named = format!("`{name}` {version}");
        assert!(
            record.contains(&named),
            "{RECORD} never says {named}, the version {HARNESS}/package.json pins. A run with \
             another version is another run: record it, with its date."
        );
    }
}

/// One baseline entry: the check, the group of its reason and the reason.
struct Entry {
    check: String,
    group: char,
    reason: String,
}

/// `  - scenario:check-id # a: reason`, the one form an entry takes.
fn entry(line: &str) -> Option<Entry> {
    let rest = line.strip_prefix("  - ")?;
    let (check, comment) = rest.split_once(" # ")?;
    let (scenario, id) = check.split_once(':')?;
    let is_name = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    if !is_name(scenario) || !is_name(id) {
        return None;
    }
    let (group, reason) = comment.split_once(": ")?;
    let mut letters = group.chars();
    let group = letters.next().filter(|c| matches!(c, 'a' | 'b' | 'c'))?;
    if letters.next().is_some() {
        return None;
    }
    Some(Entry {
        check: check.to_owned(),
        group,
        reason: reason.to_owned(),
    })
}

/// The entries of one baseline file, each held to the form above.
fn baseline(revision: &str, scope: &str) -> Vec<Entry> {
    let path = format!("{HARNESS}/baseline/{revision}/{scope}.yml");
    let mut entries = Vec::new();
    let mut headers = 0;
    for (index, line) in read(&path).lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "server:" {
            headers += 1;
            continue;
        }
        let found = entry(line).unwrap_or_else(|| {
            panic!(
                "{path}:{}: `{line}` is not a comment, `server:`, or an entry of the form \
                 `  - scenario:check-id # a: reason`. One check per entry, and the reason it \
                 does not apply after the letter of its group (a, b or c).",
                index + 1
            )
        });
        assert_eq!(
            headers,
            1,
            "{path}:{}: an entry comes before `server:`",
            index + 1
        );
        assert!(
            found.reason.split_whitespace().count() >= 3,
            "{path}:{}: the reason for {} is `{}`. Say why the check does not apply.",
            index + 1,
            found.check,
            found.reason
        );
        entries.push(found);
    }
    assert_eq!(headers, 1, "{path} has {headers} `server:` lines");
    assert!(!entries.is_empty(), "{path} lists no check");
    entries
}

#[test]
fn every_baseline_entry_is_one_check_with_its_reason_and_no_finding_is_baselined() {
    let revisions = names_in(&format!("{HARNESS}/baseline"), true);
    assert_eq!(
        revisions,
        ["2025-11-25", "2026-07-28"],
        "the baseline has one folder for each revision the run targets"
    );

    for revision in &revisions {
        let files = names_in(&format!("{HARNESS}/baseline/{revision}"), false);
        let expected: Vec<String> = SCOPES.iter().map(|scope| format!("{scope}.yml")).collect();
        assert_eq!(
            files, expected,
            "{HARNESS}/baseline/{revision} holds the four files a run is put together from"
        );

        // A run is given several files. None of them may repeat a check of another.
        for (run, scopes) in RUNS {
            let mut seen = BTreeSet::new();
            for scope in scopes {
                for found in baseline(revision, scope) {
                    assert!(
                        seen.insert(found.check.clone()),
                        "at {revision}, {run} is given {} twice; the second time in {scope}.yml",
                        found.check
                    );
                }
            }
        }

        // A finding about the programs is fixed, not excused. The second finding is about
        // an error only a program with resources can give, so only there is it a finding.
        for scope in SCOPES {
            for found in baseline(revision, scope) {
                assert_ne!(
                    found.check, SAME_ORIGIN_FINDING,
                    "{revision}/{scope}.yml baselines the same-origin finding (#512)"
                );
                assert!(
                    found.check != URI_FINDING || scope == "without-resources",
                    "{revision}/{scope}.yml baselines the resource-not-found finding (#513) for \
                     subjects that serve resources"
                );
            }
        }

        // `programs.yml` is what a program is excused and the fixture is not: the checks
        // that call the fixture's tools, each for want of a diagnostic tool (group a).
        let mut excused: Vec<String> = Vec::new();
        for found in baseline(revision, "programs") {
            assert_eq!(
                found.group, 'a',
                "{revision}/programs.yml: {} is not a missing diagnostic tool",
                found.check
            );
            excused.push(found.check);
        }
        excused.sort();
        let mut tool_checks = vec![
            "tools-call-error:tools-call-error",
            "tools-call-simple-text:tools-call-simple-text",
            "tools-call-with-progress:tools-call-with-progress",
        ];
        if revision == "2026-07-28" {
            // `test_logging_tool` is called by a scenario that this revision introduced.
            tool_checks.insert(
                0,
                "server-stateless:sep-2575-server-no-log-without-loglevel",
            );
        }
        assert_eq!(
            excused, tool_checks,
            "{revision}/programs.yml lists the checks that call the fixture's tools and no other"
        );
    }
}

/// The fixture, started over stdio as a desktop client starts a program.
struct Fixture {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Fixture {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tn-conformance-fixture"))
            .env_clear()
            .env("TN_MCP_TRANSPORT", "stdio")
            // Many calls must be served: the stdio call rate is set out of the way (#530).
            .env("TN_MCP_STDIO_CALL_RPS", "1000000")
            .env("TN_MCP_STDIO_CALL_BURST", "1000000")
            .env("RUST_LOG", "error")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the fixture starts");
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            stdin,
            lines,
        }
    }

    /// Send one `2026-07-28` request, which needs no handshake, and return the messages the
    /// fixture sent before its answer and the answer itself.
    fn ask(&mut self, id: u32, method: &str, mut params: Value) -> (Vec<Value>, Value) {
        let meta = params
            .as_object_mut()
            .expect("params are an object")
            .entry("_meta")
            .or_insert_with(|| Value::Object(serde_json::Map::new()))
            .as_object_mut()
            .expect("_meta is an object");
        meta.insert(
            "io.modelcontextprotocol/protocolVersion".to_owned(),
            Value::from("2026-07-28"),
        );
        meta.insert(
            "io.modelcontextprotocol/clientCapabilities".to_owned(),
            Value::Object(serde_json::Map::new()),
        );
        let request =
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.stdin, "{request}").expect("the request is written");
        self.stdin.flush().expect("the request is flushed");

        let deadline = Instant::now() + Duration::from_secs(30);
        let mut before = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no answer to `{method}` (request {id}) in 30 s"));
            let message: Value = serde_json::from_str(&line).expect("stdout carries JSON only");
            if message.get("id").and_then(Value::as_u64) == Some(u64::from(id)) {
                return (before, message);
            }
            before.push(message);
        }
    }

    /// Call a tool and return the notifications sent meanwhile and the result.
    fn call(&mut self, id: u32, params: Value) -> (Vec<Value>, Value) {
        let (before, answer) = self.ask(id, "tools/call", params);
        let result = answer
            .get("result")
            .unwrap_or_else(|| panic!("the call was answered with a protocol error: {answer}"))
            .clone();
        (before, result)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The notifications of one method among the messages sent before an answer.
fn notifications<'a>(messages: &'a [Value], method: &str) -> Vec<&'a Value> {
    messages
        .iter()
        .filter(|message| message.get("method").and_then(Value::as_str) == Some(method))
        .collect()
}

/// The text of the first content block of a tool result.
fn first_text(result: &Value) -> &str {
    result
        .pointer("/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("the result has no text block: {result}"))
}

#[test]
fn the_fixture_lists_the_diagnostic_tools_and_answers_as_the_suite_checks() {
    let mut fixture = Fixture::start();

    // Exactly the diagnostic tools, and the `tools` capability alone.
    let (_, listed) = fixture.ask(1, "tools/list", serde_json::json!({}));
    let mut names: Vec<&str> = listed
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .expect("tools/list answers with tools")
        .iter()
        .filter_map(|tool| tool.get("name").and_then(Value::as_str))
        .collect();
    names.sort_unstable();
    assert_eq!(
        names, FIXTURE_TOOLS,
        "the fixture serves the suite's diagnostic tools that need nothing a program lacks, \
         and nothing else: {listed}"
    );
    let (_, discovered) = fixture.ask(2, "server/discover", serde_json::json!({}));
    assert_eq!(
        discovered.pointer("/result/capabilities"),
        Some(&serde_json::json!({"tools": {}})),
        "the fixture declares what every program declares and no more: {discovered}"
    );

    // `tools-call-simple-text`: called with no `arguments` at all, a text block comes back.
    let (_, text) = fixture.call(3, serde_json::json!({"name": "test_simple_text"}));
    assert_eq!(
        first_text(&text),
        "This is a simple text response for testing."
    );
    assert_eq!(text.get("isError"), Some(&Value::Bool(false)), "{text}");

    // `tools-call-error`: `isError: true` and a text. The text is the family's error
    // object, whose message is the sentence the suite gives.
    let (_, error) = fixture.call(
        4,
        serde_json::json!({"name": "test_error_handling", "arguments": {}}),
    );
    assert_eq!(error.get("isError"), Some(&Value::Bool(true)), "{error}");
    let object: Value = serde_json::from_str(first_text(&error)).expect("the error text is JSON");
    assert_eq!(
        object.get("message").and_then(Value::as_str),
        Some("This tool intentionally returns an error for testing"),
        "{error}"
    );

    // `tools-call-with-progress`: at least three notifications that carry the token, with
    // values that do not decrease, before the result.
    let (during, _) = fixture.call(
        5,
        serde_json::json!({
            "name": "test_tool_with_progress",
            "arguments": {},
            "_meta": {"progressToken": "guard-1"}
        }),
    );
    let values: Vec<f64> = notifications(&during, "notifications/progress")
        .iter()
        .filter(|message| {
            message
                .pointer("/params/progressToken")
                .and_then(Value::as_str)
                == Some("guard-1")
        })
        .filter_map(|message| message.pointer("/params/progress").and_then(Value::as_f64))
        .collect();
    assert!(
        values.len() >= 3,
        "the suite's check needs three progress notifications; the fixture sent {values:?}"
    );
    assert!(
        values.windows(2).all(|pair| pair.first() <= pair.get(1)),
        "progress went down: {values:?}"
    );

    // The same call with no token is sent no progress: the heartbeat is the shared one.
    let (silent, _) = fixture.call(
        6,
        serde_json::json!({"name": "test_tool_with_progress", "arguments": {}}),
    );
    assert!(
        notifications(&silent, "notifications/progress").is_empty(),
        "a request with no progress token was sent progress: {silent:?}"
    );

    // `server-stateless`: the call is answered and no log message is sent.
    let (logged, done) = fixture.call(
        7,
        serde_json::json!({"name": "test_logging_tool", "arguments": {}}),
    );
    assert_eq!(done.get("isError"), Some(&Value::Bool(false)), "{done}");
    assert!(
        notifications(&logged, "notifications/message").is_empty(),
        "the fixture sent a log message to a request that set no log level: {logged:?}"
    );
}

#[test]
fn the_fixture_is_not_a_program_and_the_run_covers_exactly_the_programs() {
    // Not a program: what ships and what is counted is read from `servers/`.
    let programs = names_in("servers", true);
    assert!(
        !programs.iter().any(|name| name == FIXTURE),
        "{FIXTURE} is under servers/: it would be packaged and counted as a program"
    );
    let manifest = read("tests/conformance/Cargo.toml");
    assert!(
        manifest.contains(&format!("name = \"{FIXTURE}\"")),
        "tests/conformance/Cargo.toml no longer names the {FIXTURE} binary"
    );
    assert!(
        manifest
            .lines()
            .any(|line| line.trim() == "publish = false"),
        "tn-conformance, which holds {FIXTURE}, must stay `publish = false`"
    );

    // Not in the tool surface: neither its name nor a tool of its own.
    for golden in ["tool-surface.txt", "single-portal-surface.txt"] {
        let text = read(&format!("tests/conformance/golden/{golden}"));
        for banned in FIXTURE_TOOLS.iter().chain(std::iter::once(&FIXTURE)) {
            assert!(
                !text.contains(banned),
                "tests/conformance/golden/{golden} contains `{banned}`: the fixture's tools are \
                 not part of the published tool surface"
            );
        }
    }

    // Not named by what builds a release or an image.
    for builder in ["scripts/package-release.sh", "Dockerfile"] {
        assert!(
            !read(builder).contains(FIXTURE),
            "{builder} names {FIXTURE}, which must not ship"
        );
    }

    // And the run covers the programs of the tree, each once: a program added under
    // `servers/` has to be added to the run, with its group.
    let script = read(&format!("{HARNESS}/run.sh"));
    let mut subjects = Vec::new();
    for line in script.lines() {
        let line = line.strip_prefix("SUBJECTS='").unwrap_or(line);
        let line = line.strip_suffix('\'').unwrap_or(line);
        let mut words = line.split(' ');
        if let (Some(name), Some("with-resources" | "without-resources"), None) =
            (words.next(), words.next(), words.next())
            && name.starts_with("tn-")
        {
            subjects.push(name.to_owned());
        }
    }
    subjects.sort();
    assert_eq!(
        subjects, programs,
        "{HARNESS}/run.sh lists these programs as its subjects, and servers/ holds the others"
    );
}

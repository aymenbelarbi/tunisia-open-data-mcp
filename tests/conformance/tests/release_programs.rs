//! The eight release programs, measured as a client runs them (#457).
//!
//! Each program is started over stdio the way a desktop client starts it, with no network
//! (a network namespace from `unshare -rn`, or where that is unavailable a proxy address that
//! refuses every connection, as `scripts/release-local.sh` does for its smoke test), a home
//! and cache folder of its own, and the default configuration. The test measures, per
//! program:
//!
//! - the size of the program file;
//! - the time from process start to the answer to `initialize`;
//! - the time and the bytes of the answer to `tools/list`;
//! - the peak resident memory of the process once both answers are in (`VmHWM`).
//!
//! and checks each against `tests/conformance/perf/release-budgets.json`. It needs the
//! programs built in the release profile and is ignored in the default run:
//!
//! ```text
//! cargo build --release --locked
//! TN_RELEASE_BIN_DIR=target/release cargo test -p tn-conformance --test release_programs -- --ignored --nocapture
//! ```
//!
//! `PERF_RUNS` sets the number of starts per program (default 21). Linux only: memory is read
//! from `/proc`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

const PROGRAMS: [&str; 10] = [
    "tn-opendata-mcp",
    "tn-ins-mcp",
    "tn-environnement-mcp",
    "tn-interieur-mcp",
    "tn-publications-mcp",
    "tn-geo-mcp",
    "tn-datagovtn-mcp",
    "tn-agridata-mcp",
    "tn-transport-mcp",
    "tn-openculture-mcp",
];

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"release-programs","version":"0"}}}"#;
const INITIALIZED: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
const LIST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;

/// What one start measured.
struct Start {
    initialize: Duration,
    tools_list: Duration,
    tools_list_bytes: usize,
    peak_kib: u64,
    stdout_lines: usize,
}

fn peak_kib(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|l| l.strip_prefix("VmHWM:"))
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|n| n.parse().ok())
        })
        .unwrap_or(0)
}

fn network_namespace_available() -> bool {
    Command::new("unshare")
        .args(["-rn", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Start `program` without network, speak MCP to it, close its input and require a clean exit.
fn start_once(program: &Path, home: &Path, isolated: bool) -> Start {
    let mut command = if isolated {
        let mut c = Command::new("unshare");
        c.arg("-rn").arg(program);
        c
    } else {
        Command::new(program)
    };
    command
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", home)
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_DATA_HOME", home.join("data"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if !isolated {
        for var in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            command.env(var, "http://127.0.0.1:9");
        }
    }

    let started = Instant::now();
    let mut child = command.spawn().expect("the program starts");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();

    writeln!(stdin, "{INITIALIZE}").expect("write initialize");
    stdin.flush().expect("flush");
    stdout
        .read_line(&mut line)
        .expect("read the initialize answer");
    let initialize = started.elapsed();
    let answer: Value = serde_json::from_str(&line).expect("the first line is JSON-RPC");
    assert!(
        answer.pointer("/result/serverInfo").is_some(),
        "{}: no initialize result: {line}",
        program.display()
    );

    writeln!(stdin, "{INITIALIZED}").expect("write initialized");
    let list_started = Instant::now();
    writeln!(stdin, "{LIST}").expect("write tools/list");
    stdin.flush().expect("flush");
    line.clear();
    stdout
        .read_line(&mut line)
        .expect("read the tools/list answer");
    let tools_list = list_started.elapsed();
    let answer: Value = serde_json::from_str(&line).expect("the second line is JSON-RPC");
    let tools = answer
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .expect("tools/list answers with tools");
    assert!(!tools.is_empty(), "{}: no tools", program.display());
    let tools_list_bytes = line.trim_end().len();

    // The process is the program itself, or `unshare`, which execs it in place.
    let peak_kib = peak_kib(child.id());

    drop(stdin);
    let mut rest = String::new();
    let mut stdout_lines = 2;
    while stdout.read_line(&mut rest).expect("read") > 0 {
        stdout_lines += 1;
        rest.clear();
    }
    let status = child.wait().expect("the program exits");
    assert!(
        status.success(),
        "{}: exited with {status} when its input closed",
        program.display()
    );
    Start {
        initialize,
        tools_list,
        tools_list_bytes,
        peak_kib,
        stdout_lines,
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// min, median, max.
fn spread(mut values: Vec<f64>) -> (f64, f64, f64) {
    values.sort_by(f64::total_cmp);
    (
        values[0],
        values[values.len() / 2],
        values[values.len() - 1],
    )
}

fn budgets() -> Value {
    let path = tn_conformance::root().join("tests/conformance/perf/release-budgets.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the release budgets"))
        .expect("JSON")
}

fn budget(budgets: &Value, key: &str) -> f64 {
    budgets
        .pointer(&format!("/budgets/{key}"))
        .and_then(Value::as_f64)
        .unwrap_or_else(|| panic!("release-budgets.json has no budgets.{key}"))
}

#[test]
#[ignore = "needs the release programs: see docs/04-ops-reference/PERFORMANCE.md"]
fn release_programs_stay_within_their_budgets() {
    let dir = PathBuf::from(
        std::env::var("TN_RELEASE_BIN_DIR")
            .expect("TN_RELEASE_BIN_DIR names the folder that holds the release programs"),
    );
    let runs: usize = std::env::var("PERF_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(21);
    let isolated = network_namespace_available();
    let budgets = budgets();
    let max_size = budget(&budgets, "program_bytes");
    let max_start = budget(&budgets, "initialize_ms_median");
    let max_list = budget(&budgets, "tools_list_ms_median");
    let max_peak = budget(&budgets, "peak_rss_kib");

    println!(
        "isolation: {}; runs per program: {runs}",
        if isolated {
            "network namespace (unshare -rn)"
        } else {
            "refusing proxy address"
        }
    );
    println!(
        "| program | file bytes | initialize min/median/max ms | tools/list min/median/max ms | tools/list bytes | peak RSS min/median/max KiB |"
    );
    println!("|---|---|---|---|---|---|");
    let mut over = Vec::new();
    for name in PROGRAMS {
        let program = dir.join(name);
        let size = std::fs::metadata(&program)
            .unwrap_or_else(|e| panic!("{}: {e}", program.display()))
            .len();
        let home =
            std::env::temp_dir().join(format!("release-programs-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&home).expect("a home folder");
        // One start first, unmeasured: the first start reads the program from disk.
        let _ = start_once(&program, &home, isolated);
        let starts: Vec<Start> = (0..runs)
            .map(|_| start_once(&program, &home, isolated))
            .collect();
        let _ = std::fs::remove_dir_all(&home);

        for s in &starts {
            assert_eq!(
                s.stdout_lines, 2,
                "{name}: wrote {} lines to stdout for two requests; stdout carries the protocol only",
                s.stdout_lines
            );
        }
        let bytes = starts[0].tools_list_bytes;
        assert!(
            starts.iter().all(|s| s.tools_list_bytes == bytes),
            "{name}: tools/list size differs between starts"
        );
        let init = spread(starts.iter().map(|s| ms(s.initialize)).collect());
        let list = spread(starts.iter().map(|s| ms(s.tools_list)).collect());
        let peak = spread(starts.iter().map(|s| s.peak_kib as f64).collect());
        println!(
            "| `{name}` | {size} | {:.1} / {:.1} / {:.1} | {:.2} / {:.2} / {:.2} | {bytes} | {:.0} / {:.0} / {:.0} |",
            init.0, init.1, init.2, list.0, list.1, list.2, peak.0, peak.1, peak.2
        );
        if size as f64 > max_size {
            over.push(format!("{name}: {size} bytes, budget {max_size}"));
        }
        if init.1 > max_start {
            over.push(format!(
                "{name}: initialize median {:.1} ms, budget {max_start}",
                init.1
            ));
        }
        if list.1 > max_list {
            over.push(format!(
                "{name}: tools/list median {:.2} ms, budget {max_list}",
                list.1
            ));
        }
        if peak.2 > max_peak {
            over.push(format!(
                "{name}: peak RSS {:.0} KiB, budget {max_peak}",
                peak.2
            ));
        }
    }
    assert!(over.is_empty(), "over budget:\n  {}", over.join("\n  "));
}

/// The budget file states every budget the test reads, and a reason for each.
#[test]
fn the_release_budgets_are_complete() {
    let budgets = budgets();
    for key in [
        "program_bytes",
        "initialize_ms_median",
        "tools_list_ms_median",
        "peak_rss_kib",
    ] {
        assert!(budget(&budgets, key) > 0.0, "{key}");
        assert!(
            budgets
                .pointer(&format!("/why/{key}"))
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            "release-budgets.json gives no reason for {key}"
        );
    }
}

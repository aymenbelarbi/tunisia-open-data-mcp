//! The offline performance harness (#147).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

/// The repository root, from this test's own manifest directory. Not `tn_conformance::root()`:
/// that is fixed when the library is compiled, and a library built from another checkout of
/// the same workspace (a shared target directory) would answer for that checkout.
pub(crate) fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root resolves")
}

mod cases;
mod measure;
mod portal;
mod probe;
mod report;
mod run;

/// The measuring tests share one process, and CPU time and resident memory are
/// process-wide, so only one runs at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn perf_dir() -> std::path::PathBuf {
    crate::root().join("tests/conformance/perf")
}

async fn document(iterations: usize) -> serde_json::Value {
    let mut document = measure::everything(iterations).await;
    document["environment"] = report::environment(iterations);
    document
}

/// Write the full report: `PERF_OUT=<file> cargo test -p tn-conformance --test perf_harness
/// -- --ignored report --nocapture`. `PERF_ITERATIONS` sets the iterations per case (default 15).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "writes the report; see docs/04-ops-reference/PERFORMANCE.md"]
async fn report() {
    let _only = ONE_AT_A_TIME.lock().await;
    let iterations = std::env::var("PERF_ITERATIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let document = document(iterations).await;
    println!("{}", report::markdown(&document));
    if let Ok(path) = std::env::var("PERF_OUT") {
        let mut text = serde_json::to_string_pretty(&document).expect("renders");
        text.push('\n');
        std::fs::write(&path, text).expect("write the report");
        println!("written to {path}");
    }
}

fn counts_of_file(path: &std::path::Path) -> std::collections::BTreeMap<String, serde_json::Value> {
    let text = std::fs::read_to_string(path).expect("a committed baseline");
    measure::counts_only(&serde_json::from_str(&text).expect("a JSON baseline"))
}

/// Two runs on one commit agree on every count, and so does the committed baseline: the
/// counts are upstream requests, bytes downloaded, response bytes and rows, none of which
/// depends on the machine. Timings are never compared.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_second_run_reproduces_every_count_and_the_baseline_holds() {
    let _only = ONE_AT_A_TIME.lock().await;
    let first = measure::counts_only(&measure::everything(1).await);
    let second = measure::counts_only(&measure::everything(1).await);
    assert_eq!(first, second, "two runs on one commit disagree on a count");
    let mut checked = 0;
    for entry in std::fs::read_dir(perf_dir()).expect("the perf directory") {
        let path = entry.expect("entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        if !(name.starts_with("baseline-") && name.ends_with(".json")) {
            continue;
        }
        checked += 1;
        let committed = counts_of_file(&path);
        assert_eq!(
            first, committed,
            "the counts differ from {name}: a fixture, a tool or the harness changed. If \
             deliberate, regenerate the baseline (docs/04-ops-reference/PERFORMANCE.md)."
        );
    }
    assert!(checked >= 1, "no baseline file is committed");
}

/// Every tool any server serves is either measured here or listed with the reason it is not.
#[tokio::test]
async fn every_served_tool_is_measured_or_named_as_not() {
    let measured: std::collections::BTreeSet<&str> =
        cases::tool_cases().iter().map(|(_, s)| s.tool).collect();
    let unmeasured: std::collections::BTreeSet<&str> =
        cases::UNMEASURED.iter().map(|(t, _)| *t).collect();
    let mut missing = Vec::new();
    let mut served = std::collections::BTreeSet::new();
    for surface in tn_conformance::surfaces().await {
        for tool in &surface.tools {
            served.insert(tool.name.to_string());
            if !measured.contains(tool.name.as_ref()) && !unmeasured.contains(tool.name.as_ref()) {
                missing.push(format!("{} {}", surface.info.server_info.name, tool.name));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "tools neither measured nor listed as unmeasured: {missing:?}"
    );
    for (tool, _) in cases::UNMEASURED {
        assert!(
            served.contains(*tool),
            "`{tool}` is listed as unmeasured but no server serves it"
        );
    }
    for tool in &measured {
        assert!(
            served.contains(*tool),
            "`{tool}` is measured but no server serves it"
        );
    }
}

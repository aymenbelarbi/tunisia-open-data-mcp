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
#[path = "../../../../crates/tn-geo-server/tests/grid_publishers/recording.rs"]
mod grid_recording;

/// The repository root, from this test's own manifest directory. Not `tn_conformance::root()`:
/// that is fixed when the library is compiled, and a library built from another checkout of
/// the same workspace (a shared target directory) would answer for that checkout.
pub(crate) fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root resolves")
}

mod argument_bounds;
mod budgets;
mod cases;
mod measure;
mod output_schema;
mod output_schema_rest;
mod portal;
mod probe;
mod report;
mod run;
mod sizes;
mod throughput;
mod worst;

/// The measuring tests share one process, and CPU time and resident memory are
/// process-wide, so only one runs at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn perf_dir() -> std::path::PathBuf {
    crate::root().join("tests/conformance/perf")
}

async fn document(iterations: usize, worst_runs: usize, edge: bool) -> serde_json::Value {
    let mut document = measure::everything(iterations).await;
    document["environment"] = report::environment(iterations);
    document["worst_cases"] = tokio::task::spawn_blocking(move || {
        let mut rows = worst::run_all(worst_runs, false);
        if edge {
            rows.extend(worst::run_all(worst_runs, true));
        }
        serde_json::Value::Array(rows)
    })
    .await
    .expect("the worst-case runner finishes");
    document
}

/// Write the full report: `PERF_OUT=<file> cargo test -p tn-conformance --test perf_harness
/// -- --ignored report --nocapture`. `PERF_ITERATIONS` (default 15), `PERF_EDGE=1` adds the
/// two at-the-limit parses.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "writes the report; see docs/04-ops-reference/PERFORMANCE.md"]
async fn report() {
    let _only = ONE_AT_A_TIME.lock().await;
    let iterations = std::env::var("PERF_ITERATIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let document = document(iterations, 3, std::env::var("PERF_EDGE").is_ok()).await;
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

// ----------------------------------------------------------------------- 364: sizes

const SIZES_JSON: &str = "response-sizes.json";
const SIZES_DOC: &str = "docs/04-ops-reference/RESPONSE-SIZES.md";
const SIZES_BEGIN: &str = "<!-- response-sizes:begin -->";
const SIZES_END: &str = "<!-- response-sizes:end -->";

/// Rewrite the committed size table and the table in the document:
/// `cargo test -p tn-conformance --test perf_harness -- --ignored write_response_sizes`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "rewrites tests/conformance/perf/response-sizes.json and the table in RESPONSE-SIZES.md"]
async fn write_response_sizes() {
    let _only = ONE_AT_A_TIME.lock().await;
    let mut table = sizes::table().await;
    table["date"] = serde_json::json!(report::today());
    table["commit"] = serde_json::json!(report::commit());
    let mut text = serde_json::to_string_pretty(&table).expect("renders");
    text.push('\n');
    let target = perf_dir().join(SIZES_JSON);
    std::fs::write(&target, text).unwrap_or_else(|e| panic!("write {}: {e}", target.display()));
    let doc_path = crate::root().join(SIZES_DOC);
    let doc = std::fs::read_to_string(&doc_path).expect("the document");
    let (head, rest) = doc.split_once(SIZES_BEGIN).expect("begin marker");
    let (_, tail) = rest.split_once(SIZES_END).expect("end marker");
    let rewritten = format!(
        "{head}{SIZES_BEGIN}\n{}{SIZES_END}{tail}",
        sizes::markdown(&table)
    );
    std::fs::write(doc_path, rewritten).expect("write the document");
}

/// The sizes are bytes of scrubbed JSON, so they are the same on every run: a fresh
/// measurement equals the committed table, and the document carries exactly that table.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_response_size_table_is_current() {
    let _only = ONE_AT_A_TIME.lock().await;
    let fresh = sizes::table().await;
    let committed: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(perf_dir().join(SIZES_JSON)).expect("the committed table"),
    )
    .expect("JSON");
    assert_eq!(
        fresh["rows"], committed["rows"],
        "a response size changed. Regenerate with `cargo test -p tn-conformance --test \
         perf_harness -- --ignored write_response_sizes` and read the diff."
    );
    let doc = std::fs::read_to_string(crate::root().join(SIZES_DOC)).expect("the document");
    let between = doc
        .split_once(SIZES_BEGIN)
        .and_then(|(_, rest)| rest.split_once(SIZES_END))
        .map(|(table, _)| table.trim().to_owned())
        .expect("the markers are in the document");
    assert_eq!(
        between,
        sizes::markdown(&committed).trim(),
        "the table in {SIZES_DOC} is not the committed one; regenerate it"
    );
}

// ---------------------------------------------------------------------- 241: budgets

/// The measurement of the default set, taken once for the tests that read it.
async fn light_set() -> &'static Vec<serde_json::Value> {
    static SET: tokio::sync::OnceCell<Vec<serde_json::Value>> = tokio::sync::OnceCell::const_new();
    SET.get_or_init(|| async {
        let _only = ONE_AT_A_TIME.lock().await;
        tokio::task::spawn_blocking(|| worst::run_all(1, false))
            .await
            .expect("the runner finishes")
    })
    .await
}

/// The default-run half of the budget: every heaviest-call case except the two inputs at the
/// edge of the parser limits, which take tens of seconds in a debug build and run in
/// `the_edge_of_the_limits_stays_within_budget`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_heaviest_calls_stay_within_their_recorded_budgets() {
    let measured = light_set().await.clone();
    let _only = ONE_AT_A_TIME.lock().await;
    let found = over_budget(measured).await;
    assert!(
        found.is_empty(),
        "a heaviest-call case is over its budget (tests/conformance/perf/budgets.json):\n{}",
        found.join("\n")
    );
}

/// The ways `measured` is over the recorded budgets, each case over its budget measured again.
async fn over_budget(measured: Vec<serde_json::Value>) -> Vec<String> {
    tokio::task::spawn_blocking(move || {
        let budgets = budgets::load();
        let profile = report::profile();
        let settled = budgets::settled(measured, &budgets, profile, |id| worst::run(id, 1));
        budgets::violations(&settled, &budgets, profile)
    })
    .await
    .expect("the runner finishes")
}

/// A busy machine can push one measurement over a budget, and it is measured again. Work that
/// grew is over the budget every time, and is reported.
#[test]
fn a_figure_over_its_budget_once_is_measured_again_and_one_that_stays_over_is_reported() {
    let budget = serde_json::json!({ "cpu_ms": 100.0, "peak_rss_growth_kib": 1000.0 });
    let budgets = serde_json::json!({ "profiles": { "debug": { "a": budget } } });
    let row = |cpu: f64, peak: f64| serde_json::json!({ "id": "a", "cpu_ms": cpu, "peak_rss_growth_kib": peak });
    for (figures, calls, over) in [
        (vec![row(90.0, 900.0)], 0, 0),
        (vec![row(110.0, 900.0), row(95.0, 950.0)], 1, 0),
        (
            vec![row(110.0, 900.0), row(105.0, 1100.0), row(99.0, 900.0)],
            2,
            0,
        ),
        (
            vec![row(140.0, 1200.0), row(130.0, 1100.0), row(135.0, 1300.0)],
            2,
            2,
        ),
    ] {
        let mut figures = figures.into_iter();
        let first = figures.next().expect("a first measurement");
        let mut asked = 0;
        let settled = budgets::settled(vec![first], &budgets, "debug", |id| {
            assert_eq!(id, "a");
            asked += 1;
            figures.next().expect("no more measurements than expected")
        });
        let found = budgets::violations(&settled, &budgets, "debug");
        assert_eq!((asked, found.len()), (calls, over), "{found:?}");
    }
}

/// The check fails when a budget is exceeded: the same measurements against budgets cut to a
/// hundredth.
///
/// macOS and Windows have no `/proc`, so nothing is measured there and no row has a figure. The
/// comparison is then shown with the budgets themselves in place of the figures.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deliberately_lowered_budget_is_reported_as_exceeded() {
    let mut measured = light_set().await.clone();
    let budgets = budgets::load();
    let lowered = budgets::lowered(&budgets, 0.01);
    for row in &mut measured {
        let id = row["id"].as_str().expect("an id");
        let budget = budgets["profiles"][report::profile()][id].clone();
        for figure in ["cpu_ms", "peak_rss_growth_kib"] {
            assert_eq!(
                row[figure].is_number(),
                cfg!(target_os = "linux"),
                "{figure} is measured on Linux and nowhere else: {row}"
            );
            if row[figure].is_null() {
                row[figure] = budget[figure].clone();
            }
        }
    }
    let found = budgets::violations(&measured, &lowered, report::profile());
    assert!(
        found
            .iter()
            .any(|v| v.starts_with("pdf-200-pages") && v.contains("CPU")),
        "the 200-page PDF reads for hundreds of milliseconds, which a budget of a hundredth must catch: {found:?}"
    );
    assert!(
        found.iter().any(|v| v.contains("peak resident growth")),
        "no case reported memory over a lowered budget: {found:?}"
    );
}

/// Every case has a budget in every profile, and no budget is for a case that is gone.
#[test]
fn every_case_has_a_budget_and_every_budget_a_case() {
    let budgets = budgets::load();
    for profile in ["debug", "release"] {
        let recorded: std::collections::BTreeSet<&str> = budgets
            .pointer(&format!("/profiles/{profile}"))
            .and_then(serde_json::Value::as_object)
            .map(|m| m.keys().map(String::as_str).collect())
            .unwrap_or_default();
        let cases: std::collections::BTreeSet<&str> = worst::CASES.iter().map(|c| c.id).collect();
        assert_eq!(
            recorded, cases,
            "the {profile} budgets and the cases differ"
        );
    }
}

/// The two inputs at the edge of the parser limits against their budgets. Opt-in: a debug
/// build needs half a minute for each, a release build a few seconds.
/// `cargo test -p tn-conformance --release --test perf_harness -- --ignored the_edge`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "parses 29 MB and 100,000-row files; see docs/04-ops-reference/PERFORMANCE.md"]
async fn the_edge_of_the_limits_stays_within_budget() {
    let _only = ONE_AT_A_TIME.lock().await;
    let measured = tokio::task::spawn_blocking(|| worst::run_all(1, true))
        .await
        .expect("the runner finishes");
    let found = over_budget(measured).await;
    assert!(found.is_empty(), "over budget:\n{}", found.join("\n"));
}

/// The child process of the worst-case runner: runs the case named by `PERF_CASE`, if any.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "started by the worst-case runner with PERF_CASE set; does nothing without it"]
async fn worst_case_child() {
    worst::child().await;
}

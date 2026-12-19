//! The result document and its text rendering.

use serde_json::{Value, json};

/// Days since 1970-01-01 as a civil date.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Today in UTC, or `PERF_DATE` when set.
pub(crate) fn today() -> String {
    if let Ok(date) = std::env::var("PERF_DATE") {
        return date;
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil(i64::try_from(secs / 86_400).unwrap_or(0));
    format!("{y:04}-{m:02}-{d:02}")
}

/// The commit the work tree is at, or `unknown`.
pub(crate) fn commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(crate::root())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map_or_else(
            || "unknown".to_owned(),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_owned(),
        )
}

pub(crate) fn profile() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

/// The description of the machine and build the numbers were taken on.
pub(crate) fn environment(iterations: usize) -> Value {
    json!({
        "date": today(),
        "commit": commit(),
        "build_profile": profile(),
        "iterations_per_case": iterations,
        "cpus": std::thread::available_parallelism().map_or(0, std::num::NonZero::get),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "cpu_clock_ticks_per_second": crate::probe::TICKS_PER_SECOND,
    })
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => "n/a".to_owned(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn t(row: &Value, path: &str) -> String {
    row.pointer(path).map_or_else(|| "n/a".to_owned(), cell)
}

/// Markdown tables, one per section.
pub(crate) fn markdown(document: &Value) -> String {
    let mut out = String::new();
    let env = &document["environment"];
    out.push_str(&format!(
        "Taken {} at commit {} ({} build, {} iterations per case, {} CPUs).\n\n",
        t(env, "/date"),
        t(env, "/commit"),
        t(env, "/build_profile"),
        t(env, "/iterations_per_case"),
        t(env, "/cpus"),
    ));
    out.push_str("### Per tool\n\n| tool | transport | cold min/p50/p90/max ms | repeat min/p50/max ms | requests cold/repeat | bytes down cold | response bytes | rows returned/read | CPU ms per cold call | peak RSS growth KiB |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for row in document["tools"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "| {} | {} | {}/{}/{}/{} | {}/{}/{} | {}/{} | {} | {} | {}/{} | {} | {} |\n",
            t(row, "/tool"),
            t(row, "/transport"),
            t(row, "/timing/cold_call/min_ms"),
            t(row, "/timing/cold_call/p50_ms"),
            t(row, "/timing/cold_call/p90_ms"),
            t(row, "/timing/cold_call/max_ms"),
            t(row, "/timing/repeat_call/min_ms"),
            t(row, "/timing/repeat_call/p50_ms"),
            t(row, "/timing/repeat_call/max_ms"),
            t(row, "/counts/cold/upstream_requests"),
            t(row, "/counts/repeat_on_same_server/upstream_requests"),
            t(row, "/counts/cold/bytes_down"),
            t(row, "/counts/cold/response_bytes"),
            t(row, "/counts/cold/rows_returned"),
            t(row, "/counts/cold/rows_read"),
            t(row, "/timing/cpu_ms_per_cold_call"),
            t(row, "/timing/peak_rss_growth_kib"),
        ));
    }
    out.push_str("\n### Per workflow\n\n| workflow | transport | tool calls | upstream requests | bytes down | response bytes | rows returned/read | wall p50/p90/max ms | CPU ms per run | parse stage ms |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for row in document["workflows"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {}/{} | {}/{}/{} | {} | {} |\n",
            t(row, "/workflow"),
            t(row, "/transport"),
            t(row, "/counts/tool_calls"),
            t(row, "/counts/upstream_requests"),
            t(row, "/counts/bytes_down"),
            t(row, "/counts/response_bytes"),
            t(row, "/counts/rows_returned"),
            t(row, "/counts/rows_read"),
            t(row, "/timing/wall/p50_ms"),
            t(row, "/timing/wall/p90_ms"),
            t(row, "/timing/wall/max_ms"),
            t(row, "/timing/cpu_ms_per_run"),
            row.pointer("/timing/stage_us_one_run/parse")
                .and_then(Value::as_u64)
                .map_or_else(
                    || "none".to_owned(),
                    |us| format!("{:.2}", us as f64 / 1000.0)
                ),
        ));
    }
    out.push_str("\n### Eight callers at once\n\n| tool | transport | answered | upstream requests | wall ms | per-caller p50/max ms |\n|---|---|---|---|---|---|\n");
    for row in document["concurrency"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "| {} | {} | {}/{} | {} | {} | {}/{} |\n",
            t(row, "/tool"),
            t(row, "/transport"),
            t(row, "/counts/answered"),
            t(row, "/counts/callers"),
            t(row, "/counts/upstream_requests"),
            t(row, "/timing/wall_ms"),
            t(row, "/timing/per_caller/p50_ms"),
            t(row, "/timing/per_caller/max_ms"),
        ));
    }
    out.push_str("\n### Handshake and tool list, per protocol revision\n\n| transport | revision | tools | tools/list bytes | connect p50 ms | tools/list p50 ms |\n|---|---|---|---|---|---|\n");
    for row in document["handshakes"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            t(row, "/transport"),
            t(row, "/revision"),
            t(row, "/counts/tools"),
            t(row, "/counts/tools_list_bytes"),
            t(row, "/timing/connect/p50_ms"),
            t(row, "/timing/tools_list/p50_ms"),
        ));
    }
    if let Some(worst) = document.get("worst_cases").and_then(Value::as_array) {
        out.push_str("\n### Heaviest legal call per tool\n\n| tool | call | input bytes | CPU ms (mean of runs) | peak RSS growth KiB | parse stage ms |\n|---|---|---|---|---|---|\n");
        for row in worst {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                t(row, "/tool"),
                t(row, "/call"),
                t(row, "/input_bytes"),
                t(row, "/cpu_ms"),
                t(row, "/peak_rss_growth_kib"),
                t(row, "/parse_ms"),
            ));
        }
    }
    out
}

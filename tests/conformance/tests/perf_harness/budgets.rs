//! The recorded budgets and the check against them (#241).

use serde_json::Value;

/// Where the budgets live.
pub(crate) fn path() -> std::path::PathBuf {
    crate::root().join("tests/conformance/perf/budgets.json")
}

pub(crate) fn load() -> Value {
    let text = std::fs::read_to_string(path()).expect("the budgets file is committed");
    serde_json::from_str(&text).expect("the budgets file is JSON")
}

/// Every way `measured` (rows of the worst-case set) exceeds `budgets` for `profile`.
/// Empty when every case is within its budget and has one.
pub(crate) fn violations(measured: &[Value], budgets: &Value, profile: &str) -> Vec<String> {
    let mut out = Vec::new();
    for row in measured {
        let id = row["id"].as_str().unwrap_or("?");
        let Some(budget) = budgets.pointer(&format!("/profiles/{profile}/{id}")) else {
            out.push(format!(
                "{id}: no budget recorded for the {profile} profile"
            ));
            continue;
        };
        if let (Some(cpu), Some(limit)) = (row["cpu_ms"].as_f64(), budget["cpu_ms"].as_f64())
            && cpu > limit
        {
            out.push(format!(
                "{id}: CPU {cpu} ms exceeds the budget of {limit} ms"
            ));
        }
        if let (Some(peak), Some(limit)) = (
            row["peak_rss_growth_kib"].as_f64(),
            budget["peak_rss_growth_kib"].as_f64(),
        ) && peak > limit
        {
            out.push(format!(
                "{id}: peak resident growth {peak} KiB exceeds the budget of {limit} KiB"
            ));
        }
    }
    out
}

/// The two figures a budget is for.
const FIGURES: [&str; 2] = ["cpu_ms", "peak_rss_growth_kib"];

/// How often a case that is over its budget is measured again.
const AGAIN: usize = 2;

/// `measured`, where each case over its budget was measured again with `again` and has the lowest
/// figures it got. What else runs on the machine adds to a figure and never takes from it, so a
/// case that is over its budget every time is over it because of its own work.
pub(crate) fn settled(
    mut measured: Vec<Value>,
    budgets: &Value,
    profile: &str,
    mut again: impl FnMut(&str) -> Value,
) -> Vec<Value> {
    for row in &mut measured {
        let id = row["id"].as_str().unwrap_or("?").to_owned();
        if budgets
            .pointer(&format!("/profiles/{profile}/{id}"))
            .is_none()
        {
            continue;
        }
        for _ in 0..AGAIN {
            if violations(std::slice::from_ref(row), budgets, profile).is_empty() {
                break;
            }
            let new = again(&id);
            for figure in FIGURES {
                if new[figure].as_f64() < row[figure].as_f64() && new[figure].is_number() {
                    row[figure] = new[figure].clone();
                }
            }
        }
    }
    measured
}

/// The same budgets, cut to a fraction: what the failure test checks against.
pub(crate) fn lowered(budgets: &Value, factor: f64) -> Value {
    let mut copy = budgets.clone();
    if let Some(profiles) = copy.get_mut("profiles").and_then(Value::as_object_mut) {
        for cases in profiles.values_mut().filter_map(Value::as_object_mut) {
            for budget in cases.values_mut().filter_map(Value::as_object_mut) {
                for key in FIGURES {
                    if let Some(v) = budget.get(key).and_then(Value::as_f64) {
                        budget.insert(key.to_owned(), serde_json::json!(v * factor));
                    }
                }
            }
        }
    }
    copy
}

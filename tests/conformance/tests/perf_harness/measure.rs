//! Running the cases and collecting the numbers.
//!
//! Counts (upstream requests, bytes downloaded, response bytes, rows) do not depend on the
//! machine and are reproduced exactly by a second run. Timings, CPU and memory do, and are
//! reported as ranges and never compared for equality.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use rmcp::model::ProtocolVersion;
use serde_json::{Value, json};

use crate::cases::{self, Family, Step, Workflow};
use crate::portal::Portal;
use crate::probe::{self, MemoryWindow};
use crate::run::{self, CallCost, Transport};

/// Nearest-rank percentile of `samples` (milliseconds), 0 when there are none.
pub(crate) fn percentile(samples: &[Duration], pct: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<f64> = samples.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    sorted.sort_by(f64::total_cmp);
    let rank = ((pct / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
    round2(sorted.get(rank - 1).copied().unwrap_or(0.0))
}

pub(crate) fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn spread(samples: &[Duration]) -> Value {
    json!({
        "min_ms": percentile(samples, 0.0),
        "p50_ms": percentile(samples, 50.0),
        "p90_ms": percentile(samples, 90.0),
        "max_ms": percentile(samples, 100.0),
    })
}

/// Items an answer returned and rows it says it read, from its `data`, where it says.
pub(crate) fn rows_of(result: &Value) -> (Option<u64>, Option<u64>) {
    let data = result.pointer("/structuredContent/data");
    let number = |key: &str| data.and_then(|d| d.get(key)).and_then(Value::as_u64);
    let largest_array = data
        .and_then(Value::as_object)
        .and_then(|m| {
            m.values()
                .filter_map(|v| v.as_array().map(|a| a.len() as u64))
                .max()
        })
        .or_else(|| data.and_then(Value::as_array).map(|a| a.len() as u64));
    let returned = number("returned")
        .or_else(|| number("count"))
        .or(largest_array);
    let read = number("total_rows").or_else(|| number("total_in_catalogue"));
    (returned, read)
}

/// The deterministic part of one call.
fn counts_of(cost: &CallCost) -> Value {
    let (returned, read) = rows_of(&cost.result);
    json!({
        "upstream_requests": cost.portal.requests,
        "bytes_down": cost.portal.bytes_down,
        "bytes_up": cost.portal.bytes_up,
        "response_bytes": cost.response_bytes,
        "rows_returned": returned,
        "rows_read": read,
        "is_error": cost.is_error,
    })
}

/// A fresh portal, server and connection, and the first call on them.
async fn fresh_call(
    family: Family,
    transport: Transport,
    step: &Step,
) -> (CallCost, CallCost, Duration) {
    let portal = Portal::start(cases::handler(family));
    let address = portal.address.clone();
    run::with_server!(family, address, make => {
        let opened = Instant::now();
        let connection = run::connect(make, transport, transport.revision()).await;
        let connect_time = opened.elapsed();
        let before = probe::cpu_ticks();
        let cold = run::call(&connection.client, &portal, step).await;
        let after = probe::cpu_ticks();
        let warm = run::call(&connection.client, &portal, step).await;
        connection.close().await;
        let mut cold = cold;
        // CPU is not a property of `CallCost`; ride it in the result's side channel.
        cold.result["__cpu_ticks"] = json!(match (before, after) {
            (Some(b), Some(a)) => Some(a - b),
            _ => None,
        });
        (cold, warm, connect_time)
    })
}

/// One tool, one transport, `iterations` fresh servers.
pub(crate) async fn measure_tool(
    family: Family,
    step: &Step,
    transport: Transport,
    iterations: usize,
) -> Value {
    let memory = MemoryWindow::start();
    let mut cold_times = Vec::new();
    let mut warm_times = Vec::new();
    let mut connect_times = Vec::new();
    let mut cpu_ticks = 0_u64;
    let mut cpu_known = true;
    let mut first: Option<(CallCost, CallCost)> = None;
    for _ in 0..iterations.max(1) {
        let (mut cold, warm, connect_time) = fresh_call(family, transport, step).await;
        match cold.result.get("__cpu_ticks").and_then(Value::as_u64) {
            Some(t) => cpu_ticks += t,
            None => cpu_known = false,
        }
        if let Some(object) = cold.result.as_object_mut() {
            object.remove("__cpu_ticks");
        }
        cold_times.push(cold.elapsed);
        warm_times.push(warm.elapsed);
        connect_times.push(connect_time);
        first.get_or_insert((cold, warm));
    }
    let growth = memory.growth_kib();
    let (cold, warm) = first.expect("at least one iteration");

    // One extra, instrumented, cold call for the stage split: the servers log how long their
    // parse, sanitise and serialise stages took.
    let ((), stages) = probe::stage_micros(async {
        let _ = fresh_call(family, transport, step).await;
    })
    .await;

    json!({
        "family": family.label(),
        "tool": step.tool,
        "transport": transport.label(),
        "counts": {
            "cold": counts_of(&cold),
            "repeat_on_same_server": counts_of(&warm),
        },
        "timing": {
            "iterations": iterations.max(1),
            "connect": spread(&connect_times),
            "cold_call": spread(&cold_times),
            "repeat_call": spread(&warm_times),
            "cpu_ms_per_cold_call": cpu_known.then(|| round2(probe::ticks_to_ms(cpu_ticks) / iterations.max(1) as f64)),
            "peak_rss_growth_kib": growth,
            "stage_us_one_cold_call": stages,
        },
    })
}

/// One workflow on one transport: a fresh server, the steps in order.
pub(crate) async fn measure_workflow(
    workflow: &Workflow,
    transport: Transport,
    iterations: usize,
) -> Value {
    let memory = MemoryWindow::start();
    let mut walls = Vec::new();
    let mut cpu_ticks = 0_u64;
    let mut cpu_known = true;
    let mut totals: Option<Value> = None;
    for _ in 0..iterations.max(1) {
        let (costs, wall, ticks) = run_workflow_once(workflow, transport).await;
        match ticks {
            Some(t) => cpu_ticks += t,
            None => cpu_known = false,
        }
        walls.push(wall);
        if totals.is_none() {
            let sum = |f: &dyn Fn(&CallCost) -> u64| costs.iter().map(f).sum::<u64>();
            let steps: Vec<Value> = workflow
                .steps
                .iter()
                .zip(&costs)
                .map(|(s, c)| json!({"tool": s.tool, "counts": counts_of(c)}))
                .collect();
            totals = Some(json!({
                "tool_calls": costs.len(),
                "upstream_requests": sum(&|c| c.portal.requests),
                "bytes_down": sum(&|c| c.portal.bytes_down),
                "response_bytes": sum(&|c| c.response_bytes as u64),
                "rows_returned": costs.iter().filter_map(|c| rows_of(&c.result).0).sum::<u64>(),
                // `null` when no step's answer states a row count, not a sum of zero.
                "rows_read": costs
                    .iter()
                    .filter_map(|c| rows_of(&c.result).1)
                    .reduce(|a, b| a + b),
                "steps": steps,
            }));
        }
    }
    // One extra, instrumented, run for the stage split, as for a tool: the parse time of the
    // whole workflow is the sum of its steps' parse stages.
    let ((), stages) = probe::stage_micros(async {
        let _ = run_workflow_once(workflow, transport).await;
    })
    .await;
    json!({
        "workflow": workflow.name,
        "family": workflow.family.label(),
        "transport": transport.label(),
        "counts": totals,
        "timing": {
            "iterations": iterations.max(1),
            "wall": spread(&walls),
            "cpu_ms_per_run": cpu_known.then(|| round2(probe::ticks_to_ms(cpu_ticks) / iterations.max(1) as f64)),
            "peak_rss_growth_kib": memory.growth_kib(),
            "stage_us_one_run": stages,
        },
    })
}

/// A fresh portal and server, the steps of `workflow` in order: the cost of each step, the
/// wall time of all of them and the CPU ticks they took.
async fn run_workflow_once(
    workflow: &Workflow,
    transport: Transport,
) -> (Vec<CallCost>, Duration, Option<u64>) {
    let portal = Portal::start(cases::handler(workflow.family));
    let address = portal.address.clone();
    run::with_server!(workflow.family, address, make => {
        let connection = run::connect(make, transport, transport.revision()).await;
        let before = probe::cpu_ticks();
        let started = Instant::now();
        let mut costs = Vec::new();
        for step in &workflow.steps {
            costs.push(run::call(&connection.client, &portal, step).await);
        }
        let wall = started.elapsed();
        let after = probe::cpu_ticks();
        connection.close().await;
        (costs, wall, before.zip(after).map(|(b, a)| a - b))
    })
}

/// `callers` identical cold calls at once on one connection.
pub(crate) async fn measure_concurrent(
    family: Family,
    step: &Step,
    transport: Transport,
    callers: usize,
) -> Value {
    let portal = Portal::start(cases::handler(family));
    let address = portal.address.clone();
    run::with_server!(family, address, make => {
        let connection = run::connect(make, transport, transport.revision()).await;
        let before = portal.counts();
        let started = Instant::now();
        let mut set = tokio::task::JoinSet::new();
        for _ in 0..callers {
            let peer = connection.client.peer().clone();
            let request = run::request(step);
            set.spawn(async move {
                let at = Instant::now();
                let result = peer.call_tool(request).await;
                (at.elapsed(), result.is_ok_and(|r| r.is_error != Some(true)))
            });
        }
        let mut times = Vec::new();
        let mut answered = 0_u64;
        while let Some(done) = set.join_next().await {
            let (elapsed, ok) = done.expect("a caller task finishes");
            times.push(elapsed);
            answered += u64::from(ok);
        }
        let wall = started.elapsed();
        let used = portal.counts().since(before);
        connection.close().await;
        json!({
            "family": family.label(),
            "tool": step.tool,
            "transport": transport.label(),
            "counts": {
                "callers": callers,
                "answered": answered,
                "upstream_requests": used.requests,
                "bytes_down": used.bytes_down,
            },
            "timing": {
                "wall_ms": round2(wall.as_secs_f64() * 1000.0),
                "per_caller": spread(&times),
            },
        })
    })
}

/// Connect cost and tool-list cost per protocol revision, on the full tool surface of the
/// catalogue server.
pub(crate) async fn measure_handshakes(iterations: usize) -> Vec<Value> {
    let mut rows = Vec::new();
    let mut revisions: Vec<(Transport, ProtocolVersion)> = ProtocolVersion::KNOWN_VERSIONS
        .iter()
        .map(|v| (Transport::Stdio, v.clone()))
        .collect();
    revisions.push((Transport::Http, ProtocolVersion::V_2026_07_28));
    for (transport, version) in revisions {
        let mut connects = Vec::new();
        let mut lists = Vec::new();
        let mut list_bytes = 0;
        let mut tools = 0;
        for _ in 0..iterations.max(1) {
            let portal = Portal::start(cases::handler(Family::Ckan));
            let address = portal.address.clone();
            let opened = Instant::now();
            let connection =
                run::connect(run::ckan_server(&address), transport, version.clone()).await;
            connects.push(opened.elapsed());
            let asked = Instant::now();
            let listed = connection
                .client
                .list_tools(None)
                .await
                .expect("tools/list");
            lists.push(asked.elapsed());
            list_bytes = serde_json::to_vec(&listed).map_or(0, |v| v.len());
            tools = listed.tools.len();
            connection.close().await;
        }
        rows.push(json!({
            "transport": transport.label(),
            "revision": version.as_str(),
            "counts": {"tools": tools, "tools_list_bytes": list_bytes},
            "timing": {"connect": spread(&connects), "tools_list": spread(&lists)},
        }));
    }
    rows
}

/// Everything, as one document. `iterations` fresh servers per tool and per transport.
pub(crate) async fn everything(iterations: usize) -> Value {
    let mut tools = Vec::new();
    for (family, step) in cases::tool_cases() {
        for transport in Transport::ALL {
            tools.push(measure_tool(family, &step, transport, iterations).await);
        }
    }
    let mut workflows = Vec::new();
    for workflow in cases::workflows() {
        for transport in Transport::ALL {
            workflows.push(measure_workflow(&workflow, transport, iterations).await);
        }
    }
    let mut concurrency = Vec::new();
    for (family, tool) in [
        (Family::Ckan, "search_tunisian_open_data"),
        (Family::Ins, "describe_ins_cube"),
        (Family::Environment, "read_environment_inventory"),
    ] {
        let step = cases::tool_cases()
            .into_iter()
            .find(|(f, s)| *f == family && s.tool == tool)
            .map(|(_, s)| s)
            .expect("a measured case");
        for transport in Transport::ALL {
            concurrency.push(measure_concurrent(family, &step, transport, 8).await);
        }
    }
    let unmeasured: BTreeMap<&str, &str> = cases::UNMEASURED.iter().copied().collect();
    json!({
        "tools": tools,
        "workflows": workflows,
        "concurrency": concurrency,
        "handshakes": measure_handshakes(iterations).await,
        "unmeasured_tools": unmeasured,
    })
}

/// The `counts` of every row of `document`, keyed by what the row is: what two runs on one
/// commit must agree on exactly.
pub(crate) fn counts_only(document: &Value) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for section in ["tools", "workflows", "concurrency", "handshakes"] {
        for row in document
            .get(section)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let key = format!(
                "{section}/{}/{}/{}/{}",
                row["family"].as_str().unwrap_or(""),
                row["tool"]
                    .as_str()
                    .or(row["workflow"].as_str())
                    .unwrap_or(""),
                row["transport"].as_str().unwrap_or(""),
                row["revision"].as_str().unwrap_or(""),
            );
            let mut counts = row["counts"].clone();
            if section == "concurrency" {
                // How many calls shared the upstream answer is a property of the scheduler.
                // The caller and answered counts are exact; requests are exact only when
                // the server collapses them, which the report states and the test does not
                // require to be equal between two runs.
                if let Some(object) = counts.as_object_mut() {
                    object.remove("upstream_requests");
                    object.remove("bytes_down");
                }
            }
            out.insert(key, counts);
        }
    }
    out
}

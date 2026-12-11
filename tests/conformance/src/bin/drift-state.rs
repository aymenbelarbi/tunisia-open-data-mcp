//! `drift-state`: what the weekly portal-drift run does with its issue.
//!
//! ```text
//! drift-state --today YYYY-MM-DD --unreachable FILE --complete true|false
//!             --run-url URL [--issue-body FILE --issue-title FILE]
//! ```
//!
//! `--unreachable` holds one host per line (`scripts/drift-unreachable.sh`'s output);
//! `--issue-body` is the open `portal-unreachable` issue's body, absent when none is
//! open. Prints a [`tn_conformance::drift::Decision`] as JSON; the workflow applies it.
//! The logic, and its tests, are in `tn_conformance::drift`.

use std::collections::BTreeMap;
use std::process::ExitCode;

use tn_conformance::drift::{Day, Run, decide};

fn main() -> ExitCode {
    match run() {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("drift-state: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<String, String> {
    let mut flags = BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        flags.insert(flag, value);
    }
    let flag = |name: &str| {
        flags
            .get(name)
            .cloned()
            .ok_or_else(|| format!("missing {name}"))
    };
    let today = Day::parse(&flag("--today")?).ok_or("--today must be YYYY-MM-DD")?;
    let unreachable = std::fs::read_to_string(flag("--unreachable")?)
        .map_err(|e| format!("--unreachable: {e}"))?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    let complete = match flag("--complete")?.as_str() {
        "true" => true,
        "false" => false,
        other => return Err(format!("--complete must be true or false, not {other}")),
    };
    let url = flag("--run-url")?;
    let title = match flags.get("--issue-title") {
        Some(path) => Some(
            std::fs::read_to_string(path)
                .map_err(|e| format!("--issue-title: {e}"))?
                .trim()
                .to_owned(),
        ),
        None => None,
    };
    let body = match flags.get("--issue-body") {
        Some(path) => {
            Some(std::fs::read_to_string(path).map_err(|e| format!("--issue-body: {e}"))?)
        }
        None => None,
    };
    let decision = decide(
        body.as_deref(),
        title.as_deref(),
        &Run {
            today,
            unreachable,
            complete,
            url: &url,
        },
    );
    Ok(decision.to_json().to_string())
}

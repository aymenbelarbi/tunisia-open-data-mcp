//! `drift-state`: what the weekly portal-drift run does with its issue.
//!
//! ```text
//! drift-state --today YYYY-MM-DD --unreachable FILE --complete true|false
//!             --run-url URL
//!             [--issue-body FILE --issue-title FILE --issue-open true|false]
//! ```
//!
//! `--unreachable` holds one host per line (`scripts/drift-unreachable.sh`'s output);
//! `--issue-body` is the body of the newest issue labelled `portal-unreachable` that holds a
//! count, open or closed, and absent when there is none. Prints a [`tn_conformance::drift::Decision`] as JSON; the workflow applies it.
//! The logic, and its tests, are in `tn_conformance::drift`.

use std::collections::BTreeMap;
use std::process::ExitCode;

use tn_conformance::drift::{Day, Issue, Run, decide};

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
    let yes_or_no = |name: &str| match flag(name)?.as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(format!("{name} must be true or false, not {other}")),
    };
    let complete = yes_or_no("--complete")?;
    let url = flag("--run-url")?;
    let found = if flags.contains_key("--issue-body") {
        let text =
            |name: &str| std::fs::read_to_string(flag(name)?).map_err(|e| format!("{name}: {e}"));
        let open = yes_or_no("--issue-open")?;
        Some((text("--issue-body")?, text("--issue-title")?, open))
    } else {
        None
    };
    let decision = decide(
        found.as_ref().map(|(body, title, open)| Issue {
            body,
            title: title.trim(),
            open: *open,
        }),
        &Run {
            today,
            unreachable,
            complete,
            url: &url,
        },
    );
    Ok(decision.to_json().to_string())
}

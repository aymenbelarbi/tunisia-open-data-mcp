//! `contract-diff`: the golden contract record at the last release against the record now.
//!
//! ```text
//! contract-diff --baseline DIR --current DIR --changelog FILE [--baseline-version X.Y.Z]
//! ```
//!
//! `DIR` is a `tests/conformance/golden` directory. `FILE` holds the changelog text newer
//! than the baseline release (`scripts/check-contract-change.sh` cuts it). Prints every
//! difference, then every problem; exits 0 when there is none, 1 when the changelog owes a
//! `Breaking` or `Deprecated` entry it does not have, 2 on a usage or reading error. The
//! logic, and its tests, are in `tn_conformance::contract`.

use std::process::ExitCode;

use tn_conformance::contract::{Kind, Snapshot, check};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("contract-diff: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut flags = std::collections::BTreeMap::new();
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        flags.insert(flag, value);
    }
    let flag = |name: &str| {
        flags
            .get(name)
            .cloned()
            .ok_or_else(|| format!("{name} is required"))
    };
    let baseline = Snapshot::from_dir(std::path::Path::new(&flag("--baseline")?))?;
    let current = Snapshot::from_dir(std::path::Path::new(&flag("--current")?))?;
    let changelog = std::fs::read_to_string(flag("--changelog")?).map_err(|e| e.to_string())?;
    let since = flags
        .get("--baseline-version")
        .map_or_else(String::new, |v| format!(" since {v}"));

    let report = check(&baseline, &current, &changelog);
    let informative =
        |kind: &Kind| matches!(kind, Kind::DescriptionChanged | Kind::InstructionsChanged);
    println!(
        "contract-diff: {} difference(s){since}",
        report.changes.len()
    );
    for change in &report.changes {
        let note = if informative(&change.kind) {
            " (reworded text is a patch change; read the diff)"
        } else if change.kind == Kind::InputWidened {
            " (it also accepts null now; a minor change, no entry needed)"
        } else {
            ""
        };
        println!("  {}{note}", change.describe());
    }
    if report.problems.is_empty() {
        println!("contract-diff: every breaking or deprecating change has its changelog entry");
        return Ok(ExitCode::SUCCESS);
    }
    for problem in &report.problems {
        println!("contract-diff: FAIL {problem}");
    }
    Ok(ExitCode::from(1))
}

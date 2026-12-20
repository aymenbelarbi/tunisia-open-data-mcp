//! The documented gauntlet must be the one CI runs.
//!
//! On 2026-09-03 twelve commits were pushed and reported green on the strength
//! of the list in `CONTRIBUTING.md`. CI failed on the first of them and on every
//! one after, on all three platforms, and stayed red for two weeks. Nothing was
//! wrong with the local run: it ran what the document said, and the document
//! said something else than the workflow.
//!
//! The two differences were small and both decisive. `ci.yml` sets
//! `RUSTFLAGS: "-D warnings"` for every job, and the documented command set no
//! flags at all. `ci.yml` runs `cargo test --workspace --all-targets`, which
//! compiles the test targets *without* `--all-features`, so a field read only
//! behind a feature gate is dead code and, under that flag, an error; the
//! documented `cargo test --workspace` compiled the same source and said
//! nothing. The warning was even printed locally — once, in a build log nobody
//! re-read.
//!
//! # Why this is extraction rather than a second copy
//!
//! The commands are read out of `ci.yml` and looked for in `CONTRIBUTING.md`.
//! Neither string is written here. A guard that held its own list would be a
//! third copy, and the failure it is meant to catch — the workflow moving and
//! the document staying — is exactly the one a third copy cannot see.
//!
//! # One direction only, on purpose
//!
//! Every invocation CI runs must be documented. The reverse is not checked: a
//! contributor is free to be told to run something CI does not, and this
//! repository tells them to run `./scripts/check-docs.sh`, which no `ci.yml` job
//! executes. What must never happen again is a required check that nobody is
//! told about.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::{bash, collapse_whitespace, posix_path, root};

/// The workflow whose invocations are binding, and the document that must carry
/// them.
const WORKFLOW: &str = ".github/workflows/ci.yml";
const CONTRIBUTING: &str = "CONTRIBUTING.md";

/// Every document that tells a contributor what to run before pushing.
///
/// The pull-request template listed three commands — `cargo test --workspace` among them,
/// the exact weaker command this file was written about — for months after
/// `CONTRIBUTING.md` was fixed, because only `CONTRIBUTING.md` was checked (DOC-06).
const GAUNTLETS: &[&str] = &[CONTRIBUTING, ".github/pull_request_template.md"];

/// Every `run:` step in `ci.yml` whose command is a `cargo` invocation.
///
/// Returned with the environment prefix intact — `RUSTDOCFLAGS="-D warnings"
/// cargo doc …` is one string, because the flag is half of what that step
/// checks and a document that omitted it would be documenting a weaker command
/// under the same name.
///
/// Multi-line `run: |` blocks are skipped by construction: their first line is
/// empty after `run:`, and the shell inside them holds the three safety-guard
/// greps, which are checked by `read_only.rs` rather than by being retyped into
/// a contributor's terminal.
fn cargo_invocations(workflow: &str) -> Vec<String> {
    workflow
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_start().trim_start_matches("- ").trim_start();
            let command = trimmed.strip_prefix("run:")?.trim();
            let bare = command
                .split_once(char::is_whitespace)
                .filter(|(first, _)| first.contains('='))
                .map_or(command, |(_, rest)| rest.trim_start());
            bare.starts_with("cargo ").then(|| command.to_owned())
        })
        .collect()
}

#[test]
fn every_cargo_invocation_ci_runs_is_one_contributing_tells_you_to_run() {
    for document in GAUNTLETS {
        every_cargo_invocation_ci_runs_is_in(document);
    }
}

fn every_cargo_invocation_ci_runs_is_in(document: &str) {
    let root = root();
    let workflow = std::fs::read_to_string(root.join(WORKFLOW)).expect("ci.yml is readable");
    let guide = collapse_whitespace(&std::fs::read_to_string(root.join(document)).expect("guide"));

    let invocations = cargo_invocations(&workflow);
    assert!(
        invocations.len() >= 4,
        "only {} cargo invocations parsed out of {WORKFLOW} — the parse is broken, and a \
         guard that reads nothing agrees with everything. Parsed: {invocations:?}",
        invocations.len()
    );

    let missing: Vec<&String> = invocations
        .iter()
        .filter(|command| !guide.contains(&collapse_whitespace(command)))
        .collect();

    assert!(
        missing.is_empty(),
        "{document} does not tell a contributor to run what CI requires:\n  {}\n\n\
         A local gauntlet that is weaker than CI reports green on a commit CI will fail — \
         which is what happened on 2026-09-03, for two weeks and twelve commits. Add the \
         command to the Workflow section exactly as {WORKFLOW} spells it, or, if a prefix \
         is needed to pin a toolchain, so that the workflow's spelling is contained in it.",
        missing
            .iter()
            .map(|c| c.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

#[test]
fn the_documented_gauntlet_carries_the_flag_ci_sets_for_every_job() {
    let root = root();
    let workflow = std::fs::read_to_string(root.join(WORKFLOW)).expect("ci.yml is readable");
    let guide =
        collapse_whitespace(&std::fs::read_to_string(root.join(CONTRIBUTING)).expect("guide"));

    // The whole `env:` value, quotes included, so a change from `-D warnings`
    // to anything else has to be reflected rather than silently tolerated.
    let flags = workflow
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .strip_prefix("RUSTFLAGS:")
                .map(|value| value.trim().trim_matches('"').to_owned())
        })
        .expect("ci.yml sets RUSTFLAGS at the workflow level; if that moved, this must follow");

    assert!(
        !flags.is_empty(),
        "{WORKFLOW} sets RUSTFLAGS to nothing, which is not a state this guard can read"
    );
    // Collapsed on both sides: the comparison is against a lowercased,
    // whitespace-normalised copy of the document, so the needle has to make the
    // same trip. Formatting it raw silently never matches, which is the failure
    // shape this whole file exists to stop.
    let declared = collapse_whitespace(&format!("RUSTFLAGS=\"{flags}\""));
    assert!(
        guide.contains(&declared),
        "{WORKFLOW} runs every job with RUSTFLAGS=\"{flags}\" and {CONTRIBUTING} does not \
         mention it. The commands then match CI and the compiler does not: a warning is a \
         warning locally and an error there, which is precisely how a dead field compiled \
         clean on a developer's machine and failed on all three CI platforms."
    );
}

/// Every `cargo test` CI runs carries `--no-fail-fast`.
///
/// Without it cargo stops at the first test binary that fails and never starts
/// the rest, so a red leg reports one failure and hides every other. On
/// 2026-11-27 the first CI verdict on `main` in months (run 46073930763)
/// started 24 of the 54 test binaries on macOS and 17 on Windows, each leg
/// halted by a different first failure; what the other binaries would have
/// said on those platforms was simply unknown.
///
/// The parity test above cannot see this flag going missing from `ci.yml`:
/// the document's longer command still contains the workflow's shorter one.
#[test]
fn every_cargo_test_ci_runs_reports_every_failure_not_only_the_first() {
    let workflow = std::fs::read_to_string(root().join(WORKFLOW)).expect("ci.yml is readable");
    let tests: Vec<String> = cargo_invocations(&workflow)
        .into_iter()
        .filter(|command| command.starts_with("cargo test"))
        .collect();
    assert!(
        tests.len() >= 2,
        "expected the unit/integration and doc-test invocations in {WORKFLOW}, parsed {tests:?}"
    );
    let stopping: Vec<&String> = tests
        .iter()
        .filter(|command| !command.split_whitespace().any(|w| w == "--no-fail-fast"))
        .collect();
    assert!(
        stopping.is_empty(),
        "{WORKFLOW} runs `cargo test` without `--no-fail-fast`:\n  {}\n\nThe first failing \
         test binary then hides every later one on that platform.",
        stopping
            .iter()
            .map(|c| c.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// The MSRV job compiles with the MSRV.
///
/// It did not. The job was named *MSRV (1.88)*, installed 1.88 with
/// `dtolnay/rust-toolchain@1.88` and then ran plain `cargo check`, and rustup
/// gives `rust-toolchain.toml` (pinned to the build toolchain) precedence over
/// the action's default. Every run of the job compiled with 1.94. The parity test
/// above compared the text of the command and certified it.
///
/// So the toolchain is named on the command, as `cargo +<version>`, and the
/// version must be the workspace's `rust-version`, read from Cargo.toml rather
/// than written here.
#[test]
fn the_msrv_job_compiles_with_the_msrv_cargo_toml_declares() {
    let root = root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
    let msrv = manifest
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("rust-version")
                .and_then(|rest| rest.trim_start().strip_prefix('='))
                .map(|value| value.trim().trim_matches('"').to_owned())
        })
        .expect("Cargo.toml declares rust-version");
    let workflow = std::fs::read_to_string(root.join(WORKFLOW)).expect("ci.yml is readable");
    let job = workflow
        .split_once("\n  msrv:\n")
        .map(|(_, rest)| rest)
        .expect("ci.yml has an msrv job");
    let job: String = job
        .lines()
        .take_while(|line| !line.starts_with("  ") || line.starts_with("   "))
        .collect::<Vec<_>>()
        .join("\n");
    let checks: Vec<String> = cargo_invocations(&job)
        .into_iter()
        .filter(|command| command.split_whitespace().any(|w| w == "check"))
        .collect();
    assert!(
        !checks.is_empty(),
        "the msrv job runs no `cargo … check`; parsed from:\n{job}"
    );
    let selector = format!("+{msrv}");
    for command in &checks {
        assert!(
            command.split_whitespace().nth(1) == Some(selector.as_str()),
            "the msrv job runs `{command}`, which compiles with whatever rust-toolchain.toml \
             pins rather than the MSRV. Spell it `cargo {selector} check …`: Cargo.toml \
             declares rust-version = \"{msrv}\"."
        );
    }
}

/// `scripts/ci-local.sh` finds every step CI runs.
///
/// The local runner reads the workflows instead of carrying its own list, so it
/// cannot drift the way `CONTRIBUTING.md` once did. What it can do is misparse:
/// a YAML shape its parser does not know would make it skip a step and report
/// green on fewer checks than CI runs. So every `run:` step in `ci.yml`, by name
/// or by command, must appear in its `--list` output.
#[test]
fn the_local_runner_finds_every_step_ci_runs() {
    let root = root();
    let workflow = std::fs::read_to_string(root.join(WORKFLOW)).expect("ci.yml is readable");
    let out = bash()
        .arg(posix_path(&root.join("scripts/ci-local.sh")))
        .arg("--list")
        .output()
        .expect("ci-local.sh runs");
    assert!(
        out.status.success(),
        "ci-local.sh --list failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let listed = collapse_whitespace(&String::from_utf8_lossy(&out.stdout));

    let mut expected = Vec::new();
    let mut name: Option<String> = None;
    for line in workflow.lines() {
        let trimmed = line.trim_start().trim_start_matches("- ").trim_start();
        if let Some(n) = trimmed.strip_prefix("name:") {
            if line.trim_start().starts_with("- name:") || line.starts_with("        name:") {
                name = Some(n.trim().to_owned());
            }
        } else if let Some(command) = trimmed.strip_prefix("run:") {
            let command = command.trim();
            expected.push(if command == "|" {
                name.clone().unwrap_or_default()
            } else {
                command.to_owned()
            });
            name = None;
        } else if line.trim_start().starts_with("- ") {
            name = None;
        }
    }
    assert!(
        expected.len() >= 9,
        "parsed only {} run steps out of {WORKFLOW}: {expected:?}",
        expected.len()
    );
    let missing: Vec<&String> = expected
        .iter()
        .filter(|step| step.is_empty() || !listed.contains(&collapse_whitespace(step)))
        .collect();
    assert!(
        missing.is_empty(),
        "scripts/ci-local.sh does not find these steps of {WORKFLOW}, so a local run would \
         skip them and report green on less than CI checks:\n  {}",
        missing
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// A failing Security scan files an issue; it does not wait to be read.
///
/// From 2026-09-02 the scan failed on every run that reached a runner, 28
/// vulnerabilities and two denied warnings, and nothing alerted for seven weeks
/// (CI-03). Its `report` job now opens or updates one issue on failure and
/// closes it on success. This holds the parts that make that true: it runs after
/// all three scan jobs, it runs when they fail (`always()`), it is not skipped on
/// the schedule, and it may write issues.
#[test]
fn a_failing_security_scan_files_an_issue() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/security-scan.yml"))
        .expect("security-scan.yml");
    let job: String = workflow
        .split_once("\n  report:\n")
        .map(|(_, rest)| rest)
        .expect("security-scan.yml has a `report` job")
        .lines()
        .take_while(|line| !line.starts_with("  ") || line.starts_with("   "))
        .collect::<Vec<_>>()
        .join("\n");
    for (needle, why) in [
        (
            "needs: [audit, deny, sbom, pinned-intermediate]",
            "it must wait for every scan job",
        ),
        (
            "always()",
            "without always() it is skipped exactly when a scan fails",
        ),
        (
            "issues: write",
            "it cannot file an issue without the permission",
        ),
        (
            "github.rest.issues.create(",
            "it must open an issue when none is open",
        ),
        (
            "state: 'closed'",
            "it must close the issue once the scan is green again",
        ),
    ] {
        assert!(
            job.contains(needle),
            "security-scan.yml's report job lacks `{needle}`: {why}.\n\n{job}"
        );
    }
    assert!(
        !job.contains("schedule'") && !job.contains("== 'schedule'"),
        "the report job must run on the schedule; that is when nobody is watching"
    );
}

/// A security fix published only above this workspace's `rust-version` is reported (SEC-28).
///
/// The resolver is MSRV-aware, so `cargo update` quietly keeps a crate below a version
/// that needs a newer Rust, and cargo-audit sees a vulnerability only once it is in the
/// advisory database. A scheduled job lists what is held back and keeps one issue open
/// while anything is; this keeps it doing that.
#[test]
fn updates_the_msrv_holds_back_are_reported() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/security-scan.yml"))
        .expect("security-scan.yml");
    assert!(
        workflow.contains("\n  schedule:\n"),
        "security-scan.yml must run on a schedule, or the check below never runs"
    );
    let job: String = workflow
        .split_once("\n  msrv-held-back:\n")
        .map(|(_, rest)| rest)
        .expect("security-scan.yml has an `msrv-held-back` job")
        .lines()
        .take_while(|line| !line.starts_with("  ") || line.starts_with("   "))
        .collect::<Vec<_>>()
        .join("\n");
    for (needle, why) in [
        (
            "cargo update --dry-run --verbose",
            "the resolver's dry run is what names the held-back versions",
        ),
        (
            "requires Rust",
            "that is the phrase the resolver uses for a version the MSRV holds back",
        ),
        (
            "github.event_name == 'schedule'",
            "it must run on the schedule, when nobody is watching",
        ),
        (
            "issues: write",
            "it cannot file an issue without the permission",
        ),
        (
            "github.rest.issues.create(",
            "it must open an issue when none is open",
        ),
        (
            "state: 'closed'",
            "it must close the issue once nothing is held back",
        ),
    ] {
        assert!(
            job.contains(needle),
            "security-scan.yml's msrv-held-back job lacks `{needle}`: {why}.\n\n{job}"
        );
    }
}

/// The local run covers the Security scan, and says so where a contributor reads it (#346).
///
/// The owner decided on 2026-12-13 that GitHub Actions is not counted on, so the local run
/// is the only verdict. Until then `ci-local.sh` read two of the workflows, and a yanked
/// or vulnerable dependency stopped nothing. Every `run:` step of `security-scan.yml` and
/// both `cargo-deny` action steps must be in `--list`, and the documents and the
/// pull-request template must name the run as the gate.
#[test]
fn the_local_run_covers_the_security_scan_and_is_named_as_the_gate() {
    let root = root();
    let workflow = std::fs::read_to_string(root.join(".github/workflows/security-scan.yml"))
        .expect("security-scan.yml");
    let out = bash()
        .arg(posix_path(&root.join("scripts/ci-local.sh")))
        .arg("--list")
        .output()
        .expect("ci-local.sh runs");
    assert!(out.status.success(), "ci-local.sh --list failed");
    let listed = collapse_whitespace(&String::from_utf8_lossy(&out.stdout));

    let mut expected: Vec<String> = Vec::new();
    for line in workflow.lines() {
        let trimmed = line.trim_start().trim_start_matches("- ").trim_start();
        if let Some(command) = trimmed.strip_prefix("run:") {
            let command = command.trim();
            if command != "|" {
                expected.push(command.to_owned());
            }
        } else if let Some(name) = trimmed.strip_prefix("name:") {
            // Block steps are found by their name; a step name that is not a run step
            // (the job names, the artifact) is filtered by what the list holds below.
            if line.trim_start().starts_with("- name:") {
                expected.push(name.trim().to_owned());
            }
        } else if let Some(args) = trimmed.strip_prefix("command: check ") {
            expected.push(format!("check {}", args.trim()));
        }
    }
    let required = [
        "Install cargo-audit",
        "cargo audit --deny warnings",
        "Install cargo-cyclonedx",
        "Generate SBOM",
        "./scripts/check-pinned-intermediate.sh",
        "Updates that need a newer Rust",
        "check advisories bans licenses sources",
        "check advisories sources",
    ];
    for step in required {
        assert!(
            expected
                .iter()
                .any(|e| e.contains(step) || step.contains(e.as_str())),
            "this test's list is stale: security-scan.yml has no step `{step}`"
        );
        assert!(
            listed.contains(&collapse_whitespace(step)),
            "scripts/ci-local.sh --list does not find the Security scan step `{step}`, so the \
             gate would report green without it"
        );
    }

    for document in [
        "CONTRIBUTING.md",
        "CLAUDE.md",
        ".github/pull_request_template.md",
    ] {
        let text = collapse_whitespace(
            &std::fs::read_to_string(root.join(document)).expect("document is readable"),
        );
        assert!(
            text.contains("ci-local.sh") && text.contains("security-scan.yml"),
            "{document} must name `./scripts/ci-local.sh` as the gate and say it runs \
             `security-scan.yml` as well"
        );
    }
    let template =
        std::fs::read_to_string(root.join(".github/pull_request_template.md")).expect("template");
    let first_check = template
        .lines()
        .find(|l| l.starts_with("- ["))
        .expect("the template has checks");
    assert!(
        first_check.contains("local gate"),
        "the template's first check must ask for the local result: {first_check}"
    );
}

/// The pull-request template asks for the security review of each change class (#376).
///
/// ADR-0011, item 7, names four classes of change and what each must show, and says the
/// template gets a matching item. The template held two security lines and neither named a
/// class, so a new outbound host or a parser change passed review on the general checks
/// alone. This compares the template and `CONTRIBUTING.md` with the four classes, so a class
/// cannot be dropped from one of them, or added to the decision's list here, unnoticed.
#[test]
fn the_template_asks_for_the_security_review_of_each_change_class() {
    /// Each class, and the words that say what it must show.
    const CLASSES: &[(&str, &str)] = &[
        ("New or changed tool", "--test sanitisation"),
        ("New outbound host", "allowlist change is named"),
        ("Remote edge change", "cargo test -p tn-mcp-remote --locked"),
        ("Parser change", "fuzz target"),
    ];
    let root = tn_conformance::root();
    let template =
        std::fs::read_to_string(root.join(".github/pull_request_template.md")).expect("template");
    let contributing = std::fs::read_to_string(root.join(CONTRIBUTING)).expect("CONTRIBUTING.md");

    let mut missing = Vec::new();
    for (class, shows) in CLASSES {
        // In the template each class is a checkbox of its own, so it can be ticked alone.
        let boxed = template
            .lines()
            .any(|line| line.trim_start().starts_with("- [ ]") && line.contains(class));
        if !boxed {
            missing.push(format!("the template has no checkbox line for `{class}`"));
        }
        for (name, text) in [("the template", &template), (CONTRIBUTING, &contributing)] {
            let flat = collapse_whitespace(text);
            if !flat.contains(&collapse_whitespace(class))
                || !flat.contains(&collapse_whitespace(shows))
            {
                missing.push(format!("{name} must name `{class}` and say `{shows}`"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "ADR-0011 item 7 asks for a security review by change class:\n  {}",
        missing.join("\n  ")
    );
    assert!(
        template.contains("ADR-0011")
            && contributing.contains("## Security review by change class"),
        "the template must cite ADR-0011 and CONTRIBUTING.md must keep its `Security review by \
         change class` section"
    );
}

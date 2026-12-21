//! One list of versions, and three documents held to it (#483).
//!
//! On 2026-12-21 every version of this project took a number below 1.0.0, so that the first
//! release made for the public is 1.0.0 (ADR-0016). A renumbering goes wrong quietly: a
//! changelog heading keeps an old number, a table gives a version two dates, or a commit is
//! written down for the wrong version and a tag later lands on it. This file reads
//! `tests/conformance/golden/release-history.txt`, the one list, and holds the changelog
//! headings, the changelog's own table, the decision record and the commits themselves to it.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::process::Command;

const HISTORY: &str = "tests/conformance/golden/release-history.txt";
const CHANGELOG: &str = "CHANGELOG.md";
const RECORD: &str =
    "docs/05-architecture/decisions/ADR-0016-project-name-and-release-numbering.md";
/// The commit of a version that is cut and not merged yet.
const PENDING: &str = "pending";
/// The former number of a version first numbered after 2026-12-21: it never had another.
const NONE: &str = "-";

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Version {
    number: String,
    /// The number carried until 2026-12-21: equal to `number` when the version kept its
    /// own, and [`NONE`] for a version that did not exist then.
    formerly: String,
    date: String,
    commit: String,
}

impl Version {
    /// The number the tree called itself by at the version's commit.
    fn carried(&self) -> &str {
        if self.formerly == NONE {
            &self.number
        } else {
            &self.formerly
        }
    }
}

fn read(path: &str) -> String {
    std::fs::read_to_string(tn_conformance::root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn parts(number: &str) -> (u32, u32, u32) {
    let mut it = number.split('.').map(|p| {
        p.parse::<u32>()
            .unwrap_or_else(|_| panic!("`{number}` is not a version of three numbers"))
    });
    let triple = (
        it.next().expect("major"),
        it.next().expect("minor"),
        it.next().expect("patch"),
    );
    assert!(
        it.next().is_none(),
        "`{number}` has more than three numbers"
    );
    triple
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn history() -> Vec<Version> {
    read(HISTORY)
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(fields.len(), 4, "{HISTORY}: a line has four fields: {line}");
            Version {
                number: fields[0].to_owned(),
                formerly: if fields[1] == "=" {
                    fields[0]
                } else {
                    fields[1]
                }
                .to_owned(),
                date: fields[2].to_owned(),
                commit: fields[3].to_owned(),
            }
        })
        .collect()
}

fn workspace_version() -> String {
    let cargo = read("Cargo.toml");
    let line = cargo
        .lines()
        .find(|l| l.starts_with("version = "))
        .expect("the workspace version");
    line.split('"').nth(1).expect("a quoted version").to_owned()
}

/// The `## v<number> — <date>` headings of the changelog, top to bottom.
fn headings() -> Vec<(String, String)> {
    read(CHANGELOG)
        .lines()
        .filter_map(|l| l.strip_prefix("## v"))
        .map(|rest| {
            let number = rest.split_whitespace().next().expect("a number").to_owned();
            let date = rest
                .split_whitespace()
                .map(|w| w.trim_end_matches(','))
                .find(|w| is_date(w))
                .unwrap_or_else(|| panic!("{CHANGELOG}: the heading of v{number} has no date"))
                .to_owned();
            (number, date)
        })
        .collect()
}

/// The cells of every table row of `text` whose first cell is a version number.
fn version_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| l.starts_with('|'))
        .map(|l| {
            l.trim()
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|cells| {
            cells.first().is_some_and(|c| {
                c.split('.').count() == 3 && c.bytes().all(|b| b == b'.' || b.is_ascii_digit())
            })
        })
        .collect()
}

#[test]
fn the_list_is_in_order_and_names_each_version_once() {
    let list = history();
    assert!(list.len() >= 18, "{HISTORY} lists {} versions", list.len());
    for pair in list.windows(2) {
        assert!(
            parts(&pair[0].number) < parts(&pair[1].number),
            "{HISTORY}: {} is listed before {}",
            pair[0].number,
            pair[1].number
        );
        assert!(
            pair[0].date <= pair[1].date,
            "{HISTORY}: {} is dated after {}",
            pair[0].number,
            pair[1].number
        );
    }
    // Before 2026-12-21 no two versions carried the same number. After it, 1.0.0 names a
    // new version, which is why that one is marked as having no former number.
    let old: Vec<_> = list.iter().filter(|v| v.formerly != NONE).collect();
    let former: BTreeSet<_> = old.iter().map(|v| v.formerly.as_str()).collect();
    assert_eq!(
        former.len(),
        old.len(),
        "{HISTORY}: two versions carried the same number"
    );
    for (index, version) in list.iter().enumerate() {
        assert!(
            is_date(&version.date),
            "{HISTORY}: {} has no date",
            version.number
        );
        parts(version.carried());
        let last = index + 1 == list.len();
        assert!(
            is_commit(&version.commit) || (last && version.commit == PENDING),
            "{HISTORY}: {} needs a full commit; only the newest line may say `{PENDING}`",
            version.number
        );
        // A version that kept its number was numbered below the renumbered ones, and a
        // renumbered one moved down: nothing was renumbered upward.
        assert!(
            parts(&version.number) <= parts(version.carried()),
            "{HISTORY}: {} was {} before",
            version.number,
            version.formerly
        );
    }
}

#[test]
fn every_changelog_heading_is_a_listed_version_with_its_date() {
    let list = history();
    let heads = headings();
    assert!(!heads.is_empty(), "{CHANGELOG} has no version heading");
    for pair in heads.windows(2) {
        assert!(
            parts(&pair[0].0) > parts(&pair[1].0),
            "{CHANGELOG}: v{} stands above v{}",
            pair[0].0,
            pair[1].0
        );
    }
    let current = workspace_version();
    for (number, date) in &heads {
        // No heading may carry a number the renumbering retired: after it, nothing in the
        // changelog is newer than the version in `Cargo.toml`.
        assert!(
            parts(number) <= parts(&current),
            "{CHANGELOG}: v{number} is newer than the workspace version {current}"
        );
        let listed = list
            .iter()
            .find(|v| &v.number == number)
            .unwrap_or_else(|| panic!("{CHANGELOG}: v{number} is not in {HISTORY}"));
        assert_eq!(
            &listed.date, date,
            "v{number}: {CHANGELOG} and {HISTORY} disagree on the date"
        );
    }
    // From the oldest heading up, every listed version has its section. The versions before
    // it are the ones the changelog's last section sums up. A version still `pending` may
    // wait for its heading until it is cut.
    let oldest = parts(&heads.last().expect("a heading").0);
    for version in &list {
        if parts(&version.number) >= oldest && version.commit != PENDING {
            assert!(
                heads.iter().any(|(n, _)| n == &version.number),
                "{CHANGELOG} has no section for v{}",
                version.number
            );
        }
    }
}

#[test]
fn the_changelog_table_and_the_decision_record_give_the_same_numbers() {
    let list = history();
    let wanted: BTreeSet<(String, String, String)> = list
        .iter()
        .map(|v| (v.number.clone(), v.carried().to_owned(), v.date.clone()))
        .collect();

    for path in [CHANGELOG, RECORD] {
        let text = read(path);
        let section = if path == CHANGELOG {
            let start = text
                .find("## How the versions were renumbered")
                .unwrap_or_else(|| panic!("{path} has no section on the renumbering"));
            &text[start..]
        } else {
            text.as_str()
        };
        let rows = version_rows(section);
        let found: BTreeSet<(String, String, String)> = rows
            .iter()
            .filter(|cells| cells.len() >= 3 && is_date(&cells[2]))
            .map(|cells| {
                // A version that never carried another number: the table says `(new)`.
                let formerly = if cells[1] == "(new)" {
                    &cells[0]
                } else {
                    &cells[1]
                };
                (cells[0].clone(), formerly.clone(), cells[2].clone())
            })
            .collect();
        // The table may name the version being cut before the list holds its line.
        let current = workspace_version();
        let missing: Vec<_> = wanted.difference(&found).collect();
        let extra: Vec<_> = found
            .difference(&wanted)
            .filter(|(number, _, _)| number != &current)
            .collect();
        assert!(missing.is_empty(), "{path} lacks {missing:?} of {HISTORY}");
        assert!(
            extra.is_empty(),
            "{path} lists {extra:?}, which {HISTORY} does not"
        );

        // Where a row gives a commit, it is the list's commit for that version.
        for cells in &rows {
            if let Some(commit) = cells.get(3).filter(|c| is_commit(c)) {
                let listed = list
                    .iter()
                    .find(|v| v.number == cells[0])
                    .unwrap_or_else(|| panic!("{path}: {} is not in {HISTORY}", cells[0]));
                assert_eq!(&listed.commit, commit, "{path}: the commit of {}", cells[0]);
            }
        }
    }
}

/// Run git in the workspace; `None` when git is absent or the command fails.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(tn_conformance::root())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

#[test]
fn each_listed_commit_is_the_one_whose_manifest_carried_the_number() {
    // What a tag on the commit would promise: the tree at that commit calls itself by the
    // number the version carried then, and was committed on the listed date. The check needs
    // the history. An unpacked archive has none, and a clone made with a limited depth lacks
    // the older commits: both are said on standard error and are not failures. A full clone
    // must hold every commit.
    let Some(shallow) = git(&["rev-parse", "--is-shallow-repository"]) else {
        eprintln!("release_history: no git history here; the commits were NOT checked");
        return;
    };
    let mut checked = 0_usize;
    for version in history() {
        if version.commit == PENDING {
            continue;
        }
        let object = format!("{}^{{commit}}", version.commit);
        if git(&["cat-file", "-e", &object]).is_none() {
            assert_eq!(
                shallow, "true",
                "a full clone does not hold the commit of {}: {}",
                version.number, version.commit
            );
            eprintln!(
                "release_history: this clone does not hold the commit of {}; NOT checked",
                version.number
            );
            continue;
        }
        let manifest = git(&["show", &format!("{}:Cargo.toml", version.commit)])
            .unwrap_or_else(|| panic!("the commit of {} has no Cargo.toml", version.number));
        let carried = manifest
            .lines()
            .find(|l| l.starts_with("version = "))
            .and_then(|l| l.split('"').nth(1))
            .unwrap_or_else(|| panic!("the manifest of {} names no version", version.number));
        assert_eq!(
            carried,
            version.carried(),
            "the commit listed for {} carried another number",
            version.number
        );
        let committed = git(&["show", "-s", "--format=%cs", &version.commit]).expect("a date");
        assert_eq!(
            committed, version.date,
            "the commit listed for {} was made on another day",
            version.number
        );
        checked += 1;
    }
    eprintln!("release_history: {checked} commits checked against their manifests");
}

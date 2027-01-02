//! Every count a document states about this repository must be a real one.
//!
//! # Why this is its own suite
//!
//! It was the last third of `protocol.rs`, below a banner that file had already
//! drawn — 994 lines with a seam marked in a comment is a file telling you where
//! to cut it. Only `surfaces()` crossed the line, in two places against twelve
//! above, and it now lives in this crate's lib where both sides can reach it.
//!
//! The two halves also check different things. Above the seam: what the servers
//! advertise, read out of the binaries. Here: what the *prose* claims about
//! them, read off disk and compared with the tree. The first fails when code
//! changes; the second fails when code changes and prose does not.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use rmcp::ServerHandler as _;
use std::collections::BTreeSet;

use tn_conformance::{collapse_whitespace, surfaces};

/// The opt-out marker for a document whose counts are deliberately not ours.
///
/// Modelled on `check-docs.sh`'s `refuted-endpoint-documented`: explicit, so a
/// new document cannot drift by accident, and greppable, so every exemption can
/// be read in one command. A colon and a reason follow it, and
/// `every_historical_count_opt_out_states_a_reason` insists on the reason.
///
/// # Its blast radius is the whole file, which is larger than it looks
///
/// The check below is `if text.contains(HISTORICAL_COUNT) { continue; }` — so one marker
/// anywhere in a document switches count checking off for **all** of it, not for the line
/// that needed it. That is right for the two documents which have it, whose subject is
/// historical counts throughout. It is a trap for anyone reaching for it to excuse a single
/// sentence: the cost of one exemption is every other count in the same file going unread.
///
/// # And `CHANGELOG.md` is not governed by it at all
///
/// The marker is honoured inside the loop over `README.md`, `docs/` and `examples/`. The
/// changelog's `## Unreleased` slice is pushed *after* that loop, unconditionally — so a
/// marker placed in `CHANGELOG.md` does not silence the whole file; it does nothing. This
/// paragraph first said the opposite, from memory of a checkout that had moved: it cited a
/// sentence as living in the unreleased section when it was in a released one the guard
/// never reads, and claimed a marker there would have blanked the section. Both were wrong,
/// and an adversarial review found them because it read the tree.
///
/// What is still true: reword prose rather than exempt a file, and never expect this marker
/// to do anything in the changelog.
const HISTORICAL_COUNT: &str = "<!-- historical-count:";

/// Every markdown document this repository publishes.
///
/// **This used to be two hand-written lists of six.** Both were inclusion lists,
/// which is the shape that fails silently: a document not on the list is not
/// checked, and nothing anywhere says it is missing. The lists were themselves
/// written *because* a guard scoped to `README.md` had certified `README.md`
/// while five other files drifted — and then they froze at the six files that
/// happened to exist, so `SECURITY-MODEL.md`, `COMPATIBILITY.md`, `PORTAL-MATRIX.md`
/// and everything written since were unguarded for the same reason, one level up.
///
/// So the rule is a walk with an explicit opt-out. A document that legitimately
/// states a count which is not this repository's carries `HISTORICAL_COUNT` and
/// says why. Measured before the change: exactly two documents need it.
///
/// `CHANGELOG.md`'s **released** sections are excluded structurally rather than
/// by marker: they record counts that were true when written, and editing
/// history to satisfy a test would be the wrong repair.
///
/// Its `## Unreleased` section is a different thing and is **included**. That
/// reasoning had a hole exactly where it mattered — the section describes the
/// present, not the past, and it is where the anti-drift work was being written
/// up while it drifted. It said "Three regions so far" when there were eight
/// across two documents, and "2 conformance files → 7" when there were eleven.
/// Neither would have been caught, because the file was skipped whole.
fn published_prose() -> Vec<(String, String)> {
    published_documents()
        .into_iter()
        .filter(|(_, text)| !text.contains(HISTORICAL_COUNT))
        .collect()
}

/// Every published document, marker or not.
///
/// [`published_prose`] drops the two documents carrying `HISTORICAL_COUNT`, which is right for
/// a count guard and wrong for anything else: `COMPATIBILITY.md` is one of the two, and it is
/// where a stale test-file citation sat for as long as the file existed. A guard that walks
/// the prose list cannot see it. The walk lives here; the filter is the count guards' own.
fn published_documents() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }

    let root = tn_conformance::root();
    let mut paths = vec![root.join("README.md")];
    walk(&root.join("docs"), &mut paths);
    walk(&root.join("examples"), &mut paths);
    paths.sort();

    let mut documents = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        documents.push((name, text));
    }

    // The changelog's unreleased section only — everything from `## Unreleased`
    // to the first released heading. Sliced rather than marked, because a
    // marker inside the section would have to move every release.
    let changelog = root.join("CHANGELOG.md");
    if let Ok(text) = std::fs::read_to_string(&changelog)
        && let Some((_, rest)) = text.split_once("## Unreleased")
    {
        let unreleased = rest.split("\n## v").next().unwrap_or(rest);
        documents.push((
            "CHANGELOG.md (## Unreleased)".to_owned(),
            unreleased.to_owned(),
        ));
    }

    assert!(
        documents.len() > 20,
        "found only {} markdown documents — the walk is broken, and a broken walk is a \
         guard that passes because it checked nothing",
        documents.len()
    );
    documents
}

/// An opt-out with no reason is an opt-out nobody can review.
///
/// The marker exists so a document may say something true that this guard would
/// otherwise call drift — `COMPATIBILITY.md` counts the names the original specs
/// prescribed, not the tools that ship. That is a judgement, and a judgement
/// with no stated basis is indistinguishable from someone silencing a failure.
#[test]
fn every_historical_count_opt_out_states_a_reason() {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = vec![root.join("README.md")];
    walk(&root.join("docs"), &mut paths);
    walk(&root.join("examples"), &mut paths);
    paths.sort();

    let mut opted_out = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some((_, rest)) = text.split_once(HISTORICAL_COUNT) else {
            continue;
        };
        let reason = rest.split("-->").next().unwrap_or("").trim();
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        assert!(
            reason.len() >= 30,
            "`{name}` opts out of the count guards with `{HISTORICAL_COUNT}{reason} -->`, \
             which says nothing a reviewer can weigh. Write why the counts in this document \
             are not this repository's."
        );
        opted_out.push(name);
    }

    // Not a cap, a record: the exemptions should be few enough to read, and a
    // number that starts climbing means the rule is being worked around rather
    // than the documents being fixed.
    assert!(
        opted_out.len() <= 4,
        "{} documents now opt out of the count guards ({}). Each one is a document nothing \
         checks; if the list is growing, the rule is wrong or the documents are.",
        opted_out.len(),
        opted_out.join(", ")
    );
}

/// The English word for a small number, for prose that spells counts out.
///
/// Covers the range a tool surface plausibly occupies. It stopped at twenty
/// once, and the twenty-first tool made the guard demand `21 tools` of a README
/// that correctly said `twenty-one` — a guard failing on its own gap rather
/// than on drift.
fn spelled(n: usize) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 5] = ["twenty", "thirty", "forty", "fifty", "sixty"];

    if let Some(word) = ONES.get(n) {
        return (*word).to_owned();
    }
    let Some(tens) = TENS.get(n / 10 - 2) else {
        return n.to_string();
    };
    match n % 10 {
        0 => (*tens).to_owned(),
        unit => format!("{tens}-{}", ONES.get(unit).copied().unwrap_or_default()),
    }
}

/// Every document that states a tool count must state a real one.
///
/// This guards the defect that produced it, twice over.
///
/// **First version:** the README claimed "twelve tools" while `tools/list`
/// returned fifteen, and the examples claimed seven where the bundled server
/// returned nine — numbers a first-time reader disproves with the very first
/// command they run. Nothing noticed, because the tool surface was guarded and
/// the prose about it was not.
///
/// **Then the guard itself proved too narrow.** It read `README.md` and nothing
/// else, and in the same turn it was passing, five other files drifted:
/// `repo-architecture.md` said eighteen, `dependency-matrix.md` and both
/// example READMEs said nine, `RUST-SHARED-CRATES.md` said "nine of the
/// fifteen". A guard scoped to one file certifies that one file.
///
/// So the rule is now negative rather than positive, which is what makes it
/// general: **no listed document may contain an `N tools` phrase whose N is not
/// a count some combination of servers actually serves.** New drift fails
/// without anyone remembering to extend a per-file expectation.
///
/// Deliberately checks the *rendered numeral*, spelled or in digits: the thing
/// that misleads a reader is the word on the page.
#[tokio::test]
async fn every_document_that_states_a_tool_count_states_a_real_one() {
    let documents = published_prose();

    let surfaces = surfaces().await;
    let total: usize = surfaces.iter().map(|s| s.tools.len()).sum();

    // Every number that may legitimately precede the word "tools" — which is
    // any subset of the servers, not just one server or all of them. The README
    // tells readers that running the bundled server *and* `tn-ins-mcp` together
    // gives 26, and that sentence is true.
    let counts: Vec<usize> = surfaces.iter().map(|s| s.tools.len()).collect();
    let mut legitimate: BTreeSet<usize> = BTreeSet::new();
    for mask in 1..(1_usize << counts.len()) {
        legitimate.insert(
            counts
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, c)| *c)
                .sum(),
        );
    }
    // And each single-portal binary on its own, which lists only what its portal serves
    // (TOOL-06): the README's table gives each its count.
    legitimate.extend(single_portal_counts());

    // The README still has to state the counts, not merely avoid wrong ones —
    // absence is its own kind of drift.
    //
    // The per-server tables these counts headed moved to the tool reference (#405). So the
    // count is held in both places a reader meets it: in the README, where each server's
    // remaining tools are listed under `## The tools you will use most`, and in the
    // reference, in the heading over that server's table.
    let readme = include_str!("../../../README.md");
    let reference = include_str!("../../../docs/04-ops-reference/TOOL-REFERENCE.md");
    for surface in &surfaces {
        let count = surface.tools.len();
        let stated = format!("({count} tools)");
        assert!(
            readme.contains(&stated),
            "README never says `{stated}` for {} — it serves {count} tools. The per-server \
             counts live under `## The tools you will use most`.",
            surface.server,
        );
        let named = format!("`{}`", surface.server);
        assert!(
            reference.lines().any(|line| line.starts_with("## ")
                && line.contains(&named)
                && line.contains(&stated)),
            "docs/04-ops-reference/TOOL-REFERENCE.md has no `## {named} … {stated}` heading — \
             {} serves {count} tools, and that heading is over the table that lists them.",
            surface.server,
        );
    }
    assert!(
        readme.contains(&format!("{} tools", spelled(total))),
        "README never says `{} tools`, but the family serves {total}",
        spelled(total)
    );

    // And nowhere in the published prose may a count appear that is not real.
    //
    // From the smallest surface upward, not from one. A count below the smallest server's
    // surface cannot be a claim about a surface — "two tools reported the same event" is a
    // sentence about two particular tools, and the rule used to forbid it, which meant ordinary
    // true prose had to be rewritten to satisfy a guard about something else. The floor is
    // derived from the tree, so it moves if a smaller server ever ships; the banned set above
    // it is unchanged, and `19` stays banned.
    let floor = counts.iter().copied().min().unwrap_or(1);
    for (path, text) in &documents {
        for wrong in floor..=40_usize {
            if legitimate.contains(&wrong) {
                continue;
            }
            for phrase in [
                format!("{wrong} tools"),
                format!("{} tools", spelled(wrong)),
            ] {
                assert!(
                    !states_count(text, &phrase),
                    "`{path}` says `{phrase}`. The family serves {total} tools across \
                     {} servers ({}); no combination of them serves {wrong}.\n\n\
                     If this document deliberately counts something else — the names a \
                     spec prescribed, a measurement taken on a date — mark it with \
                     `{HISTORICAL_COUNT} … -->` and say so.",
                    surfaces.len(),
                    surfaces
                        .iter()
                        .map(|s| format!("{} {}", s.server, s.tools.len()))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
    }
}

/// How many tools each single-portal binary lists, from the server itself.
fn single_portal_counts() -> Vec<usize> {
    tn_ckan_server::PortalId::ALL
        .into_iter()
        .map(|portal| tn_ckan_server::CkanMcpServer::advertised_for(&[portal]).len())
        .collect()
}

/// Every tool count the README writes as a bare numeral must be real too.
///
/// The test above looks for the phrase `N tools`, and the README states counts
/// two other ways that phrase does not reach — both of which had drifted, and
/// both silently, in a document written for someone who has never used an MCP
/// server:
///
/// - The program table (under `## Which program to install`; § 3 when this was
///   written) has a **`Tools` column**, and every one of its seven rows said
///   `13` against a surface of 17. The mermaid diagram four lines below it said
///   17, so the page disagreed with itself on the screen.
/// - The terminal check (under `## 3. Check that it works`; § 4 then) tells a
///   reader to pipe `tools/list` into `wc -l` and says **`# expect: 9`**. That was
///   the very first command the install instructions gave, and following it
///   produced 17.
///
/// Neither is prose, so neither can be caught by looking for words. This reads
/// the two shapes structurally and holds them to the same set of real counts.
#[tokio::test]
async fn every_tool_count_written_as_a_bare_numeral_is_real() {
    let readme = include_str!("../../../README.md");
    let surfaces = surfaces().await;
    let counts: Vec<usize> = surfaces.iter().map(|s| s.tools.len()).collect();
    let mut legitimate: BTreeSet<usize> = BTreeSet::new();
    for mask in 1..(1_usize << counts.len()) {
        legitimate.insert(
            counts
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, c)| *c)
                .sum(),
        );
    }
    // And each single-portal binary on its own, which lists only what its portal serves
    // (TOOL-06): the README's table gives each its count.
    legitimate.extend(single_portal_counts());

    let cell = |line: &str, index: usize| -> Option<String> {
        line.split('|')
            .nth(index)
            .map(|c| c.trim().trim_matches('*').trim().to_owned())
    };

    // A `Tools` column, wherever one appears.
    let mut column: Option<usize> = None;
    for line in readme.lines() {
        if !line.trim_start().starts_with('|') {
            column = None;
            continue;
        }
        if let Some(at) = line
            .split('|')
            .position(|c| c.trim().eq_ignore_ascii_case("Tools"))
        {
            column = Some(at);
            continue;
        }
        let Some(at) = column else { continue };
        let Some(value) = cell(line, at) else {
            continue;
        };
        let Ok(stated) = value.parse::<usize>() else {
            continue;
        };
        assert!(
            legitimate.contains(&stated),
            "README's `Tools` column says {stated} on the row `{}`, and no combination of \
             servers serves {stated} ({}).",
            line.trim(),
            counts
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(" + ")
        );
    }

    // `# expect: N` beside a piped `tools/list`.
    let mut checked = 0;
    for (at, _) in readme.match_indices("# expect: ") {
        let rest = readme.get(at + "# expect: ".len()..).unwrap_or_default();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let Ok(stated) = digits.parse::<usize>() else {
            continue;
        };
        checked += 1;
        assert!(
            legitimate.contains(&stated),
            "README tells the reader to `# expect: {stated}` from a tool listing, and no \
             server serves {stated} tools."
        );
    }
    assert!(
        checked > 0,
        "the README no longer has an `# expect: N` line, so this half of the guard is \
         checking nothing — either restore the check-it-runs command or delete this"
    );
}

/// Every document that states how many *programs* exist must state the real number.
///
/// The sibling above guards tool counts. Nothing guarded binary counts, and on
/// 2026-08-16 that cost more than a wrong sentence.
///
/// `tn-interieur-mcp` was built, documented and merged in M5. Ten documents and
/// two build files went on saying seven — including `scripts/package-release.sh`
/// and the `Dockerfile`, which are not prose but *the lists that decide what
/// ships*. Every archive and every container image would have been one server
/// short, and nothing would have failed: a binary nobody names is a binary
/// nobody misses. The README meanwhile said "seven programs" directly above a
/// table with eight rows in it.
///
/// So this is not a documentation-tidiness test. It is the guard that would
/// have turned a silent release defect into a red build. The two build files
/// now derive their lists from `servers/` instead of repeating them; this holds
/// the prose to the same source of truth.
/// `crates` is checked alongside, because it was the unguarded twin.
///
/// Every argument above applied to `crates/` word for word, and nothing checked
/// it: "the eleven library crates" and "The eleven crates in `crates/`" were
/// headings above tables that the count guards never read, in the two documents
/// that are the inventory. Both are now generated, so they cannot go stale — but
/// the count is stated in six other places that are not.
#[test]
fn every_document_that_states_a_program_count_states_a_real_one() {
    let documents = published_prose();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let directories = |dir: &str| -> usize {
        let path = root.join(dir);
        std::fs::read_dir(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .count()
    };

    // Read from the tree rather than from a constant here, so this test cannot
    // become the eleventh place that says seven.
    let servers = directories("servers");
    let crates = directories("crates");
    assert!(
        servers > 1 && crates > 1,
        "found {servers} server and {crates} crate directories — the walk is broken"
    );

    // Absence is its own drift: the README must state it, not merely avoid
    // stating it wrongly.
    let readme = documents
        .iter()
        .find(|(path, _)| path == "README.md")
        .map(|(_, text)| text.as_str())
        .expect("README.md is in the published prose");
    assert!(
        states_count(readme, &format!("{} programs", spelled(servers)))
            || states_count(readme, &format!("{servers} programs")),
        "README never says how many programs there are, and there are {servers}"
    );

    // Each noun group with its directory, its real count, and the `in \`dir/\``
    // phrasing that names it.
    let subjects: [(usize, &str, &[&str]); 2] = [
        (
            servers,
            "servers/",
            &["binaries", "programs", "server programs"],
        ),
        (
            crates,
            "crates/",
            &["crates", "library crates", "shared crates"],
        ),
    ];

    for (path, text) in &documents {
        let text = &collapse_whitespace(text);
        for (real, dir, nouns) in subjects {
            // Rule 1: a count larger than the number of directories is
            // impossible under any reading, subset or total.
            for wrong in (real + 1)..=24_usize {
                for noun in nouns {
                    for phrase in [
                        format!("{wrong} {noun}"),
                        format!("{} {noun}", spelled(wrong)),
                    ] {
                        assert!(
                            !collapsed_states_count(text, &phrase),
                            "`{path}` says `{phrase}`, but only {real} directories exist \
                             under {dir}"
                        );
                    }
                }
            }

            // Rule 2: phrasings that can only mean *all* of them must say the
            // real number. A bare `N binaries` is deliberately not checked —
            // `dependency-matrix.md` says "anything two binaries need moves down
            // into a crate" and "five binaries are 26 lines long", and both are
            // true statements about a subset. Flagging those would make the
            // guard something people delete rather than something they trust.
            for wrong in 1..=24_usize {
                if wrong == real {
                    continue;
                }
                for noun in nouns {
                    for shape in [
                        format!("all {wrong} {noun}"),
                        format!("all {} {noun}", spelled(wrong)),
                        format!("the {wrong} {noun}"),
                        format!("the {} {noun}", spelled(wrong)),
                        format!("there are {wrong} {noun}"),
                        format!("there are {} {noun}", spelled(wrong)),
                        format!("{wrong} {noun} are built"),
                        format!("{} {noun} are built", spelled(wrong)),
                        format!("{wrong} {noun} in `{dir}`"),
                        format!("{} {noun} in `{dir}`", spelled(wrong)),
                    ] {
                        assert!(
                            !collapsed_states_count(text, &shape),
                            "`{path}` says `{shape}`. {real} directories exist under {dir}"
                        );
                    }
                }
            }
        }
    }
}

/// Does `text` state exactly this count?
///
/// Case-insensitive, because prose capitalises at a sentence start —
/// `dependency-matrix.md` drifted as "Nine tools", mid-table.
///
/// Boundary-aware on the left, and both false positives it prevents were
/// produced by earlier drafts of this very function:
///
/// - `3 tools` matches inside `13 tools`, so a digit before the match
///   disqualifies it;
/// - `one tools` matches inside **`twenty-one tools`**, so a *hyphen* before
///   the match disqualifies it too. Spelled compounds are hyphenated, which
///   makes `-` part of the numeral rather than a separator.
fn states_count(text: &str, phrase: &str) -> bool {
    collapsed_states_count(&collapse_whitespace(text), phrase)
}

/// [`states_count`] for a text already collapsed. A test that looks for a thousand phrases
/// collapses each document once instead of a thousand times: minutes of the gate.
fn collapsed_states_count(text: &str, phrase: &str) -> bool {
    text.match_indices(&collapse_whitespace(phrase))
        .any(|(at, _)| {
            text.get(..at)
                .and_then(|before| before.chars().next_back())
                .is_none_or(|c| !c.is_alphanumeric() && c != '-')
        })
}

/// Every way this codebase writes one number: `2898`, `2,898`, `2_898`.
///
/// Three renderings because three are in use — plain in prose and JSON, comma-grouped in
/// tables, underscore-grouped in Rust literals. Generated rather than listed per figure, so
/// a superseded number is banned in the spellings it might appear in rather than the one
/// whoever wrote the ban happened to be looking at.
fn spellings_of(number: u32) -> Vec<String> {
    let plain = number.to_string();
    let grouped = |sep: char| {
        let digits: Vec<char> = plain.chars().rev().collect();
        let mut out: Vec<char> = Vec::new();
        for (i, c) in digits.iter().enumerate() {
            if i > 0 && i.is_multiple_of(3) {
                out.push(sep);
            }
            out.push(*c);
        }
        out.iter().rev().collect::<String>()
    };
    // Deduplicated by membership, not `Vec::dedup`, which removes only *consecutive*
    // repeats and was correct here only because the three happened to be adjacent.
    let mut all: Vec<String> = Vec::new();
    for spelling in [plain.clone(), grouped(','), grouped('_')] {
        if !all.contains(&spelling) {
            all.push(spelling);
        }
    }
    all
}

/// Whether `line` states `spelling` as a whole number rather than as part of a longer one.
///
/// A bare `contains` would match `2898` inside `12898`, and this guard walks source as well
/// as prose. An identifier such as `x2898` is excluded; a bare id like `/dataset/2898` is not
/// distinguishable from a stated number and would be flagged, which has not happened. So the match must be the **entire** number-like token at that
/// position: expand over digits and the two group separators, and require what comes out
/// equals the spelling.
///
/// # The first version rejected the case it was written for
///
/// It treated `,` as never-a-boundary, to stop `2,897` matching inside `12,897`. In Rust the
/// character after a struct-field number is a comma of a different kind — `dataset_count:
/// 2_898,` — so the check refused the one line this ban exists to catch. Found by restoring
/// the defect and watching the guard pass, which is the only reason to do that.
fn states_number(line: &str, spelling: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    // A separator continues a number only when a digit follows it in the direction of
    // travel. Without that, the Rust trailing comma in `dataset_count: 2_898,` reads as part
    // of the number and the match is discarded -- which is exactly what happened.
    let sep = |i: usize| chars.get(i).is_some_and(|c| *c == ',' || *c == '_');
    line.match_indices(spelling).any(|(at, _)| {
        let start = line.get(..at).map_or(0, |s| s.chars().count());
        let end = start + spelling.chars().count();
        // Expand over the whole number-like run, then demand it is exactly the spelling.
        let mut lo = start;
        while lo > 0 && (digit(lo - 1) || (lo >= 2 && sep(lo - 1) && digit(lo - 2))) {
            lo -= 1;
        }
        let mut hi = end;
        while digit(hi) || (sep(hi) && digit(hi + 1)) {
            hi += 1;
        }
        if lo != start || hi != end {
            return false;
        }
        // And not glued to an identifier on either side.
        let outside = |c: Option<&char>| c.is_none_or(|c| !c.is_alphanumeric() && *c != '_');
        outside(lo.checked_sub(1).and_then(|i| chars.get(i))) && outside(chars.get(hi))
    })
}

// ------------------------------------------- what the documents say about the tree

/// Backticked spans of `text`, in order.
fn backticked(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

/// A span that reads as a path into this tree: has a `/`, ends in `.rs`, is one token.
fn looks_like_a_source_path(span: &str) -> bool {
    span.ends_with(".rs")
        && span.contains('/')
        && !span.contains(char::is_whitespace)
        && !span.contains(['*', '<', '{'])
        && !span.contains("::")
}

/// Every source file a document names by path exists.
///
/// `TESTING-STRATEGY.md` pointed at `tn-mcp-remote/tests/edge.rs`, which is one directory
/// short of the file. Nothing checked it: `check-docs.sh` resolves markdown links and this
/// suite checked counts, so a path in backticks was prose to both. Bare basenames are out of
/// scope on purpose — eight `main.rs` and eight `error.rs` make "does it exist" the wrong
/// question — and the crate-relative paths in released changelog sections are excluded with
/// the rest of released history.
#[test]
fn every_source_path_a_document_names_exists() {
    let root = tn_conformance::root();
    let mut checked = 0_usize;
    let mut missing = Vec::new();
    for (name, text) in published_documents() {
        for span in backticked(&text).filter(|s| looks_like_a_source_path(s)) {
            checked += 1;
            if !root.join(span).is_file() {
                missing.push(format!("{name}: `{span}`"));
            }
        }
    }
    assert!(
        checked > 20,
        "only {checked} source paths found across the documents; the scan is broken, not the tree"
    );
    assert!(
        missing.is_empty(),
        "these documents name source files that do not exist:\n  {}",
        missing.join("\n  ")
    );
}

/// Every test a document places in a file is defined in that file.
///
/// `COMPATIBILITY.md` said `every_prescribed_tool_has_a_recorded_outcome` lived in
/// `tests/conformance/tests/protocol.rs`. The file exists, so a path check passes it; the
/// function has never been there, so a reader sent to it finds nothing. The phrase shape is
/// `` `ident` in `file.rs` `` — two of them in the documents when this was written, one
/// right — and the check is that some file the citation could mean contains `fn ident`.
///
/// Case-preserving whitespace collapse, because `collapse_whitespace` lowercases and
/// identifiers do not.
#[test]
fn every_test_a_document_places_in_a_file_is_defined_there() {
    let root = tn_conformance::root();
    let mut sources = Vec::new();
    tn_conformance::rust_sources(&root, &mut sources);

    let is_ident = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let mut phrases = 0_usize;
    let mut misplaced = Vec::new();
    for (name, text) in published_documents() {
        let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let spans: Vec<&str> = backticked(&joined).collect();
        // Adjacent spans separated by exactly " in ".
        for pair in spans.windows(2) {
            let [ident, file] = pair else { continue };
            if !is_ident(ident) || !file.ends_with(".rs") {
                continue;
            }
            let glue = format!("`{ident}` in `{file}`");
            if !joined.contains(&glue) {
                continue;
            }
            phrases += 1;
            let candidates: Vec<std::path::PathBuf> = if file.contains('/') {
                vec![root.join(file)]
            } else {
                sources
                    .iter()
                    .filter(|p| p.file_name().and_then(|n| n.to_str()) == Some(*file))
                    .cloned()
                    .collect()
            };
            let defined = candidates.iter().any(|p| {
                std::fs::read_to_string(p).is_ok_and(|src| src.contains(&format!("fn {ident}(")))
            });
            if !defined {
                misplaced.push(format!("{name}: `{ident}` is not defined in `{file}`"));
            }
        }
    }
    assert!(
        phrases > 0,
        "no `ident` in `file.rs` phrases found; the scan is broken"
    );
    assert!(
        misplaced.is_empty(),
        "these documents send a reader to a file for a test it does not hold:\n  {}",
        misplaced.join("\n  ")
    );
}

// ------------------------------------------- the specs' own prescribed names

/// Transcribed from § 5 of each spec as uploaded, not from any later
/// revision of them — the point is to measure against what was asked for.
const PRESCRIBED: [(&str, &str); 33] = [
    ("MCP-01", "searchdatasets"),
    ("MCP-01", "getdatasetdetails"),
    ("MCP-01", "getresourceschema"),
    ("MCP-01", "queryresourcerows"),
    ("MCP-01", "listorganizations"),
    ("MCP-01", "listthemes"),
    ("MCP-01", "getdownloadlink"),
    ("MCP-02", "getclimateobservations"),
    ("MCP-02", "getcropproduction"),
    ("MCP-02", "getwaterresources"),
    ("MCP-02", "listagriculturalcooperatives"),
    ("MCP-03", "searchstatisticalcubes"),
    ("MCP-03", "listcubedimensions"),
    ("MCP-03", "resolvedimensionelement"),
    ("MCP-03", "getobservations"),
    ("MCP-03", "refreshcatalogue"),
    ("MCP-04", "findneareststops"),
    ("MCP-04", "liststopsbyarea"),
    ("MCP-04", "findtaxilines"),
    ("MCP-05", "findculturalinstitutions"),
    ("MCP-05", "findculturalevents"),
    ("MCP-07", "listenvironmentfiles"),
    ("MCP-07", "getfilemetadata"),
    ("MCP-07", "queryenvironmentrecords"),
    ("MCP-07", "refreshenvironmentcatalogue"),
    ("MCP-08", "searchpetroleumcontracts"),
    ("MCP-08", "getenergybalance"),
    ("MCP-08", "getminingproduction"),
    ("MCP-08", "getusefuladdresses"),
    ("MCP-09", "listpublicdatasets"),
    ("MCP-09", "getdatasetinventorydetails"),
    ("MCP-09", "searchinventorybytheme"),
    ("MCP-09", "listopeninventories"),
];

/// What the ledger says became of one prescribed name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// Shipped, under these `snake_case` names.
    Ships(Vec<String>),
    /// Not built, or not a tool: refused with a reason.
    Refused,
}

/// The ledger in `COMPATIBILITY.md`, parsed: prescribed name → outcome.
///
/// Rows are lines opening with a single backticked name. The outcome cell is classified by
/// what it opens with, emphasis stripped — and **a phrasing this does not know is a panic,
/// not a skip.** That is the anti-exemption property: a new way of saying "built" or
/// "refused" must be classified on purpose, because a row that is silently neither is a row
/// the spec guard silently stops checking.
///
/// Shipped names are the identifier-shaped spans before the first clause break, so
/// `ships as **`list_themes`**, backed by `group_list`` yields one name and not two. Each must
/// be in the golden surface; if that heuristic ever grabs a non-tool, this fails loudly rather
/// than widening what the spec guard accepts.
///
/// Only prescribed names are classified. The section also carries rows for tools the specs
/// never asked for — `read_tabular_resource` is one — whose cells describe rather than
/// classify, and the first run of this panicked on exactly that row. Skipping them is safe
/// because the caller asserts the classified key set equals `PRESCRIBED`: a prescribed row
/// cannot be skipped without that assertion naming it.
fn ledger() -> std::collections::BTreeMap<String, Outcome> {
    let prescribed: std::collections::BTreeSet<&str> = PRESCRIBED.iter().map(|(_, n)| *n).collect();
    let root = tn_conformance::root();
    let text = std::fs::read_to_string(root.join("docs/01-program/COMPATIBILITY.md"))
        .expect("COMPATIBILITY.md");
    let section = text
        .split("\n## Every tool the original specs named")
        .nth(1)
        .expect("the ledger section");
    let golden = std::fs::read_to_string(root.join("tests/conformance/golden/tool-surface.txt"))
        .expect("golden surface");
    let surface: std::collections::BTreeSet<&str> = golden
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(1))
        .collect();

    let mut out = std::collections::BTreeMap::new();
    for line in section.lines() {
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some((name, rest)) = rest.split_once("` | ") else {
            continue;
        };
        if name.contains(['`', ' ']) || !prescribed.contains(name) {
            continue;
        }
        let cell = rest.trim_end_matches('|').trim();
        let opening = cell.replace('*', "").to_lowercase();
        let outcome = if opening.starts_with("ships as") || opening.starts_with("merged into") {
            let head = cell.split(['.', ',', ';', '—']).next().unwrap_or(cell);
            let names: Vec<String> = head
                .split('`')
                .skip(1)
                .step_by(2)
                .filter(|s| s.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
                .map(str::to_owned)
                .collect();
            assert!(
                !names.is_empty(),
                "ledger row `{name}` ships but names no tool: {cell}"
            );
            for shipped in &names {
                assert!(
                    surface.contains(shipped.as_str()),
                    "ledger row `{name}` says it ships as `{shipped}`, which is not in the golden \
                     surface — either the ledger is wrong or the clause-break heuristic grabbed \
                     a word that is not a tool"
                );
            }
            Outcome::Ships(names)
        } else if opening.starts_with("not built") || opening.starts_with("not a tool") {
            Outcome::Refused
        } else {
            panic!(
                "ledger row for `{name}` opens with a phrase this guard cannot classify: {cell}\n\
                 Rows open with `ships as`, `merged into`, `not built` or `not a tool`. A new \
                 phrasing must be added here deliberately, never ignored."
            );
        };
        out.insert(name.to_owned(), outcome);
    }
    out
}

/// The `## 0.1 Implementation status` block of one spec, or empty if it has none.
fn status_block(spec: &str) -> (String, String) {
    let dir = tn_conformance::root().join("docs/02-server-specs");
    let mut matches: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("docs/02-server-specs")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&format!("{spec}-")))
        })
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "exactly one spec file for {spec}: {matches:?}"
    );
    let path = matches.remove(0);
    let name = path
        .strip_prefix(tn_conformance::root())
        .unwrap_or(&path)
        .display()
        .to_string();
    let text = std::fs::read_to_string(&path).expect("spec readable");
    let Some(start) = text.lines().position(|l| {
        let t = l.trim_start_matches('#').trim();
        (l.starts_with("## ") || l.starts_with("### ")) && t.starts_with("0.1")
    }) else {
        return (name, String::new());
    };
    let block: Vec<&str> = text
        .lines()
        .skip(start + 1)
        .take_while(|l| !l.starts_with("## "))
        .collect();
    (name, block.join("\n"))
}

/// No spec's § 0.1 block contradicts the ledger, in either direction.
///
/// # A second copy of the ledger, unguarded
///
/// Every spec restates its tools' outcomes in an implementation-status block. The ledger in
/// `COMPATIBILITY.md` has been guarded since the day a prescribed name was found with no
/// recorded outcome; the blocks never were, and three drifted: MCP-04 said the taxi tool was
/// *"still not built"* while `find_taxi_lines` sat in the golden surface, and MCP-02's table
/// said `*not built*` for two tools that line 84 of the same file said ship. Anyone auditing
/// "what is left" from the specs would have been told the opposite of the truth.
///
/// # The rule, as measured rather than as first drafted
///
/// - A **status table** — a table whose header's second cell says *implemented as* or
///   *shipped as* — is judged by its **status cell only**. The Notes cell is narrative, and
///   MCP-01's says *"this row said not built until 2026-08-16"* about a tool that ships.
/// - In a status cell, *not built* / *not a tool* means the ledger must say Refused;
///   otherwise every identifier in the cell must be one the ledger says it ships as. That is
///   what makes this bidirectional: a ledger row flipped to "not built" while the spec still
///   names the tool fails too.
/// - In **prose**, whitespace-collapsed, a *not built* / *not a tool* must sit with at least
///   one prescribed name, and each must be Refused. Naming a dataset slug is not naming a
///   tool: that was MCP-04's sentence exactly.
/// - **Inverse:** every name the ledger says ships must appear in its spec's block at all.
/// - Scope is the specs with rows in `PRESCRIBED`, so MCP-06 — whose ledger rows are
///   descriptive rather than named — is out by construction, not by exemption. Triggers are
///   the two phrases and nothing broader: *"refused"* appears in three reversed-refusal
///   narratives and *"unbuilt"* names nothing.
#[test]
fn every_status_block_agrees_with_the_ledger() {
    let ledger = ledger();
    let prescribed: std::collections::BTreeSet<&str> = PRESCRIBED.iter().map(|(_, n)| *n).collect();
    let recorded: std::collections::BTreeSet<&str> = ledger.keys().map(String::as_str).collect();
    assert_eq!(
        recorded, prescribed,
        "the ledger's rows and PRESCRIBED disagree — a name was added to one and not the other"
    );

    let triggered = |cell: &str| cell.contains("not built") || cell.contains("not a tool");
    let idents = |cell: &str| -> Vec<String> {
        cell.split('`')
            .skip(1)
            .step_by(2)
            .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
            .map(str::to_owned)
            .collect()
    };

    let mut specs: Vec<&str> = PRESCRIBED.iter().map(|(s, _)| *s).collect();
    specs.dedup();
    let mut offenders = Vec::new();
    for spec in specs {
        let (file, block) = status_block(spec);

        // Status tables, row by row, by status cell.
        let mut in_status_table = false;
        for (i, line) in block.lines().enumerate() {
            if !line.starts_with('|') {
                in_status_table = false;
                continue;
            }
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [first, status, ..] = cells.as_slice() else {
                continue;
            };
            let head = status.replace('*', "").to_lowercase();
            if head.contains("implemented as") || head.contains("shipped as") {
                in_status_table = true;
                continue;
            }
            if !in_status_table || first.starts_with("---") {
                continue;
            }
            let Some(name) = first.strip_prefix('`').and_then(|f| f.strip_suffix('`')) else {
                continue;
            };
            let Some(outcome) = ledger.get(name) else {
                continue;
            };
            let status_plain = status.replace('*', "").to_lowercase();
            match outcome {
                Outcome::Refused => {
                    if !triggered(&status_plain) {
                        offenders.push(format!(
                            "{file} § 0.1 (block line {}): `{name}` is refused in the ledger but its \
                             status cell reads `{status}`",
                            i + 1
                        ));
                    }
                }
                Outcome::Ships(shipped) => {
                    if triggered(&status_plain) {
                        offenders.push(format!(
                            "{file} § 0.1 (block line {}): `{name}` ships as {} but its status cell \
                             reads `{status}`",
                            i + 1,
                            shipped.join(" + ")
                        ));
                    } else {
                        for ident in idents(status) {
                            if !shipped.contains(&ident) {
                                offenders.push(format!(
                                    "{file} § 0.1 (block line {}): `{name}`'s status cell names \
                                     `{ident}`, which the ledger does not list for it ({})",
                                    i + 1,
                                    shipped.join(" + ")
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Prose: every paragraph that is not a table.
        let prose: String = block
            .split("\n\n")
            .filter(|para| !para.trim_start().starts_with('|'))
            .collect::<Vec<_>>()
            .join("\n\n");
        let collapsed = collapse_whitespace(&prose);
        for sentence in collapsed.split(['.', '\n']).filter(|s| triggered(s)) {
            let named: Vec<String> = idents(sentence)
                .into_iter()
                .filter(|n| ledger.contains_key(n))
                .collect();
            if named.is_empty() {
                offenders.push(format!(
                    "{file} § 0.1: a sentence says something is not built and names no prescribed \
                     tool, so the claim cannot be checked against the ledger: \"{}\"",
                    sentence.trim()
                ));
            }
            for n in named {
                if let Some(Outcome::Ships(shipped)) = ledger.get(&n) {
                    offenders.push(format!(
                        "{file} § 0.1: prose says `{n}` is not built; the ledger says it ships as {}",
                        shipped.join(" + ")
                    ));
                }
            }
        }

        // Inverse: what ships must be mentioned.
        for (s, name) in PRESCRIBED {
            if s != spec {
                continue;
            }
            if let Some(Outcome::Ships(shipped)) = ledger.get(name)
                && !block.contains(&format!("`{name}`"))
            {
                offenders.push(format!(
                    "{file} § 0.1 never mentions `{name}`, which the ledger says ships as {}",
                    shipped.join(" + ")
                ));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "spec status blocks disagree with the ledger in COMPATIBILITY.md:\n  {}\n\n\
         The ledger is the record; a block that says otherwise sends an auditor to build \
         something that exists or to rely on something refused.",
        offenders.join("\n  ")
    );
}

/// Every tool the original nine specs named must have a recorded outcome.
///
/// The nine server specs uploaded on 2026-07-31 name 33 tools. Most ship
/// under different names; the rest were refused with a reason, or are blocked
/// by portals that do not answer — all defensible, and all worthless unless a
/// reader can find out which is which. (An earlier version of this comment
/// counted them, and the count was stale within a fortnight. `ledger()` above
/// classifies each row; the tallies live nowhere else.)
///
/// The per-spec § 0.1 blocks did not deliver that. They were written from
/// GitHub issue #28 rather than from the specs' own § 5 lists, so two names —
/// `listagriculturalcooperatives` and `liststopsbyarea` — had no outcome
/// anywhere and nobody noticed for weeks. This test makes that failure mode a
/// build failure: `COMPATIBILITY.md` must mention every prescribed name.
///
/// It deliberately does *not* check what the outcome says. A test cannot judge
/// whether "not built" is well-reasoned; it can insist the question was
/// answered somewhere a reader will find it.
#[test]
fn every_prescribed_tool_has_a_recorded_outcome() {
    let ledger = include_str!("../../../docs/01-program/COMPATIBILITY.md");
    let mut missing: Vec<&str> = Vec::new();
    for (spec, name) in PRESCRIBED {
        if !ledger.contains(name) {
            missing.push(name);
            eprintln!("{spec} § 5 named `{name}`, and COMPATIBILITY.md never mentions it");
        }
    }
    assert!(
        missing.is_empty(),
        "{} of {} prescribed tools have no recorded outcome: {}. \
         Add each to `## Every tool the original specs named` — shipped under a new name, \
         refused with a reason, or blocked with its issue.",
        missing.len(),
        PRESCRIBED.len(),
        missing.join(", ")
    );
}

// ------------------------------------------- the coverage figure, in one place

/// The culture catalogue is answered from a list published with the program (ADR-0040), and
/// three documents say how large it is. They say what the list holds.
#[test]
fn the_documents_state_the_size_of_the_recorded_culture_list() {
    let (datasets, files, tables) = tn_ckan_client::RecordedCatalogue::openculture()
        .expect("the recorded list reads")
        .size();
    for (page, said) in [
        (
            "docs/02-server-specs/MCP-05-openculture-gov-tn-5.md",
            format!("{datasets} datasets with {files} files, {tables} of them loaded as tables"),
        ),
        (
            "docs/04-ops-reference/TOOL-REFERENCE.md",
            format!("The culture portal has {tables} queryable tables"),
        ),
        (
            "DATA-NOTICES.txt",
            format!("{datasets} datasets, as listed on"),
        ),
    ] {
        let text = std::fs::read_to_string(tn_conformance::root().join(page)).expect(page);
        assert!(text.contains(&said), "{page} does not say `{said}`");
    }
}

/// The one figure this project repeats most, checked against the tree.
///
/// # Why this test exists
///
/// **DataStore coverage on the national catalog lived in fourteen places and was
/// wrong in all of them.** `73 / 971` — 7.5% — came from a sample that
/// over-represented the queryable slice by a factor of two; a full enumeration
/// on 2026-08-17 found **192 of 5,157**, 3.72%.
///
/// The sweep in `REVERIFY-2026-08-17.md` recorded that correction a day before
/// the fourteen copies were fixed, and **the correction did not propagate**.
/// Finding a fact wrong once is not the same as fixing it when it lives in
/// fourteen places, which is exactly the argument of #56 applied to a number
/// rather than to a tool count.
///
/// So the number now has a source of truth — `PortalProfile`'s
/// `datastore_coverage` — and this fails when prose disagrees with it.
///
/// # What it checks, and what it deliberately does not
///
/// It checks the two places a **model** is told the figure: the server
/// instructions every client receives on connect, and the tool description that
/// explains why a resource is not queryable. Those are the copies that reach a
/// user, and they are the ones that were wrong.
///
/// It does not walk all prose looking for percentages. Too many percentages in
/// this repository measure something else — Solr field sparsity, PDF text-layer
/// coverage, portal availability — and a guard that cannot tell them apart would
/// be exempted into uselessness within a month. The narrow check that cannot be
/// argued with beats the broad one that gets muted.
#[tokio::test]
async fn the_coverage_figure_a_model_is_told_matches_the_tree() {
    let coverage =
        tn_ckan_server::PortalProfile::of(tn_ckan_server::PortalId::DataGovTn).datastore_coverage;
    let share = coverage
        .share_percent()
        .expect("the national catalog's coverage is measured");
    let stated = format!("{share:.1}%");

    // No portal is contacted: `connect(&[])` builds a registry with no clients,
    // and `get_info` reads static text.
    let server = tn_ckan_server::CkanMcpServer::new(
        "tn-opendata-mcp",
        std::sync::Arc::new(tn_ckan_server::PortalRegistry::connect(&[]).await),
    );
    let instructions = server
        .get_info()
        .instructions
        .expect("the server ships instructions");
    assert!(
        instructions.contains(&stated),
        "the server instructions do not state `{stated}`, the figure `PortalProfile` holds. \
         Every client is told this on connect, and it was `7.5%` — twice the real value — \
         for a fortnight after a full enumeration had refuted it.\n\ninstructions:\n{instructions}"
    );

    let described = coverage.describe();
    assert!(
        described.contains(&stated),
        "`DatastoreCoverage::describe` renders `{described}`, which does not contain \
         `{stated}`. It used to round to whole percent, which turned 3.72% into `4%`."
    );
}

/// The superseded figure must not come back.
///
/// A narrow, high-signal ban: the exact string that was wrong. Documents that
/// legitimately *record* the correction are listed, and the list is short enough
/// to read — if it grows, that is the signal that this ban has outlived its
/// usefulness rather than that another exemption is needed.
#[test]
fn the_superseded_coverage_figure_appears_only_where_its_correction_is_recorded() {
    // These record history and must keep the old figure to make sense of it.
    const RECORDS_THE_CORRECTION: &[&str] = &[
        "CHANGELOG.md",
        "REVERIFY-2026-08-17.md",
        "RECON-2026-08.md",
        "KNOWN-LIMITATIONS.md",
        "profile.rs",
        "decisions_live.rs",
        "documented_counts.rs",
    ];

    let mut offenders = Vec::new();
    for (path, text) in published_prose() {
        // `path` may carry a section suffix — `CHANGELOG.md (## Unreleased)` —
        // so the file name is matched inside it rather than at the end.
        if RECORDS_THE_CORRECTION
            .iter()
            .any(|name| path.contains(name))
        {
            continue;
        }
        if text.contains("7.5%") || text.contains("73 of 971") {
            offenders.push(path);
        }
    }

    assert!(
        offenders.is_empty(),
        "`7.5%` or `73 of 971` is back in {offenders:?}. DataStore coverage on the national \
         catalog is {} ({}), measured by enumerating every resource, and held by \
         `NATIONAL_DATASTORE_COVERAGE`. The 7.5% was a 971-resource sample of a 5,157-resource \
         catalogue and it reached fourteen places, including what every client is told on \
         connect.",
        tn_ckan_server::NATIONAL_DATASTORE_COVERAGE
            .ratio_label()
            .unwrap_or_default(),
        tn_ckan_server::NATIONAL_DATASTORE_COVERAGE
            .share_label()
            .unwrap_or_default()
    );
}

/// Every tool the family serves must be findable in the README, and described in the tool
/// reference the README points at.
///
/// The count guards above check the *numbers* and passed while this was wrong.
/// `README.md` § 7 was headed "all thirty-five tools" over
/// `#### tn-opendata-mcp (20 tools)`, and both numerals were correct — the golden
/// surface holds exactly 35, split 20/6/5/4. What they cannot see is that the
/// table underneath held seventeen rows plus a note about `search` and `fetch`,
/// and **`find_agricultural_cooperatives` appeared nowhere in the file at all**.
/// A shipped tool that no reader of the README can discover, behind two
/// perfectly accurate headings.
///
/// The full tables now live in `docs/04-ops-reference/TOOL-REFERENCE.md` (#405); the README
/// keeps a line for the tools used most and names the rest under
/// `## The tools you will use most`. Both files are held to the whole surface, so the move
/// cannot lose a name from either.
///
/// So this asks the question the numerals cannot: is each name *there*. Matched
/// backticked, because that is how the README writes a tool name, and matching
/// bare would let the prose word "search" satisfy the check for the tool.
///
/// It carries no weight for `search` and `fetch` themselves — they are
/// documented once collectively rather than per server, and their names are
/// common enough that the assertion is nearly free. That is stated rather than
/// worked around: the twenty-seven distinctive names are what this defends.
#[tokio::test]
async fn every_tool_the_family_serves_appears_in_the_readme() {
    let surfaces = surfaces().await;
    let documents = [
        ("README.md", include_str!("../../../README.md")),
        (
            "docs/04-ops-reference/TOOL-REFERENCE.md",
            include_str!("../../../docs/04-ops-reference/TOOL-REFERENCE.md"),
        ),
    ];

    let mut missing = Vec::new();
    for (path, text) in documents {
        for surface in &surfaces {
            for tool in &surface.tools {
                let name = &tool.name;
                if !text.contains(&format!("`{name}`")) {
                    missing.push(format!("{path}: {} {name}", surface.server));
                }
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these tools ship and a document a reader is pointed at never names them:\n{}\n\n\
         The README names every tool under `## The tools you will use most`, and \
         TOOL-REFERENCE.md is the reference it links to. A tool absent from either is a \
         tool nobody outside this repository knows exists.",
        missing.join("\n")
    );

    assert!(
        documents.iter().any(|(path, text)| *path == "README.md"
            && text.contains("](docs/04-ops-reference/TOOL-REFERENCE.md)")),
        "the README no longer links to docs/04-ops-reference/TOOL-REFERENCE.md, where each \
         tool's arguments are described"
    );
}

/// No source comment may claim more servers than `servers/` holds.
///
/// The prose guards above walk markdown only, so five Rust doc comments put the
/// figure at **one more than the tree holds** — in `tn-cache`, `tn-http` and
/// three `tn-mcp-common` modules, including the rationale for the instructions
/// text every client is sent — for as long as there have been eight.
///
/// Only counts *larger* than the real one are refused, which is the same
/// asymmetry the noun guard above uses and for the same reason: "four servers"
/// is a true statement about a subset and flagging it would make this a guard
/// people delete. Ordinals are untouched, so `archive_readme.rs`'s "a ninth
/// server would have shipped an archive holding nine binaries" — a
/// counterfactual, and the reason that guard exists — still reads as written.
#[test]
fn no_source_comment_claims_more_servers_than_the_tree_holds() {
    let root = tn_conformance::root();
    let real = std::fs::read_dir(root.join("servers"))
        .expect("servers/ exists")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .count();
    assert!(
        real > 1,
        "found {real} server directories — the walk is broken"
    );

    let mut files = Vec::new();
    tn_conformance::rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );

    let mut offenders = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        // Over the whole file with whitespace collapsed, not per line: `//!` prose wraps at
        // ninety columns, and a per-line `contains` cannot see `nine\n//! servers` -- the
        // defect `states_count` was fixed for, left here in the same commit.
        let collapsed = collapse_whitespace(&text);
        {
            for wrong in (real + 1)..=24_usize {
                for phrase in [
                    format!("{wrong} servers"),
                    format!("{} servers", spelled(wrong)),
                ] {
                    if collapsed.contains(&phrase) {
                        offenders.push(format!(
                            "{}: `{phrase}`",
                            file.strip_prefix(&root).unwrap_or(file).display()
                        ));
                    }
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "these comments claim more servers than exist — `servers/` holds {real}:\n{}",
        offenders.join("\n")
    );
}

/// Figures superseded on 2026-08-20 must appear only where their correction is.
///
/// Same shape as `the_superseded_coverage_figure_appears_only_where_its_correction_is_recorded`
/// above, and for the same reason: a narrow, high-signal ban on the exact strings
/// that were wrong. Three of them, each a number that had been re-measured and
/// whose old value survived somewhere nobody looked:
///
/// - **`39 datasets`** for the road-safety subset. Re-measured 2026-08-17 as
///   **41**, recorded in `COMPATIBILITY.md` and in `decisions_live.rs`'s
///   `was: 41` — and still `39` in the MCP-06 spec, in
///   `interieur_server.rs`'s own module documentation, and in the
///   re-verification document *dated the day the 41 was taken*, under a heading
///   listing what that re-verification confirmed.
/// - **`2,898`** for the national catalogue, against `2,897` in seventeen
///   places including a unit-test assertion. All three `2,898`s — two in prose,
///   one written `2_898` in Rust and found a day later — were introduced inside
///   the two commits titled *"corrected in all fourteen places"*: an unrelated
///   digit changed while rewriting the cell beside it.
/// - **`24 governorates`** for the collective-taxi dataset, which is Tunisia's
///   governorate count and not this dataset's coverage. It contradicted its own
///   module header two functions above it.
///
/// Walks Rust as well as markdown, because two of the three lived in source.
/// `CHANGELOG.md` and the correction notes are reached the same way the guard
/// above reaches them: by naming the files whose job is to record history.
#[test]
fn the_figures_superseded_on_the_twentieth_appear_only_where_corrected() {
    /// Files whose purpose is to hold what a figure used to be.
    const RECORDS_THE_CORRECTION: &[&str] = &[
        "CHANGELOG.md",
        "REVERIFY-2026-08-17.md",
        "documented_counts.rs",
    ];
    /// A superseded **number**, and what replaced it.
    ///
    /// Separate from [`SUPERSEDED`] because a number is written more than one way and a ban
    /// on one spelling of it is a ban on one spelling of it. `2,898` was listed below as a
    /// literal, which caught the two markdown copies and was blind to the third — Rust
    /// writes the same number `2_898`, and that copy sat in `PortalProfile::of`, was copied
    /// into `PortalReport`, and was returned by `list_portals` to **every model that asked
    /// this family how large the national catalogue is**.
    ///
    /// The changelog entry recording the earlier sweep says `2,898` *"appeared exactly
    /// twice"*. There were three. The third was invisible for the same reason the wrapped
    /// tool count was invisible to `states_count`: the guard knew what to look for and not
    /// how the text is written. Two instances of one lesson in one file is enough to make
    /// it a rule — **ban the number, generate the spellings.**
    ///
    /// `5_157` is the national catalogue's resource total of the enumeration on 2026-08-17.
    /// The enumeration of 2026-12-21 counted 5,241, held with the share in
    /// `NATIONAL_DATASTORE_COVERAGE` (#486). The count beside it, 192, is not banned: it is
    /// also an address prefix and an issue number, and a ban that fires on those is
    /// muted within a month. The denominator is distinctive, so the old pair cannot return
    /// without it.
    ///
    /// The third field names the files that may state the number in addition to
    /// `RECORDS_THE_CORRECTION`. It is per ban: the files that hold dated evidence of the
    /// 5,157 enumeration have no reason to be exempt from the `2,898` ban or the phrase bans.
    const SUPERSEDED_NUMBERS: &[(u32, &str, &[&str])] = &[
        (
            2_898,
            "the national catalogue holds 2,897 datasets, as every other place says",
            &[],
        ),
        (
            5_157,
            "the national catalogue held 5,241 resources on 2026-12-21, of which 215 were \
             DataStore-active; quote them from `NATIONAL_DATASTORE_COVERAGE`",
            &[
                // Dated evidence keeps the figures it recorded: the 2026-08-17 enumeration
                // had 5,157 resources, and these say so because that is what was counted.
                "REVERIFY-2026-12-11.md",
                "REVERIFY-2026-12-21.md",
                "ADR-0009-handling-untrusted-portal-content.md",
                // The output of one recorded run of `list_portals`, made before the figure
                // moved.
                "CLIENT-VERIFICATION.md",
            ],
        ),
    ];

    /// The exact superseded string, and what replaced it.
    const SUPERSEDED: &[(&str, &str)] = &[
        (
            "39 datasets",
            "the road-safety subset is 41, re-measured 2026-08-17 across all 210 titles",
        ),
        (
            "1,251 lines across 24 governorates",
            "the collective-taxi dataset covers 19 governorates; 24 is Tunisia's total",
        ),
        (
            "92%",
            "4.1% of the national catalog's resources are DataStore-queryable (215 of 5,241, \
             2026-12-21), so the rest is about 96%; 92% was the complement of the superseded \
             7.5% sample (DOC-10)",
        ),
    ];

    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n == "target" || n == ".git")
                {
                    continue;
                }
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "md" || e == "rs") {
                out.push(path);
            }
        }
    }

    let root = tn_conformance::root();
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(
        files.len() > 100,
        "only {} files walked — the walk is broken and this guard checks nothing",
        files.len()
    );

    let mut offenders = Vec::new();
    for file in &files {
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if RECORDS_THE_CORRECTION.contains(&name) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        // Phrases are matched over the whitespace-collapsed file, because a 34-character
        // phrase wraps and a per-line search then stops matching -- silently. Numbers stay
        // per line: a number does not wrap, and the line is worth naming.
        let collapsed = collapse_whitespace(&text);
        for (stale, correction) in SUPERSEDED {
            if collapsed.contains(&collapse_whitespace(stale)) {
                offenders.push(format!(
                    "{}: `{stale}` — {correction}",
                    file.strip_prefix(&root).unwrap_or(file).display()
                ));
            }
        }
        for (number, line) in text.lines().enumerate() {
            for (stale, correction, exempt) in SUPERSEDED_NUMBERS {
                if exempt.contains(&name) {
                    continue;
                }
                for spelling in spellings_of(*stale) {
                    if states_number(line, &spelling) {
                        offenders.push(format!(
                            "{}:{}: `{spelling}` — {correction}",
                            file.strip_prefix(&root).unwrap_or(file).display(),
                            number + 1
                        ));
                    }
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "superseded figures are back:\n{}\n\n\
         Each was re-measured and corrected; a copy surviving somewhere is how the first \
         one lasted three days inside a document written to record that it had changed.",
        offenders.join("\n")
    );
}

/// The boundary rule, pinned — it was wrong twice while being written.
///
/// Both mistakes passed the suite, because a ban that matches nothing and a ban with nothing
/// to match look identical. The cases below are the ones that distinguish them.
#[test]
fn a_superseded_number_is_recognised_in_every_spelling_and_nothing_else() {
    assert_eq!(spellings_of(2_898), ["2898", "2,898", "2_898"]);
    // Under four digits the three spellings coincide, so there is one of them.
    assert_eq!(spellings_of(419), ["419"]);

    // The line this ban exists to catch. A Rust trailing comma is not a group separator,
    // and the first version treated it as one and refused the match.
    assert!(states_number(
        "                dataset_count: 2_898,",
        "2_898"
    ));
    assert!(states_number("| 2,898 datasets |", "2,898"));
    assert!(states_number("holds 2898 datasets", "2898"));
    assert!(states_number("(2_898)", "2_898"));

    // Part of a longer number is not a statement of this one.
    assert!(!states_number("12898 things", "2898"));
    assert!(!states_number("28980 things", "2898"));
    assert!(!states_number("112,898 things", "2,898"));
    assert!(!states_number("2,8987", "2,898"));
    // Nor part of an identifier.
    assert!(!states_number("let x2898 = 1;", "2898"));
    assert!(!states_number("resource_2898_id", "2898"));
}

/// Every `[workspace.dependencies]` entry is used by at least one member.
///
/// `async-trait` and `wiremock` sat there referenced by no member manifest and
/// no line of Rust — `wiremock` under a `# --- dev ---` heading, which reads as
/// "the test doubles this workspace uses" and named a crate nothing had ever
/// imported. Neither reached `Cargo.lock`, so nothing was being compiled or
/// audited; what they cost was a reader's belief that the workspace mocks HTTP.
///
/// A version claim with no consumer is the same shape as every other defect
/// this file guards: a fact written down that nothing can contradict.
#[test]
fn every_workspace_dependency_is_used_by_a_member() {
    let root = tn_conformance::root();
    let manifest =
        std::fs::read_to_string(root.join("Cargo.toml")).expect("the workspace manifest");

    let block = manifest
        .split("[workspace.dependencies]")
        .nth(1)
        .expect("the workspace declares shared dependencies")
        // Ends at the next top-level table.
        .split("\n[")
        .next()
        .expect("a section has a first part");

    // Only lines that *start* a declaration. A multi-line entry —
    // `reqwest = { version = "0.13", features = [\n    "json",\n] }` — puts its
    // features on indented continuation lines, and the first draft of this read
    // each of those as a dependency named `"json",`. Column zero is what
    // separates the two, and every entry in this manifest sits there.
    let declared: Vec<&str> = block
        .lines()
        .filter(|line| !line.starts_with([' ', '\t', '#']) && !line.trim().is_empty())
        .filter_map(|line| line.split(['=', '.']).next())
        .map(str::trim)
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .collect();
    assert!(
        declared.len() > 10,
        "only {} workspace dependencies parsed — the split is broken and this guard \
         checks nothing",
        declared.len()
    );

    // Every member manifest, concatenated. Which member uses a crate does not
    // matter; that none does is the finding.
    fn manifests(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n == "target" || n == ".git")
                {
                    continue;
                }
                manifests(&path, out);
            } else if path.file_name().is_some_and(|n| n == "Cargo.toml") {
                out.push(path);
            }
        }
    }
    let mut found = Vec::new();
    manifests(&root, &mut found);
    let members: Vec<&std::path::PathBuf> = found
        .iter()
        .filter(|p| p.parent() != Some(root.as_path()))
        .collect();
    assert!(
        members.len() > 10,
        "only {} member manifests found — the walk is broken",
        members.len()
    );
    let all: String = members
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<Vec<_>>()
        .join("\n");

    let unused: Vec<&&str> = declared
        .iter()
        .filter(|name| {
            // Both spellings a member may use: `name.workspace = true` and
            // `name = { workspace = true, features = [...] }`.
            !all.contains(&format!("{name}.workspace"))
                && !all.contains(&format!("{name} = {{ workspace"))
        })
        .collect();

    assert!(
        unused.is_empty(),
        "these `[workspace.dependencies]` entries are used by no member: {unused:?}\n\n\
         An entry with no consumer pins a version nothing resolves and tells a reader \
         the workspace depends on something it does not. Remove it, or add the member \
         that was meant to use it."
    );
}

/// A fixture directory must hold a fixture.
///
/// `crate-boundaries.md` states the rule and nothing enforced it:
///
/// > One directory per upstream format actually recorded. **A fixture
/// > directory with no fixtures is a claim that something was tested.**
///
/// `fixtures/json/` and `fixtures/xml/` held a `.gitkeep` and nothing else,
/// for as long as they had existed. Both formats *are* recorded — JSON under
/// `fixtures/ckan/`, XML under `fixtures/ins/` — so the empty pair asserted a
/// second, separate corpus that was never gathered. Removed, along with
/// `scripts/.gitkeep` and `tests/conformance/.gitkeep`, which held open
/// directories with seven scripts and seventeen suites in them.
#[test]
fn no_fixture_directory_is_empty() {
    let root = tn_conformance::root();
    let fixtures = root.join("fixtures");

    let mut empty = Vec::new();
    let mut checked = 0_usize;
    for entry in std::fs::read_dir(&fixtures)
        .expect("fixtures/ exists")
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        checked += 1;
        // Recursive: `fixtures/ckan` keeps its per-portal subdirectories, and a
        // corpus one level down is still a corpus.
        fn holds_a_file(dir: &std::path::Path) -> bool {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return false;
            };
            entries.filter_map(Result::ok).any(|e| {
                let p = e.path();
                if p.is_dir() {
                    holds_a_file(&p)
                } else {
                    p.file_name().is_some_and(|n| n != ".gitkeep")
                }
            })
        }
        if !holds_a_file(&path) {
            empty.push(
                path.strip_prefix(&root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
            );
        }
    }

    assert!(
        checked > 3,
        "only {checked} fixture directories found — the walk is broken"
    );
    assert!(
        empty.is_empty(),
        "these fixture directories hold no fixture: {empty:?}\n\n\
         `crate-boundaries.md`: \"A fixture directory with no fixtures is a claim that \
         something was tested.\" Record the corpus, or remove the directory."
    );
}

/// Every live suite in the tree is scheduled to run.
///
/// A guard nothing runs is not a guard. `portal-drift.yml` was written to end
/// exactly that state for `resource_map_live` — and then thirteen `*_live.rs`
/// suites accumulated while it named four. The nine it missed included
/// `interieur_live` (11 tests, 44 assertions) and `decisions_live`, which
/// re-runs the counts that closed six decisions: the newest guards, and the
/// most expensive to get right.
///
/// Checks membership, not the schedule's shape. The workflow decides how often
/// and in what order; this only refuses a suite that is written and never
/// listed.
#[test]
fn every_live_suite_is_named_in_the_drift_workflow() {
    let root = tn_conformance::root();
    let workflow = std::fs::read_to_string(root.join(".github/workflows/portal-drift.yml"))
        .expect("portal-drift.yml exists");

    fn live_suites(dir: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n == "target" || n == ".git")
                {
                    continue;
                }
                live_suites(&path, out);
            } else if let Some(stem) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|stem| stem.ends_with("_live"))
                .filter(|_| path.parent().is_some_and(|p| p.ends_with("tests")))
            {
                out.push(stem.to_owned());
            }
        }
    }

    let mut suites = Vec::new();
    live_suites(&root, &mut suites);
    suites.sort();
    suites.dedup();
    assert!(
        suites.len() > 5,
        "only {} live suites found — the walk is broken and this guard checks nothing",
        suites.len()
    );

    // Only the commands that *invoke* a suite count.
    //
    // Two drafts got this wrong, in opposite directions. The first asked
    // whether the workflow text contained the name anywhere, and dropping
    // `interieur_live` from the run list left it green — the header comment
    // still mentioned it. The second read line by line, and missed every suite
    // that happened to sit at the end of a backslash-continued list, because
    // that line ends `; do` rather than `\`.
    //
    // So: strip comments, join continuations, then look only at the joined
    // commands that name a test target.
    let joined = workflow
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\\\n", " ");

    let scheduled: std::collections::BTreeSet<&str> = joined
        .lines()
        .filter(|line| {
            line.contains("--test ") || line.contains("for suite in") || line.contains("run_suite ")
        })
        .flat_map(str::split_whitespace)
        .filter(|token| token.trim_end_matches(&[';', '"'][..]).ends_with("_live"))
        .map(|token| token.trim_end_matches(&[';', '"'][..]))
        .collect();

    let unscheduled: Vec<&String> = suites
        .iter()
        .filter(|s| !scheduled.contains(s.as_str()))
        .collect();
    assert!(
        unscheduled.is_empty(),
        "these live suites are written and never run: {unscheduled:?}\n\n\
         Name them in `.github/workflows/portal-drift.yml`, or say in that file why one \
         is deliberately excluded — `portal_characterisation` is, and it says so in its \
         own workflow."
    );
}

/// The README's headline dataset total is the sum of its own portal table.
///
/// It said "roughly 4,700" after the portal table had been re-measured to 4,784, because
/// nothing tied the two together (review DOC-07). The headline is rounded, so it is held to
/// the nearest hundred of the table's sum. The table is under `## The portals` (it was § 8
/// until #405).
#[test]
fn the_headline_dataset_total_is_the_portal_tables_sum() {
    let readme = include_str!("../../../README.md");
    let section = readme
        .split_once("\n## The portals\n")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("the README has a `## The portals` section");
    let mut sum = 0_u64;
    let mut rows = 0;
    for line in section.lines().filter(|l| l.starts_with("| [")) {
        let size = line.split('|').nth(3).unwrap_or_default().trim();
        if let Some(count) = size.strip_suffix(" datasets") {
            sum += count
                .replace(',', "")
                .parse::<u64>()
                .expect("a dataset count");
            rows += 1;
        }
    }
    assert!(
        rows >= 5,
        "the README's `## The portals` table lists {rows} portals counted in datasets"
    );

    let headline = readme
        .split_once("roughly **")
        .and_then(|(_, rest)| rest.split_once(" datasets**"))
        .map(|(number, _)| number.replace(',', ""))
        .expect("the README's headline states roughly **N datasets**");
    let headline: u64 = headline.parse().expect("a number");
    let nearest = (sum + 50) / 100 * 100;
    assert_eq!(
        headline, nearest,
        "the README's headline says roughly {headline} datasets; the portals under \
         `## The portals` sum to {sum}, which rounds to {nearest}"
    );
}

/// The tool reference states how many tools the servers list and under how many names (DOC-25).
///
/// The two numbers differ because `search` and `fetch` are on every server. Both are read off
/// `golden/tool-surface.txt`, so a tool added or removed fails here until the sentence is
/// corrected.
#[test]
fn the_tool_reference_states_the_listed_count_and_the_distinct_count() {
    let surface = std::fs::read_to_string(
        tn_conformance::root().join("tests/conformance/golden/tool-surface.txt"),
    )
    .expect("tool-surface.txt");
    let listed: Vec<&str> = surface
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .collect();
    let distinct: BTreeSet<&str> = listed
        .iter()
        .filter_map(|l| l.split_whitespace().nth(1))
        .collect();
    let reference = std::fs::read_to_string(
        tn_conformance::root().join("docs/04-ops-reference/TOOL-REFERENCE.md"),
    )
    .expect("the tool reference");
    let want = format!(
        "list {} tools between them, under {} distinct names",
        listed.len(),
        distinct.len()
    );
    assert!(
        collapse_whitespace(&reference).contains(&want),
        "TOOL-REFERENCE.md no longer says `{want}`"
    );
}

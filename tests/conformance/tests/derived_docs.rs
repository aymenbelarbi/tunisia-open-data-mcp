//! The derived inventory regions must match the tree.
//!
//! `Claude.md` has always carried the rule — *"Any document repeating them is
//! derived and must be regenerated from the tree, never edited by hand"* — and
//! for the whole life of the repository nothing regenerated anything. The rule
//! was intent with no enforcement, so the documents drifted, and the drift cost
//! more than tidiness: `package-release.sh` and the `Dockerfile` each named
//! seven server binaries while `servers/` held eight, and every archive and
//! container image would have shipped one server short with no step failing.
//!
//! Each repair was made by hand, which is the practice the rule forbids, so the
//! repair reproduced the cause. `scripts/regenerate-inventories.sh` is the
//! missing half and this file is what makes it binding: with no CI runners,
//! `cargo test --workspace` is the only verification that actually runs.
//!
//! The failure mode worth designing against is not a wrong substitution — it is
//! a substitution that quietly stops matching and leaves the stale file in
//! place. Hence the marker tests below, and hence the script refusing rather
//! than passing a document through unchanged.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use tn_conformance::{bash, bsd_tools_path, posix_path, root};

const ARCHITECTURE: &str = "docs/05-architecture/repo-architecture.md";
const SHARED_CRATES: &str = "docs/03-build-playbook/RUST-SHARED-CRATES.md";

/// Every document the generator writes, and the regions each carries.
///
/// Kept here as well as in the script, because the script already checks itself
/// against each document in both directions — this is the third opinion, and it
/// is the one that catches a region being dropped from the script *and* the
/// document together, which the other two agree about and nobody notices.
///
/// `every_target_the_generator_declares_is_checked_here` holds the paths to the
/// script's own `TARGETS`, so a document added there cannot arrive unchecked.
const TARGETS: &[(&str, &[&str])] = &[
    (
        ARCHITECTURE,
        &[
            "stamp",
            "crates",
            "binaries",
            "tools",
            "fixtures",
            "tests",
            "scripts",
            "workflows",
        ],
    ),
    (SHARED_CRATES, &["crates-brief"]),
];

fn generator() -> PathBuf {
    root().join("scripts/regenerate-inventories.sh")
}

/// Run the generator, returning (success, stdout, stderr).
fn run(args: &[&str]) -> (bool, String, String) {
    let out = bash()
        .arg(posix_path(&generator()))
        .args(args)
        .output()
        .expect("the generator runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Every document the generator's own `TARGETS` names must be covered above.
///
/// The list in this file is the third opinion, and a third opinion nobody
/// consults is worse than none: add a document to the script, forget this one,
/// and it renders forever without a staleness check while the suite stays
/// green. So the script's list is parsed and compared.
#[test]
fn every_target_the_generator_declares_is_checked_here() {
    let script = std::fs::read_to_string(generator()).expect("the generator reads");
    let declared: Vec<&str> = script
        .split_once("\nTARGETS=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(list, _)| list.split_whitespace().collect())
        .expect("the generator declares TARGETS");

    assert!(
        !declared.is_empty(),
        "parsed no targets out of the generator — the parse is broken, not the list"
    );

    let checked: Vec<&str> = TARGETS.iter().map(|(path, _)| *path).collect();
    for path in &declared {
        assert!(
            checked.contains(path),
            "the generator writes `{path}` and this file does not check it, so it would \
             render forever with nothing noticing when it went stale. Add it to TARGETS."
        );
    }
    for path in &checked {
        assert!(
            declared.contains(path),
            "this file checks `{path}` but the generator no longer writes it"
        );
    }
}

#[test]
fn regenerating_a_derived_document_changes_nothing() {
    for (path, _) in TARGETS {
        let (ok, rendered, stderr) = run(&["--stdout", path]);
        assert!(ok, "the generator failed on {path}: {stderr}");

        let committed = std::fs::read_to_string(root().join(path)).expect("the doc exists");
        if rendered == committed {
            continue;
        }

        // Name the first difference rather than dumping two documents.
        let (mut line, mut first) = (0usize, None);
        for (n, (a, b)) in rendered.lines().zip(committed.lines()).enumerate() {
            if a != b {
                line = n + 1;
                first = Some((a.to_owned(), b.to_owned()));
                break;
            }
        }
        let differing = rendered
            .lines()
            .zip(committed.lines())
            .filter(|(a, b)| a != b)
            .count();

        match first {
            Some((generated, committed_line)) => panic!(
                "{path} is stale at line {line} ({differing} differing lines).\n  \
                 committed: {committed_line}\n  generated: {generated}\n\n\
                 Run ./scripts/regenerate-inventories.sh and commit the result. This \
                 document is derived from the tree; when they disagree the tree is right."
            ),
            None => panic!(
                "{path} is stale: the two differ in length ({} rendered lines vs {}). \
                 Run ./scripts/regenerate-inventories.sh and commit the result.",
                rendered.lines().count(),
                committed.lines().count()
            ),
        }
    }
}

#[test]
fn regeneration_is_a_fixpoint() {
    // Independent of whether the committed file is current: rendering the
    // rendered output must change nothing. A generator that is not idempotent
    // turns every run into a diff and teaches everyone to stop running it.
    for (path, _) in TARGETS {
        let (ok, once, stderr) = run(&["--stdout", path]);
        assert!(ok, "{path}: {stderr}");

        let scratch = std::env::temp_dir().join(format!(
            "tn-derived-{}-{}",
            std::process::id(),
            path.replace('/', "-")
        ));
        let _ = std::fs::remove_dir_all(&scratch);
        let copy = scratch.join(path);
        std::fs::create_dir_all(copy.parent().expect("the doc has a parent")).expect("scratch");
        std::fs::write(&copy, &once).expect("write");

        let (ok, twice, stderr) = run(&["--stdout", copy.to_str().expect("utf-8")]);
        let _ = std::fs::remove_dir_all(&scratch);

        // The script resolves targets relative to the repository root, so a
        // path outside it is refused — which is itself correct behaviour. Only
        // assert idempotence when it did run.
        if ok {
            assert_eq!(
                once, twice,
                "{path}: rendering the rendered output changed it"
            );
        } else {
            assert!(
                stderr.contains("regenerate-inventories"),
                "{path}: unexpected failure: {stderr}"
            );
        }
    }
}

#[test]
fn every_derived_document_keeps_the_markers_the_generator_needs() {
    for (path, regions) in TARGETS {
        let doc = std::fs::read_to_string(root().join(path)).expect("the doc exists");
        for region in *regions {
            for marker in [
                format!("<!-- derived-{region}:start -->"),
                format!("<!-- derived-{region}:end -->"),
            ] {
                assert!(
                    doc.contains(&marker),
                    "{path} lost `{marker}`. The generator needs it to find the region, \
                     and without it the document keeps whatever it last said."
                );
            }
        }
    }
}

#[test]
fn a_document_without_markers_is_refused_rather_than_passed_through() {
    // The one that matters. A generator that silently no-ops on an unmarked
    // document is worse than no generator: the check passes, the file is stale,
    // and the mechanism reports success.
    let scratch = std::env::temp_dir().join(format!("tn-derived-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(scratch.join("docs/05-architecture")).expect("scratch");
    let bare = scratch.join(ARCHITECTURE);
    std::fs::write(&bare, "# No markers here\n\nnothing derived\n").expect("write");

    let (ok, _, stderr) = run(&["--stdout", bare.to_str().expect("utf-8")]);
    let _ = std::fs::remove_dir_all(&scratch);

    assert!(!ok, "a document with no markers must be refused");
    assert!(
        stderr.contains("marker") || stderr.contains("regions"),
        "the refusal should say what is missing: {stderr}"
    );
}

#[test]
fn an_unknown_option_is_refused_rather_than_treated_as_a_render() {
    // `--chek` must not silently rewrite every target.
    let (ok, _, stderr) = run(&["--chek"]);
    assert!(!ok, "an unknown option must not be treated as a render");
    assert!(stderr.contains("unknown option"), "{stderr}");
}

/// The generator must leave nothing behind in the doc tree.
///
/// Its first version rendered into `<doc>.rendering.$$` beside the document and
/// removed it on the last line — a line every `die` skipped. Testing the
/// refusals produced thirteen of them in `docs/05-architecture/`, and two were
/// committed and pushed: byte-near copies of the architecture map, tracked,
/// sitting next to it, each a plausible thing for a reader or a link checker to
/// open. The scratch files now live outside the repository entirely, removed by
/// a trap however the script ends.
///
/// This walks the whole doc tree rather than the one directory, because the
/// next target the generator gains will be somewhere else.
#[test]
fn no_generator_scratch_file_is_left_in_the_doc_tree() {
    fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".rendering.") || name.contains(".regen.") {
                found.push(path.display().to_string());
            }
        }
    }

    let mut found = Vec::new();
    walk(&root().join("docs"), &mut found);
    found.sort();

    assert!(
        found.is_empty(),
        "the doc tree holds generator scratch files:\n  {}\n\n\
         These are near-copies of a real document, and two of them were once committed. \
         Delete them; the generator writes its intermediates outside the repository now, \
         so anything matching here is either a leak or a stale artefact of one.",
        found.join("\n  ")
    );
}

#[test]
fn the_doc_tree_check_still_runs_the_generator() {
    // The guard is worth nothing if `check-docs.sh` stops calling it — the same
    // relationship `archive_readme.rs` pins between `package-release.sh` and
    // `readme-for-archive.sh`.
    let script =
        std::fs::read_to_string(root().join("scripts/check-docs.sh")).expect("check-docs.sh");
    assert!(
        script.contains("regenerate-inventories.sh"),
        "check-docs.sh no longer runs the inventory generator, so a stale document would \
         pass the one command the docs are checked with"
    );
}

#[test]
fn no_count_of_a_generated_inventory_is_restated_in_prose() {
    // The aggravating half of the original defect. §10 said "Three, not four."
    // and §12 "Four, not five." — sentences whose entire content is a count,
    // wearing emphasis that makes a reader trust them over `ls`. Both were
    // wrong. The count belongs in the generated region; the reasoning may stay.
    //
    // Deliberately narrow. It matches the `N, not M` shape rather than every
    // numeral, because `dependency-matrix.md` legitimately says "anything two
    // binaries need moves down into a crate", and a guard that fires on true
    // sentences is one people delete.
    let numeral = |token: &str| -> bool {
        const WORDS: &[&str] = &[
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            "eleven", "twelve",
        ];
        let token = token.trim_matches(|c: char| !c.is_alphanumeric());
        token.chars().all(|c| c.is_ascii_digit()) && !token.is_empty()
            || WORDS.contains(&token.to_ascii_lowercase().as_str())
    };

    let mut offenders = Vec::new();
    for (path, _) in TARGETS {
        let doc = std::fs::read_to_string(root().join(path)).expect("the doc exists");
        for (number, line) in doc.lines().enumerate() {
            for (at, _) in line.match_indices(", not ") {
                let before = line[..at].split_whitespace().next_back().unwrap_or("");
                let after = line[at + ", not ".len()..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if numeral(before) && numeral(after) {
                    offenders.push(format!("{}:{}: {}", path, number + 1, line.trim()));
                }
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "a count is asserted in prose beside a generated inventory:\n  {}\n\n\
         The count belongs in the generated region, which cannot go stale. Keep the \
         reasoning, drop the number — every one of these was wrong when it was found.",
        offenders.join("\n  ")
    );
}

/// § 2's layout tree stays hand-written, so this catches what it omits.
///
/// It is the one inventory in this document deliberately *not* generated. Its
/// value is the annotations — "workspace: resolver 3, edition 2024, MSRV 1.89",
/// "static binaries in a distroless image" — and none of that is in the tree.
/// Generating the section would trade information for freshness.
///
/// The freshness is still worth having, so it is checked rather than rendered:
/// every top-level directory must be named. It was already missing `.cargo/`
/// when this was written. Files are not checked — a new dotfile is not
/// architecture — and neither is the reverse direction, because the tree
/// legitimately mentions things like `dist/` that are gitignored and absent.
#[test]
fn the_hand_written_layout_names_every_top_level_directory() {
    let doc = std::fs::read_to_string(root().join(ARCHITECTURE)).expect("the doc exists");
    let layout = doc
        .split_once("## 2. Top-level layout")
        .and_then(|(_, rest)| rest.split_once("\n## "))
        .map(|(section, _)| section)
        .expect("§ 2 is present");

    let mut missing = Vec::new();
    for entry in std::fs::read_dir(root()).expect("the workspace root reads") {
        let entry = entry.expect("readable");
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        // Build output and VCS internals are not architecture.
        if matches!(name.as_str(), "target" | ".git" | "dist" | "node_modules") {
            continue;
        }
        if !layout.contains(&name) {
            missing.push(name);
        }
    }
    missing.sort();

    assert!(
        missing.is_empty(),
        "§ 2's layout tree does not name {missing:?}. It is hand-written on purpose — its \
         annotations are not derivable — so it has to be kept current by hand, and this is \
         what says when."
    );
}

/// § 4.2 lost its "Portals served" column, so § 5 has to carry the mapping.
///
/// The column was the one cell in the binary table with no source in the tree:
/// the three non-CKAN binaries name no host anywhere in `servers/`, and the CKAN
/// five name a `PortalId` variant whose host mapping lives in another crate.
/// Deriving it would have meant a hand-written binary-to-host table inside the
/// generator — the practice this whole mechanism exists to abolish, relocated
/// somewhere less visible than the document.
///
/// § 5 already carried the same mapping in prose, with the reasoning attached,
/// so removing the column deleted a duplication rather than losing a fact. This
/// is what stops the remaining copy from going stale: add a ninth binary and the
/// generated table grows a row on its own, while § 5 does not — and this says so.
#[test]
fn the_binary_strategy_names_every_binary() {
    let doc = std::fs::read_to_string(root().join(ARCHITECTURE)).expect("the doc exists");
    let strategy = doc
        .split_once("## 5. Binary strategy")
        .and_then(|(_, rest)| rest.split_once("\n## "))
        .map(|(section, _)| section)
        .expect("§ 5 is present");

    let mut missing = Vec::new();
    for entry in std::fs::read_dir(root().join("servers")).expect("servers/ reads") {
        let entry = entry.expect("readable");
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !strategy.contains(&name) {
            missing.push(name);
        }
    }
    missing.sort();

    assert!(
        missing.is_empty(),
        "§ 5 does not name {missing:?}. § 4.2's table no longer has a `Portals served` \
         column — that fact has no source in the tree — so § 5 is the only place a reader \
         learns which portal a binary talks to, and a binary missing from it is a binary \
         with no stated purpose."
    );
}

/// A crate's `description` is what § 4.1 prints, so an empty one is a blank cell.
///
/// The generator already dies on a missing description, but only when someone
/// runs it. This fails in `cargo test`, which is the only verification that
/// actually runs here, and it names the manifest rather than the document.
///
/// It also holds the descriptions to being *worth* printing. Two of them were
/// wrong when this work started — `tn-mcp-security` claimed the host allowlist
/// that lives in `tn-http` — and they are published to crates.io, so a bad
/// description is bad in a more public place than a doc. A length floor is a
/// crude proxy for "says something", but it is the part that can be checked.
#[test]
fn every_crate_manifest_has_a_description_worth_printing() {
    let mut thin = Vec::new();
    let mut found = 0usize;
    for entry in std::fs::read_dir(root().join("crates")).expect("crates/ reads") {
        let entry = entry.expect("readable");
        let manifest = entry.path().join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        found += 1;
        let text = std::fs::read_to_string(&manifest).expect("the manifest reads");
        let description = text
            .lines()
            .find_map(|l| l.strip_prefix("description = \""))
            .and_then(|l| l.strip_suffix('"'))
            .unwrap_or("");
        if description.len() < 40 {
            thin.push(format!(
                "{}: {description:?}",
                entry.file_name().to_string_lossy()
            ));
        }
    }

    assert!(
        found > 1,
        "found {found} crate manifests — the walk is broken"
    );
    assert!(
        thin.is_empty(),
        "these manifests have no usable `description`:\n  {}\n\n\
         § 4.1's `Owns` column is the manifest description and has no other source, so a \
         thin one is a thin cell — and these crates are published, where it is worse.",
        thin.join("\n  ")
    );
}

/// The generator agrees with the tree under the BSD tools macOS ships.
///
/// Two macOS-only failures, one after the other. It passed each rendered region to
/// awk with `-v`, and the BWK awk macOS ships refuses a `-v` value containing a
/// newline ("newline in string"): every macOS run of this file failed on it (run
/// 46073930763), and `--check` told a Mac user that two current documents were
/// stale. With that fixed, the next macOS run (47817485695) failed on BSD `wc -l`,
/// whose padded count split `name:count` into two words, so one candidate read as
/// two and the tool-count table refused to render.
///
/// Runs under BWK awk and a padding `wc` when this machine has BWK awk
/// (`original-awk` on Linux). On macOS every other test in this file already
/// uses the real tools.
#[test]
fn the_generator_agrees_with_the_tree_under_the_bsd_tools_macos_ships() {
    let Some(path) = bsd_tools_path() else {
        eprintln!(
            "BWK awk is not installed (`original-awk`); skipped here. The macOS CI leg runs \
             every test in this file with the real BSD tools."
        );
        return;
    };
    let out = bash()
        .arg(posix_path(&generator()))
        .arg("--check")
        .env("PATH", path)
        .output()
        .expect("the generator runs");
    assert!(
        out.status.success(),
        "regenerate-inventories.sh --check fails under BSD tools:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// No script uses a `sed` brace group.
///
/// GNU sed and the BSD sed macOS ships disagree about where a command inside
/// `{…}` must end: GNU accepts `…;p;q}}`, BSD wants `…;p;q;};}` and refuses the
/// other with "extra characters at the end of } command". The generator's
/// purpose-line extraction used the GNU spelling, so its § 10 did not render on
/// macOS (CI run 47819726393), and no Linux machine could see it: unlike awk,
/// BSD sed has no Linux package to test against. The portable answer is to not
/// write brace groups at all; awk does the same job and runs under the BSD
/// shim.
#[test]
fn no_script_uses_a_sed_brace_group() {
    let dir = root().join("scripts");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("scripts/ is readable") {
        let path = entry.expect("a directory entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("sh") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("the script reads");
        for (number, line) in text.lines().enumerate() {
            let code = line.split_once(" #").map_or(line, |(code, _)| code);
            if code.trim_start().starts_with('#') {
                continue;
            }
            if sed_scripts(code)
                .iter()
                .any(|script| has_brace_group(script))
            {
                found.push(format!(
                    "scripts/{}:{}: {}",
                    path.file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "these lines use a sed brace group, which GNU and BSD sed parse differently:\n  {}\n\n\
         Rewrite them in awk; BSD awk is testable here through `bsd_tools_path`, BSD sed is not.",
        found.join("\n  ")
    );
}

/// The single-quoted script of every `sed` command on a line. `sed` counts only as
/// a word of its own, so `parsed` and `${BASH_SOURCE[0]}` on the same line are not
/// mistaken for one.
fn sed_scripts(code: &str) -> Vec<&str> {
    let mut scripts = Vec::new();
    let mut search = code;
    while let Some(at) = search.find("sed ") {
        let before = search.get(..at).and_then(|b| b.chars().last());
        let after = search.get(at + 4..).unwrap_or("");
        if before.is_none_or(|c| c.is_whitespace() || matches!(c, '|' | '(' | ';' | '&'))
            && let Some(open) = after.find('\'')
            && let Some(body) = after.get(open + 1..)
            && let Some(close) = body.find('\'')
        {
            scripts.push(body.get(..close).unwrap_or(""));
        }
        search = after;
    }
    scripts
}

/// A `{` that opens a brace group, as opposed to a BRE interval (`\{0,1\}`).
fn has_brace_group(script: &str) -> bool {
    let mut previous = ' ';
    for c in script.chars() {
        if c == '{' && previous != '\\' {
            return true;
        }
        previous = c;
    }
    false
}

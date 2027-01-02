//! Documents that describe the tree, held to it.
//!
//! # Why these and not every document
//!
//! Most prose about this repository is argument, and no test can check an argument. These
//! are different: each is a **list with a mechanical answer** — the environment variables a
//! process reads, the internal dependency edges a manifest declares, the portal sizes a
//! profile holds. A list with a mechanical answer that nothing mechanically checks is this
//! repository's oldest defect shape, and each of these had already produced an instance of
//! it.
//!
//! `dependency-matrix.md` opened by claiming to be *derived from the tree* and offering a
//! `cargo metadata` command to regenerate it. It carried no generated region, was not a
//! target of `regenerate-inventories.sh`, and nothing checked it — while its own header
//! recorded that its tool counts had drifted once already. The guard below found two edges
//! it was missing on its first run, both of them into `tn-mcp-security`, which is the crate
//! whose entire premise is that security decisions live in one findable place.
//!
//! The environment-variable tables were, by contrast, exactly right when this was written.
//! That is worth saying plainly rather than dressing a regression guard up as a fix: fourteen
//! variables, named identically in the code, in the README's *Configuration* section (§ 10 at
//! the time) and in `DEPLOYMENT.md`. What was missing was anything keeping them so.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Every `TN_*` name that appears as a string literal under a directory.
///
/// Crude on purpose: a literal is what `std::env::var` is given, and a name assembled from
/// fragments would be unreadable in the source as well as here. If that ever happens, this
/// guard fails by not seeing it — which is the safe direction, because the failure is
/// "documented but never read", and that is a stale row rather than an undocumented knob.
fn env_names_under(dir: &Path) -> BTreeSet<String> {
    let mut sources = Vec::new();
    tn_conformance::rust_sources(dir, &mut sources);
    let mut found = BTreeSet::new();
    for path in sources {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (at, _) in text.match_indices("\"TN_") {
            let rest = &text[at + 1..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                .collect();
            // A closing quote must actually follow, or this is a prefix of something else.
            if rest[name.len()..].starts_with('"') {
                found.insert(name);
            }
        }
    }
    found
}

/// The `TN_*` names a document mentions, in backticks or bare.
fn env_names_in(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (at, _) in text.match_indices("TN_") {
        let name: String = text[at..]
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        found.insert(name);
    }
    found
}

/// Every environment variable a shipped process reads is documented, and vice versa.
///
/// # The two documents, and what each owes
///
/// `docs/04-ops-reference/DEPLOYMENT.md` holds the complete table: it must name every
/// variable a running server reads. The README names only the few a desktop user is likely
/// to set, and links to that table for the rest. So the README may name any subset, every
/// name in it must be real, and the link to `DEPLOYMENT.md#environment` must be there.
///
/// Until 2026-12-19 both documents had to carry the whole table. Two hand-maintained copies
/// of one table cost the README about fifty lines against its length limit, and a bundle
/// working near that limit removed a user-facing sentence to make room for a new variable.
/// One complete table and one pointer to it removes the pressure.
///
/// # Scope: shipped code only
///
/// Only `crates/*/src` and `servers/*/src` — the code that runs when someone starts a
/// server. Test harnesses, every `crates/*/tests` and `servers/*/tests`, are deliberately
/// out of scope, and there are real ones:
/// `TN_CHARACTERISE_PORTALS` narrows the concurrency ladder in
/// `crates/tn-http/tests/portal_characterisation.rs` and is set by a workflow. It configures
/// a measurement, not a server; `TN_CACHE_TEST_HOLD_DIR` turns a cache test binary into
/// the lock holder another test kills. Demanding either appear in a user-facing
/// configuration table would push this guard toward the exemption list that makes such
/// rules rot.
///
/// So a `tests/` variable is **neither required nor forbidden** here: it need not appear, and
/// documenting one anyway is tolerated rather than an error. Both directions skip the harness
/// set explicitly.
///
/// That last sentence is here because the first version of this comment claimed the opposite
/// — that documenting a harness variable would fail the inverse check — and the break-it run
/// showed it passing. The code was right and the prose was wrong, which is the failure this
/// whole file exists to catch, committed in the file that catches it.
#[test]
fn every_environment_variable_the_code_reads_is_documented() {
    let root = tn_conformance::root();
    // Scanned the way the doc comment says: each package's `src` is shipped, each
    // package's `tests` is harness. This walked all of `crates/` and exempted only
    // `crates/tn-http/tests` until 2026-12-08, so the first harness variable anywhere
    // else — `TN_CACHE_TEST_HOLD_DIR`, which makes a test binary hold a cache lock in
    // a child process — was reported as an undocumented server setting.
    let mut read_by_code = BTreeSet::new();
    let mut harness = BTreeSet::new();
    for parent in ["crates", "servers"] {
        let Ok(packages) = std::fs::read_dir(root.join(parent)) else {
            continue;
        };
        for package in packages.flatten() {
            read_by_code.append(&mut env_names_under(&package.path().join("src")));
            harness.append(&mut env_names_under(&package.path().join("tests")));
        }
    }

    assert!(
        !read_by_code.is_empty(),
        "no TN_* variable found in the shipped source at all — the scan is broken, not the tree"
    );

    // (label, path, must it name every variable the shipped code reads?)
    let documents = [
        ("README.md", root.join("README.md"), false),
        (
            "docs/04-ops-reference/DEPLOYMENT.md",
            root.join("docs/04-ops-reference/DEPLOYMENT.md"),
            true,
        ),
    ];

    let mut offenders = Vec::new();
    for (label, path, complete) in &documents {
        let text = std::fs::read_to_string(path).expect("configuration document");
        let documented = env_names_in(&text);

        if *complete {
            for name in &read_by_code {
                if !documented.contains(name) {
                    offenders.push(format!(
                        "`{name}` is read by the shipped code and {label} never names it"
                    ));
                }
            }
        }
        for name in &documented {
            if !read_by_code.contains(name) && !harness.contains(name) {
                offenders.push(format!(
                    "{label} documents `{name}`, which no shipped source reads — either it was \
                     renamed in the code and not here, or it never existed"
                ));
            }
        }
    }

    let readme = std::fs::read_to_string(root.join("README.md")).expect("README.md");
    if !readme.contains("docs/04-ops-reference/DEPLOYMENT.md#environment") {
        offenders.push(
            "README.md names only some variables, so it must link to the complete table at \
             `docs/04-ops-reference/DEPLOYMENT.md#environment`, and it does not"
                .to_owned(),
        );
    }

    assert!(
        offenders.is_empty(),
        "the configuration tables and the code disagree:\n  {}\n\n\
         DEPLOYMENT.md must name every variable a running server reads. The README names \
         the few a desktop user sets and links to that table; neither may name a variable \
         no shipped source reads. Test-harness variables are out of scope on purpose — see \
         this test's doc comment.",
        offenders.join("\n  ")
    );
}

/// The README stays short enough to be read, and says so before it is full.
///
/// Lines alone did not hold it: on 2027-01-02 it had 484 lines, under the limit, and 8,122 words,
/// because a table row can hold a page of text. So this counts both, and the longest row.
///
/// The remedy is in the message, because the wrong one was once taken: move detail that only an
/// operator or a contributor needs into the document the README links, and leave a sentence and the
/// link. Deleting a fact to fit is never the fix.
#[test]
fn the_readme_stays_short_enough_to_be_read() {
    const LINES: usize = 490;
    const WORDS: usize = 6_800;
    const ROW: usize = 60;

    let readme =
        std::fs::read_to_string(tn_conformance::root().join("README.md")).expect("README.md");
    let lines = readme.lines().count();
    let words = readme.split_whitespace().count();

    assert!(
        lines > 100,
        "README.md has {lines} lines: the file was not read, or it was emptied"
    );
    let remedy = "Move detail that only an operator or a contributor needs into the document the \
                  README links to, and leave one sentence and the link. Never remove a fact to \
                  make room.";
    assert!(
        lines <= LINES && words <= WORDS,
        "README.md has {lines} lines and {words} words; its limits are {LINES} and {WORDS}. {remedy}"
    );
    // The map of documents is rows of links by nature, so it is left out.
    let (body, _) = readme
        .split_once("\n## Documentation\n")
        .expect("the map of documents");
    for row in body.lines().filter(|l| l.starts_with('|')) {
        let words = row.split_whitespace().filter(|w| *w != "|").count();
        assert!(
            words <= ROW,
            "a table row of README.md has {words} words; the limit is {ROW}. {remedy}\n{row}"
        );
    }
}

/// The internal dependency edges each crate declares, from its manifest.
///
/// Reads `[dependencies]` only, stopping at the next section header, so `[dev-dependencies]`
/// and `[build-dependencies]` are excluded — a test-only edge is not an architectural one.
/// Optional dependencies **are** included: `tn-tabular`'s and `tn-ckan-client`'s edges into
/// `tn-mcp-security` are both optional, arrive with the `mcp` feature, and are exactly the
/// two the matrix was missing. An edge that exists under a feature someone ships is an edge.
fn declared_internal_dependencies() -> BTreeMap<String, BTreeSet<String>> {
    let crates = tn_conformance::root().join("crates");
    let mut out = BTreeMap::new();
    let entries = std::fs::read_dir(&crates).expect("crates/");
    for entry in entries.flatten() {
        let path = entry.path();
        let manifest = path.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("crate directory name")
            .to_owned();
        let text = std::fs::read_to_string(&manifest).expect("crate manifest");

        let mut deps = BTreeSet::new();
        let mut inside = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                inside = trimmed == "[dependencies]";
                continue;
            }
            if !inside || !trimmed.starts_with("tn-") {
                continue;
            }
            let dep: String = trimmed
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                .collect();
            deps.insert(dep);
        }
        out.insert(name, deps);
    }
    out
}

/// The dependency matrix names every internal edge the manifests declare, and no others.
///
/// # What this replaces
///
/// A banner reading *"Derived from the tree. Regenerate rather than edit"*, above a
/// `cargo metadata` one-liner, on a document with no generated region, no entry in
/// `regenerate-inventories.sh`, and no check of any kind. An unenforced claim of derivation
/// is worse than an honest admission of hand-maintenance, because a reader who believes it
/// stops checking.
///
/// # Why a guard rather than a generated region
///
/// The table's third column is the reason each edge exists — that `tn-cache` depends on
/// `tn-mcp-security` because cache keys become filenames, that `tn-mcp-common`'s security
/// edge is what lets `dispatch` enforce the response budget once for the whole family.
/// A generator cannot write that, and moving it out to make the table renderable would
/// discard the only part a person needs. So the prose stays hand-written and the *edges* are
/// checked, which is the half that has a mechanical answer.
#[test]
fn the_dependency_matrix_names_every_internal_edge() {
    let declared = declared_internal_dependencies();
    assert_eq!(
        declared.len(),
        16,
        "expected sixteen library crates, found {}: {:?}",
        declared.len(),
        declared.keys().collect::<Vec<_>>()
    );

    let path = tn_conformance::root().join("docs/05-architecture/dependency-matrix.md");
    let text = std::fs::read_to_string(&path).expect("dependency-matrix.md");

    let mut documented: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some((crate_name, rest)) = rest.split_once("` | ") else {
            continue;
        };
        if !declared.contains_key(crate_name) {
            continue;
        }
        let cell = rest.split(" | ").next().unwrap_or("");
        let edges: BTreeSet<String> = cell
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|s| s.starts_with("tn-"))
            .map(str::to_owned)
            .collect();
        documented.insert(crate_name.to_owned(), edges);
    }

    let missing_rows: Vec<&String> = declared
        .keys()
        .filter(|name| !documented.contains_key(*name))
        .collect();
    assert!(
        missing_rows.is_empty(),
        "the dependency matrix has no row for {missing_rows:?}"
    );

    let mut offenders = Vec::new();
    for (name, actual) in &declared {
        let stated = documented.get(name).expect("asserted present above");
        for edge in actual.difference(stated) {
            offenders.push(format!(
                "`{name}` depends on `{edge}` and the matrix does not say so"
            ));
        }
        for edge in stated.difference(actual) {
            offenders.push(format!(
                "the matrix says `{name}` depends on `{edge}`, and its manifest does not"
            ));
        }
    }

    assert!(
        offenders.is_empty(),
        "docs/05-architecture/dependency-matrix.md disagrees with the manifests:\n  {}\n\n\
         The Matrix table's second column must list exactly the `tn-*` entries in that \
         crate's [dependencies], optional ones included — an edge behind a feature someone \
         ships is an edge.",
        offenders.join("\n  ")
    );
}

/// The picture of the layers draws the graph the manifests declare (#454).
///
/// `docs/assets/diagrams/crate-layers.dot` puts each library crate in a numbered band and
/// writes in its box which crates use it, so that no arrow has to cross the page. Three things
/// are checked: every crate is drawn once, no crate uses a higher band or, without an arrow or
/// the order of band 1, its own, and "used by" names exactly the crates whose manifests do.
#[test]
fn the_crate_layers_picture_draws_the_declared_graph() {
    let declared = declared_internal_dependencies();
    let path = tn_conformance::root().join("docs/assets/diagrams/crate-layers.dot");
    let text = std::fs::read_to_string(&path).expect("crate-layers.dot");
    let drawn = DrawnLayers::read(&text);
    assert!(
        drawn.boxes.len() >= 13,
        "only {} crates were found in crate-layers.dot; the scan is broken",
        drawn.boxes.len()
    );

    let mut offenders = Vec::new();
    for name in declared.keys() {
        match drawn.boxes.iter().filter(|b| b.name == *name).count() {
            1 => {}
            times => offenders.push(format!("`{name}` is drawn {times} times")),
        }
    }
    for (place, drawn_box) in drawn.boxes.iter().enumerate() {
        let name = drawn_box.name.as_str();
        let Some(uses) = declared.get(name) else {
            offenders.push(format!("`{name}` is drawn and no crate has that name"));
            continue;
        };
        for used in uses {
            let Some((at, its_box)) = drawn
                .boxes
                .iter()
                .enumerate()
                .find(|(_, b)| b.name == *used)
            else {
                continue;
            };
            let allowed = match its_box.band.cmp(&drawn_box.band) {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Greater => false,
                // Band 1 says that each crate uses those to its right; elsewhere an arrow does.
                std::cmp::Ordering::Equal if drawn_box.band == 1 => at > place,
                std::cmp::Ordering::Equal => {
                    drawn.arrows.contains(&(name.to_owned(), used.clone()))
                }
            };
            if !allowed {
                offenders.push(format!(
                    "`{name}` uses `{used}`, and the picture shows it beside or below"
                ));
            }
        }
        // Who uses it, from the bands above: inside a band the arrow or the order says so.
        let higher = |user: &str| {
            drawn
                .boxes
                .iter()
                .any(|b| b.name == user && b.band > drawn_box.band)
        };
        let actual: BTreeSet<String> = declared
            .iter()
            .filter(|(user, theirs)| theirs.contains(name) && higher(user))
            .map(|(user, _)| user.clone())
            .collect();
        let written = match &drawn_box.used_by {
            UsedBy::Nobody => BTreeSet::new(),
            UsedBy::These(names) => names.clone(),
            UsedBy::AllBut(names) => declared
                .keys()
                .filter(|user| higher(user) && !names.contains(*user))
                .cloned()
                .collect(),
        };
        if written != actual {
            offenders.push(format!(
                "the box of `{name}` says it is used by {written:?}, and the manifests say {actual:?}"
            ));
        }
    }
    for (from, to) in &drawn.arrows {
        if !declared.get(from).is_some_and(|uses| uses.contains(to)) {
            offenders.push(format!(
                "the picture draws `{from}` -> `{to}`, and the manifest declares no such dependency"
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "docs/assets/diagrams/crate-layers.dot disagrees with the manifests:\n  {}\n\n\
         Edit the source and run ./scripts/render-diagrams.sh.",
        offenders.join("\n  ")
    );
}

/// What `crate-layers.dot` says, read from its source.
struct DrawnLayers {
    /// The library crates in the order of the source.
    boxes: Vec<DrawnCrate>,
    /// The visible arrows between two library crates.
    arrows: BTreeSet<(String, String)>,
}

struct DrawnCrate {
    name: String,
    band: u32,
    used_by: UsedBy,
}

enum UsedBy {
    Nobody,
    These(BTreeSet<String>),
    AllBut(BTreeSet<String>),
}

impl DrawnLayers {
    fn read(text: &str) -> Self {
        let mut boxes = Vec::new();
        let mut arrows = BTreeSet::new();
        let mut band = 0;
        for line in text.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("subgraph cluster_") {
                band = rest
                    .chars()
                    .next()
                    .and_then(|digit| digit.to_digit(10))
                    .expect("a band's name starts with its number");
            } else if line.starts_with("// Hold the bands") {
                break;
            } else if let Some((name, label)) = line
                .strip_prefix('"')
                .and_then(|rest| rest.split_once("\" "))
                .filter(|(_, rest)| rest.trim_start().starts_with('['))
            {
                boxes.push(DrawnCrate {
                    name: name.to_owned(),
                    band,
                    used_by: UsedBy::read(label),
                });
            } else if let Some((from, to)) = line
                .strip_prefix('"')
                .and_then(|rest| rest.split_once("\" -> \""))
            {
                let to = to.split('"').next().unwrap_or_default();
                arrows.insert((from.to_owned(), to.to_owned()));
            }
        }
        Self { boxes, arrows }
    }
}

impl UsedBy {
    /// The names after "used by" in a label. Programs are not crates and are left aside.
    fn read(label: &str) -> Self {
        let plain = label.replace("<BR/>", " ").replace("</small>", "|");
        let Some(list) = plain
            .split_once("used by ")
            .and_then(|(_, rest)| rest.split('|').next())
        else {
            return Self::Nobody;
        };
        let list = list.replace(" and the programs", "");
        let names = |list: &str| -> BTreeSet<String> {
            list.split(',')
                .map(|name| format!("tn-{}", name.trim()))
                .collect()
        };
        match list.trim().strip_prefix("all but ") {
            Some(rest) => Self::AllBut(names(rest)),
            None => Self::These(names(&list)),
        }
    }
}

/// The README's portal sizes and their dates (the tables under `## Where the data comes from`)
/// are the ones `PortalProfile` holds.
///
/// # Scope: the rows of the CKAN portals, and saying so is half the guard
///
/// Only the CKAN portals have a `PortalId`, so only those have a typed source to
/// be checked against. The INS, environment and interior rows are measured facts with no
/// profile behind them — nothing here can check them, and a guard whose scope is unstated is
/// a guard a reader over-trusts. That failure has already been found twice in this
/// repository: a liveness check that fired only on total death, and a workaround guard
/// reading a frozen fixture. Both were named for more than they did.
///
/// # Why the date and not only the number
///
/// The count was checked from the day the coverage figure was; the *date* was not, because
/// `dataset_count` had none. `DatastoreCoverage::Measured` has carried a `measured` field
/// throughout, so one figure on a row aged visibly and the one beside it did not — and the
/// undated one is the one that drifted — the superseded catalogue size that outlived its
/// own correction is the case in point. Dating it is the fix; checking the date is what
/// keeps it a fact rather than a decoration.
#[test]
fn the_portal_sizes_and_their_dates_match_the_profile() {
    use tn_ckan_server::{PortalId, PortalProfile};

    let readme =
        std::fs::read_to_string(tn_conformance::root().join("README.md")).expect("README.md");

    let rows: Vec<&str> = readme
        .lines()
        .filter(|l| l.starts_with("| [") && l.contains(" datasets"))
        .collect();

    let mut checked = 0;
    for id in PortalId::ALL {
        let profile = PortalProfile::of(id);
        let host = profile.host();
        let row = rows
            .iter()
            .find(|l| l.contains(host))
            .unwrap_or_else(|| panic!("the README's tables of sources have no row for `{host}`"));

        // `2_897` in Rust is `2,897` in the table.
        let count = profile.dataset_count;
        let grouped = if count >= 1_000 {
            format!("{},{:03}", count / 1_000, count % 1_000)
        } else {
            count.to_string()
        };
        assert!(
            row.contains(&format!(" {grouped} datasets ")),
            "the README's row for `{host}` does not state its profile's dataset_count \
             ({grouped}). The profile is the source; the table is derived from it by hand."
        );
        assert!(
            row.contains(&format!(" {} |", profile.dataset_count_measured)),
            "the README's row for `{host}` does not carry the date its profile records for that \
             count ({}). A size without its day cannot be seen to age.",
            profile.dataset_count_measured
        );
        checked += 1;
    }

    assert_eq!(
        checked,
        PortalId::ALL.len(),
        "expected to check every portal that has a PortalId; the other rows have no typed \
         source and are out of scope by construction"
    );
}

// ---------------------------------------------------------------------------------------------
// An `install` line after a `cargo build` takes its file from where that build put it (DOC-02).
// ---------------------------------------------------------------------------------------------

/// The `target/...` paths an `install` line names that do not match the build above it in the
/// same fenced block.
///
/// `cargo build --release` writes to `target/release/`, a plain `cargo build` to
/// `target/debug/`, and a build with `--target <triple>` to `target/<triple>/release/`. A line
/// that installs from the wrong one fails on a reader's machine with "No such file", or worse,
/// installs a stale program from an earlier build.
fn install_paths_that_miss_their_build(block: &str) -> Vec<String> {
    let mut expected: Option<String> = None;
    let mut wrong = Vec::new();
    for line in block.lines() {
        let line = line.trim();
        if line.starts_with("cargo build") {
            let words: Vec<&str> = line.split_whitespace().collect();
            let profile = if words.contains(&"--release") {
                "release"
            } else {
                "debug"
            };
            expected = Some(match words.iter().position(|w| *w == "--target") {
                Some(at) => format!("target/{}/{profile}/", words.get(at + 1).unwrap_or(&"")),
                None => format!("target/{profile}/"),
            });
        } else if let Some(want) = &expected {
            let installs = line.starts_with("install ") || line.starts_with("sudo install ");
            if installs {
                for word in line.split_whitespace().filter(|w| w.starts_with("target/")) {
                    if !word.starts_with(want.as_str()) {
                        wrong.push(format!("{word} (the build above writes {want})"));
                    }
                }
            }
        }
    }
    wrong
}

fn fenced_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match current.take() {
                Some(done) => blocks.push(done),
                None => current = Some(String::new()),
            }
        } else if let Some(open) = current.as_mut() {
            open.push_str(line);
            open.push('\n');
        }
    }
    blocks
}

#[test]
fn an_install_after_a_cargo_build_takes_its_file_from_where_the_build_wrote_it() {
    let mut seen_pair = false;
    let mut failures = Vec::new();
    for path in tn_conformance::reader_documents() {
        let text = std::fs::read_to_string(&path).expect("a reader document is readable");
        for block in fenced_blocks(&text) {
            if block.contains("cargo build") && block.contains("install ") {
                seen_pair = true;
            }
            for wrong in install_paths_that_miss_their_build(&block) {
                failures.push(format!(
                    "{}: {wrong}",
                    tn_conformance::relative(&path, &tn_conformance::root())
                ));
            }
        }
    }
    assert!(
        seen_pair,
        "no document pairs a `cargo build` with an `install` any more; the guard checks nothing"
    );
    assert!(
        failures.is_empty(),
        "install lines that miss their build:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_install_guard_rejects_the_wrong_directory() {
    let good =
        "cargo build --release --bin x\nsudo install -m 755 target/release/x /usr/local/bin/\n";
    assert!(install_paths_that_miss_their_build(good).is_empty());
    let debug_dir = "cargo build --release --bin x\ninstall target/debug/x /usr/local/bin/\n";
    assert_eq!(install_paths_that_miss_their_build(debug_dir).len(), 1);
    let plain_build = "cargo build --bin x\ninstall target/release/x /usr/local/bin/\n";
    assert_eq!(install_paths_that_miss_their_build(plain_build).len(), 1);
    let cross = "cargo build --release --target t --bin x\ninstall target/release/x /bin/\n";
    assert_eq!(install_paths_that_miss_their_build(cross).len(), 1);
    let cross_ok = "cargo build --release --target t --bin x\ninstall target/t/release/x /bin/\n";
    assert!(install_paths_that_miss_their_build(cross_ok).is_empty());
}

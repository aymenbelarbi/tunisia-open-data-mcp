//! `Cargo.lock` never goes back below the versions that closed an advisory.
//!
//! On 2026-12-07 two commits closed every advisory the Security scan had reported
//! since 2026-09-02: 31 vulnerabilities and 3 denied warnings by that day's
//! database, and `cargo audit --deny warnings` reported nothing afterwards. The scan is weekly
//! and, for seven weeks, nobody read it. A lockfile that slipped back under a
//! fixed version, through a careless `cargo update -p … --precise`, a merge that
//! took the wrong side of `Cargo.lock`, or a dependency pinning an old release,
//! should fail `cargo test` on the commit that does it, not a scan a week later.
//!
//! Each floor is the first release that fixed the advisories named beside it, and
//! each absence is a crate removed because nothing should depend on it again.
//! The versions are read from `Cargo.lock`; no network is involved.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;

/// (crate, first release without the advisories, the advisories it closed)
///
/// Each floor is the advisory's own `patched` bound on the version line this
/// workspace uses, read from the RustSec database on 2026-12-07, not a version
/// that merely happened to be locked that day.
const FLOORS: &[(&str, &str, &str)] = &[
    ("calamine", "0.39.0", "RUSTSEC-2026-0436, -0628"),
    (
        "quinn-proto",
        "0.11.19",
        "RUSTSEC-2026-0338..0342, -0523, -0524",
    ),
    ("quinn-udp", "0.5.16", "RUSTSEC-2026-0538"),
    ("rmcp", "3.9.0", "RUSTSEC-2026-0457, -0461, -0462"),
    (
        "rustls",
        "0.23.46",
        "RUSTSEC-2026-0285, -0346, -0348, -0349",
    ),
    ("rustls-webpki", "0.103.16", "RUSTSEC-2026-0382"),
    ("serde_json", "1.0.157", "RUSTSEC-2026-0649, -0650"),
    ("tokio", "1.53.3", "RUSTSEC-2026-0386"),
    ("url", "2.5.9", "RUSTSEC-2026-0592"),
    ("webpki-root-certs", "1.0.10", "RUSTSEC-2026-0383"),
    (
        "zip",
        "9.0.5",
        "RUSTSEC-2026-0367..0369, -0429, -0545..0548",
    ),
];

/// The crates that parse portal bytes, at the line this workspace keeps them on (#304).
///
/// No advisory is open against any of them, so these are not advisory floors: each is the
/// release the lockfile holds, kept so a merge or a careless `cargo update --precise` cannot
/// take it back. The advisory scan stays the cover for new advisories; the floor is what also
/// fails offline. `quick-xml` is also required to be a single version (see below).
/// The reasons for each line are in `docs/01-program/COMPATIBILITY.md`, "Parser dependencies".
const PARSER_FLOORS: &[(&str, &str, &str)] = &[
    (
        "quick-xml",
        "0.42.0",
        "the line calamine uses: one XML parser in the tree",
    ),
    (
        "scraper",
        "0.29.0",
        "the HTML parser of the interior and environment crawlers",
    ),
    (
        "lopdf",
        "0.42.0",
        "the line pdf-extract 0.12.1 takes; held, not moved",
    ),
    ("pdf-extract", "0.12.1", "the latest release"),
    (
        "weezl",
        "0.1.12",
        "the LZW decoder lopdf runs, which pdf_guard models",
    ),
];

/// Crates removed on purpose, with the reason they must not come back unnoticed.
const ABSENT: &[(&str, &str)] = &[
    (
        "chrono",
        "unmaintained (RUSTSEC-2026-0543); it arrived only through rmcp < 3.12, and deny.toml bans it",
    ),
    (
        "webpki-roots",
        "declared and never used (RUSTSEC-2026-0381); trust comes from the platform store and the pins",
    ),
];

/// Every `(name, version)` in `Cargo.lock`.
fn locked() -> Vec<(String, String)> {
    let lock = std::fs::read_to_string(root().join("Cargo.lock")).expect("Cargo.lock reads");
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    for line in lock.lines() {
        if let Some(n) = line.strip_prefix("name = ") {
            name = Some(n.trim_matches('"').to_owned());
        } else if let Some(v) = line.strip_prefix("version = ")
            && let Some(n) = name.take()
        {
            out.push((n, v.trim_matches('"').to_owned()));
        }
    }
    assert!(
        out.len() > 100,
        "parsed only {} packages from Cargo.lock; the parse is broken",
        out.len()
    );
    out
}

/// A version as numbers, pre-release suffix dropped. Enough for these floors,
/// which are all plain releases.
fn numbers(version: &str) -> Vec<u64> {
    version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

#[test]
fn no_locked_version_is_below_the_release_that_fixed_its_advisory() {
    let locked = locked();
    let mut below = Vec::new();
    for (krate, floor, closed) in FLOORS {
        let versions: Vec<&String> = locked
            .iter()
            .filter(|(n, _)| n == krate)
            .map(|(_, v)| v)
            .collect();
        assert!(
            !versions.is_empty(),
            "{krate} is not in Cargo.lock; if it was removed on purpose, move it from \
             FLOORS to ABSENT and say why"
        );
        for version in versions {
            if numbers(version) < numbers(floor) {
                below.push(format!("{krate} {version} < {floor} ({closed})"));
            }
        }
    }
    assert!(
        below.is_empty(),
        "Cargo.lock has gone back below a fixed release:\n  {}\n\nRun `cargo update -p <crate>` \
         and find what pinned the old version.",
        below.join("\n  ")
    );
}

#[test]
fn the_parser_crates_are_on_the_lines_the_compatibility_document_records() {
    let locked = locked();
    let mut wrong = Vec::new();
    for (krate, floor, why) in PARSER_FLOORS {
        let versions: Vec<&String> = locked
            .iter()
            .filter(|(n, _)| n == krate)
            .map(|(_, v)| v)
            .collect();
        assert!(!versions.is_empty(), "{krate} is not in Cargo.lock");
        for version in versions {
            if numbers(version) < numbers(floor) {
                wrong.push(format!("{krate} {version} < {floor} ({why})"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a parser crate went back below the line the repository keeps it on:\n  {}",
        wrong.join("\n  ")
    );
}

#[test]
fn the_tree_holds_one_xml_parser() {
    let copies: Vec<String> = locked()
        .into_iter()
        .filter(|(n, _)| n == "quick-xml")
        .map(|(_, v)| v)
        .collect();
    assert_eq!(
        copies.len(),
        1,
        "two copies of quick-xml double the surface to patch: {copies:?}; `cargo tree -d` names \
         what holds the older one"
    );
}

/// The crates held on purpose are held in Dependabot's file too.
///
/// Without the rule Dependabot proposes `lopdf` 0.48 and `weezl` 0.2 every week (it did, in
/// #350 and #352), and merging either would break the build or model the wrong decoder.
/// `sha2` is held with them (#496): a test-only dependency on the line `lopdf` 0.42 brings,
/// where 0.11 would add a second copy of the digest crates (it was proposed in #495).
/// Both Cargo entries need it: the fuzz workspace has its own lockfile.
#[test]
fn dependabot_holds_the_pdf_crates_the_compatibility_document_holds() {
    let text =
        std::fs::read_to_string(root().join(".github/dependabot.yml")).expect("dependabot.yml");
    let cargo_entries: Vec<&str> = text
        .split("  - package-ecosystem: ")
        .filter(|entry| entry.starts_with("cargo"))
        .collect();
    assert_eq!(
        cargo_entries.len(),
        2,
        "expected one Cargo entry for the workspace and one for fuzz/"
    );
    let held = ["lopdf", "weezl", "sha2"];
    let mut missing = Vec::new();
    for entry in cargo_entries {
        let directory = entry
            .lines()
            .find_map(|l| l.trim().strip_prefix("directory: "))
            .unwrap_or("?");
        for krate in held {
            let rule = format!("- dependency-name: {krate}");
            if !entry.lines().any(|l| l.trim() == rule) {
                missing.push(format!("{krate} in the entry for {directory}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "Dependabot is not told to hold: {}. The reason is in \
         docs/01-program/COMPATIBILITY.md, \"Parser dependencies\"; remove the rule only \
         when that decision changes.",
        missing.join(", ")
    );
    let document = std::fs::read_to_string(root().join("docs/01-program/COMPATIBILITY.md"))
        .expect("COMPATIBILITY.md");
    for krate in held {
        assert!(
            document.contains(&format!("| `{krate}` |")),
            "COMPATIBILITY.md no longer records `{krate}`, but Dependabot still holds it"
        );
    }
}

#[test]
fn crates_removed_on_purpose_have_not_come_back() {
    let locked = locked();
    let back: Vec<String> = ABSENT
        .iter()
        .filter(|(krate, _)| locked.iter().any(|(n, _)| n == krate))
        .map(|(krate, why)| format!("{krate}: {why}"))
        .collect();
    assert!(
        back.is_empty(),
        "these crates are in Cargo.lock again:\n  {}\n\n`cargo tree -i <crate>` names what \
         brought each one back.",
        back.join("\n  ")
    );
}

/// The advisory IDs an acceptance list names.
fn ids_in(text: &str) -> std::collections::BTreeSet<String> {
    let mut ids = std::collections::BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("RUSTSEC-") {
        let id: String = rest
            .get(at..)
            .unwrap_or("")
            .chars()
            .take("RUSTSEC-0000-0000".len())
            .collect();
        if id.len() == "RUSTSEC-0000-0000".len()
            && id
                .chars()
                .skip("RUSTSEC-".len())
                .all(|c| c.is_ascii_digit() || c == '-')
        {
            ids.insert(id);
        }
        rest = rest.get(at + "RUSTSEC-".len()..).unwrap_or("");
    }
    ids
}

/// The two scanners accept the same advisories, and the security model records them.
///
/// cargo-audit reads `.cargo/audit.toml` and cargo-deny reads `deny.toml`; they share no
/// config, and `docs/01-program/SECURITY-MODEL.md` is where an acceptance is argued. Three
/// lists of one decision drift unless something compares them, and they had: on 2026-12-07
/// cargo-deny's default `unmaintained` scope covered only direct dependencies, so the
/// accepted `ttf-parser` notice, two levels down, was never even examined by it
/// ("advisory-not-detected"), while cargo-audit applied it to the whole tree (SEC-19).
#[test]
fn both_scanners_accept_the_same_advisories_and_the_security_model_records_them() {
    let read = |p: &str| std::fs::read_to_string(root().join(p)).expect(p);
    let ignore_block = |text: &str| -> String {
        text.split_once("ignore = [")
            .and_then(|(_, rest)| rest.split_once("\n]"))
            .map(|(block, _)| block.to_owned())
            .unwrap_or_default()
    };
    let audit = ids_in(&ignore_block(&read(".cargo/audit.toml")));
    let deny_text = read("deny.toml");
    let deny = ids_in(&ignore_block(&deny_text));
    let model = read("docs/01-program/SECURITY-MODEL.md");
    let accepted = model
        .split_once("## Accepted advisories")
        .map(|(_, rest)| rest.split("\n## ").next().unwrap_or(rest).to_owned())
        .expect("SECURITY-MODEL.md has an Accepted advisories section");
    let recorded = ids_in(&accepted);

    assert!(
        !audit.is_empty(),
        "no ids parsed out of .cargo/audit.toml's ignore list"
    );
    assert_eq!(
        audit, deny,
        ".cargo/audit.toml and deny.toml accept different advisories"
    );
    for id in &audit {
        assert!(
            recorded.contains(id),
            "{id} is accepted by both scanners and not argued in SECURITY-MODEL.md's \
             Accepted advisories section"
        );
    }
    for (setting, why) in [
        (
            "unmaintained = \"all\"",
            "an unmaintained crate anywhere in the tree",
        ),
        ("unsound = \"all\"", "an unsound crate anywhere in the tree"),
    ] {
        assert!(
            deny_text.contains(setting),
            "deny.toml lacks `{setting}`, so cargo-deny does not report {why}, while \
             cargo-audit --deny warnings does: the two scanners would disagree about what \
             counts"
        );
    }
}

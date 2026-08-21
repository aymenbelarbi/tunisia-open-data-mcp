//! The README inside a release archive must not describe an unreleased project.
//!
//! `package-release.sh` puts a README into every archive, and for four releases
//! that was the repository's own — which opens by saying **no release has been
//! published**. True where it is written; false everywhere it is read. Someone
//! who downloaded `tn-gov-data-mcp-0.4.0-…tar.gz`, unpacked it and opened the
//! README was told the version was still awaiting its tag, that the Releases
//! page was empty, and that building from source was the way in. The document
//! contradicted the artifact it was inside and argued against installing it.
//!
//! The first attempt at a fix added a sentence to the status block — *"if you
//! are reading this inside a downloaded archive, the tag was pushed from
//! elsewhere and this paragraph is out of date."* It hedged its own paragraph
//! and nothing else. The status line, the "Releases page is empty" sentence and
//! the Option A heading all still contradicted the archive, unqualified. That is
//! the failure this file exists to stop repeating: a partial fix that reads like
//! a complete one.
//!
//! So `readme-for-archive.sh` substitutes the release-state regions, and these
//! tests hold both halves — that the markers it needs are present, and that its
//! output carries none of the repository-only claims.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::process::Command;
use tn_conformance::root;

/// Run the generator for a version and return the README it produces.
fn archive_readme(version: &str) -> String {
    let out = Command::new("bash")
        .arg(root().join("scripts/readme-for-archive.sh"))
        .arg(version)
        .output()
        .expect("the script runs");
    assert!(
        out.status.success(),
        "readme-for-archive.sh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).expect("the README is UTF-8")
}

/// Claims that are true of the repository and false inside a published archive.
///
/// Each of these was in the README that four releases would have shipped.
const REPOSITORY_ONLY: &[&str] = &[
    "awaiting its tag",
    "No release has been published",
    "No release has ever been published",
    "is the way in",
    "is empty and",
    "once v",
];

#[test]
fn the_archive_readme_makes_no_claim_that_the_release_does_not_exist() {
    let readme = archive_readme("0.4.0");
    for claim in REPOSITORY_ONLY {
        assert!(
            !readme.contains(claim),
            "the README shipped inside the archive contains `{claim}`, which tells a \
             reader who just downloaded a release that it does not exist"
        );
    }
}

/// The README and `RELEASE.md` agree on the date runners stopped being allocated.
///
/// # A fact worth stating twice is a fact worth guarding
///
/// The release banner explains *why* the Releases page is empty — no Actions runner has been
/// allocated since a particular date — because a reader looking at an empty page and a red
/// Actions tab otherwise has to guess, and the likeliest guess is that the code is broken.
/// `RELEASE.md` already held that date. Putting it in the README as well is a second copy,
/// which is the thing this repository keeps finding in its own tree, so it arrives with the
/// check that keeps the two equal rather than without one.
///
/// The date is deliberately extracted rather than hard-coded here: a literal in the test
/// would be a **third** copy, and the guard would then be pinning the two documents to
/// itself instead of to each other.
#[test]
fn the_readme_and_the_release_runbook_agree_on_when_runners_stopped() {
    let root = tn_conformance::root();
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README");
    let runbook =
        std::fs::read_to_string(root.join("docs/04-ops-reference/RELEASE.md")).expect("RELEASE.md");

    let dates = |text: &str| -> std::collections::BTreeSet<String> {
        let mut found = std::collections::BTreeSet::new();
        for window in text
            .as_bytes()
            .windows(10)
            .filter(|w| w.iter().all(u8::is_ascii))
        {
            let candidate = String::from_utf8_lossy(window).into_owned();
            let shaped = candidate.len() == 10
                && candidate.get(4..5) == Some("-")
                && candidate.get(7..8) == Some("-")
                && candidate
                    .chars()
                    .enumerate()
                    .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
            if shaped {
                found.insert(candidate);
            }
        }
        found
    };

    // The sentence in each document that carries the claim, so an unrelated date elsewhere
    // in either file cannot satisfy or break this.
    let readme_claim = readme
        .lines()
        .find(|l| l.contains("allocated to this repository since"))
        .expect("the README banner should say when runners stopped");
    let runbook_claim = runbook
        .lines()
        .find(|l| l.contains("has been allocated") && dates(l).len() == 1)
        .expect("RELEASE.md should say when runners stopped");

    let (in_readme, in_runbook) = (dates(readme_claim), dates(runbook_claim));
    assert_eq!(
        in_readme, in_runbook,
        "the README says runners stopped on {in_readme:?} and RELEASE.md says {in_runbook:?}. \
         One of them has been updated and the other has not, which is how a reader ends up \
         with two accounts of why there is no release.\n  README:  {readme_claim}\n  \
         RELEASE: {runbook_claim}"
    );
    assert_eq!(
        in_readme.len(),
        1,
        "expected exactly one date: {in_readme:?}"
    );
}

/// No archive filename in the shipped README names a release other than this one.
///
/// # Naming the right version is not the same as naming only it
///
/// [`the_archive_readme_names_the_version_it_ships_with`] asserts the requested version
/// appears. It cannot see a *second* version also appearing, and one was: the download table,
/// the `tar -xzf` line, the `install` line and the Windows path are passed through from the
/// repository copy, which had its own literal written down. `readme-for-archive.sh 0.5.0`
/// therefore produced a banner reading *"This is release v0.5.0"* above a table listing
/// `tn-gov-data-mcp-0.4.0-*.tar.gz`, and told a reader holding one archive to unpack another.
///
/// The generator substitutes the version into those filenames now, so this asserts the
/// property that fix has: **exactly one** release version is named, and it is the one asked
/// for. Reverting the substitution fails this and leaves the sibling test green, which is why
/// both exist.
#[test]
fn the_archive_readme_names_no_version_but_its_own() {
    for version in ["0.4.0", "0.5.0", "1.2.3-rc.1"] {
        let readme = archive_readme(version);
        let expected = format!("tn-gov-data-mcp-{version}");
        let mut wrong = Vec::new();
        for (number, line) in readme.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("tn-gov-data-mcp-") {
                let tail = rest.get(at..).unwrap_or_default();
                if !tail.starts_with(&expected) {
                    let named: String = tail
                        .chars()
                        .take_while(|c| !c.is_whitespace() && *c != '`' && *c != '/')
                        .collect();
                    wrong.push(format!("{}: {named}", number + 1));
                }
                rest = rest
                    .get(at + "tn-gov-data-mcp-".len()..)
                    .unwrap_or_default();
            }
        }
        assert!(
            wrong.is_empty(),
            "the archive README for {version} names an archive from another release, so it \
             tells a reader holding one download to unpack a different one:\n  {}",
            wrong.join("\n  ")
        );
    }
}

/// The repository copy states the version the workspace is actually at.
///
/// The generator rewrites these on the way into an archive, so a stale literal here cannot
/// reach a released document — but it can still reach a reader of this repository, who is
/// told to download a filename that will never exist. One line of `Cargo.toml`, one grep.
#[test]
fn the_repository_readme_names_the_workspace_version() {
    let root = tn_conformance::root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("workspace manifest");
    let version = manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|v| v.split('"').next())
        .expect("[workspace.package] version");

    let readme = std::fs::read_to_string(root.join("README.md")).expect("README");
    let expected = format!("tn-gov-data-mcp-{version}");
    for (number, line) in readme.lines().enumerate() {
        if let Some(at) = line.find("tn-gov-data-mcp-0.") {
            assert!(
                line.get(at..).is_some_and(|t| t.starts_with(&expected)),
                "README.md:{}: names an archive from a release other than the workspace's \
                 {version}, so it tells a reader to download a file that will never exist:\n  \
                 {line}",
                number + 1
            );
        }
    }
}

#[test]
fn the_archive_readme_names_the_version_it_ships_with() {
    // Not merely the absence of wrong claims — the reader should be able to tell
    // which release they are holding without going back to the filename.
    for version in ["0.4.0", "1.2.3-rc.1"] {
        let readme = archive_readme(version);
        assert!(
            readme.contains(version),
            "the archive README for {version} never names it"
        );
    }
}

#[test]
fn the_repository_readme_keeps_the_markers_the_substitution_needs() {
    // The regions are delimited rather than pattern-matched precisely so that
    // rewording the prose cannot silently disable the substitution. If a marker
    // is dropped the script exits non-zero, and this says so before a release
    // does.
    let readme = std::fs::read_to_string(root().join("README.md")).expect("README.md exists");
    for marker in [
        "<!-- release-status:start -->",
        "<!-- release-status:end -->",
        "<!-- release-option-a:start -->",
        "<!-- release-option-a:end -->",
    ] {
        assert!(
            readme.contains(marker),
            "README.md lost `{marker}`; readme-for-archive.sh needs it to find the \
             release-state text, and without it the archive would ship the repository copy"
        );
    }
}

#[test]
fn a_readme_without_markers_fails_rather_than_shipping_the_repository_copy() {
    // The failure mode that matters is silence. If the markers vanish, the
    // script must refuse — not pass the file through unchanged, which would
    // reintroduce the original defect with nothing to notice it.
    let dir = std::env::temp_dir().join(format!("tn-archive-readme-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let unmarked = dir.join("README.md");
    std::fs::write(&unmarked, "# No markers here\n\nawaiting its tag\n").expect("write");

    let out = Command::new("bash")
        .arg(root().join("scripts/readme-for-archive.sh"))
        .arg("0.4.0")
        .arg(&unmarked)
        .output()
        .expect("the script runs");

    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !out.status.success(),
        "a README with no markers must be refused"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("marker"), "{stderr}");
}

#[test]
fn packaging_generates_the_archive_readme_rather_than_copying_the_repository_one() {
    // The guard above is worthless if `package-release.sh` goes back to `cp`.
    let script = std::fs::read_to_string(root().join("scripts/package-release.sh"))
        .expect("package-release.sh exists");
    assert!(
        script.contains("readme-for-archive.sh"),
        "package-release.sh no longer generates the archive README"
    );
    assert!(
        !script.contains("cp LICENSE README.md"),
        "package-release.sh copies the repository README again, which is the defect"
    );
}

/// The archive README's counts come from the tree, not from a literal.
///
/// The first version of `readme-for-archive.sh` printed "Eight server programs,
/// **twenty-five tools**, seven portals" as text — a hard-coded server count in
/// a packaging file, added in the same change that removed one from
/// `package-release.sh`. Neither documentation guard reaches a shell script and
/// the tests above check phrases, version and markers but never a number, so a
/// ninth server would have shipped an archive holding nine binaries whose README
/// said eight. Only the repository README would have failed the build.
///
/// This asserts the counts equal what the tree holds, so the literal cannot come
/// back without failing.
#[test]
fn the_archive_readme_counts_what_the_tree_actually_holds() {
    let readme = archive_readme("0.4.0");

    let servers = std::fs::read_dir(root().join("servers"))
        .expect("servers/ exists")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .count();
    let tools = std::fs::read_to_string(root().join("tests/conformance/golden/tool-surface.txt"))
        .expect("the golden surface exists")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .count();

    assert!(
        servers > 1 && tools > 1,
        "the walk is broken: {servers}/{tools}"
    );
    assert!(
        readme.contains(&format!("{servers} server programs")),
        "the archive README does not say `{servers} server programs`, and servers/ holds {servers}"
    );
    assert!(
        readme.contains(&format!("**{tools} tools**")),
        "the archive README does not say `{tools} tools`, and the golden surface has {tools}"
    );

    // The portal count went out rather than being guarded: nothing in the tree
    // states how many portals this family talks to, so any number there would be
    // a literal wearing a guard's clothes.
    //
    // Scoped to the generated block. The body of the README discusses portals at
    // length and must go on doing so; the claim being retired is the *count* in
    // the one paragraph this script writes.
    let block = readme
        .split_once("**This is release v")
        .map(|(_, rest)| rest.split_once("\n---").map_or(rest, |(b, _)| b))
        .expect("the generated status block is present");
    assert!(
        !block.contains("portals"),
        "the generated block states a portal count, which has no source in the tree:\n{block}"
    );
}

/// `examples/README.md` ships unmodified, so it must be true in both places.
///
/// `package-release.sh` copies `examples/` into every archive with `cp -r`, and
/// `readme-for-archive.sh` rewrites only `README.md`. So this one file is read
/// in two contexts with opposite premises: in the repository, where no release
/// exists and the Releases page is empty, and inside an unpacked archive, where
/// the reader has already downloaded one.
///
/// It used to open *"**1. Get a binary** — from [Releases](…), or build one"*,
/// followed by a `sha256sum -c` of an archive the repository reader does not
/// have. Step one and step two both failed for anyone starting from a clone —
/// which is everyone, because there is no release. The guards above cover the
/// archive copy of the *repository* README and never reached this file.
///
/// The rule: the route that works from a clone must be named, and pointing at
/// Releases must carry the caveat the repository README carries in its
/// substituted region.
#[test]
fn the_examples_readme_is_true_from_a_clone_as_well_as_from_an_archive() {
    let readme = std::fs::read_to_string(root().join("examples/README.md"))
        .expect("examples/README.md exists");

    assert!(
        readme.contains("cargo build --release"),
        "examples/README.md never names the route that works from a clone. There is no \
         published release, so building from source is the only way to get a binary."
    );

    if readme.contains("/releases") {
        let hedged = [
            "no release has been published",
            "the page is empty",
            "once there is",
        ];
        assert!(
            hedged.iter().any(|h| readme.contains(h)),
            "examples/README.md sends the reader to the Releases page without saying it \
             is empty. It ships inside the archive unmodified, so it has to read \
             correctly for someone who has a release *and* someone who does not."
        );
    }

    // And the verification step must not read as unconditional: a reader who
    // built from source has no `.tar.gz` to check.
    if readme.contains("sha256sum -c") {
        assert!(
            readme.contains("only if you downloaded it") || readme.contains("skip"),
            "examples/README.md tells every reader to verify a checksum of an archive \
             that a source build never produces"
        );
    }
}

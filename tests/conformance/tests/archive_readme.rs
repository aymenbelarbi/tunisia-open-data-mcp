//! The README inside a release archive must not describe an unreleased project.
//!
//! `package-release.sh` puts a README into every archive, and for four releases
//! that was the repository's own — which opens by saying **no release has been
//! published**. True where it is written; false everywhere it is read. Someone
//! who downloaded the archive of version 0.4.0, unpacked it and opened the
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

use tn_conformance::{bash, collapse_whitespace, posix_path, root};

/// Run the generator for a version and return the README it produces.
fn archive_readme(version: &str) -> String {
    let out = bash()
        .arg(posix_path(&root().join("scripts/readme-for-archive.sh")))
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
/// # Five of the six phrases here matched nothing
///
/// The list was written from the README that four releases would have shipped, and the
/// README moved on: `"awaiting its tag"`, `"is the way in"` and three more occurred **zero**
/// times, so the guard was passing on an empty set while three new repository-only sentences
/// were being added to the fence — none of them listed. A list of phrases that a document no
/// longer contains is a guard that checks nothing, which is why
/// [`every_repository_only_claim_is_in_the_repository_readme`] now insists each entry occurs.
///
/// Matched over whitespace-collapsed, lowercased text, so a wrapped or bolded phrase is the
/// same phrase.
const REPOSITORY_ONLY: &[&str] = &[
    "its release page may not be published yet",
    "publishing the page is a step the",
    "if it lists v1.0.0, download the archive for your machine from it",
    "the release page has not been published yet",
];

/// The list above is only a guard while every entry is a live sentence.
#[test]
fn every_repository_only_claim_is_in_the_repository_readme() {
    let readme = std::fs::read_to_string(tn_conformance::root().join("README.md")).expect("README");
    let collapsed = collapse_whitespace(&readme);
    for claim in REPOSITORY_ONLY {
        assert!(
            collapsed.contains(claim),
            "`{claim}` is in REPOSITORY_ONLY and not in README.md, so the archive guard is \
             passing on a phrase nothing could leak. Update the list to what the fence says."
        );
    }
}

#[test]
fn the_archive_readme_makes_no_claim_that_the_release_does_not_exist() {
    let readme = collapse_whitespace(&archive_readme("0.4.0"));
    for claim in REPOSITORY_ONLY {
        assert!(
            !readme.contains(claim),
            "the README shipped inside the archive contains `{claim}`, which tells a \
             reader who just downloaded a release that it does not exist"
        );
    }
}

/// No document states, in the present tense, that this repository has no Actions runners.
///
/// It replaces a guard that held the README and `RELEASE.md` to the same date for when
/// runners stopped. That guard kept two copies of a claim equal and could not tell that both
/// had become false: runners came back on 2026-10-05, and for seven weeks five documents and a
/// test went on saying none had been allocated since 2026-09-14. Availability changed four
/// times in three months. It belongs in a record that is checked, not in prose
/// that has to be noticed and rewritten each time.
///
/// Dated history is fine and stays: `after-pushing.md` and the changelog say what happened
/// when. What this refuses is the present-tense sentence a reader would act on.
#[test]
fn no_document_says_this_repository_has_no_runners() {
    let root = tn_conformance::root();
    let mut files = vec![
        root.join("README.md"),
        root.join("CONTRIBUTING.md"),
        root.join("docs/04-ops-reference/RELEASE.md"),
        root.join("docs/04-ops-reference/KNOWN-LIMITATIONS.md"),
        root.join("docs/01-program/COMPATIBILITY.md"),
        root.join("docs/01-program/OWNER-ACTIONS.md"),
    ];
    // Every runbook: five of them said it on 2026-12-21, the day jobs started again (#497).
    if let Ok(entries) = std::fs::read_dir(root.join("docs/06-runbooks")) {
        files.extend(entries.filter_map(Result::ok).map(|e| e.path()));
    }
    if let Ok(entries) = std::fs::read_dir(root.join(".github/workflows")) {
        files.extend(entries.filter_map(Result::ok).map(|e| e.path()));
    }
    let claims = [
        "none has been allocated",
        "has had no runner",
        "there are no runners",
        "no runner has been allocated",
        "needs an actions runner, and none",
        "does not run on this account",
        "not running on this account",
        "actions stays off",
        "until actions runs again",
        "if github actions runs again",
        "when runners are available",
        "if runners are available",
    ];
    let mut found = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let collapsed = collapse_whitespace(&text);
        for claim in claims {
            if collapsed.contains(claim) {
                found.push(format!(
                    "{}: \"{claim}\"",
                    file.strip_prefix(&root).unwrap_or(file).display()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "these documents say, in the present tense, that the repository has no runners:\n  {}\n\n\
         GitHub Actions does not run on this account, so the verdict is `./scripts/ci-local.sh`. \
         Point the reader at that script instead of stating runner availability, and keep dated history in \
         docs/06-runbooks/after-pushing.md.",
        found.join("\n  ")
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
/// the archives of 0.4.0, and told a reader holding one archive to unpack another.
///
/// The generator substitutes the version into those filenames now, so this asserts the
/// property that fix has: **exactly one** release version is named, and it is the one asked
/// for. Reverting the substitution fails this and leaves the sibling test green, which is why
/// both exist.
#[test]
fn the_archive_readme_names_no_version_but_its_own() {
    for version in ["0.4.0", "0.5.0", "1.2.3-rc.1"] {
        let readme = archive_readme(version);
        let expected = format!("tunisia-open-data-mcp-{version}");
        let mut wrong = Vec::new();
        for (number, line) in readme.lines().enumerate() {
            let mut rest = line;
            while let Some(at) = rest.find("tunisia-open-data-mcp-") {
                let tail = rest.get(at..).unwrap_or_default();
                if !tail.starts_with(&expected) {
                    let named: String = tail
                        .chars()
                        .take_while(|c| !c.is_whitespace() && *c != '`' && *c != '/')
                        .collect();
                    wrong.push(format!("{}: {named}", number + 1));
                }
                rest = rest
                    .get(at + "tunisia-open-data-mcp-".len()..)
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

/// Every archive filename in `text` that names a release other than `version`.
///
/// A helper rather than a loop inside the test, so the cases the test cannot stage against the
/// real tree — a workspace at `1.1.0` with a stale `1.0.0` in the README — are proved on a
/// synthetic document instead of being asserted about in a comment.
fn archive_names_not_of(text: &str, version: &str) -> Vec<(usize, String)> {
    const PREFIX: &str = "tunisia-open-data-mcp-";
    let expected = format!("{PREFIX}{version}");
    let mut wrong = Vec::new();
    for (number, line) in text.lines().enumerate() {
        for (at, _) in line.match_indices(PREFIX) {
            let tail = line.get(at..).unwrap_or_default();
            // A filename, not the project name in prose: a digit follows the prefix.
            let is_filename = tail
                .get(PREFIX.len()..)
                .and_then(|t| t.chars().next())
                .is_some_and(|c| c.is_ascii_digit());
            if is_filename && !tail.starts_with(&expected) {
                let named: String = tail
                    .chars()
                    .take_while(|c| !c.is_whitespace() && *c != '`' && *c != '/' && *c != '\\')
                    .collect();
                wrong.push((number + 1, named));
            }
        }
    }
    wrong
}

/// The workspace version, read from the `[workspace.package]` section and no other.
///
/// The first version of this took the first `version = "` in the file, which was the right
/// section only because `[workspace.package]` happens to precede `[workspace.dependencies]`.
fn workspace_version() -> String {
    let manifest =
        std::fs::read_to_string(tn_conformance::root().join("Cargo.toml")).expect("Cargo.toml");
    let section = manifest
        .split("[workspace.package]")
        .nth(1)
        .expect("[workspace.package] section")
        .split("\n[")
        .next()
        .unwrap_or_default();
    section
        .lines()
        .find_map(|l| l.trim().strip_prefix("version = \""))
        .and_then(|v| v.split('"').next())
        .expect("version under [workspace.package]")
        .to_owned()
}

/// The repository copy states the version the workspace is actually at.
///
/// The generator rewrites these on the way into an archive, so a stale literal here cannot
/// reach a released document — but it can still reach a reader of this repository, who is
/// told to download a filename that will never exist.
///
/// # Three holes in the first version
///
/// It found the first match per line only; it searched for the archive prefix followed by `0.`
/// and so could not see a stale name once a version began with another digit; and it read the first
/// `version = "` in `Cargo.toml` regardless of section. All three are now in
/// [`archive_names_not_of`] and [`workspace_version`], and the second is proved below on a
/// synthetic README because it cannot be staged on the real one.
#[test]
fn the_repository_readme_names_the_workspace_version() {
    let version = workspace_version();
    let readme = std::fs::read_to_string(tn_conformance::root().join("README.md")).expect("README");
    let wrong = archive_names_not_of(&readme, &version);
    assert!(
        wrong.is_empty(),
        "README.md names archives from a release other than the workspace's {version}, so it \
         tells a reader to download files that will never exist:\n  {}",
        wrong
            .iter()
            .map(|(n, name)| format!("line {n}: {name}"))
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// The cases the real tree cannot stage.
#[test]
fn a_stale_archive_name_is_found_whatever_the_major_version_and_however_many_per_line() {
    let readme = "one `tunisia-open-data-mcp-1.0.0-x.tar.gz` and `tunisia-open-data-mcp-1.1.0-y.tar.gz` here\n\
                  and tunisia-open-data-mcp-1.0.0-z on its own\n\
                  the project tunisia-open-data-mcp itself is not a filename\n";
    let wrong = archive_names_not_of(readme, "1.1.0");
    assert_eq!(
        wrong,
        vec![
            (1, "tunisia-open-data-mcp-1.0.0-x.tar.gz".to_owned()),
            (2, "tunisia-open-data-mcp-1.0.0-z".to_owned()),
        ]
    );
    assert!(
        archive_names_not_of(readme, "1.0.0").len() == 1,
        "only the 1.1.0 name is foreign"
    );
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
        "<!-- launch-film:start -->",
        "<!-- launch-film:end -->",
    ] {
        assert!(
            readme.contains(marker),
            "README.md lost `{marker}`; readme-for-archive.sh needs it to find the text it \
             replaces or drops, and without it the archive would ship the repository copy"
        );
    }
}

/// The archive holds the diagrams and no other picture, and it holds no film. So the block
/// that shows the launch film in the repository README is dropped on the way into an
/// archive: left in, it would be a broken picture linking to a file the reader does not have.
#[test]
fn the_archive_readme_carries_no_launch_film() {
    let repository = std::fs::read_to_string(root().join("README.md")).expect("README.md exists");
    assert!(
        repository.contains("](docs/assets/launch/"),
        "README.md no longer shows the launch film, so this test checks nothing; remove it \
         with the `launch-film` markers and their rule in readme-for-archive.sh"
    );
    let archive = archive_readme(&workspace_version());
    let stray: Vec<&str> = archive
        .lines()
        .filter(|line| line.contains("docs/assets/launch/") || line.contains("launch-film"))
        .collect();
    assert!(
        stray.is_empty(),
        "the archive README still carries the launch film block, which the archive does not \
         hold:\n  {}",
        stray.join("\n  ")
    );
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

    let out = bash()
        .arg(posix_path(&root().join("scripts/readme-for-archive.sh")))
        .arg("0.4.0")
        .arg(posix_path(&unmarked))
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
    //
    // The block is the quotation the script prints: the rest of the banner line and every
    // following line that starts with `>`. It was delimited by the horizontal rule that
    // happened to follow it in the README until 2026-12-19, so removing a decorative rule
    // from the README made this read the whole document.
    let block = readme
        .split_once("**This is release v")
        .map(|(_, rest)| {
            rest.lines()
                .enumerate()
                .take_while(|(index, line)| *index == 0 || line.starts_with('>'))
                .map(|(_, line)| line)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .expect("the generated status block is present");
    assert!(
        block.lines().count() > 3,
        "the generated block was not found as a quotation; the scope is broken:\n{block}"
    );
    assert!(
        !block.contains("portals"),
        "the generated block states a portal count, which has no source in the tree:\n{block}"
    );

    // The Option A block is generated too, and it carried `all eight programs` as a literal
    // -- the exact mistake the script's own header records as the reason `SERVERS` is
    // counted from the tree. This assertion is scoped like the one above: the block this
    // script writes states no program count at all; the banner already states the real one.
    let option_a = readme
        .split_once("### Option A")
        .map(|(_, rest)| rest.split_once("\n|").map_or(rest, |(b, _)| b))
        .expect("the generated Option A block is present");
    assert!(
        !option_a.contains("programs") && !option_a.contains("binaries"),
        "the generated Option A block states a program count, which the banner already states \
         from the tree:\n{option_a}"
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

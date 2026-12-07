//! The checks standing between a typo and a permanent tag.
//!
//! # Why these are tested at all
//!
//! `scripts/package-release.sh` opens with the rule this file is applying:
//! *logic that only ever executes inside a CI run is logic whose first
//! execution is also its first test.* Packaging obeyed it. The release **tag**
//! did not — its guards were written as inline steps in
//! `.github/workflows/tag.yml`, and then Actions stopped allocating runners, so
//! they could not be executed at all. Unproven code guarding a permanent,
//! unmovable artefact is the wrong way round.
//!
//! So the guards live in `scripts/check-release-tag.sh`, the workflow calls it,
//! and this drives it. Every case below runs against a throwaway git repository
//! rather than this one, because the happy path is otherwise untestable here:
//! `v0.3.0` already exists locally, and the script — correctly — refuses to
//! move a tag that exists.
//!
//! # What a tag being permanent actually costs
//!
//! Every failing case here is cheap to fix before the tag and impossible after
//! it. The archive names, the container tag and the release title all derive
//! from the version string; a release page with no notes cannot be given notes
//! retroactively without editing history someone may already have fetched.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use tn_conformance::{bash, bsd_tools_path, posix_path};

/// The script under test.
fn script() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/check-release-tag.sh")
}

/// A throwaway repository with a chosen version and changelog.
///
/// A real `git init`, because two of the checks ask git whether a tag exists.
/// Faking that would leave the only part of the script that touches anything
/// outside its own arguments unexercised.
///
/// Hand-rolled rather than pulling in `tempfile`, following
/// `crates/tn-cache/tests/cache.rs`, which made the same call for the same
/// reason: the helper is a few lines and this workspace adds dependencies
/// deliberately.
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(cargo_version: &str, changelog: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tn-release-tag-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create the fixture directory");

        std::fs::write(
            dir.join("Cargo.toml"),
            format!("[workspace.package]\nversion = \"{cargo_version}\"\n"),
        )
        .expect("write Cargo.toml");
        std::fs::write(dir.join("CHANGELOG.md"), changelog).expect("write CHANGELOG.md");

        Command::new("git")
            .args(["init", "-q", "."])
            .current_dir(&dir)
            .output()
            .expect("git runs");

        Self { dir }
    }

    fn path(&self) -> &Path {
        &self.dir
    }

    /// Tag the fixture, so the "tags are not moved" check has something to find.
    fn tag(&self, name: &str) {
        // An empty commit first: a tag needs an object to point at.
        for args in [
            vec!["config", "user.email", "t@example.invalid"],
            vec!["config", "user.name", "test"],
            vec!["commit", "-q", "--allow-empty", "-m", "x"],
            vec!["tag", name],
        ] {
            Command::new("git")
                .args(&args)
                .current_dir(&self.dir)
                .output()
                .expect("git runs");
        }
    }

    /// Run the script against this fixture. Returns (success, stdout, stderr).
    fn check(&self, version: &str) -> (bool, String, String) {
        self.check_with(version, &[])
    }

    /// As [`Self::check`], with extra arguments.
    fn check_with(&self, version: &str, args: &[&str]) -> (bool, String, String) {
        self.check_under(None, version, args)
    }

    /// As [`Self::check_with`], with `PATH` replaced when one is given.
    fn check_under(
        &self,
        path: Option<&std::ffi::OsStr>,
        version: &str,
        args: &[&str],
    ) -> (bool, String, String) {
        let mut command = bash();
        command
            .arg(posix_path(&script()))
            .arg(version)
            .args(args)
            .env("TN_RELEASE_ROOT", posix_path(self.path()));
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let out = command.output().expect("the script runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A changelog with a section for `version`, and an older one after it.
///
/// The second section is not decoration: it is what makes `--notes` provable.
/// An extractor with no lower bound returns the rest of the file, and against a
/// one-section fixture that is indistinguishable from correct.
fn changelog_for(version: &str) -> String {
    format!(
        "# Changelog\n\n## v{version} — 2026-08-15, a release\n\nSome notes.\n\n\
         ## v0.0.1 — 2020-01-01, ancient\n\nNot these.\n"
    )
}

#[test]
fn a_version_that_matches_everything_is_allowed_and_yields_its_heading() {
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));
    let (ok, stdout, stderr) = fixture.check("1.4.2");

    assert!(ok, "should be allowed; stderr: {stderr}");
    assert_eq!(
        stdout, "v1.4.2 — 2026-08-15, a release",
        "the tag message is the changelog heading, so the tag says what the release is \
         rather than repeating its own number"
    );
}

#[test]
fn a_leading_v_is_refused_and_the_message_says_what_was_meant() {
    // The most likely typo: the tag is `v1.4.2` and the version is `1.4.2`.
    // Passing the tag name would otherwise produce `vv1.4.2`.
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));
    let (ok, _, stderr) = fixture.check("v1.4.2");

    assert!(!ok);
    assert!(
        stderr.contains("without a leading 'v'") && stderr.contains("'1.4.2'"),
        "the message should name the version that was meant: {stderr}"
    );
}

#[test]
fn a_version_the_workspace_does_not_build_is_refused() {
    // The one mistake worth failing hardest on. Archive names, the container
    // tag and the release title all derive from this string, and it is
    // permanent from the moment the tag exists.
    let fixture = Fixture::new("1.4.2", &changelog_for("9.9.9"));
    let (ok, _, stderr) = fixture.check("9.9.9");

    assert!(!ok);
    assert!(
        stderr.contains("9.9.9") && stderr.contains("1.4.2"),
        "the message should name both versions so the fix is obvious: {stderr}"
    );
}

#[test]
fn a_version_with_no_changelog_section_is_refused() {
    // A release page with nothing on it. The workflow's first draft only
    // *warned* about this; failing is right, because writing the notes takes a
    // minute before the tag and cannot be done cleanly after it.
    let fixture = Fixture::new("1.4.2", "# Changelog\n\n## v1.0.0 — older\n");
    let (ok, _, stderr) = fixture.check("1.4.2");

    assert!(!ok);
    assert!(
        stderr.contains("no '## v1.4.2' section"),
        "the message should name the heading it looked for: {stderr}"
    );
}

#[test]
fn an_existing_tag_is_never_moved() {
    // Anyone who already pulled that tag's artifacts would be left holding
    // something it no longer points at.
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));
    fixture.tag("v1.4.2");
    let (ok, _, stderr) = fixture.check("1.4.2");

    assert!(!ok, "an existing tag must not be re-cut");
    assert!(
        stderr.contains("already exists") && stderr.contains("not moved"),
        "{stderr}"
    );
}

#[test]
fn nonsense_that_is_not_a_version_is_refused() {
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));
    for nonsense in ["1.2", "latest", "1.4.2.3", "", "1.4.x"] {
        let (ok, _, stderr) = fixture.check(nonsense);
        assert!(!ok, "`{nonsense}` should be refused");
        assert!(
            !stderr.is_empty(),
            "`{nonsense}` was refused with no explanation"
        );
    }
}

#[test]
fn a_pre_release_version_is_allowed() {
    // `0.4.0-rc.1` is a legitimate thing to tag, and a semver check written
    // only for `major.minor.patch` would refuse it.
    let fixture = Fixture::new("0.4.0-rc.1", &changelog_for("0.4.0-rc.1"));
    let (ok, stdout, stderr) = fixture.check("0.4.0-rc.1");

    assert!(ok, "a pre-release should be taggable; stderr: {stderr}");
    assert!(stdout.starts_with("v0.4.0-rc.1"), "{stdout}");
}

#[test]
fn the_workflow_calls_the_script_rather_than_repeating_it() {
    // The point of extracting these checks. If `tag.yml` grows its own copy of
    // a guard, that copy is untested again and this file stops covering the
    // thing that actually runs.
    let workflow = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/tag.yml"),
    )
    .expect("tag.yml exists");

    assert!(
        workflow.contains("check-release-tag.sh"),
        "tag.yml should call the script these tests cover"
    );
    for reimplemented in ["grep -m1 '^version = '", "ls-remote --exit-code --tags"] {
        assert!(
            !workflow.contains(reimplemented),
            "tag.yml has its own copy of `{reimplemented}`, which nothing tests"
        );
    }
}

/// `--already-tagged` skips the "does not exist yet" rule and nothing else.
///
/// `release.yml` runs after the push that created the tag, so the tag is always
/// present by then. Wiring the plain form into that workflow — which is what the
/// first attempt at this did — produces a step that fails on every single
/// release, while looking like a careful safety check.
#[test]
fn already_tagged_allows_the_tag_to_exist_but_still_checks_everything_else() {
    let fixture = Fixture::new("1.2.3", &changelog_for("1.2.3"));
    fixture.tag("v1.2.3");

    // The pre-tag form refuses it, which is the behaviour tagging relies on.
    let (ok, _, stderr) = fixture.check("1.2.3");
    assert!(!ok, "the pre-tag form must still refuse an existing tag");
    assert!(stderr.contains("not moved"), "{stderr}");

    // The post-tag form accepts it, and still yields the heading.
    let (ok, stdout, stderr) = fixture.check_with("1.2.3", &["--already-tagged"]);
    assert!(
        ok,
        "--already-tagged should accept an existing tag: {stderr}"
    );
    assert!(stdout.contains("1.2.3"), "{stdout}");
}

#[test]
fn already_tagged_does_not_excuse_a_version_the_workspace_does_not_build() {
    // The flag relaxes exactly one rule. If it relaxed the version match, a
    // mistyped tag would sail through the very job added to catch it.
    let fixture = Fixture::new("1.2.3", &changelog_for("9.9.9"));
    fixture.tag("v9.9.9");
    let (ok, _, stderr) = fixture.check_with("9.9.9", &["--already-tagged"]);
    assert!(
        !ok,
        "a version the workspace does not build must still be refused"
    );
    assert!(stderr.contains("builds 1.2.3"), "{stderr}");
}

#[test]
fn an_unknown_option_is_refused_rather_than_ignored() {
    // A typo'd flag that is silently ignored would turn a check into a no-op,
    // which is worse than not having it.
    let fixture = Fixture::new("1.2.3", &changelog_for("1.2.3"));
    let (ok, _, stderr) = fixture.check_with("1.2.3", &["--check-remot"]);
    assert!(!ok, "an unknown option must not be ignored");
    assert!(stderr.contains("unknown option"), "{stderr}");
}

/// `release.yml` must call the script too, and with the right form.
#[test]
fn the_release_workflow_calls_the_script_in_its_post_tag_form() {
    let workflow = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release.yml"),
    )
    .expect("release.yml exists");

    assert!(
        workflow.contains("check-release-tag.sh"),
        "release.yml publishes a release without checking the tag names the version built"
    );
    assert!(
        workflow.contains("--already-tagged"),
        "release.yml runs after the tag exists, so it needs --already-tagged; the plain \
         form would fail every release"
    );
}

// ------------------------------------------------------- the release page

/// An empty section is refused, because it is the page the guard exists to stop.
///
/// The check used to grep for the `## vX.Y.Z` heading alone. A heading followed
/// immediately by the next heading satisfied it — so the guard whose whole
/// purpose is "a release page must say something" was satisfied by a release
/// page that says nothing. Confirmed against the real script before the fix.
#[test]
fn a_changelog_section_with_no_body_is_refused() {
    let fixture = Fixture::new(
        "1.4.2",
        "# Changelog\n\n## v1.4.2 — 2026-08-15\n\n## v1.4.1 — 2026-08-01\n\nOld notes.\n",
    );
    let (ok, _, stderr) = fixture.check("1.4.2");

    assert!(!ok, "an empty section must not be taggable");
    assert!(
        stderr.contains("empty"),
        "the message must say what is wrong, not just that something is: {stderr}"
    );
}

/// `--notes` returns this version's section and stops at the next one.
#[test]
fn notes_are_this_versions_section_and_end_where_the_next_begins() {
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));
    let (ok, stdout, stderr) = fixture.check_with("1.4.2", &["--notes"]);

    assert!(ok, "should succeed; stderr: {stderr}");
    assert!(stdout.contains("Some notes."), "the section body: {stdout}");
    assert!(
        !stdout.contains("Not these."),
        "the extractor ran past the next heading and swept up an older release: {stdout}"
    );
    assert!(
        !stdout.contains("## v1.4.2"),
        "the heading is the release title, which `gh release create` sets from the tag; \
         repeating it in the body prints it twice: {stdout}"
    );
}

/// A version is not a prefix of a longer one.
///
/// `## v1.4.20` starts with `## v1.4.2`, and the old heading check was a bare
/// prefix grep. A release could have taken another release's notes.
#[test]
fn a_version_does_not_match_a_longer_version_that_starts_with_it() {
    let fixture = Fixture::new(
        "1.4.2",
        "# Changelog\n\n## v1.4.20 — later\n\nThe wrong notes.\n",
    );
    let (ok, _, stderr) = fixture.check("1.4.2");

    assert!(
        !ok,
        "1.4.2 has no section of its own and must not borrow 1.4.20's"
    );
    assert!(stderr.contains("no '## v1.4.2' section"), "{stderr}");
}

// ------------------------------------------------------------ pre-release

/// `--is-stable` answers the question both dangerous actions turn on.
///
/// Phrased positively on purpose. Publishing as the current release and moving
/// `:latest` are the irreversible half, so they are gated on an explicit
/// success — any failure of this script declines to do them, rather than doing
/// them by default.
#[test]
fn is_stable_separates_a_release_from_a_candidate() {
    let fixture = Fixture::new("1.4.2", &changelog_for("1.4.2"));

    let (stable, _, _) = fixture.check_with("1.4.2", &["--is-stable"]);
    assert!(stable, "1.4.2 is a stable release");

    let (candidate, _, _) = fixture.check_with("1.4.2-rc.1", &["--is-stable"]);
    assert!(
        !candidate,
        "1.4.2-rc.1 is a candidate; treating it as stable is what moves :latest onto it"
    );

    // And it answers about the version alone: a candidate the fixture cannot
    // build and has no changelog for still gets a straight answer, because the
    // caller is asking what kind of version it is, not whether it may be tagged.
    let (nonsense, _, _) = fixture.check_with("9.9.9-beta", &["--is-stable"]);
    assert!(!nonsense, "9.9.9-beta is a candidate whatever else is true");
}

/// The workflow must consume both answers rather than deciding for itself.
#[test]
fn the_release_workflow_takes_its_notes_and_its_prerelease_flag_from_the_script() {
    let workflow = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release.yml"),
    )
    .expect("release.yml exists");

    assert!(
        workflow.contains("--notes"),
        "the release page is built from the preamble and commit subjects alone; the \
         changelog section the tag guard forced someone to write never reaches it"
    );
    assert!(
        !workflow.contains("--notes-file .github/release-notes-preamble.md"),
        "the preamble is still the whole page"
    );
    assert!(
        workflow.contains("--prerelease"),
        "a candidate would publish as the current release"
    );
    assert!(
        workflow.contains("--is-stable"),
        "the pre-release decision must come from the tested script, not from a \
         string test written twice in YAML"
    );
    assert!(
        !workflow.contains(":latest\n"),
        ":latest is pushed unconditionally, so a release candidate takes it"
    );
}

// ------------------------------------------- a tag that cannot be stranded

/// The text of one top-level job block in a workflow, by name.
///
/// Slicing by indentation rather than searching the whole file, because the
/// assertions below are about *which job* carries a condition. A `.contains`
/// over the whole document cannot tell `publish`'s gate from `image`'s, and
/// two jobs that must both be reachable are exactly the thing being checked.
fn job_block<'a>(workflow: &'a str, name: &str) -> &'a str {
    let header = format!("\n  {name}:\n");
    let start = workflow
        .find(&header)
        .unwrap_or_else(|| panic!("release.yml has no `{name}:` job"))
        + 1;
    let rest = &workflow[start..];
    // The next line at two-space indentation that is not a comment ends it.
    let end = rest
        .match_indices("\n  ")
        .find(|(i, _)| {
            let after = &rest[i + 3..];
            !after.starts_with(' ') && !after.starts_with('#') && !after.starts_with('-')
        })
        .map_or(rest.len(), |(i, _)| i + 1);
    &rest[..end]
}

fn release_workflow() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/release.yml"),
    )
    .expect("release.yml exists")
}

/// A tag pushed into a repository with no runners must still be publishable.
///
/// `publish` and `image` were gated on `github.ref_type == 'tag'` and nothing
/// else. That is correct while runners exist and a trap while they do not: the
/// tag's one push-triggered run dies in seconds, and re-running a workflow run
/// — GitHub's only recovery — expires. The tag is permanent and tags are never
/// moved, so the release became unreachable by any route.
///
/// Both jobs must therefore be reachable from a `workflow_dispatch`, which is
/// what `needs.verify.outputs.publish` buys. Restoring either gate to
/// `github.ref_type` fails this.
#[test]
fn the_two_publishing_jobs_are_reachable_without_a_tag_push() {
    let workflow = release_workflow();

    for job in ["publish", "image"] {
        let block = job_block(&workflow, job);
        assert!(
            block.contains("if: needs.verify.outputs.publish == 'true'"),
            "`{job}` is not gated on the resolved publish decision, so a tag whose own run \
             never reached a runner cannot be published by any other route"
        );
        assert!(
            !block.contains("if: github.ref_type == 'tag'"),
            "`{job}` is gated on the ref type again — a dispatch can no longer publish, \
             which is the state that stranded three prepared versions"
        );
        assert!(
            block.contains("needs.verify.outputs.ref"),
            "`{job}` checks out the default ref, so a publishing dispatch would release \
             the branch head under the tag's name"
        );
    }
}

/// And the default must stay a dry run.
///
/// The whole safety of the input above rests on it being off unless asked for.
/// A `default: true` would turn every rehearsal into a publication, which is
/// the failure the dry-run path exists to prevent.
#[test]
fn publishing_is_opt_in_and_the_ordinary_dispatch_stays_a_dry_run() {
    let workflow = release_workflow();
    let header = workflow
        .split("jobs:")
        .next()
        .expect("release.yml has a jobs: section");

    let publish_input = header
        .split("      publish:")
        .nth(1)
        .expect("release.yml has no `publish` dispatch input");
    assert!(
        publish_input.contains("type: boolean"),
        "the publish input is not a boolean, so `inputs.publish` is a string and the \
         `if` conditions above compare against the wrong thing"
    );
    assert!(
        publish_input.contains("default: false"),
        "publishing is no longer opt-in; every dry run would mint a release"
    );
}

/// The version is resolved once, and the publishing jobs read that answer.
///
/// `GITHUB_REF_NAME` names the *branch* on a `workflow_dispatch`, so any job
/// still deriving the version from it would tag `ghcr.io/...:main` and ask
/// `gh release create main` the first time the recovery path was used — which
/// is precisely the path that only ever runs when something has already gone
/// wrong, and therefore the one least likely to be noticed.
#[test]
fn the_publishing_jobs_take_the_version_from_the_one_place_it_is_resolved() {
    let workflow = release_workflow();

    for job in ["build", "publish", "image"] {
        let block = job_block(&workflow, job);
        let code: String = block
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !code.contains("GITHUB_REF_NAME"),
            "`{job}` still derives the version from GITHUB_REF_NAME, which is the branch \
             name on a publishing dispatch"
        );
    }

    let verify = job_block(&workflow, "verify");
    assert!(
        verify.contains("id: resolve"),
        "nothing resolves the version, so the jobs above have nothing to read"
    );
    for output in ["version:", "tag:", "publish:", "ref:"] {
        assert!(
            verify.contains(&format!("      {output} ${{{{ steps.resolve.outputs.")),
            "`verify` does not export `{output}`, so `needs.verify.outputs` is empty and \
             every consumer silently interpolates nothing"
        );
    }
}

// -------------------------------------------- a release big enough to break it

/// A large changelog section must not kill the script.
///
/// `check-release-tag.sh` extracted its heading and body with
/// `printf '%s\n' "$SECTION" | head -n 1` and `| tail -n +2`. Under
/// `set -euo pipefail` that dies of **SIGPIPE** once the section is large
/// enough that `head` exits before `printf` has finished writing: the pipeline
/// reports 141, `set -e` aborts, and the script prints **nothing at all** —
/// no message on stdout, none on stderr.
///
/// Found cutting v0.5.0, whose section is roughly 1,500 lines. Every release
/// before it was small enough to get away with, which is the shape of the
/// problem: the guard standing between a typo and a permanent tag worked on
/// small releases and failed silently on the first big one. With a runner, the
/// `verify` job would have failed with an empty error.
///
/// Sized well past the pipe buffer so the race is not a race.
#[test]
fn a_changelog_section_larger_than_a_pipe_buffer_is_still_read() {
    let body: String = (0..40_000)
        .map(|n| format!("- entry {n}, long enough to matter for the byte count\n"))
        .collect();
    let changelog = format!("# Changelog\n\n## v2.0.0 — 2026-08-20\n\n{body}\n## v1.9.0\n\nOld.\n");
    let fixture = Fixture::new("2.0.0", &changelog);

    let (ok, stdout, stderr) = fixture.check("2.0.0");
    assert!(
        ok,
        "a {} KiB changelog section defeats the script. stdout: {stdout:?}, stderr: {stderr:?}",
        changelog.len() / 1024
    );
    assert!(
        stdout.contains("v2.0.0"),
        "the tag message should be the heading; got {stdout:?}"
    );

    // And `--notes` must return the whole body, not the prefix that fitted.
    let (notes_ok, notes, _) = fixture.check_with("2.0.0", &["--notes"]);
    assert!(notes_ok, "--notes failed on a large section");
    assert!(
        notes.contains("- entry 0,") && notes.contains("- entry 39999,"),
        "--notes truncated the section: {} bytes back from {} bytes of body",
        notes.len(),
        body.len()
    );
    assert!(
        !notes.contains("## v1.9.0"),
        "--notes ran past the section boundary into the previous release"
    );
}

/// The dots in a version are literal under every awk, including macOS's.
///
/// The section heading is found with a regex built from the version, its dots
/// escaped. The script passed it to awk with `-v`, which escape-processes the
/// value, and the BWK awk that macOS ships turns `\.` into `.`. There, the dots
/// became wildcards and `0.7.0` matched a `## v0x7x0` heading, so a release could
/// take another section's notes on a maintainer's Mac and nowhere else.
///
/// Run with the default awk, and again under BWK awk when this machine has it
/// (`original-awk` on Linux). On macOS the default run already is BWK awk.
#[test]
fn a_dot_in_the_version_is_literal_under_every_awk() {
    let fixture = Fixture::new(
        "0.7.0",
        "# Changelog\n\n## v0x7x0 — 2026-08-15, not this one\n\nWrong notes.\n",
    );
    let bwk = bsd_tools_path();
    let mut runs = vec![("default awk", None)];
    if let Some(path) = bwk.as_deref() {
        runs.push(("BWK awk", Some(path)));
    } else {
        eprintln!(
            "BWK awk is not installed (`original-awk`); only the default awk was exercised. \
             The macOS CI leg runs this test with BWK awk as the system awk."
        );
    }
    for (label, path) in runs {
        let (ok, stdout, stderr) = fixture.check_under(path, "0.7.0", &[]);
        assert!(
            !ok,
            "under {label}, `## v0x7x0` was accepted as the section for 0.7.0, so the dots \
             in the version were read as wildcards.\nstdout: {stdout}\nstderr: {stderr}"
        );
        assert!(
            stderr.contains("no '## v0.7.0' section"),
            "under {label}, the refusal should be the missing section: {stderr}"
        );
    }
}

//! The read-only promise, checked where it can actually run.
//!
//! # The claim being defended
//!
//! `README.md` tells a first-time reader, under *Safety*, that this family
//! **cannot** change or delete government data: *"There are no write operations
//! anywhere in the code, and no setting adds one."* That is
//! the strongest promise this project makes to someone about to run it on a
//! work machine, and it is the one a reviewer would check first.
//!
//! # Why it moved out of the workflow
//!
//! It was enforced by two `grep` steps in `.github/workflows/ci.yml` and
//! nowhere else. `scripts/package-release.sh` states the rule that makes that a
//! problem — *logic that only ever executes inside a CI run is logic whose first
//! execution is also its first test* — and `scripts/check-release-tag.sh` was
//! extracted for exactly this reason when Actions stopped allocating runners.
//! A guard that cannot run is not a guard. This one now runs in
//! `cargo test --workspace`, on every machine, with no runner involved.
//!
//! The workflow keeps its steps; they are a second line, not the only one.
//!
//! # Why the CKAN list was not enough
//!
//! The workflow bans CKAN's own write actions — `package_create`,
//! `datastore_upsert` and friends. Every portal in this family used to be CKAN,
//! so that was the whole surface. It no longer is.
//!
//! Measured 2026-08-15 on `opendata.interieur.gov.tn`, a CakePHP site with no
//! API: **41 of the 101 recorded pages carry**
//!
//! ```text
//! $.get('https://opendata.interieur.gov.tn/fr/datas/ajax_rating', { id: 158, note: … })
//! ```
//!
//! A **GET** that records a rating against a dataset. It is a write, it is
//! reachable by a crawler that follows links, it is not a CKAN action, and the
//! CKAN-shaped ban would not have seen it. A crawler for that portal is exactly
//! the kind of code about to be written, which is when the guard needs widening
//! — not after.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use tn_conformance::{bash, markdown_sources, posix_path, root, rust_sources};

/// A string that must not appear in code, and why.
struct Forbidden {
    needle: &'static str,
    reason: &'static str,
}

/// Everything that would make this family capable of changing upstream data.
///
/// Matched as literal strings including the quotes where the value is an API
/// action name, so prose in doc comments stays free to explain why each is
/// absent — several of them are discussed at length in `COMPATIBILITY.md` and in
/// the crate docs, and a guard that forbade *mentioning* them would forbid
/// documenting the decision.
const FORBIDDEN: &[Forbidden] = &[
    // CKAN's own write surface. Four portals in this family are CKAN.
    Forbidden {
        needle: "\"package_create\"",
        reason: "CKAN dataset creation",
    },
    Forbidden {
        needle: "\"package_update\"",
        reason: "CKAN dataset mutation",
    },
    Forbidden {
        needle: "\"package_delete\"",
        reason: "CKAN dataset deletion",
    },
    Forbidden {
        needle: "\"resource_create\"",
        reason: "CKAN resource creation",
    },
    Forbidden {
        needle: "\"resource_update\"",
        reason: "CKAN resource mutation",
    },
    Forbidden {
        needle: "\"resource_delete\"",
        reason: "CKAN resource deletion",
    },
    Forbidden {
        needle: "\"datastore_create\"",
        reason: "DataStore table creation",
    },
    Forbidden {
        needle: "\"datastore_upsert\"",
        reason: "DataStore row mutation",
    },
    Forbidden {
        needle: "\"datastore_delete\"",
        reason: "DataStore row deletion",
    },
    // Not CKAN, and the reason this list stopped being CKAN-shaped.
    Forbidden {
        needle: "ajax_rating",
        reason: "opendata.interieur.gov.tn records a dataset rating from a GET; \
                 a crawler that follows it writes to a government portal",
    },
];

/// Whether a line is documentation rather than code.
///
/// One function because there were three copies: inline in the write guard,
/// inline in the TLS guard, and retyped as a local closure inside the test that
/// exists to pin the exemption *"exactly this wide and no wider"*. That last
/// one meant narrowing or widening the real rule left the test holding it
/// green — it compared two string literals against a rule nothing else used.
fn is_documentation(line: &str) -> bool {
    let code = line.trim_start();
    code.starts_with("//") || code.starts_with("* ")
}

#[test]
fn no_code_in_this_family_can_write_to_a_portal() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found under {} — the walk is broken, and a guard that \
         scans nothing passes silently",
        files.len(),
        root.display()
    );

    let mut violations = Vec::new();
    for file in &files {
        // This file names every forbidden string on purpose.
        if file.ends_with("read_only.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            // Comments are exempt, and this is not a loophole — it is the
            // difference between doing the thing and explaining why the thing
            // is not done. The CKAN entries achieve the same by requiring the
            // quotes an action name carries in code, which is why
            // `COMPATIBILITY.md` and several crate docs can discuss
            // `package_create` at length.
            //
            // `ajax_rating` has no such quoting, so it needs this: the module
            // documentation in `tn-html-crawl` names the endpoint precisely so
            // the next person knows why it must never be requested, and that
            // documentation tripped this guard the first time it ran.
            if is_documentation(line) {
                continue;
            }
            for forbidden in FORBIDDEN {
                if line.contains(forbidden.needle) {
                    violations.push(format!(
                        "{}:{}: `{}` — {}",
                        file.strip_prefix(&root).unwrap_or(file).display(),
                        number + 1,
                        forbidden.needle,
                        forbidden.reason
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "this family is read-only, and the README promises it in those words. Found:\n{}",
        violations.join("\n")
    );
}

#[test]
fn documenting_a_banned_endpoint_is_allowed_but_calling_it_is_not() {
    // The exemption above has to be exactly this wide and no wider. When
    // `tn-interieur-mcp` was written, its module documentation explained why
    // `ajax_rating` must never be requested — and the guard failed the build
    // for saying so, which would have left the next reader with a ban and no
    // reason for it.
    let banned = FORBIDDEN
        .iter()
        .find(|f| f.needle == "ajax_rating")
        .expect("the interior ministry's rating endpoint is on the list");

    // Every shape documentation actually takes in this tree, and the two shapes
    // code does — driven through `is_documentation`, which is the function both
    // guards above call.
    let documented = [
        "    //! `$.get('…/fr/datas/ajax_rating', { id: 1 })` records a rating.",
        "/// Never request `ajax_rating`: it is a write.",
        "// ajax_rating records a rating",
        "     * ajax_rating, in a block comment",
    ];
    let called = [
        r#"    let url = Url::parse("https://host/fr/datas/ajax_rating")?;"#,
        r#"const RATING: &str = "/fr/datas/ajax_rating";"#,
    ];

    for line in documented {
        assert!(line.contains(banned.needle), "test line lost the needle");
        assert!(
            is_documentation(line),
            "documentation naming the endpoint must be exempt, and `{line}` is not \
             recognised as documentation. The exemption has been narrowed, so the module \
             docs explaining why the endpoint must never be requested now fail the build \
             — which is what happened the first time this guard ran."
        );
    }
    for line in called {
        assert!(line.contains(banned.needle), "test line lost the needle");
        assert!(
            !is_documentation(line),
            "code naming the endpoint must not be exempt, and `{line}` is being treated as \
             documentation. The exemption has been widened into a loophole."
        );
    }
}

/// Ways to stop verifying a TLS certificate, and why each is banned.
///
/// The workflow matches these with regexes; these are the literal shapes the
/// code would actually take, which is what a Rust `contains` can check without
/// a regex crate. `ServerCertVerifier for` rather than the `impl` form, so any
/// path prefix — `rustls::client::danger::ServerCertVerifier` — is caught.
///
/// # Each literal is split, so this table cannot match itself
///
/// `ci.yml` greps every `*.rs` file for these patterns and exempts no file and
/// no comment. Spelled whole, the four entries below *are* four bypasses as far
/// as that grep is concerned — and were: the TLS step failed on this file, and
/// on the sentence above it, for every commit between 2026-09-03 and
/// 2026-09-14. `concat!` puts the pieces together at compile time, so the
/// needle exists for the guard and the pattern never exists in the source.
const TLS_BYPASSES: &[Forbidden] = &[
    Forbidden {
        needle: concat!("danger_accept_invalid_", "certs("),
        reason: "accepts any certificate, including one presented by an interceptor",
    },
    Forbidden {
        needle: concat!("danger_accept_invalid_", "hostnames("),
        reason: "accepts a valid certificate issued for a different host",
    },
    Forbidden {
        needle: concat!(".dangerous", "()"),
        reason: "the rustls escape hatch for installing a custom verifier",
    },
    Forbidden {
        needle: concat!("ServerCertVerifier", " for"),
        reason: "a hand-written verifier, which is how verification gets quietly skipped",
    },
];

/// The TLS-bypass ban, moved where it can run.
///
/// This lived only in `ci.yml`, which is the state
/// `no_code_in_this_family_can_write_to_a_portal` was written to end — and the
/// lesson did not get generalised at the time, so this one and the
/// `datastore_search_sql` ban stayed in YAML with no runner allocated. A guard
/// that cannot run is not a guard, whatever it is guarding.
///
/// It matters more than the others. Two portals in this family are reached over
/// a deliberately non-default TLS path — a pinned Sectigo intermediate for
/// `*.data.gov.tn`, a TunTrust anchor for agridata and transport — and the
/// tempting repair for any failure there is one line that turns verification
/// off. `tls.rs` exists so the correct anchor is configured instead, and
/// `crates/tn-http/src/tls.rs`'s decision table records which host gets which.
#[test]
fn no_code_in_this_family_bypasses_tls_verification() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );

    let mut violations = Vec::new();
    for file in &files {
        // No exemption for this file. It used to need one, because the table
        // above spelled the bypasses whole; `concat!` removed the reason, and
        // with it a hole — a bypass written into the conformance suite itself
        // was the one place this guard did not look.
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if is_documentation(line) {
                continue;
            }
            for bypass in TLS_BYPASSES {
                if line.contains(bypass.needle) {
                    violations.push(format!(
                        "{}:{}: `{}` — {}",
                        file.strip_prefix(&root).unwrap_or(file).display(),
                        number + 1,
                        bypass.needle,
                        bypass.reason
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "TLS verification is bypassed at a call site:\n{}\n\n\
         Pin or trust the correct issuer instead — `crates/tn-http/src/tls.rs` holds the \
         per-host decision table and `docs/06-runbooks/troubleshooting.md` the diagnosis.",
        violations.join("\n")
    );
}

/// The one file outside `tn-http` that makes an HTTP request in shipped code.
const KEY_FETCH: &str = "crates/tn-mcp-remote/src/oauth/keys.rs";

/// Whether a line uses the HTTP library for more than its URL type, however it is imported.
fn uses_the_http_library(line: &str) -> bool {
    line.replace("reqwest::Url", "").contains("reqwest")
}

/// Portal requests go through `tn-http`, which holds the allowlist. OAuth mode (#544) adds
/// one other request: the `GET` of the authorization server's public keys, at an address the
/// operator configured. This keeps it the only one: no other file uses the library, and that
/// file sends nothing but a `GET`, without a body or a credential.
#[test]
fn the_only_request_that_is_not_to_a_portal_is_the_get_of_the_issuers_keys() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    rust_sources(&root.join("servers"), &mut files);
    let mut makes_requests = Vec::new();
    for file in &files {
        let name = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let code: Vec<&str> = text
            .split("#[cfg(test)]\nmod ")
            .next()
            .unwrap_or_default()
            .lines()
            .filter(|line| !is_documentation(line))
            .collect();
        // Shipped code only, and not the portal client, whose rules are its own crate's.
        if name.contains("/src/")
            && !name.starts_with("crates/tn-http/")
            && code.iter().any(|line| uses_the_http_library(line))
        {
            makes_requests.push((name, code.join("\n")));
        }
    }
    let names: Vec<&str> = makes_requests
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        [KEY_FETCH],
        "a file outside `tn-http` uses the HTTP library. A portal is asked through \
         `tn_http::PortalClient`, which checks the allowlist."
    );
    for (name, code) in &makes_requests {
        assert_eq!(code.matches(".get(url.clone())").count(), 1, "{name}");
        assert_eq!(code.matches(".send()").count(), 1, "{name}");
        for other in [
            ".post(",
            ".put(",
            ".patch(",
            ".delete(",
            ".request(",
            ".execute(",
            ".body(",
            ".json(&",
            ".form(",
            ".multipart(",
            ".bearer_auth(",
            ".basic_auth(",
            "AUTHORIZATION",
        ] {
            assert!(
                !code.contains(other),
                "{name} uses `{other}`: it may only GET"
            );
        }
    }
}

/// The ways to write the name of the header that asks for a part of a file.
const RANGE_HEADER: [&str; 3] = [
    concat!("header::", "RANGE"),
    concat!("\"Ran", "ge\""),
    concat!("\"ran", "ge\""),
];

/// The shipped files among `files` that name the header, apart from the client's own crate.
fn asks_for_parts(files: &[(String, String)]) -> Vec<&str> {
    files
        .iter()
        .filter(|(name, _)| name.contains("/src/") && !name.starts_with("crates/tn-http/"))
        .filter(|(_, text)| {
            text.lines()
                .filter(|line| !is_documentation(line))
                .any(|line| RANGE_HEADER.iter().any(|written| line.contains(written)))
        })
        .map(|(name, _)| name.as_str())
        .collect()
}

/// A part of a file is asked for in one place, `PortalClient::get_part` (#752). It holds what
/// makes a part safe to use: the ceiling on its size, the check that the bytes that came are the
/// bytes that were asked for, and the edition they belong to.
#[test]
fn only_the_portal_client_asks_for_a_part_of_a_file() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root.join("crates"), &mut files);
    rust_sources(&root.join("servers"), &mut files);
    let files: Vec<(String, String)> = files
        .iter()
        .map(|file| {
            let name = file.strip_prefix(&root).unwrap_or(file).to_string_lossy();
            let text = std::fs::read_to_string(file).unwrap_or_default();
            (name.replace('\\', "/"), text)
        })
        .collect();
    assert_eq!(
        asks_for_parts(&files),
        Vec::<&str>::new(),
        "ask for a part of a file with `tn_http::PortalClient::get_part`"
    );
    // The check finds the one place there is when it is somewhere else.
    let (_, client) = files
        .iter()
        .find(|(name, _)| name == "crates/tn-http/src/client.rs")
        .expect("the client");
    let moved = [("crates/tn-geo-grid/src/lib.rs".to_owned(), client.clone())];
    assert_eq!(asks_for_parts(&moved), ["crates/tn-geo-grid/src/lib.rs"]);
}

/// The shapes `ci.yml`'s TLS step matches, as a whitespace-stripped line reads.
///
/// Its regexes allow space before the parenthesis and require it after `impl`,
/// so a line is compared with every space and tab removed. The last shape is
/// therefore also matched when the two words are written with nothing between
/// them, which the regex would not match; nobody writes that, and the
/// alternative is a regex engine this crate has no dependency on.
///
/// The shapes are split for the same reason [`TLS_BYPASSES`] is, and one of them
/// had to be: naming the squeezed form in the sentence above was itself a
/// matching line, caught by this test on its first run.
const WORKFLOW_TLS_SHAPES: &[&str] = &[
    concat!("danger_accept_invalid_", "certs("),
    concat!("danger_accept_invalid_", "hostnames("),
    concat!(".dangerous", "()"),
    concat!("impl", "ServerCertVerifier"),
];

/// No `.rs` file spells a pattern the workflow greps for — **comments included**.
///
/// [`TLS_BYPASSES`] exempts documentation, on the argument its twin states in as
/// many words: the difference between doing the thing and explaining why the
/// thing is not done. That argument is right for a Rust guard and means nothing
/// to a grep. `ci.yml`'s TLS step filters no comments and excludes no file, so
/// the two guards disagree about exactly one category of line — and that is
/// where the failure lived: four lines of this file, one of them a doc comment,
/// failed the TLS step on every commit from 2026-09-03 to 2026-09-14 while
/// `no_code_in_this_family_bypasses_tls_verification` passed on all of them.
///
/// This is the guard that closes the gap, and it is deliberately the strict one:
/// naming a bypass in a Rust comment is a build failure here because it is a
/// build failure there. `CONTRIBUTING.md` names them at length and always may —
/// the workflow greps `*.rs` and `*.sh`, not Markdown.
#[test]
fn no_rust_file_spells_a_pattern_the_workflows_tls_step_greps_for() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );

    let mut violations = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            let squeezed: String = line.chars().filter(|c| !c.is_whitespace()).collect();
            for shape in WORKFLOW_TLS_SHAPES {
                if squeezed.contains(shape) {
                    violations.push(format!(
                        "{}:{}: {}",
                        file.strip_prefix(&root).unwrap_or(file).display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "these lines match `ci.yml`'s TLS-bypass grep, which reads comments as code:\n{}\n\n\
         If the line performs a bypass, remove it — `crates/tn-http/src/tls.rs` holds the \
         per-host decision table. If it only names one, split the literal with `concat!` as \
         `TLS_BYPASSES` does, or move the sentence to Markdown, which the workflow does not \
         read.",
        violations.join("\n")
    );
}

/// And the same for the shell scripts and the workflows, where `curl -k` is the one-line
/// version.
///
/// One pattern, held by `scripts/check-no-insecure-curl.sh`, which `ci.yml` runs too
/// (#246). The scan that stood here looked for the flag between two spaces, so `curl -sk`
/// passed it, and it read `scripts/` only. `workflow_hygiene.rs` runs the script on
/// fixtures to show what it catches and what it leaves alone.
#[test]
fn no_script_in_this_repository_disables_certificate_verification() {
    let output = tn_conformance::bash()
        .arg(tn_conformance::posix_path(
            &root().join("scripts/check-no-insecure-curl.sh"),
        ))
        .output();
    let Ok(output) = output else {
        panic!("bash runs");
    };
    assert!(
        output.status.success(),
        "a script or a workflow invokes curl with certificate verification disabled:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `datastore_search_sql` is refused by design, so calling it is a bug.
///
/// Arbitrary SQL composed by a model is an injection surface, and nothing in
/// this family opens one. Matched with the quotes an action name carries in
/// code, so `COMPATIBILITY.md` and the crate docs stay free to explain at
/// length why it is absent — which they do, and which is the reason nobody
/// re-adds it.
///
/// **This doc comment used to say the endpoint was "unusable upstream", and
/// that is no longer true.** Recorded 2026-08-01 as HTTP 500 with an HTML body;
/// re-tested 2026-08-17, it answers HTTP 200 with `"success": true`. The ban is
/// unaffected — it never rested on the endpoint being broken — but a guard
/// whose stated reason has evaporated is a guard someone deletes.
///
/// Like the TLS ban, this ran only in `ci.yml` until now.
#[test]
fn no_code_in_this_family_calls_datastore_search_sql() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 50,
        "only {} Rust files found — the walk is broken",
        files.len()
    );

    let mut violations = Vec::new();
    for file in &files {
        if file.ends_with("read_only.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if line.contains("\"datastore_search_sql\"") {
                violations.push(format!(
                    "{}:{}",
                    file.strip_prefix(&root).unwrap_or(file).display(),
                    number + 1
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "`datastore_search_sql` is called at:\n{}\n\n\
         Arbitrary SQL composed by a model is an injection surface, and nothing in this \
         family opens one. Use `datastore_search` filters instead. (The endpoint works, \
         as of 2026-08-17 — that is not the reason.)",
        violations.join("\n")
    );
}

#[test]
fn the_workflow_still_carries_its_own_copy() {
    // Deliberately NOT extracted-and-deleted. The release-tag guards moved out
    // of YAML because they could not run at all; these can run in both places,
    // and a push that never reaches a developer's machine should still be
    // checked. What must not happen is the workflow being the *only* home
    // again, which is the state this file was written to end.
    let workflow =
        std::fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml exists");

    // The workflow greps with alternations rather than the literal action names,
    // which is why this asserts on the patterns and not on the strings — the
    // first draft looked for `package_create`, found the regex that matches it,
    // and failed.
    for pattern in [
        r#""(package|resource)_(create|update|delete)""#,
        r#""datastore_(create|upsert|delete)""#,
        "ajax_rating",
        // The two that were CI-only until the same argument was applied to them.
        "danger_accept_invalid_",
        r#""datastore_search_sql""#,
    ] {
        assert!(
            workflow.contains(pattern),
            "ci.yml no longer bans `{pattern}`; it is the second line of this guard, \
             not a redundant one"
        );
    }
}

/// The workflow's write-operation grep must exempt comments, as its twin does.
///
/// It did not, and it matched **ten lines of this repository's own
/// documentation** — `tn-html-crawl/src/interieur.rs`'s module doc explaining
/// why `ajax_rating` must never be requested, and eight lines of this very file.
/// The step would have failed the build the first time a runner ran it, and the
/// obvious repair under that pressure is to delete the explanation, which is the
/// only thing that stops the next person re-adding the call.
///
/// Its Rust twin has exempted comments since it was written, for a reason stated
/// there in as many words: *the difference between doing the thing and
/// explaining why the thing is not done.* This holds the workflow to it.
#[test]
fn the_workflows_write_guard_exempts_comments_as_this_one_does() {
    let workflow =
        std::fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml exists");
    let step = workflow
        .split_once("- name: No portal write operations")
        .and_then(|(_, rest)| rest.split_once("\n      - name:"))
        .map_or_else(
            || panic!("the write-operation step is present"),
            |(step, _)| step.to_owned(),
        );

    assert!(
        step.contains("grep -v"),
        "ci.yml's write-operation step filters nothing out, so it matches the prose that \
         documents the ban — ten lines of it when this was written. Exempt comment lines, \
         the way `no_code_in_this_family_can_write_to_a_portal` does.\n\nThe step:\n{step}"
    );
    assert!(
        step.contains("read_only.rs"),
        "ci.yml's write-operation step does not exempt read_only.rs, which names every \
         forbidden string on purpose because it is the list.\n\nThe step:\n{step}"
    );
}

#[test]
fn the_interior_ministrys_rating_endpoint_is_named_somewhere_a_reader_will_find_it() {
    // A ban with no explanation gets deleted by whoever trips over it. The
    // reason this one exists is a measurement, and the measurement has to be
    // findable from the ban.
    let here = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/read_only.rs"),
    )
    .expect("this file is readable");
    assert!(
        here.contains("41 of the 101 recorded pages"),
        "the module documentation must keep the count that justifies the ban"
    );
}

/// No document may enumerate a *subset* of the CKAN write actions.
///
/// Three did. `ENDPOINT-REFERENCE.md` claimed to state the family-wide
/// exclusions and listed seven of ten, omitting `resource_update`,
/// `resource_delete` and `ajax_rating` — the last being the one entry that made
/// the list stop being CKAN-shaped, and so the one a reader consulting a ban
/// list most needs. `MCP-01` listed seven of the nine CKAN actions on a portal
/// that supports all nine; `MCP-05` listed two.
///
/// All three now point at `FORBIDDEN` above, which is executable and therefore
/// cannot be seven-tenths right. The rule is all or nothing rather than
/// all-always, because a spec discussing one action in prose is a different
/// thing from a document publishing the ban list — and a guard that fires on
/// true sentences is one people delete.
///
/// `ajax_rating` is not required: it is one portal's endpoint, and a CKAN spec
/// has no business listing it. That asymmetry is exactly why the family-wide
/// list belongs in one place.
#[test]
fn no_document_publishes_a_partial_copy_of_the_write_ban() {
    const CKAN_WRITES: &[&str] = &[
        "package_create",
        "package_update",
        "package_delete",
        "resource_create",
        "resource_update",
        "resource_delete",
        "datastore_create",
        "datastore_upsert",
        "datastore_delete",
    ];

    // Every needle above is in FORBIDDEN, so the two lists cannot drift apart.
    for action in CKAN_WRITES {
        assert!(
            FORBIDDEN
                .iter()
                .any(|f| f.needle.trim_matches('"') == *action),
            "`{action}` is checked here but is not in FORBIDDEN, so the guard and the ban \
             disagree about what a write is"
        );
    }

    let root = root();
    let mut docs = Vec::new();
    markdown_sources(&root.join("docs"), &mut docs);
    assert!(
        docs.len() > 10,
        "found {} documents — walk broken",
        docs.len()
    );

    let mut partial = Vec::new();
    for doc in &docs {
        let Ok(text) = std::fs::read_to_string(doc) else {
            continue;
        };
        let named: Vec<&str> = CKAN_WRITES
            .iter()
            .copied()
            .filter(|action| text.contains(action))
            .collect();
        if !named.is_empty() && named.len() < CKAN_WRITES.len() {
            let absent: Vec<&str> = CKAN_WRITES
                .iter()
                .copied()
                .filter(|a| !named.contains(a))
                .collect();
            partial.push(format!(
                "{}: names {} of {}, missing {}",
                doc.strip_prefix(&root).unwrap_or(doc).display(),
                named.len(),
                CKAN_WRITES.len(),
                absent.join(", ")
            ));
        }
    }

    assert!(
        partial.is_empty(),
        "a document publishes part of the write ban:\n{}\n\n\
         Point at `FORBIDDEN` in tests/conformance/tests/read_only.rs instead. Every copy \
         of this list that has ever been written by hand was missing entries, and a ban \
         list missing entries reads as complete.",
        partial.join("\n")
    );
}

/// Every `scripts/…` path this codebase names must exist.
///
/// `climate.rs` told a caller, in a live remediation string on a drift error,
/// to *"Re-run `scripts/survey-agridata.sh`"*. There has never been such a
/// script. Someone hitting that error followed an instruction into nothing —
/// and unlike a stale comment, this one was in the shipped binary, returned to
/// a model as the suggested next step.
///
/// It reads Rust and markdown alike: a runbook naming a script that does not
/// exist fails a reader exactly as hard.
#[test]
fn every_script_this_repository_names_exists() {
    let root = root();
    let mut sources = Vec::new();
    rust_sources(&root, &mut sources);
    let docs = ["README.md", "CLAUDE.md", "CONTRIBUTING.md"];
    for name in docs {
        let path = root.join(name);
        if path.is_file() {
            sources.push(path);
        }
    }
    markdown_sources(&root.join("docs"), &mut sources);

    let mut missing = Vec::new();
    for file in &sources {
        // This file names the script that did not exist, on purpose, as the
        // example — the same exemption `no_code_in_this_family_can_write_to_a_portal`
        // takes for the forbidden strings it lists.
        //
        // Deliberately *not* a blanket comment exemption: the original defect
        // appeared both in a shipped `.suggesting(...)` string and in a `//!`
        // module doc, and exempting comments would have caught only one of them.
        if file.ends_with("read_only.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            for (at, _) in line.match_indices("scripts/") {
                let rest = &line[at..];
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
                    .collect();
                if !name.ends_with(".sh") {
                    continue;
                }
                if !root.join(&name).is_file() {
                    missing.push(format!(
                        "{}:{}: names `{name}`, which does not exist",
                        file.strip_prefix(&root).unwrap_or(file).display(),
                        number + 1
                    ));
                }
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these name a script that is not in the tree:\n{}",
        missing.join("\n")
    );
}

/// Every `crates/…` or `servers/…` module a document names must exist.
///
/// The sibling above exists because a shipped error told a caller to run a
/// script that had never been written. The same hazard applies to module paths
/// and nothing covered it: `check-docs.sh` validates index integrity, empty
/// stubs, refuted endpoints and link resolution, and never looks at a `.rs`
/// path (`grep '\.rs\b' scripts/check-docs.sh` returns nothing).
///
/// **In code a stale path is already safe.** `provenance.rs` and
/// `sanitisation.rs` carry each module path twice — once as a display string and
/// once inside `include_str!` — so a rename that misses one is a compile error.
/// Documents are the half that fails quietly, and they are also where a reader
/// goes first.
///
/// It goes in green: one document names a module path today and it is correct.
/// The value is prospective — it is what makes the module renames safe to do.
#[test]
fn every_module_path_a_document_names_exists() {
    let root = root();
    let mut docs = Vec::new();
    for name in ["README.md", "CLAUDE.md", "CONTRIBUTING.md"] {
        let path = root.join(name);
        if path.is_file() {
            docs.push(path);
        }
    }
    markdown_sources(&root.join("docs"), &mut docs);
    markdown_sources(&root.join("examples"), &mut docs);
    assert!(
        docs.len() > 20,
        "found {} documents — walk broken",
        docs.len()
    );

    let mut missing = Vec::new();
    for doc in &docs {
        let Ok(text) = std::fs::read_to_string(doc) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            for prefix in ["crates/", "servers/", "tests/"] {
                for (at, _) in line.match_indices(prefix) {
                    // Boundary-aware on the left, and both false positives it
                    // prevents were produced by the first draft of this test:
                    //
                    // - `tests/` matches inside `tests/conformance/tests/…`, so
                    //   every correct path reported itself twice, the second
                    //   time as a truncation of itself that does not exist;
                    // - `tn-mcp-remote/tests/edge.rs` is a crate-relative
                    //   reference, and reading it as root-relative turned a true
                    //   sentence into a broken path.
                    //
                    // It fired on nine lines and all nine were correct, which is
                    // the failure mode a guard has to survive: one that cries
                    // wolf gets deleted, and then the real thing goes unnoticed.
                    if line[..at]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
                    {
                        continue;
                    }
                    let name: String = line[at..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'))
                        .collect();
                    // Only files, and only Rust — a directory reference like
                    // `crates/tn-http/` is prose about a crate, not a path
                    // claim, and `Cargo.toml` paths are covered by the fact that
                    // the workspace would not build without them.
                    if !name.ends_with(".rs") {
                        continue;
                    }
                    if !root.join(&name).is_file() {
                        missing.push(format!(
                            "{}:{}: names `{name}`, which does not exist",
                            doc.strip_prefix(&root).unwrap_or(doc).display(),
                            number + 1
                        ));
                    }
                }
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these documents name a Rust module that is not in the tree:\n{}\n\n\
         A reader following one of these finds nothing, and unlike a stale path in code \
         — which the conformance guards turn into a compile error — nothing else here \
         would have said so.",
        missing.join("\n")
    );
}

/// Every tool a workflow installs names the version it installs.
///
/// `cargo install <tool> --locked` reads as pinned and is not: `--locked` pins
/// that tool's *own* dependencies from its lockfile, while the tool itself is
/// whatever crates.io serves that minute. Three installs across two workflows
/// were written that way.
///
/// Two costs, and the second is the one that bites during a release. Nothing
/// records which generator produced a given bill of materials, so an SBOM
/// cannot be reproduced from the tag that shipped it — and `release.yml` and
/// `security-scan.yml` both generate one, so the same tree could yield two.
/// And an unpinned fetch is a network call that can fail: `cargo install` sits
/// in `publish`, which runs after `verify` and `build` have already succeeded,
/// on a tag that is already permanent.
///
/// The same tool in two workflows must also name the same version, for the
/// reason every other check in this suite exists: one answer, written twice,
/// drifts.
#[test]
fn no_workflow_installs_an_unpinned_tool() {
    let workflows = root().join(".github/workflows");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&workflows)
        .expect("the workflow directory exists")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yml" || e == "yaml"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no workflows were walked");

    // tool -> (version, where it was found)
    let mut pinned: std::collections::BTreeMap<String, (String, String)> =
        std::collections::BTreeMap::new();
    let mut unpinned = Vec::new();

    for path in &files {
        let text = std::fs::read_to_string(path).expect("the workflow reads");
        let shown = path
            .strip_prefix(root())
            .unwrap_or(path)
            .display()
            .to_string();
        for (n, line) in text.lines().enumerate() {
            let Some(rest) = line.split("cargo install ").nth(1) else {
                continue;
            };
            let mut words = rest.split_whitespace();
            let Some(tool) = words.next() else { continue };
            let at = format!("{shown}:{}", n + 1);

            let version = rest
                .split_whitespace()
                .skip_while(|w| *w != "--version")
                .nth(1);
            match version {
                None => unpinned.push(format!("{at}: `{tool}`")),
                Some(v) => {
                    if let Some((seen, first)) = pinned.get(tool) {
                        assert_eq!(
                            seen, v,
                            "`{tool}` is installed at {seen} in {first} and at {v} in {at}; \
                             two workflows using two versions of one generator is how one \
                             tree comes to have two bills of materials"
                        );
                    } else {
                        pinned.insert(tool.to_owned(), (v.to_owned(), at));
                    }
                }
            }
        }
    }

    assert!(
        unpinned.is_empty(),
        "these install a tool whose version is whatever crates.io serves that minute — \
         `--locked` pins the tool's dependencies, not the tool:\n  {}",
        unpinned.join("\n  ")
    );
    assert!(
        !pinned.is_empty(),
        "no `cargo install` was found at all, so this guard is watching nothing"
    );
}

/// A ban must not be justified by a defect that has since been fixed.
///
/// `datastore_search_sql` was recorded on 2026-08-01 as returning HTTP 500 with
/// a 39 KB HTML error page. Re-tested 2026-08-17, it answers **HTTP 200** with
/// `"success": true` and a real result set.
///
/// That superseded reason had spread: a CI error message, this file's own doc
/// comment and assertion text, two crate docs, a smoke check whose documented
/// expectation was the old status code, and the server specs and reference
/// documents.
///
/// The ban is unaffected and always was: arbitrary SQL composed by a model is an
/// injection surface whether or not the portal serves it. But a refusal recorded
/// as somebody else's defect is a refusal that gets reversed the day the defect
/// is fixed — and that day has passed.
///
/// So: anything writing the old reason near the endpoint's name must write the
/// correction beside it. That is required to be *present*, rather than the file
/// being on a list of blessed names — a list lets a document keep the claim by
/// being on it.
///
/// Anchored on the stale claim, not on the endpoint's name. The first draft of
/// this guard asked whether the correction appeared anywhere within 25 lines of
/// `datastore_search_sql`, and it **passed with the old paragraph restored**: an
/// unrelated `2026-08-17` further down the same document laundered it. Widening
/// or narrowing the window only moved which reintroduction slipped through. The
/// question that actually discriminates is whether the correction sits beside
/// *the stale sentence*.
///
/// Two exclusions, both narrow. `CHANGELOG.md`, because released sections are
/// history and must keep what they said. And this function's own body, because
/// it necessarily writes every needle it searches for — the ban's doc comment
/// and assertion message, twenty lines above, stay in scope and are where the
/// last stale copy was actually found.
#[test]
fn the_reason_datastore_search_sql_is_banned_is_not_a_defect_that_was_fixed() {
    /// How close a stale sentence must be to the endpoint's name to be about it.
    const NEAR: usize = 8;
    /// How close the correction must then sit to that sentence.
    const BESIDE: usize = 3;
    const STALE: &[&str] = &[
        "HTTP 500",
        "unusable",
        "must still 500",
        "500 with an HTML",
        "500, HTML",
    ];
    /// Any of these beside the claim marks it as recorded history rather than
    /// current fact. The date is the plain form; `HTTP 200` covers a line that
    /// quotes the old claim and refutes it in the same breath, which is how
    /// `REVERIFY-2026-08-17.md` is written.
    const FIXED: &[&str] = &["2026-08-17", "HTTP 200", "Corrected", "Re-tested"];
    /// This guard's own body, which writes every needle above.
    const SELF: &str =
        "fn the_reason_datastore_search_sql_is_banned_is_not_a_defect_that_was_fixed";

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
            } else if path
                .extension()
                .is_some_and(|e| e == "md" || e == "rs" || e == "yml")
                && path.file_name().is_some_and(|n| n != "CHANGELOG.md")
            {
                out.push(path);
            }
        }
    }

    let root = root();
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(
        files.len() > 100,
        "only {} files walked — the walk is broken and this guard is checking nothing",
        files.len()
    );

    let mut offenders = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        // Where this guard's own body starts, if it is in this file. Everything
        // from there on is the needle table and cannot be judged by it.
        let own_body = lines
            .iter()
            .position(|l| l.contains(SELF))
            .unwrap_or(usize::MAX);
        let named: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("datastore_search_sql"))
            .map(|(i, _)| i)
            .collect();

        for (number, line) in lines.iter().enumerate() {
            if number >= own_body || !STALE.iter().any(|s| line.contains(s)) {
                continue;
            }
            // A stale sentence somewhere else in a long document is not this
            // endpoint's problem.
            if !named.iter().any(|i| number.abs_diff(*i) <= NEAR) {
                continue;
            }
            let lo = number.saturating_sub(BESIDE);
            let hi = lines.len().min(number + BESIDE + 1);
            let beside = lines.get(lo..hi).unwrap_or_default().join("\n");
            if !FIXED.iter().any(|f| beside.contains(f)) {
                offenders.push(format!(
                    "{}:{}",
                    file.strip_prefix(&root).unwrap_or(file).display(),
                    number + 1
                ));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "`datastore_search_sql` is described as broken, with nothing beside it saying it \
         was re-tested on 2026-08-17 and works, at:\n{}\n\n\
         Say why it is actually refused — arbitrary SQL from a model is an injection \
         surface — or record the correction beside the old claim.",
        offenders.join("\n")
    );
}

/// The `run: |` blocks of the *Safety guards* job in `ci.yml`, by step name.
///
/// A block is every line indented deeper than its `run: |` line, dedented by
/// the first line's indentation. The job ends at the next two-space-indented
/// key, which is the next job.
fn safety_guard_steps(workflow: &str) -> Vec<(String, String)> {
    let job = workflow
        .split_once("\n  guards:\n")
        .map(|(_, rest)| rest)
        .expect("ci.yml has a `guards` job");
    let job_end = job
        .lines()
        .position(|line| {
            line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':')
        })
        .unwrap_or(usize::MAX);
    let lines: Vec<&str> = job.lines().take(job_end).collect();

    let mut steps = Vec::new();
    let mut name = String::new();
    let mut rest = lines.as_slice();
    while let Some((line, tail)) = rest.split_first() {
        rest = tail;
        let trimmed = line.trim_start();
        if let Some(n) = trimmed.strip_prefix("- name:") {
            n.trim().clone_into(&mut name);
        }
        if trimmed != "run: |" {
            continue;
        }
        let run_indent = line.len() - trimmed.len();
        let taken = rest
            .iter()
            .take_while(|l| {
                let content = l.trim_start();
                content.is_empty() || l.len() - content.len() > run_indent
            })
            .count();
        let (block, after) = rest.split_at(taken);
        rest = after;
        let strip = block
            .iter()
            .find(|l| !l.trim().is_empty())
            .map_or(0, |l| l.len() - l.trim_start().len());
        let script: String = block
            .iter()
            .map(|l| l.get(strip..).unwrap_or("").to_owned() + "\n")
            .collect();
        steps.push((name.clone(), script));
    }
    steps
}

/// Every step of `ci.yml`'s *Safety guards* job passes on this tree.
///
/// Run, not read. The Rust twins above check the same bans, but a twin agreeing
/// is not the step passing: the step is a grep, and a grep reads comments,
/// fixtures and this file's own lists as code unless it is told not to. Twice
/// that difference was the whole failure:
///
/// - 2026-09-03 to 2026-09-14: the TLS step matched four lines of this file and
///   failed every commit, while `no_code_in_this_family_bypasses_tls_verification`
///   passed on all of them.
/// - 2026-11-27: the `datastore_search_sql` step matched this file at :513 and
///   :1013 and failed the first CI run on main in months (run 46073930763). The
///   2026-09-17 fix had replayed one of the three steps; this replays all of them.
///
/// The steps run with bash from the repository root, exactly as written in the
/// workflow, so a step that the next edit to this file breaks fails here — on a
/// developer's machine, before a runner is involved.
#[test]
fn every_safety_guard_step_passes_on_this_tree() {
    let root = root();
    let workflow =
        std::fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("ci.yml exists");
    let steps = safety_guard_steps(&workflow);
    assert!(
        steps.len() >= 3,
        "parsed {} shell steps out of ci.yml's guards job — the parse is broken, and a guard \
         that runs nothing passes everything: {steps:?}",
        steps.len()
    );

    let mut failures = Vec::new();
    for (name, script) in &steps {
        let out = bash()
            .arg("-e")
            .arg("-c")
            .arg(script)
            .current_dir(posix_path(&root))
            .output()
            .expect("bash runs");
        if !out.status.success() {
            failures.push(format!(
                "step `{name}` failed:\n{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "these steps of ci.yml's Safety guards job fail on this tree, so CI will fail them \
         too:\n\n{}",
        failures.join("\n")
    );
}

/// No test runs `bash` by its bare name; they all go through
/// `tn_conformance::bash()`.
///
/// On Windows a bare `bash` can resolve to the WSL launcher in the system
/// directory, which `std::process::Command` searches before `PATH`. On
/// 2026-11-27 (job 140757115846) every `archive_readme` test that ran a script
/// failed on Windows with an empty stderr. The helper finds Git Bash; a sixth
/// call site that bypassed it would bring the failure back for its suite only.
#[test]
fn no_test_runs_bash_by_its_bare_name() {
    let root = root();
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    let needle = concat!("Command::new(", "\"bash\")");
    let mut violations = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (number, line) in text.lines().enumerate() {
            if line.contains(needle) {
                violations.push(format!(
                    "{}:{}",
                    file.strip_prefix(&root).unwrap_or(file).display(),
                    number + 1
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "these lines run bash by its bare name, which on Windows can be the WSL launcher \
         rather than Git Bash:\n{}\n\nUse `tn_conformance::bash()` and pass paths through \
         `tn_conformance::posix_path`.",
        violations.join("\n")
    );
}

//! The documentation's diagrams are images, each rendered from a committed source (#454).
//!
//! A diagram is a source under `docs/assets/diagrams/` (`<name>.dot`) and the image
//! `scripts/render-diagrams.sh` renders from it (`<name>.svg`). Both are committed, so a
//! reader needs no tool and a reviewer sees the picture change with its source.
//!
//! Committed images drift in ways a reviewer does not see: a source edited without a fresh
//! render, an image nothing embeds, an image without a description for a screen reader, a
//! page drawing with Mermaid again. Each of those is a test here. What these tests cannot
//! see is whether a picture is true or well drawn: that stays with the person who reviews it.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tn_conformance::{bash, markdown_sources, reader_documents, relative, root};

const DIR: &str = "docs/assets/diagrams";

/// The widest image `scripts/render-diagrams.sh` accepts, in points.
const MAX_WIDTH_PT: u32 = 700;

/// Documents that explain a flow, a structure or a choice, and therefore embed a diagram.
///
/// A document is added here when its diagram is drawn, so the diagram cannot be dropped
/// without this list being edited in the same change.
const CARRY_A_DIAGRAM: &[&str] = &[
    "README.md",
    "CONTRIBUTING.md",
    "docs/00-index/DOCS-INDEX.md",
    "docs/01-program/ARCHITECTURE.md",
    "docs/01-program/COMPATIBILITY.md",
    "docs/01-program/OWNER-ACTIONS.md",
    "docs/01-program/QUERY-CAPABILITIES.md",
    "docs/01-program/SECURITY-MODEL.md",
    "docs/01-program/TESTING-STRATEGY.md",
    "docs/01-program/THREAT-MODEL.md",
    "docs/01-program/TRANSPORTS.md",
    "docs/02-server-specs/MCP-01-data-gov-tn.md",
    "docs/02-server-specs/MCP-02-agridata-tn-2.md",
    "docs/02-server-specs/MCP-03-ins-dataportal-3.md",
    "docs/02-server-specs/MCP-04-data-transport-tn-4.md",
    "docs/02-server-specs/MCP-05-openculture-gov-tn-5.md",
    "docs/02-server-specs/MCP-06-opendata-interieur-gov-tn-6.md",
    "docs/02-server-specs/MCP-07-environnement-gov-tn-7.md",
    "docs/02-server-specs/MCP-08-data-industrie-gov-tn-8.md",
    "docs/02-server-specs/MCP-09-registre-data-gov-tn-9.md",
    "docs/02-server-specs/MCP-10-openbaladiati-10.md",
    "docs/02-server-specs/MCP-21-geography-21.md",
    "docs/05-architecture/geo-design.md",
    "docs/07-reference/GEO-LAYER-QUALITY-2027-01-02.md",
    "docs/05-architecture/publications-program.md",
    "docs/04-ops-reference/BUNDLES.md",
    "docs/04-ops-reference/DATA-HANDLING.md",
    "docs/04-ops-reference/DATA-MODEL-REFERENCE.md",
    "docs/04-ops-reference/DEPLOYMENT.md",
    "docs/04-ops-reference/ENDPOINT-REFERENCE.md",
    "docs/04-ops-reference/OBSERVABILITY.md",
    "docs/04-ops-reference/hosting/README.md",
    "docs/04-ops-reference/hosting/AWS-LAMBDA.md",
    "docs/04-ops-reference/hosting/CLOUDFLARE-TUNNEL.md",
    "docs/04-ops-reference/hosting/CONTAINER-IMAGE.md",
    "docs/04-ops-reference/hosting/DOCKER-COMPOSE.md",
    "docs/04-ops-reference/hosting/GOOGLE-CLOUD-RUN.md",
    "docs/04-ops-reference/hosting/K3S.md",
    "docs/04-ops-reference/hosting/MICROK8S.md",
    "docs/04-ops-reference/hosting/MODAL.md",
    "docs/04-ops-reference/hosting/ORACLE-DOCKER.md",
    "docs/04-ops-reference/hosting/ORACLE-OKE.md",
    "docs/04-ops-reference/hosting/RENDER.md",
    "docs/04-ops-reference/hosting/SELF-HOSTING.md",
    "docs/04-ops-reference/hosting/TALOS.md",
    "docs/04-ops-reference/OPERATIONS.md",
    "docs/04-ops-reference/PERFORMANCE.md",
    "docs/04-ops-reference/PORTAL-MATRIX.md",
    "docs/04-ops-reference/RELEASE.md",
    "docs/04-ops-reference/TABLE-PREVIEW.md",
    "docs/04-ops-reference/TOOL-REFERENCE.md",
    "docs/04-ops-reference/USER-GUIDE.md",
    "docs/05-architecture/crate-boundaries.md",
    "docs/05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md",
    "docs/05-architecture/decisions/README.md",
    "docs/05-architecture/dependency-matrix.md",
    "docs/05-architecture/ins-request-checks.md",
    "docs/05-architecture/parser-worker.md",
    "docs/05-architecture/repo-architecture.md",
    "docs/05-architecture/state-and-cache-policy.md",
    "docs/06-runbooks/after-pushing.md",
    "docs/06-runbooks/cache-refresh.md",
    "docs/06-runbooks/incident-response.md",
    "docs/06-runbooks/local-gate.md",
    "docs/06-runbooks/relay.md",
    "docs/06-runbooks/release-local.md",
    "docs/06-runbooks/resource-map.md",
    "docs/06-runbooks/smoke-tests.md",
    "docs/06-runbooks/startup.md",
    "docs/06-runbooks/troubleshooting.md",
    "docs/07-reference/fold-rules.md",
    "docs/07-reference/value-states.md",
    "examples/prompts/flagship-path.md",
    "fuzz/README.md",
];

/// Every document that may embed a picture: the reader documents, and the pages that say where
/// the test files come from, which sit beside those files under `fixtures/`.
fn illustrated_documents() -> Vec<PathBuf> {
    let mut out = reader_documents();
    markdown_sources(&root().join("fixtures"), &mut out);
    out.sort();
    out
}

fn names_with(extension: &str) -> BTreeSet<String> {
    fs::read_dir(root().join(DIR))
        .unwrap_or_else(|_| panic!("{DIR} exists"))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some(extension))
        .filter_map(|path| path.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect()
}

/// A Markdown text with its code taken out: fenced blocks and inline spans.
///
/// An image written inside code is an example of the syntax, not a picture on the page.
fn without_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.lines() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            fenced = !fenced;
            out.push('\n');
            continue;
        }
        if !fenced {
            // Odd pieces sit between a pair of backticks.
            for (index, piece) in line.split('`').enumerate() {
                if index % 2 == 0 {
                    out.push_str(piece);
                }
            }
        }
        out.push('\n');
    }
    out
}

/// The images a Markdown text embeds, as `(alt text, target)`.
fn embedded_images(text: &str) -> Vec<(String, String)> {
    let text = without_code(text);
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        let Some(close) = after.find("](") else {
            break;
        };
        let alt = &after[..close];
        let target_and_rest = &after[close + 2..];
        let Some(end) = target_and_rest.find(')') else {
            break;
        };
        // An alt text never spans a paragraph; one that does is a stray `![`.
        if !alt.contains("\n\n") {
            out.push((alt.to_owned(), target_and_rest[..end].to_owned()));
        }
        rest = &target_and_rest[end..];
    }
    out
}

/// A target resolved against the document that names it, as a path from the repository root.
fn resolved(document: &Path, target: &str) -> String {
    let mut parts: Vec<String> =
        relative(document.parent().expect("a document has a folder"), &root())
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .map(str::to_owned)
            .collect();
    for part in target.split('#').next().unwrap_or("").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other.to_owned()),
        }
    }
    parts.join("/")
}

/// Which documents embed which diagram.
fn embeddings() -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for document in illustrated_documents() {
        let text = fs::read_to_string(&document).expect("a listed document is readable");
        for (_, target) in embedded_images(&text) {
            let path = resolved(&document, &target);
            if let Some(name) = path
                .strip_prefix(&format!("{DIR}/"))
                .and_then(|file| file.strip_suffix(".svg"))
            {
                out.entry(name.to_owned())
                    .or_default()
                    .push(relative(&document, &root()));
            }
        }
    }
    out
}

#[test]
fn every_diagram_has_its_source_and_its_image() {
    let sources = names_with("dot");
    let images = names_with("svg");
    assert!(!sources.is_empty(), "{DIR} holds no diagram source");
    let unrendered: Vec<_> = sources.difference(&images).collect();
    let sourceless: Vec<_> = images.difference(&sources).collect();
    assert!(
        unrendered.is_empty() && sourceless.is_empty(),
        "{DIR}: sources with no image {unrendered:?}; images with no source {sourceless:?}. \
         Run ./scripts/render-diagrams.sh, or delete the file that has no partner."
    );
}

#[test]
fn every_image_was_rendered_from_its_source_as_it_is_now() {
    let output = bash()
        .arg("scripts/render-diagrams.sh")
        .arg("--check")
        .current_dir(root())
        .output()
        .expect("bash runs scripts/render-diagrams.sh");
    assert!(
        output.status.success(),
        "scripts/render-diagrams.sh --check failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn every_image_is_self_contained_and_described() {
    let mut problems = Vec::new();
    for name in names_with("svg") {
        let text = fs::read_to_string(root().join(DIR).join(format!("{name}.svg")))
            .expect("an image is readable");
        for needed in [
            "role=\"img\"",
            "<title id=\"t\">",
            "<desc id=\"d\">",
            "data-source=\"sha256:",
        ] {
            if !text.contains(needed) {
                problems.push(format!(
                    "{name}.svg has no `{needed}`: it was not written by the renderer"
                ));
            }
        }
        // Nothing an image viewer would run or fetch.
        for banned in [
            "<script",
            "<foreignObject",
            "<image",
            "<!DOCTYPE",
            "<!ENTITY",
            " href=",
            "xlink:href=",
            "url(http",
            "@import",
            "javascript:",
        ] {
            if text.contains(banned) {
                problems.push(format!("{name}.svg contains `{banned}`"));
            }
        }
        let width = text
            .split("width=\"")
            .nth(1)
            .and_then(|rest| rest.split("pt\"").next())
            .and_then(|digits| digits.parse::<u32>().ok());
        match width {
            Some(width) if width <= MAX_WIDTH_PT => {}
            other => problems.push(format!(
                "{name}.svg is {other:?} points wide; the limit is {MAX_WIDTH_PT}, above which \
                 GitHub shrinks the text"
            )),
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn every_embedded_image_exists_and_says_what_it_shows() {
    let mut problems = Vec::new();
    let mut seen = 0;
    for document in illustrated_documents() {
        let text = fs::read_to_string(&document).expect("a listed document is readable");
        let shown = relative(&document, &root());
        for (alt, target) in embedded_images(&text) {
            if target.starts_with("http://") || target.starts_with("https://") {
                problems.push(format!(
                    "{shown} embeds an image from another site: {target}"
                ));
                continue;
            }
            seen += 1;
            let path = resolved(&document, &target);
            if !root().join(&path).is_file() {
                problems.push(format!(
                    "{shown} embeds `{target}`, and {path} does not exist"
                ));
            }
            // A description, not a label: a reader who cannot see the picture gets its content.
            if alt.split_whitespace().count() < 8 {
                problems.push(format!(
                    "{shown}: the alt text of `{target}` is `{alt}`. Say what the picture shows, \
                     in a sentence"
                ));
            }
        }
    }
    assert!(
        seen >= 5,
        "only {seen} embedded images were found; the scan is broken"
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_image_is_an_orphan() {
    let embedded = embeddings();
    let orphans: Vec<String> = names_with("svg")
        .into_iter()
        .filter(|name| !embedded.contains_key(name))
        .collect();
    assert!(
        orphans.is_empty(),
        "no document embeds {orphans:?}. Embed each where it explains something, or delete \
         the image and its source."
    );
}

#[test]
fn the_documents_that_explain_a_flow_carry_a_diagram() {
    let embedded = embeddings();
    let carriers: BTreeSet<&String> = embedded.values().flatten().collect();
    let missing: Vec<&&str> = CARRY_A_DIAGRAM
        .iter()
        .filter(|path| !carriers.contains(&(**path).to_owned()))
        .collect();
    assert!(
        missing.is_empty(),
        "these documents are listed as carrying a diagram and embed none: {missing:?}"
    );
    // The list is only a guard while each entry is a real document.
    for path in CARRY_A_DIAGRAM {
        assert!(
            root().join(path).is_file(),
            "{path} is in CARRY_A_DIAGRAM and does not exist"
        );
    }
}

#[test]
fn no_document_draws_with_mermaid() {
    let offenders: Vec<String> = illustrated_documents()
        .into_iter()
        .filter(|document| {
            fs::read_to_string(document)
                .expect("a listed document is readable")
                .lines()
                .any(|line| line.trim_start().starts_with("```mermaid"))
        })
        .map(|document| relative(&document, &root()))
        .collect();
    assert!(
        offenders.is_empty(),
        "{offenders:?} draw with Mermaid. A diagram is an image under {DIR}, rendered by \
         scripts/render-diagrams.sh, so every diagram has one style and a description."
    );
}

/// An `<img>` tag is an image the scan above does not read, so no document uses one.
#[test]
fn every_image_is_embedded_with_markdown_syntax() {
    let offenders: Vec<String> = illustrated_documents()
        .into_iter()
        .filter(|document| {
            without_code(&fs::read_to_string(document).expect("a listed document is readable"))
                .to_lowercase()
                .contains("<img")
        })
        .map(|document| relative(&document, &root()))
        .collect();
    assert!(
        offenders.is_empty(),
        "{offenders:?} embed an image with an <img> tag. Write `![what it shows](path)`, so \
         the checks on the file and on its description read it."
    );
}

/// The scanners above, on inputs the tree cannot stage.
#[test]
fn the_image_scan_reads_the_forms_the_documents_use() {
    let text = "Before ![A long enough description of the picture here](../assets/diagrams/a.svg) \
                and [a link](b.md), then ![short](c.svg).";
    let found = embedded_images(text);
    let targets: Vec<&str> = found.iter().map(|(_, target)| target.as_str()).collect();
    assert_eq!(targets, ["../assets/diagrams/a.svg", "c.svg"], "{found:?}");
    let descriptions: Vec<&str> = found.iter().map(|(alt, _)| alt.as_str()).collect();
    assert_eq!(descriptions.last(), Some(&"short"), "{found:?}");
    // An image written as code is an example, on one line or in a fenced block.
    let shown_as_code = "Write `![alt](x.svg)` like this:\n\n```markdown\n![alt](y.svg)\n```\n\n\
                         ![A real picture after the block, with words](z.svg)\n";
    let found = embedded_images(shown_as_code);
    let targets: Vec<&str> = found.iter().map(|(_, target)| target.as_str()).collect();
    assert_eq!(targets, ["z.svg"], "{found:?}");
    let document = root().join("docs/04-ops-reference/USER-GUIDE.md");
    assert_eq!(
        resolved(&document, "../assets/diagrams/a.svg"),
        "docs/assets/diagrams/a.svg"
    );
    assert_eq!(
        resolved(&root().join("README.md"), "docs/assets/diagrams/a.svg#x"),
        "docs/assets/diagrams/a.svg"
    );
}

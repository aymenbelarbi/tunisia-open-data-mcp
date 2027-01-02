//! The README reaches every document, and the index groups them as the README does (#455).
//!
//! A reader finds a document in one of two places: the tables under `## Documentation` in
//! `README.md`, or `docs/00-index/DOCS-INDEX.md`, which names every file. Both sort the
//! documents by what the reader wants to do, and both use the same groups. Two lists drift:
//! a new document lands in one and not the other, or is filed under a different heading in
//! each, and then neither is a map. These tests hold the two together.
//!
//! What they cannot see is whether a document sits in the right group, or says what its row
//! claims. That stays with the person who reviews the change.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use tn_conformance::{markdown_sources, reader_documents, relative, root};

const README: &str = "README.md";
const INDEX: &str = "docs/00-index/DOCS-INDEX.md";

/// Folders the README reaches through one link to the folder or its own index.
const REACHED_THROUGH_AN_INDEX: &[&str] = &["docs/05-architecture/decisions/ADR-"];

/// The index section that lists what was removed. It groups nothing a reader is sent to.
const REMOVED: &str = "Removed documents";

/// A link target resolved against the folder of the document that holds it.
fn resolved(folder: &str, target: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in target.split('#').next().unwrap_or("").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// The link targets of a line of Markdown.
fn targets(line: &str) -> Vec<&str> {
    line.split("](")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .collect()
}

/// The README's map: each linked path with the `###` heading it sits under.
fn readme_groups() -> BTreeMap<String, String> {
    let readme = fs::read_to_string(root().join(README)).expect("README.md");
    let (_, section) = readme
        .split_once("\n## Documentation\n")
        .expect("README.md has a `## Documentation` section");
    let section = section.split("\n## ").next().unwrap_or(section);
    let mut out = BTreeMap::new();
    let mut group = String::new();
    for line in section.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            group = title.trim().to_owned();
        } else if line.starts_with('|') && !group.is_empty() {
            for target in targets(line) {
                let path = resolved("", target);
                assert!(
                    out.insert(path.clone(), group.clone()).is_none(),
                    "{README} lists {path} twice under `## Documentation`"
                );
            }
        }
    }
    out
}

/// The index: each linked path with the `##` heading it sits under.
fn index_groups() -> BTreeMap<String, String> {
    let index = fs::read_to_string(root().join(INDEX)).expect("the index");
    let folder = INDEX.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut out = BTreeMap::new();
    let mut group = String::new();
    for line in index.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            group = title.trim().to_owned();
        } else if line.starts_with('|') && !group.is_empty() && group != REMOVED {
            for target in targets(line) {
                out.insert(resolved(folder, target), group.clone());
            }
        }
    }
    out
}

/// The README's documentation map names every document, or the index that lists it.
///
/// The map is how a reader finds a document, so a document it does not name is one nobody
/// is sent to. Decision records are reached through the page that lists them.
#[test]
fn the_readme_reaches_every_document() {
    // The index is named in the sentence over the tables.
    let mut linked: BTreeSet<String> = readme_groups().into_keys().collect();
    linked.insert(INDEX.to_owned());
    let mut unreached = Vec::new();
    let mut documents = reader_documents();
    markdown_sources(&root().join("fixtures"), &mut documents);
    for document in documents {
        let path = relative(&document, &root());
        if path == README
            || REACHED_THROUGH_AN_INDEX
                .iter()
                .any(|prefix| path.starts_with(prefix))
        {
            continue;
        }
        // A folder's own README is reached by a link to the folder.
        let folder = path
            .strip_suffix("/README.md")
            .is_some_and(|folder| linked.contains(folder));
        if !linked.contains(&path) && !folder {
            unreached.push(path);
        }
    }
    assert!(
        unreached.is_empty(),
        "README.md links to none of these documents: {unreached:?}. Add each to a table \
         under `## Documentation`, in the one group it belongs to, or remove the document."
    );
    for prefix in REACHED_THROUGH_AN_INDEX {
        let folder = prefix
            .rsplit_once('/')
            .map_or(*prefix, |(folder, _)| folder);
        assert!(
            linked.iter().any(|target| target.starts_with(folder)),
            "README.md has no link into {folder}, which is how its documents are reached"
        );
    }
}

/// The index and the README use the same groups, under the same names.
#[test]
fn the_index_has_the_groups_of_the_readme() {
    let readme: BTreeSet<String> = readme_groups().into_values().collect();
    let index: BTreeSet<String> = index_groups().into_values().collect();
    assert!(
        readme.len() >= 4,
        "only {readme:?} were read from README.md; the scan is broken"
    );
    assert_eq!(
        readme, index,
        "the groups under `## Documentation` in README.md and the `##` headings of {INDEX} \
         differ. They are one grouping, written twice."
    );
}

/// A document sits in the same group in the README and in the index.
#[test]
fn a_document_is_in_the_same_group_in_the_readme_and_the_index() {
    let readme = readme_groups();
    let index = index_groups();
    let mut seen = 0;
    let mut problems = Vec::new();
    for (path, group) in &index {
        // The README names a folder where the index names each file in it.
        let in_readme = readme.get(path).or_else(|| {
            path.rsplit_once('/').and_then(|(folder, _)| {
                readme
                    .get(folder)
                    .or_else(|| readme.get(&format!("{folder}/README.md")))
            })
        });
        if let Some(other) = in_readme {
            seen += 1;
            if other != group {
                problems.push(format!(
                    "{path}: `{other}` in README.md, `{group}` in {INDEX}"
                ));
            }
        }
    }
    assert!(
        seen >= 40,
        "only {seen} documents were found in both; the scan is broken"
    );
    assert!(
        problems.is_empty(),
        "a document is filed under two groups. Move it in one of the two:\n{}",
        problems.join("\n")
    );
}

/// The index lists a document once.
#[test]
fn the_index_lists_each_document_once() {
    let index = fs::read_to_string(root().join(INDEX)).expect("the index");
    let folder = INDEX.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut in_removed = false;
    for line in index.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            in_removed = title.trim() == REMOVED;
        } else if line.starts_with('|') && !in_removed {
            // The first link of a row is the document the row is about.
            if let Some(target) = targets(line).first() {
                *count.entry(resolved(folder, target)).or_default() += 1;
            }
        }
    }
    let twice: Vec<_> = count.iter().filter(|(_, n)| **n > 1).collect();
    assert!(
        twice.is_empty(),
        "{INDEX} lists these more than once: {twice:?}"
    );
}

/// The scanners above, on inputs the tree cannot stage.
#[test]
fn the_map_scan_reads_the_forms_the_documents_use() {
    assert_eq!(
        resolved("docs/00-index", "../../README.md#documentation"),
        "README.md"
    );
    assert_eq!(
        resolved("docs/00-index", "../04-ops-reference/USER-GUIDE.md"),
        "docs/04-ops-reference/USER-GUIDE.md"
    );
    assert_eq!(
        resolved("", "docs/02-server-specs/"),
        "docs/02-server-specs"
    );
    assert_eq!(
        targets("| | [A](a.md), [b](docs/b.md#x) | text (not a link) |"),
        vec!["a.md", "docs/b.md#x"]
    );
}

/// The anchors GitHub gives the headings of a page: lower case, punctuation dropped, a hyphen for
/// each space, and a number behind the second heading of the same words.
fn anchors(page: &str) -> BTreeSet<String> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = BTreeSet::new();
    let mut fenced = false;
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let title = line.trim_start_matches('#');
        let level = line.len() - title.len();
        if fenced || !(1..=6).contains(&level) || !title.starts_with(' ') {
            continue;
        }
        // A link in a heading counts by its words: `](` opens the part that is dropped.
        let mut words = String::new();
        let mut rest = title.trim();
        while let Some((before, after)) = rest.split_once("](") {
            words.push_str(before);
            rest = after.split_once(')').map_or("", |(_, after)| after);
        }
        words.push_str(rest);
        let slug: String = words
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let before = seen.entry(slug.clone()).or_default();
        out.insert(if *before == 0 {
            slug
        } else {
            format!("{slug}-{before}")
        });
        *before += 1;
    }
    out
}

#[test]
fn anchors_are_the_ones_github_gives() {
    let page = "# A\n## 1. Choose a program\n## Option A: the `tn-x` archive\n## See [the map](m.md)\n\
                ```\n# not a heading\n```\n## A\n#no space\n## Où, déjà?\n";
    let expected = [
        "a",
        "1-choose-a-program",
        "option-a-the-tn-x-archive",
        "see-the-map",
        "a-1",
        "où-déjà",
    ];
    assert_eq!(
        anchors(page),
        expected.iter().map(|a| (*a).to_owned()).collect()
    );
}

/// A link to a heading leads to a heading that exists.
///
/// `scripts/check-docs.sh` checks that the file of a link exists and not its heading. When the
/// README was written anew on 2027-01-02, its headings got other names, and a hosting guide went
/// on linking to an old one. The pages of the website link to the README's headings too.
#[test]
fn every_link_to_a_heading_finds_it() {
    let mut documents = reader_documents();
    markdown_sources(&root().join("fixtures"), &mut documents);
    let mut known: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut checked = 0;
    let mut broken = Vec::new();
    let mut check = |from: &str, page: &str, anchor: &str| {
        let found = known.entry(page.to_owned()).or_insert_with(|| {
            fs::read_to_string(root().join(page)).map_or_else(|_| BTreeSet::new(), |t| anchors(&t))
        });
        checked += 1;
        if !found.contains(anchor) {
            broken.push(format!("{from}: {page}#{anchor}"));
        }
    };

    for document in &documents {
        let from = relative(document, &root());
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        let text = fs::read_to_string(document).expect("a document");
        let mut fenced = false;
        for line in text.lines() {
            if line.starts_with("```") {
                fenced = !fenced;
            }
            if fenced {
                continue;
            }
            for link in line.split("](").skip(1) {
                let target = link.split([')', ' ']).next().unwrap_or("");
                let Some((path, anchor)) = target.split_once('#') else {
                    continue;
                };
                let page = if path.is_empty() {
                    from.clone()
                } else {
                    resolved(folder, path)
                };
                if !path.contains("://") && page.ends_with(".md") {
                    check(&from, &page, anchor);
                }
            }
        }
    }
    for page in fs::read_dir(root().join("docs/site/pages")).expect("the website") {
        let page = page.expect("a page").path();
        let html = fs::read_to_string(&page).expect("a page of the website");
        for link in html
            .split("github.com/aymenbelarbi/tunisia-open-data-mcp#")
            .skip(1)
        {
            let anchor = link.split('"').next().unwrap_or("");
            check(&relative(&page, &root()), README, anchor);
        }
    }

    assert!(
        checked > 500,
        "only {checked} links to headings were found: the reader of links is broken"
    );
    assert!(
        broken.is_empty(),
        "these links lead to a heading that does not exist:\n{}",
        broken.join("\n")
    );
}

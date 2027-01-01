//! The recorded files of the three publishers (#553): each is described, and none names the
//! employee who made it.
//!
//! The publishers' workbooks and reports carry an author in their hidden properties. A
//! recording is published with this repository, so the name is overwritten first. This fails
//! when a new recording is added as it was downloaded.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};

use tn_conformance::root;

const REMOVED: &str = "name removed";

fn recordings() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for publisher in std::fs::read_dir(root().join("fixtures/publications")).unwrap() {
        let publisher = publisher.unwrap().path();
        if publisher.is_dir() {
            for file in std::fs::read_dir(publisher).unwrap() {
                found.push(file.unwrap().path());
            }
        }
    }
    found.sort();
    assert!(found.len() >= 10, "only {} recordings found", found.len());
    found
}

fn extension(path: &Path) -> &str {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
}

/// The text after `/Author` in a PDF, in the two encodings a producer uses.
fn pdf_author(bytes: &[u8]) -> Option<String> {
    let at = bytes.windows(7).position(|w| w == b"/Author")? + 7;
    let rest = &bytes[at..];
    let open = rest.iter().position(|&b| b == b'(' || b == b'<')?;
    let value: Vec<u8> = rest[open + 1..].iter().copied().take(80).collect();
    // UTF-16 keeps a zero before each ASCII letter.
    Some(
        value
            .into_iter()
            .filter(|b| b.is_ascii() && *b != 0)
            .map(char::from)
            .collect(),
    )
}

#[test]
fn no_recording_names_the_employee_who_made_it() {
    for path in recordings() {
        let bytes = std::fs::read(&path).unwrap();
        let shown = path.display();
        match extension(&path) {
            "xls" => {
                // Excel writes the user's name in the workbook and in its properties.
                let text: String = bytes.iter().map(|&b| char::from(b)).collect();
                assert!(
                    text.contains(REMOVED),
                    "{shown}: the author is not overwritten"
                );
            }
            "pdf" => {
                if let Some(author) = pdf_author(&bytes) {
                    assert!(author.starts_with(REMOVED), "{shown}: author {author:?}");
                }
                assert!(
                    !bytes.windows(9).any(|w| w == b"/Metadata"),
                    "{shown}: a metadata stream may name the author; remove it"
                );
            }
            // Text without properties.
            "html" | "json" | "csv" => {}
            // Made here: no workbook of the statistics institute was opened.
            "xlsx" => assert!(
                path.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("made-for-a-test")),
                "{shown}: an author may stand in its properties"
            ),
            other => panic!("{shown}: say here how a .{other} file is checked"),
        }
    }
}

#[test]
fn every_recording_is_described_and_every_description_has_a_file() {
    let folder = root().join("fixtures/publications");
    let readme = std::fs::read_to_string(folder.join("README.md")).unwrap();
    let described: Vec<&str> = readme
        .lines()
        .filter_map(|line| line.strip_prefix("| `")?.split('`').next())
        .collect();
    let mut present: Vec<String> = recordings()
        .iter()
        // The README writes `/`, and Windows shows a path with `\`.
        .map(|p| {
            let shown = p.strip_prefix(&folder).unwrap().display().to_string();
            shown.replace('\\', "/")
        })
        .collect();
    let mut described: Vec<String> = described.into_iter().map(str::to_owned).collect();
    present.sort();
    described.sort();
    assert_eq!(present, described);
}

/// The template asks eight questions of every new source, and an empty answer is not allowed.
#[test]
fn every_site_answers_the_eight_questions() {
    let read = |name: &str| std::fs::read_to_string(root().join("docs/07-reference").join(name));
    let record = [
        read("RECON-2026-12-27.md").unwrap(),
        read("RECON-2027-01-01.md").unwrap(),
    ]
    .join("\n");
    for site in [
        "1. The finance",
        "2. The energy",
        "3. The agriculture",
        "2. The Humanitarian",
        "3. The Central Bank",
        "4. Public procurement",
        "5. The statistics institute",
        "6. What partner countries",
    ] {
        let section = record.split(&format!("## {site}")).nth(1).expect(site);
        let section = section.split("\n## ").next().unwrap();
        for question in [
            "1. Identity.",
            "2. Verified.",
            "3. Refuted.",
            "4. Size.",
            "5. Licence and terms.",
            "6. Personal data.",
            "7. Limits.",
            "8. Not examined.",
        ] {
            // `**4. Size.**` in the first document, `4. **Size.**` in the second.
            let (number, name) = question.split_once(' ').unwrap();
            let answer = [format!("**{question}**"), format!("\n{number} **{name}**")]
                .iter()
                .find_map(|heading| section.split(heading.as_str()).nth(1))
                .unwrap_or_else(|| panic!("{site} site does not answer {question}"));
            let answer = answer.split("\n**").next().unwrap();
            let next: usize = number.trim_end_matches('.').parse().unwrap();
            let next = format!("\n{}. **", next + 1);
            let answer = answer.split(next.as_str()).next().unwrap().trim();
            assert!(answer.len() > 20, "{site}: {question} has no answer");
        }
    }
}

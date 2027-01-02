//! Every recorded data set inside the programs has a notice, and every form they are given out
//! in carries it (#735).
//!
//! The publishers' terms ask that they be named. An answer does that while a program runs;
//! `DATA-NOTICES.txt` does it for whoever holds the file.

#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::Path;

use tn_conformance::{posix_path, root};

/// The folders of a crate whose files are compiled into programs.
const DATA_FOLDERS: [&str; 3] = ["data", "recorded", "resources"];

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every recorded data file in the tree, as a path from the root.
fn recorded_files() -> BTreeSet<String> {
    let crates = std::fs::read_dir(root().join("crates")).expect("crates/ is there");
    crates
        .filter_map(Result::ok)
        .flat_map(|krate| DATA_FOLDERS.map(|folder| krate.path().join(folder)))
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .filter_map(Result::ok)
        .map(|file| posix_path(file.path().strip_prefix(root()).unwrap_or(Path::new(""))))
        .collect()
}

/// The numbered entries of the notices, each with its title line.
fn entries(notices: &str) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    for line in notices.lines() {
        let numbered = line
            .split_once(". ")
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if numbered {
            entries.push(String::new());
        }
        if let Some(entry) = entries.last_mut() {
            entry.push_str(line);
            entry.push('\n');
        }
    }
    entries
}

/// The value of a field of an entry, its continuation lines included.
fn field(entry: &str, name: &str) -> Option<String> {
    let mut lines = entry.lines().skip_while(|line| {
        line.strip_prefix(name)
            .is_none_or(|rest| !rest.starts_with("  "))
    });
    let first = lines.next()?.strip_prefix(name)?.trim().to_owned();
    Some(
        lines
            .take_while(|line| line.starts_with("    "))
            .fold(first, |text, line| text + " " + line.trim()),
    )
}

#[test]
fn every_recorded_file_is_in_exactly_one_entry() {
    let notices = read("DATA-NOTICES.txt");
    let files = recorded_files();
    assert!(!files.is_empty(), "no recorded file was found");
    for file in &files {
        let naming = notices.split_whitespace().filter(|word| word == file);
        assert_eq!(
            naming.count(),
            1,
            "{file} needs one entry in DATA-NOTICES.txt"
        );
    }
    for word in notices
        .split_whitespace()
        .filter(|w| w.starts_with("crates/"))
    {
        assert!(
            files.contains(word),
            "{word} is in the notices and not in the tree"
        );
    }
}

#[test]
fn each_publisher_s_entry_is_complete_and_attributes_one_source() {
    let notices = read("DATA-NOTICES.txt");
    let entries = entries(&notices);
    let (own, publishers): (Vec<_>, Vec<_>) = entries.iter().partition(|entry| {
        entry.contains("this project wrote") || entry.contains("This project wrote")
    });
    assert_eq!(own.len(), 1, "the files of this project have one entry");

    let mut attributions = BTreeSet::new();
    for entry in publishers {
        let title = entry.lines().next().unwrap_or_default();
        for name in [
            "Publisher",
            "Edition",
            "Address",
            "Read on",
            "Terms",
            "Attribution",
            "Changes",
        ] {
            let value = field(entry, name);
            assert!(
                value.is_some_and(|value| !value.is_empty()),
                "\"{title}\" has no {name}"
            );
        }
        let attribution = field(entry, "Attribution").unwrap_or_default();
        let publishers = [
            "Institut National de la Statistique",
            "World Bank,",
            "Technologies en Education",
            "Ministère de l'Agriculture",
            "Ministère des Affaires Culturelles",
            "UNESCO",
            "Digital Earth Africa,",
        ];
        let named = publishers
            .iter()
            .filter(|p| attribution.contains(**p))
            .count();
        assert_eq!(
            named, 1,
            "\"{title}\" attributes {named} publishers: {attribution}"
        );
        assert!(
            attributions.insert(attribution),
            "two entries share an attribution"
        );
    }
}

/// What an answer gives as the attribution of a source is what the notices give.
#[test]
fn the_answers_and_the_notices_attribute_alike() {
    let notices = read("DATA-NOTICES.txt");
    let attributions: Vec<String> = entries(&notices)
        .iter()
        .filter_map(|entry| field(entry, "Attribution"))
        .collect();
    for source in [
        tn_geo_server::sources::RecordedSource::Census,
        tn_geo_server::sources::RecordedSource::Outlines,
    ] {
        let record = source.record().expect("the file states its source");
        assert!(
            attributions
                .iter()
                .any(|a| a.starts_with(&record.attribution)),
            "no entry begins with \"{}\"",
            record.attribution
        );
    }
}

#[test]
fn every_form_of_distribution_carries_the_licence_and_both_notices() {
    for (path, how) in [
        ("scripts/package-release.sh", "cp "),
        ("scripts/package-mcpb.sh", "cp "),
        ("Dockerfile", "COPY "),
    ] {
        let script = read(path);
        for file in ["LICENSE", "THIRD-PARTY-NOTICES.txt", "DATA-NOTICES.txt"] {
            assert!(
                script
                    .lines()
                    .any(|line| line.starts_with(how) && line.contains(file)),
                "{path} does not copy {file}"
            );
        }
    }
    let archive = read("scripts/readme-for-archive.sh");
    assert!(
        archive.contains("`DATA-NOTICES.txt`"),
        "the archive's README does not list it"
    );
}

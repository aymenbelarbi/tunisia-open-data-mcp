//! The script a person in Tunisia runs to record the sites that answer only there (#688).
//!
//! It asks sites that do not answer here, so no run of it is part of the suite. Its `--check`
//! serves four small sites on this machine and looks at what was asked: the robots file first,
//! nothing more on a site that closes itself or cannot say, and no data file downloaded.
#![allow(clippy::expect_used)]

use std::process::Command;

#[test]
fn the_recorder_asks_only_what_each_site_allows() {
    let run = Command::new("python3")
        .current_dir(tn_conformance::root())
        .args(["-I", "scripts/record-tunisian-sites.py", "--check"])
        .env("NO_PROXY", "*")
        .env("no_proxy", "*")
        .output()
        .expect("python3 runs");
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}

/// The script takes one address per line, and the owner action names how many there are.
#[test]
fn the_list_of_sites_is_readable_and_counted() {
    let read = |path: &str| {
        std::fs::read_to_string(tn_conformance::root().join(path))
            .expect("a file of the repository")
    };
    let list = read("scripts/tunisian-sites.txt");
    let sites: Vec<&str> = list.lines().filter(|line| !line.starts_with('#')).collect();
    for site in &sites {
        let host = site
            .strip_prefix("https://")
            .or_else(|| site.strip_prefix("http://"))
            .unwrap_or_default();
        assert!(
            host.ends_with(".tn") && !host.contains('/'),
            "{site} is not the address of a Tunisian site"
        );
    }
    let action = read("docs/01-program/OWNER-ACTIONS.md");
    assert!(
        action.contains(&format!("The list has {} sites.", sites.len())),
        "OA-62 names another number than {}",
        sites.len()
    );
}

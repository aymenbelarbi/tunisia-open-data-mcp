// Shared by the `tests/info_flags.rs` of each server program (DOC-27, #451). The including
// file defines `EXE`, the path of the built program, and `NAME`, its name.

use std::process::{Command, Stdio};

fn run(flag: &str) -> (String, String, bool) {
    let output = Command::new(EXE)
        .arg(flag)
        // A hung program fails the test by never answering; nothing is piped in.
        .stdin(Stdio::null())
        // The test asks for no network, no proxy and no state folder.
        .env_remove("TN_MCP_TRANSPORT")
        .env("TN_DRIFT_BASELINE", "/nonexistent-directory-for-the-test/baseline.json")
        .output()
        .expect("the program runs");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.success(),
    )
}

#[test]
fn version_prints_the_name_and_the_version_on_one_line_and_exits_zero() {
    for flag in ["--version", "-V"] {
        let (stdout, stderr, ok) = run(flag);
        assert!(ok, "{NAME} {flag} did not exit 0: {stderr}");
        assert_eq!(
            stdout,
            format!("{NAME} {}\n", env!("CARGO_PKG_VERSION")),
            "{NAME} {flag}"
        );
        assert!(stderr.is_empty(), "{NAME} {flag} wrote to stderr: {stderr}");
    }
}

#[test]
fn help_says_what_it_is_names_its_variables_and_points_to_the_readme() {
    for flag in ["--help", "-h"] {
        let (stdout, stderr, ok) = run(flag);
        assert!(ok, "{NAME} {flag} did not exit 0: {stderr}");
        assert!(stdout.starts_with(&format!("{NAME} {}\n", env!("CARGO_PKG_VERSION"))));
        assert!(stdout.contains("read-only"), "{NAME}: {stdout}");
        assert!(stdout.contains("TN_MCP_TRANSPORT"), "{NAME}: {stdout}");
        assert!(
            stdout.contains("Configuration section of the README"),
            "{NAME}: {stdout}"
        );
        assert!(stderr.is_empty(), "{NAME} {flag} wrote to stderr: {stderr}");
    }
}

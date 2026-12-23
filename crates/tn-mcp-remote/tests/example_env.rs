//! The hosted example file must not carry a credential the server accepts (#248).
//!
//! A file copied and not edited has to refuse to start. A value written in the file as a
//! placeholder, even commented out, has to be one the server refuses too, so that
//! uncommenting it is no way to a running server.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_mcp_remote::{ConfigError, RemoteConfig};

fn example() -> String {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hosted/env.example");
    std::fs::read_to_string(&path).expect("examples/hosted/env.example")
}

/// The `KEY=VALUE` lines that are not comments, as a shell would load them.
fn assignments(text: &str, uncomment: bool) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let line = if uncomment {
                line.trim_start_matches('#').trim_start()
            } else if line.starts_with('#') {
                return None;
            } else {
                line
            };
            let (key, value) = line.split_once('=')?;
            let is_key = !key.is_empty()
                && key.starts_with("TN_MCP_")
                && key.chars().all(|c| c.is_ascii_uppercase() || c == '_');
            is_key.then(|| (key.to_owned(), value.to_owned()))
        })
        .collect()
}

fn resolve(pairs: Vec<(String, String)>) -> Result<RemoteConfig, ConfigError> {
    RemoteConfig::resolve(move |key| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()))
}

/// The unedited file resolves to the no-token error, not to a running configuration.
#[test]
fn the_example_file_unedited_does_not_start_a_server() {
    let error = resolve(assignments(&example(), false)).unwrap_err();
    assert!(matches!(error, ConfigError::NoToken), "{error}");
}

/// The OAuth lines of the file, uncommented, start with the address the file listens on (#547).
#[test]
fn the_example_files_oauth_settings_start_on_its_own_address() {
    let mut settings = assignments(&example(), false);
    settings.extend(
        assignments(&example(), true)
            .into_iter()
            .filter(|(key, _)| key.starts_with("TN_MCP_OAUTH_") || key == "TN_MCP_TLS_AT_PROXY"),
    );
    let config = resolve(settings).expect("the OAuth settings of the example start");
    assert!(config.oauth.is_some() && config.is_publicly_bound());
}

/// Whatever token value the file shows, commented out or not, is refused.
#[test]
fn no_token_value_in_the_example_file_is_accepted() {
    for (key, value) in assignments(&example(), true) {
        if key != "TN_MCP_TOKEN" || value.trim().is_empty() {
            continue;
        }
        let outcome = resolve(vec![(key, value.clone())]);
        assert!(
            outcome.is_err(),
            "the example file carries an accepted token: {value}"
        );
    }
}

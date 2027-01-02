//! The two flags every server program answers without starting: `--version` and `--help`.
//!
//! A server is started by an assistant and speaks JSON-RPC on standard input and output, so
//! a person who runs it by hand to see whether it is installed would otherwise find a
//! program that waits for input and says nothing. These flags answer on standard output,
//! with nothing else written there, and exit before anything is read from the network, the
//! environment's state files or the portals (DOC-27, #451).

/// The variables every program reads, with a few words each. The full list, with defaults
/// and the remote-mode limits, is in `docs/04-ops-reference/DEPLOYMENT.md`.
const COMMON_VARIABLES: &[(&str, &str)] = &[
    (
        "TN_MCP_TRANSPORT",
        "stdio (default), or http for remote mode (then TN_MCP_TOKEN or TN_MCP_TOKEN_FILE is required, \
         or TN_MCP_OAUTH_ISSUER with TN_MCP_OAUTH_RESOURCE)",
    ),
    (
        "TN_REFUSE_PLAINTEXT",
        "1 refuses every plain-HTTP request to a portal that serves no HTTPS",
    ),
    (
        "TN_RELAY_URL",
        "the address of a relay in Tunisia, asked when a Tunisian site does not answer this program \
         (with TN_RELAY_TOKEN or TN_RELAY_TOKEN_FILE)",
    ),
    ("TN_LOG_FORMAT", "json or human; logs always go to stderr"),
    ("RUST_LOG", "log filter, info by default"),
    (
        "HTTPS_PROXY, HTTP_PROXY, ALL_PROXY, NO_PROXY",
        "the standard proxy variables; with one set, the proxy must filter egress by address",
    ),
];

/// What `args` (the program's arguments after its name) asks for, as the text to print:
/// the one version line for `--version` or `-V`, the help for `--help` or `-h`, and `None`
/// for anything else, which means the program serves.
#[must_use]
pub fn info_text(
    first_argument: Option<&str>,
    name: &str,
    about: &str,
    extra_variables: &[(&str, &str)],
) -> Option<String> {
    match first_argument? {
        "--version" | "-V" => Some(format!("{name} {}\n", env!("CARGO_PKG_VERSION"))),
        "--help" | "-h" => {
            let mut text = format!(
                "{name} {}\n{about}\n\nUsage: {name} [--version | --help]\n\n\
                 An assistant starts this program and talks to it on standard input and output; \
                 with no argument it serves. It is read-only: it never writes to a portal.\n\n\
                 Environment variables it reads (the most used; the others are in the \
                 documentation):\n",
                env!("CARGO_PKG_VERSION")
            );
            for (variable, meaning) in COMMON_VARIABLES.iter().chain(extra_variables) {
                text.push_str(&format!("  {variable}\n      {meaning}\n"));
            }
            text.push_str(
                "\nSee the Configuration section of the README \
                 (https://github.com/aymenbelarbi/tunisia-open-data-mcp#configuration) and \
                 docs/04-ops-reference/DEPLOYMENT.md for every variable and its default.\n",
            );
            Some(text)
        }
        _ => None,
    }
}

/// Print the answer to `--version` or `--help` when the program was started with one, and
/// say whether it did: the caller returns at once when this is `true`.
///
/// Call it first in `main`, before logging is set up or anything is built. It writes the
/// text to standard output and nothing else.
#[must_use]
pub fn answer_info_flag(name: &str, about: &str, extra_variables: &[(&str, &str)]) -> bool {
    let first = std::env::args().nth(1);
    match info_text(first.as_deref(), name, about, extra_variables) {
        Some(text) => {
            // A closed pipe (`--help | head -1`) is the reader's choice, not a failure: `print!`
            // would panic on it.
            let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_one_line_with_the_name_and_the_version() {
        let text = info_text(Some("--version"), "tn-x-mcp", "about", &[]).unwrap_or_default();
        assert_eq!(text, format!("tn-x-mcp {}\n", env!("CARGO_PKG_VERSION")));
        assert_eq!(info_text(Some("-V"), "tn-x-mcp", "about", &[]), Some(text));
    }

    #[test]
    fn help_names_the_program_its_variables_and_the_configuration_section() {
        let text = info_text(
            Some("--help"),
            "tn-x-mcp",
            "Serves X.",
            &[("X_DIR", "where X lives")],
        )
        .unwrap_or_default();
        for needed in [
            "tn-x-mcp",
            "Serves X.",
            "TN_MCP_TRANSPORT",
            "X_DIR",
            "Configuration section of the README",
        ] {
            assert!(text.contains(needed), "help lacks {needed}: {text}");
        }
    }

    #[test]
    fn anything_else_is_not_an_info_request() {
        assert_eq!(info_text(None, "n", "a", &[]), None);
        assert_eq!(info_text(Some("--worker"), "n", "a", &[]), None);
    }
}

//! One logging setup for every binary in the family.
//!
//! # stdout is not available
//!
//! This is a correctness constraint, not a preference. Every server speaks
//! JSON-RPC over stdio, so stdout carries the protocol stream: a single stray
//! log line there corrupts the session, and the client's error will point
//! anywhere but here. Diagnostics go to **stderr**, always, with no option to
//! change it — an option would eventually be set.
//!
//! # Why this is not seven copies
//!
//! It was, until this module: each binary built its own subscriber. Seven
//! copies of a setup are seven places for the stderr rule to be forgotten by
//! whoever adds the eighth.

use std::io::IsTerminal as _;

use tracing_subscriber::EnvFilter;

/// How log events are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// One line per event, for a human reading a terminal.
    Human,
    /// One JSON object per event, for a collector.
    ///
    /// Structured fields — `call_id`, `tool`, `drift_kind` — survive as real
    /// keys here, which is what makes an alert rule possible. Under
    /// [`Self::Human`] they are flattened into the message.
    Json,
}

impl LogFormat {
    /// The format `TN_LOG_FORMAT` asks for.
    #[must_use]
    pub fn from_env() -> Self {
        Self::decide(
            std::env::var("TN_LOG_FORMAT").ok().as_deref(),
            std::io::stderr().is_terminal(),
        )
    }

    /// The decision itself, separated from how the inputs are obtained.
    ///
    /// Split out because the alternative is a test that mutates process
    /// environment — which is `unsafe` under edition 2024 and forbidden
    /// workspace-wide, and which would race any other test doing the same.
    ///
    /// With no variable set, the default follows the destination: a terminal
    /// gets readable lines, anything else gets parseable ones, on the theory
    /// that something is collecting them. An operator gets the right thing
    /// without configuring anything, which is the only default worth having.
    #[must_use]
    pub fn decide(requested: Option<&str>, stderr_is_terminal: bool) -> Self {
        match requested {
            Some("json") => Self::Json,
            Some("human" | "text" | "pretty") => Self::Human,
            // An unrecognised value falls through to the heuristic rather than
            // failing to start: a typo in a deployment must not cost a server.
            _ if stderr_is_terminal => Self::Human,
            _ => Self::Json,
        }
    }
}

/// Install the family's logging setup, choosing the format from the
/// environment.
///
/// Honours `RUST_LOG`, defaulting to `info`. Calling this twice is a no-op
/// rather than a panic: a test harness that installs its own subscriber must
/// not make the server it is testing abort.
pub fn init() {
    init_with(LogFormat::from_env());
}

/// As [`init`], with the format chosen explicitly.
pub fn init_with(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);

    let installed = match format {
        LogFormat::Json => builder.json().flatten_event(true).try_init().is_ok(),
        LogFormat::Human => builder.try_init().is_ok(),
    };

    if installed {
        tracing::debug!(?format, "logging initialised on stderr");
    }
}

/// Log the standard startup line.
///
/// Every server logs the same three things at start, and an operator comparing
/// two servers' logs should not have to notice that one of them spelled it
/// differently.
pub fn log_startup(server: &str, version: &str) {
    tracing::info!(server, version, pid = std::process::id(), "starting");
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn an_explicit_request_wins_over_the_destination_heuristic() {
        assert_eq!(LogFormat::decide(Some("json"), true), LogFormat::Json);
        assert_eq!(LogFormat::decide(Some("human"), false), LogFormat::Human);
    }

    #[test]
    fn the_default_follows_where_the_logs_are_going() {
        assert_eq!(LogFormat::decide(None, true), LogFormat::Human);
        assert_eq!(LogFormat::decide(None, false), LogFormat::Json);
    }

    #[test]
    fn a_typo_falls_back_rather_than_refusing_to_start() {
        // A deployment with `TN_LOG_FORMAT=jsonn` should log oddly, not fail.
        assert_eq!(LogFormat::decide(Some("jsonn"), false), LogFormat::Json);
        assert_eq!(LogFormat::decide(Some(""), true), LogFormat::Human);
    }

    #[test]
    fn the_aliases_a_human_would_guess_all_work() {
        for spelling in ["human", "text", "pretty"] {
            assert_eq!(LogFormat::decide(Some(spelling), false), LogFormat::Human);
        }
    }

    #[test]
    fn initialising_twice_does_not_abort() {
        // A test harness with its own subscriber must not take down the
        // server under test.
        init_with(LogFormat::Human);
        init_with(LogFormat::Human);
    }
}

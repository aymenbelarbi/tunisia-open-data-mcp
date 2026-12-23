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
//!
//! # rmcp is held at `info`
//!
//! At `debug`, rmcp logs every request it receives and every result it sends, whole:
//! `tracing::debug!(%id, ?result, "response message")`. A tool result is portal text —
//! untrusted, possibly carrying control characters — so turning on `RUST_LOG=debug` to
//! diagnose something wrote raw portal payloads into the log pipeline (SEC-26).
//!
//! So a second filter sits beside `RUST_LOG`, and an event is written only when both
//! allow it: everything as `RUST_LOG` says, except that targets under `rmcp` stop at
//! `info`. Beside it rather than inside it, because no spelling of `RUST_LOG` —
//! `debug`, `rmcp=trace`, `rmcp::service=debug`, a span filter — can then lift it.
//! `TN_LOG_UNTRUSTED=1` lifts it, for a diagnosis that needs rmcp's own detail and an
//! operator who has decided where those logs go; a warning at startup says it is set.
//!
//! One part of it stops at `warn`: the code that runs an HTTP session writes the session's
//! id, in the line that opens it and in a span around its own lines. An id is not a
//! credential, but it is the client's, and no diagnosis at `info` needs it (#542).

use std::io::IsTerminal as _;

use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::{FilterExt as _, Targets};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{EnvFilter, Layer as _, Registry};

/// The most verbose level the `rmcp` targets are written at, unless
/// `TN_LOG_UNTRUSTED=1`.
pub const RMCP_CEILING: LevelFilter = LevelFilter::INFO;

/// The part of `rmcp` that writes the ids of HTTP sessions at `info`, held at `warn`.
const RMCP_SESSIONS: &str = "rmcp::transport::streamable_http_server::session";

/// Whether `TN_LOG_UNTRUSTED` lifts the rmcp ceiling: only for exactly `1`, so a typo
/// keeps the payloads out of the logs rather than letting them in.
#[must_use]
pub fn untrusted_payloads_allowed(value: Option<&str>) -> bool {
    value == Some("1")
}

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
/// Honours `RUST_LOG`, defaulting to `info`, with `rmcp` held at [`RMCP_CEILING`]
/// unless `TN_LOG_UNTRUSTED=1` (see the module docs). Calling this twice is a no-op
/// rather than a panic: a test harness that installs its own subscriber must
/// not make the server it is testing abort.
pub fn init() {
    init_with(LogFormat::from_env());
}

/// As [`init`], with the format chosen explicitly.
pub fn init_with(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let untrusted = untrusted_payloads_allowed(std::env::var("TN_LOG_UNTRUSTED").ok().as_deref());
    let installed = subscriber(filter, untrusted, format, std::io::stderr)
        .try_init()
        .is_ok();

    if installed {
        tracing::debug!(?format, "logging initialised on stderr");
        if untrusted {
            tracing::warn!(
                "TN_LOG_UNTRUSTED=1: rmcp may log whole requests and tool results at debug, \
                 portal text included. Unset it once the diagnosis is done."
            );
        }
    }
}

/// The filter that holds `rmcp` at [`RMCP_CEILING`], or lets everything through when
/// untrusted payloads are allowed.
fn ceiling(untrusted: bool) -> Targets {
    let everything = Targets::new().with_default(LevelFilter::TRACE);
    if untrusted {
        everything
    } else {
        everything
            .with_target("rmcp", RMCP_CEILING)
            .with_target(RMCP_SESSIONS, LevelFilter::WARN)
    }
}

/// The subscriber [`init_with`] installs, writing to `writer`: separated so a test can
/// read what it writes.
fn subscriber<W>(
    filter: EnvFilter,
    untrusted: bool,
    format: LogFormat,
    writer: W,
) -> impl tracing::Subscriber + Send + Sync
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    // Both must allow an event: `RUST_LOG` as the operator wrote it, and the ceiling.
    let gate = filter.and(ceiling(untrusted));
    let layer: Box<dyn tracing_subscriber::Layer<Registry> + Send + Sync> = match format {
        LogFormat::Json => tracing_subscriber::fmt::layer()
            .json()
            .flatten_event(true)
            .with_writer(writer)
            .with_filter(gate)
            .boxed(),
        LogFormat::Human => tracing_subscriber::fmt::layer()
            .fmt_fields(one_line_fields())
            .with_writer(writer)
            .with_filter(gate)
            .boxed(),
    };
    tracing_subscriber::registry().with(layer)
}

/// How the human format writes the fields of an event and of a span: on one line.
///
/// The stock formatter writes a value recorded with `%` exactly as it is. Such a value
/// can hold text this process did not write: a tool name from a client, an error that
/// quotes a portal. A line break in it started a second log line that the process never
/// logged, and a terminal escape reached the operator's terminal (#222). Here every
/// control character, line or paragraph separator and hidden formatting character in a value
/// is written as an escape instead. The JSON format needs none of this: it encodes
/// every string.
fn one_line_fields()
-> impl for<'writer> tracing_subscriber::fmt::FormatFields<'writer> + Send + Sync + 'static {
    use tracing_subscriber::field::MakeExt as _;

    tracing_subscriber::fmt::format::debug_fn(|writer, field, value| {
        let raw = format!("{value:?}");
        let mut text = String::with_capacity(raw.len());
        for c in raw.chars() {
            if crate::correlation::breaks_a_log_line(c) {
                text.extend(c.escape_default());
            } else {
                text.push(c);
            }
        }
        if field.name() == "message" {
            write!(writer, "{text}")
        } else {
            write!(writer, "{}={text}", field.name())
        }
    })
    .delimited(" ")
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

    /// A writer the tests can read back.
    #[derive(Clone, Default)]
    struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Captured {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
        }
    }

    /// What the installed setup writes for `rust_log`, given one event of each kind: rmcp's
    /// debug payload line, an rmcp info line, and a debug line of this family's own.
    fn written(rust_log: &str, untrusted: bool) -> String {
        let captured = Captured::default();
        let sink = captured.clone();
        let subscriber = subscriber(
            EnvFilter::new(rust_log),
            untrusted,
            LogFormat::Human,
            move || sink.clone(),
        );
        tracing::subscriber::with_default(subscriber, || {
            // Inside a span named as rmcp names its own, so a directive that filters by
            // span is exercised too.
            let span = tracing::info_span!(target: "rmcp::service", "serve_inner");
            let _inside = span.enter();
            tracing::debug!(target: "rmcp::service", result = "PORTAL-PAYLOAD", "response message");
            tracing::info!(target: "rmcp::service", "serve finished");
            tracing::debug!(target: "tn_ckan_server::server", "OUR-DEBUG-LINE");
        });
        captured.text()
    }

    /// #222: text this process did not write cannot start a second line or carry a
    /// terminal escape into the human log, wherever it is recorded: in the span of a tool
    /// call, or in an event field written with `%`.
    #[test]
    fn foreign_text_stays_on_its_own_log_line_in_the_human_format() {
        let hostile = "x\n2026-01-01T00:00:00Z  INFO forged \u{1b}]0;title\u{7}\u{202e}";
        let captured = Captured::default();
        let sink = captured.clone();
        let subscriber = subscriber(EnvFilter::new("info"), false, LogFormat::Human, move || {
            sink.clone()
        });
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("tool_call", tool = %hostile);
            let _inside = span.enter();
            tracing::warn!(error = %hostile, reason = hostile, "tool call failed");
        });
        let log = captured.text();
        assert_eq!(log.matches('\n').count(), 1, "more than one line: {log:?}");
        assert!(log.ends_with('\n'), "{log:?}");
        for raw in ['\u{7}', '\u{202e}'] {
            assert!(!log.contains(raw), "a raw {raw:?} was written: {log:?}");
        }
        assert!(
            !log.contains("\u{1b}]0;"),
            "a raw escape sequence was written: {log:?}"
        );
        // Still readable, and the message keeps its place.
        assert!(
            log.contains("tool call failed") && log.contains("forged"),
            "{log:?}"
        );
    }

    /// SEC-26: `RUST_LOG=debug` turns on this family's debug lines and not rmcp's payloads,
    /// whichever way the operator spells it.
    #[test]
    fn debug_logging_does_not_write_rmcp_payloads() {
        for rust_log in [
            "debug",
            "trace",
            "rmcp=debug",
            "rmcp::service=trace,debug",
            "debug,rmcp=trace",
            "[serve_inner]=trace,debug",
            "[serve_inner]=trace",
        ] {
            let text = written(rust_log, false);
            assert!(
                !text.contains("PORTAL-PAYLOAD"),
                "RUST_LOG={rust_log} wrote rmcp's payload:\n{text}"
            );
            assert!(
                text.contains("serve finished"),
                "RUST_LOG={rust_log} lost rmcp's info line:\n{text}"
            );
        }
        // The positive control for this family's own lines.
        assert!(written("debug", false).contains("OUR-DEBUG-LINE"));
    }

    /// #542: the id of an HTTP session is in no line, neither the one that opens it nor a
    /// warning inside the session's span, however `RUST_LOG` is spelled.
    #[test]
    fn a_session_id_is_not_logged() {
        let written = |rust_log: &str, untrusted: bool| {
            let captured = Captured::default();
            let sink = captured.clone();
            let subscriber = subscriber(
                EnvFilter::new(rust_log),
                untrusted,
                LogFormat::Human,
                move || sink.clone(),
            );
            tracing::subscriber::with_default(subscriber, || {
                // The names rmcp uses in `session/local.rs`.
                let target = "rmcp::transport::streamable_http_server::session::local";
                assert!(target.starts_with(RMCP_SESSIONS));
                tracing::info!(
                    target: "rmcp::transport::streamable_http_server::session::local",
                    session_id = "THE-ID", "create new session"
                );
                let span = tracing::info_span!(
                    target: "rmcp::transport::streamable_http_server::session::local",
                    "streamable_http_session", id = "THE-ID"
                );
                let _inside = span.enter();
                tracing::warn!(
                    target: "rmcp::transport::streamable_http_server::session::local",
                    "A-WARNING"
                );
            });
            captured.text()
        };
        for rust_log in ["info", "trace", "rmcp=trace"] {
            let text = written(rust_log, false);
            assert!(!text.contains("THE-ID"), "RUST_LOG={rust_log}: {text}");
            assert!(text.contains("A-WARNING"), "RUST_LOG={rust_log}: {text}");
        }
        // The control: the lines above do carry it.
        assert!(written("info", true).contains("THE-ID"));
    }

    /// The opt-in, and the control showing the test above could see a payload at all.
    #[test]
    fn the_opt_in_lets_rmcp_debug_through() {
        let text = written("debug", true);
        assert!(text.contains("PORTAL-PAYLOAD"), "{text}");
        // The opt-in widens nothing `RUST_LOG` did not ask for.
        assert!(!written("info", true).contains("PORTAL-PAYLOAD"));
    }

    #[test]
    fn only_exactly_one_opts_in() {
        assert!(untrusted_payloads_allowed(Some("1")));
        for value in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some("yes"),
            Some(" 1"),
        ] {
            assert!(!untrusted_payloads_allowed(value), "{value:?}");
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

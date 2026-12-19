//! Tying every log line from one tool call back to that call.
//!
//! Without this, a server handling two concurrent calls interleaves its lines
//! and an operator reading stderr cannot tell which upstream request belonged
//! to which tool invocation. That is the difference between "the portal was
//! slow" and "`read_tabular_resource` was slow".

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use tracing::Span;

static NEXT: AtomicU64 = AtomicU64::new(1);

/// A short identifier, unique within this process and unlikely to collide
/// across processes on the same host.
///
/// A counter prefixed with the process id, not a UUID: pulling in a `uuid`
/// dependency to correlate lines inside a single stderr stream would be paying
/// a supply-chain cost for 122 bits nobody reads. The pid disambiguates the
/// case that actually happens — an operator running two servers and tailing
/// both into one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CallId {
    process: u32,
    sequence: u64,
}

impl CallId {
    /// The next identifier for this process.
    #[must_use]
    pub fn next() -> Self {
        Self {
            process: std::process::id(),
            sequence: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The per-process sequence number, mostly for tests.
    #[must_use]
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
}

impl fmt::Display for CallId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:06}", self.process, self.sequence)
    }
}

/// The identifier of this process run: the time it started, in seconds since the Unix
/// epoch, fixed on first use.
///
/// Every security event of the remote edge and every tool-call line carries it, so an
/// operator reading a log that spans restarts can tell which run a line belongs to, and
/// a restart shows as a new value (ADR-0007 item 7). Not a secret and not unique across
/// hosts; the process id in [`CallId`] and the host separate those.
#[must_use]
pub fn boot_id() -> &'static str {
    static BOOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BOOT.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
            .to_string()
    })
}

/// The span every tool call runs inside.
///
/// Lives here rather than in each server so the field names are identical
/// across the family: a query that works against one server's logs works
/// against all of them, which is the only reason to have correlation IDs at
/// all.
/// `server` is a `&str` rather than a `&'static str` because the four CKAN
/// binaries share one server type and differ only by the name they are
/// constructed with.
#[must_use]
pub fn tool_call_span(server: &str, tool: &str, call: CallId) -> Span {
    tracing::info_span!(
        "tool_call",
        server = %server,
        tool = %log_safe(tool),
        call_id = %call,
        boot = boot_id(),
    )
}

/// The longest client-supplied name written to a log, in characters.
const LOG_SAFE_MAX_CHARS: usize = 96;

/// Whether `c` must be written as an escape in a human-readable log line.
///
/// Three kinds: control characters, which end a line or drive a terminal; the
/// Unicode line and paragraph separators, which some viewers break a line on; and
/// the hidden formatting characters of [`tn_mcp_security::is_hidden_format`] —
/// bidirectional overrides, zero-width spaces, tag characters — which change what
/// a reader sees without showing themselves. The last list is the family's one
/// definition, shared with the result sanitiser, so a character is hidden for a
/// log line exactly when it is hidden for an answer.
#[must_use]
pub(crate) fn breaks_a_log_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') || tn_mcp_security::is_hidden_format(c)
}

/// A client-supplied string in a form that cannot start a second log line.
///
/// The tool name of a call arrives from the client and is written into the span of
/// every line of that call before anything has checked it against the tool list. In
/// the human log format a field recorded with `%` is written as it is, so a name
/// holding a line break started a second, forged line, and one holding a terminal
/// escape reached the operator's terminal (#222). The JSON format was never affected:
/// it encodes every string.
///
/// Control characters, the Unicode line and paragraph separators and the hidden
/// formatting characters are written as escapes (`\n`, `\u{1b}`), and a name longer than 96
/// characters is cut and marked with `…`. A name with none of these is returned
/// unchanged, so the tool names of this family look as they always did.
#[must_use]
pub fn log_safe(text: &str) -> std::borrow::Cow<'_, str> {
    let clean = |c: char| !breaks_a_log_line(c);
    if text.chars().all(clean) && text.chars().count() <= LOG_SAFE_MAX_CHARS {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::new();
    for (position, c) in text.chars().enumerate() {
        if position == LOG_SAFE_MAX_CHARS {
            out.push('…');
            break;
        }
        if clean(c) {
            out.push(c);
        } else {
            out.extend(c.escape_default());
        }
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    #[derive(Clone, Default)]
    struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_boot_identifier_is_fixed_for_the_run_and_every_tool_call_line_carries_it() {
        let boot = boot_id();
        assert!(
            !boot.is_empty() && boot.bytes().all(|b| b.is_ascii_digit()),
            "{boot}"
        );
        assert_eq!(boot_id(), boot, "it must not change within a run");

        let sink = Sink::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let span = tool_call_span("s", "t", CallId::next());
            let _entered = span.enter();
            tracing::info!("tool call");
        });
        let log = String::from_utf8(sink.0.lock().expect("lock").clone()).expect("utf-8");
        assert!(
            log.contains(&format!("boot=\"{boot}\"")) || log.contains(&format!("boot={boot}")),
            "{log}"
        );
    }

    /// What one tool call writes, in the given format, when the client named the tool
    /// `name` and the call's failure reason is `reason`.
    fn logged(format: crate::LogFormat, name: &str, reason: &str) -> String {
        let sink = Sink::default();
        let writer = sink.clone();
        let layer = tracing_subscriber::fmt::layer().with_writer(move || writer.clone());
        let log = |subscriber: Box<dyn tracing::Subscriber + Send + Sync>| {
            tracing::subscriber::with_default(subscriber, || {
                let span = tool_call_span("s", name, CallId::next());
                let _entered = span.enter();
                tracing::warn!(
                    outcome = "error",
                    kind = "invalid_arguments",
                    reason,
                    "tool call failed"
                );
            });
        };
        {
            use tracing_subscriber::layer::SubscriberExt;
            match format {
                crate::LogFormat::Json => log(Box::new(
                    tracing_subscriber::registry().with(layer.json().flatten_event(true)),
                )),
                crate::LogFormat::Human => {
                    log(Box::new(tracing_subscriber::registry().with(layer)))
                }
            }
        }
        String::from_utf8(sink.0.lock().expect("lock").clone()).expect("utf-8")
    }

    /// #222: the tool name and the text of a refusal come from the client. Neither may
    /// start a second log line or carry a terminal escape into the log, in either format.
    #[test]
    fn a_client_supplied_name_cannot_forge_or_corrupt_a_log_line() {
        let name = "read\n2026-01-01T00:00:00Z  INFO forged line \u{1b}]0;title\u{7}";
        let reason = "unknown argument `x\nERROR forged \u{1b}]0;title\u{7}`";
        for format in [crate::LogFormat::Human, crate::LogFormat::Json] {
            let log = logged(format, name, reason);
            assert_eq!(
                log.matches('\n').count(),
                1,
                "{format:?} wrote more than one line: {log:?}"
            );
            assert!(log.ends_with('\n'), "{log:?}");
            assert!(
                !log.contains('\u{7}'),
                "{format:?} wrote a raw BEL: {log:?}"
            );
            assert!(
                !log.contains("\u{1b}]0;"),
                "{format:?} wrote a raw escape sequence: {log:?}"
            );
            assert!(
                log.contains("forged line"),
                "the name is still readable: {log:?}"
            );
        }
    }

    #[test]
    fn a_plain_name_is_logged_unchanged_and_a_long_one_is_cut() {
        assert!(matches!(
            log_safe("read_tabular_resource"),
            std::borrow::Cow::Borrowed("read_tabular_resource")
        ));
        assert_eq!(log_safe("a\nb\u{202e}c"), "a\\nb\\u{202e}c");
        // A zero-width space and a tag character: hidden for an answer, so hidden here.
        assert_eq!(log_safe("a\u{200b}b\u{e0041}"), "a\\u{200b}b\\u{e0041}");
        // The joiner Arabic text needs is content, in a log line as in an answer.
        assert_eq!(log_safe("a\u{200d}b"), "a\u{200d}b");
        let long = "x".repeat(200);
        let cut = log_safe(&long);
        assert_eq!(cut.chars().count(), 97);
        assert!(cut.ends_with('…'));
    }

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn identifiers_do_not_repeat() {
        let ids: BTreeSet<String> = (0..1_000).map(|_| CallId::next().to_string()).collect();
        assert_eq!(ids.len(), 1_000);
    }

    #[test]
    fn identifiers_are_unique_across_threads() {
        // Two concurrent tool calls are the case this exists for, so a racy
        // counter would break it exactly when it is needed.
        let handles: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    (0..500)
                        .map(|_| CallId::next().sequence())
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        let mut all = BTreeSet::new();
        for handle in handles {
            for sequence in handle.join().expect("thread") {
                assert!(all.insert(sequence), "sequence {sequence} issued twice");
            }
        }
        assert_eq!(all.len(), 4_000);
    }

    #[test]
    fn the_rendering_carries_the_process_so_two_servers_can_share_a_log() {
        let rendered = CallId::next().to_string();
        let (process, sequence) = rendered.split_once('-').expect("pid-sequence");
        assert_eq!(process, std::process::id().to_string());
        assert_eq!(sequence.len(), 6, "zero-padded so logs sort readably");
    }
}

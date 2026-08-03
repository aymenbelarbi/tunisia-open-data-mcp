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
        tool = %tool,
        call_id = %call,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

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

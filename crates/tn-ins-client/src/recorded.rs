//! The catalogue the portal sent on a day it answered, shipped inside the program (ADR-0017).
//!
//! From 2026-12-11 `dataportal.ins.tn` answered every request with `IncorrectRequest`,
//! well-formed or not, for longer than any cache keeps a value. ADR-0010 named that as the
//! case in which to reconsider a snapshot. The catalogue is the part of the portal every tool
//! needs first, and it is small and slow to change: 78 cubes with their dimensions and declared
//! periods. So it ships, and answers when the portal will not.
//!
//! Element lists and observations do not ship. They are read from the portal each time, and a
//! call that needs them still fails while the portal refuses.
//!
//! The file is `fixtures/ins/get_structure.xml` byte for byte, which
//! `tests/record_fixtures.rs` recorded from the live portal. `tests/recorded_catalogue.rs`
//! keeps the two the same, so a fresh recording cannot leave this copy behind.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::OnceCell;

use crate::catalogue::{Catalogue, parse_structure};

/// The portal's `GetStructure` answer, as recorded.
const STRUCTURE: &str = include_str!("../recorded/get_structure.xml");

/// The day the recording was made, UTC.
pub const RECORDED_ON: &str = "2026-08-02";

/// When the recording was committed, in seconds since 1970: 2026-08-02T12:50:11Z. The portal
/// answered minutes before. An answer built on the recording states its age from here.
pub const RECORDED_AT_UNIX: u64 = 1_785_675_011;

/// How long the portal is given to serve its catalogue when nothing is cached: 20 seconds,
/// the wait the family gives any refresh that has a value to fall back on (ADR-0010). The
/// recording is that value here. Without the bound a portal that accepts a connection and
/// never replies held every call for the request's whole budget, 270 seconds.
pub(crate) const PATIENCE: Duration = tn_cache::STALE_REFRESH_DEADLINE;

/// How much longer than [`PATIENCE`] the wait for the catalogue is. The cache serves a
/// catalogue past its age after the same 20 seconds; the margin lets that answer arrive first.
pub(crate) const CACHE_MARGIN: Duration = Duration::from_millis(250);

/// How long a failed request for the catalogue is remembered: 60 seconds. Within it the
/// recording answers at once and the portal is not asked for its catalogue again.
pub(crate) const RECHECK_AFTER: Duration = Duration::from_secs(60);

/// Why the portal's own catalogue was not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// The portal answered, and what it answered was a refusal or not a catalogue.
    Refused,
    /// The portal did not answer.
    NoAnswer,
}

impl Why {
    /// What an answer built on the recording says about it.
    ///
    /// Fixed words. The portal's own status text stays in the log line: a caveat is read by a
    /// model, and nothing the portal wrote belongs in a sentence this program vouches for.
    pub(crate) fn caveat(self) -> String {
        let what = match self {
            Self::Refused => "INS refused the request for its catalogue",
            Self::NoAnswer => "INS did not answer the request for its catalogue",
        };
        format!(
            "{what}. This answer uses the catalogue recorded from the portal on {RECORDED_ON} \
             and shipped with this program: a cube added or changed since then is missing or \
             out of date."
        )
    }
}

/// What a failed call suggests when the catalogue under it was the recording.
///
/// Without it a caller reads `IncorrectRequest` as a verdict on its arguments.
pub const PORTAL_STATE: &str = "INS is not serving its catalogue either, so this is the \
    portal's state and not a fault in these arguments. Element lists and observations come \
    from the portal and are not shipped with the program. `list_ins_cubes` and \
    `describe_ins_cube` still answer, from the catalogue recorded on 2026-08-02. Try again \
    later.";

/// What a refusal decided from the recording adds to its suggestion.
///
/// "No cube `X`" is a verdict on the caller's argument only while the catalogue is current.
pub const CHECKED_AGAINST_RECORDING: &str = "This was checked against the catalogue recorded \
    from INS on 2026-08-02, because INS is not serving its own: a cube or dimension added \
    since then is not in it.";

/// The recorded catalogue, parsed once.
///
/// Parsed off the async workers, like every parse of portal bytes: the first call to need it
/// would otherwise hold a worker for the parse. `None` when the parse could not run (no slot
/// in time, or its deadline passed), which is not kept, so the next call tries again; and if
/// the shipped file does not parse, which `tests/recorded_catalogue.rs` rules out.
pub(crate) async fn catalogue() -> Option<Arc<Catalogue>> {
    static PARSED: OnceCell<Arc<Catalogue>> = OnceCell::const_new();
    PARSED
        .get_or_try_init(|| async {
            tn_mcp_common::off_the_workers_keeping("parsing the recorded INS catalogue", || {
                parse_structure(STRUCTURE)
            })
            .await
            .ok()
            .and_then(Result::ok)
            .map(Arc::new)
            .ok_or(())
        })
        .await
        .ok()
        .cloned()
}

/// How old the recording is, as a value past its window: it is served because a refresh failed.
pub(crate) fn age(now_unix: u64) -> tn_mcp_common::CacheAge {
    tn_mcp_common::CacheAge::stale(std::time::Duration::from_secs(
        now_unix.saturating_sub(RECORDED_AT_UNIX),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn the_shipped_catalogue_parses_into_the_cubes_the_portal_listed() {
        let catalogue = catalogue().await.expect("the shipped catalogue parses");
        assert_eq!(catalogue.cubes.len(), 78);
        assert!(catalogue.cubes.iter().any(|cube| cube.id == "C_NSO"));
    }

    #[test]
    fn the_suggestion_names_the_day_the_constant_names() {
        assert!(PORTAL_STATE.contains(RECORDED_ON));
        assert!(Why::Refused.caveat().contains(RECORDED_ON));
        assert!(Why::NoAnswer.caveat().contains("did not answer"));
        assert!(CHECKED_AGAINST_RECORDING.contains(RECORDED_ON));
    }

    #[test]
    fn the_recording_is_always_reported_as_past_its_window() {
        let age = age(RECORDED_AT_UNIX + 3_600);
        assert!(age.is_stale());
        assert_eq!(age.age().as_secs(), 3_600);
        // A clock behind the recording must not wrap round to a huge age.
        assert_eq!(super::age(0).age().as_secs(), 0);
    }
}

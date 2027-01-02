//! By which route an answer's data reached this process.
//!
//! Some Tunisian sites answer only inside Tunisia. With a relay configured, `tn-http` reads
//! such a site through a machine in the country when the site does not answer directly, and a
//! few small files come from a dated copy when neither way works (ADR-0039). A reader of
//! the answer has to be told which of the three it was.
//!
//! The HTTP client knows the route, the cache keeps the value long after, and the dispatcher
//! writes the answer. None of them calls the others about it, so the route travels with the
//! task: the dispatcher wraps a call in [`collect`], and whoever hands over a source's data
//! calls [`note`]. A cache runs its refresh on a task of its own, so it collects there, keeps
//! the route beside the value, and notes it again for every caller that is given the value.
//!
//! Nothing is noted for a direct read while no relay is configured, so an answer then names no
//! route, as before. A dated copy is noted whether or not there is a relay.
//!
//! Data that is compiled in and never read from its source by this process has no route. Its
//! answers name the edition and the day it was recorded.
//!
//! A site that serves no HTTPS is noted in the same way, by [`note_in_the_clear`]: the client
//! learns while reading that the connection was not encrypted, and the answer has to say so.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};

tokio::task_local! {
    static COLLECTED: Arc<Mutex<Trip>>;
}

/// The way a source's data came.
///
/// Ordered by how far it is from a direct read. An answer made of several reads is reported
/// by the farthest of them, so that no reader takes a relayed part for a direct one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// This process asked the source itself.
    Direct,
    /// The operator's relay asked the source, because it did not answer this process.
    Relay,
    /// The source did not serve it, and a copy recorded earlier was read.
    Copy,
}

impl Route {
    /// The word written in answers and log lines.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Relay => "relay",
            Self::Copy => "copy",
        }
    }
}

/// What was noted while an answer's data was read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// The farthest route. `None` when no source was read, or when every read was direct and
    /// no relay is configured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<Route>,
    /// The sites read without encryption because they serve no HTTPS, by host.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub in_the_clear: BTreeSet<String>,
}

impl Trip {
    fn add(&mut self, other: &Self) {
        self.route = self.route.max(other.route);
        self.in_the_clear.extend(other.in_the_clear.iter().cloned());
    }
}

/// Run `job` and return, beside its output, what was noted while it ran.
pub async fn collect<F: Future>(job: F) -> (F::Output, Trip) {
    let collected = Arc::new(Mutex::new(Trip::default()));
    let output = COLLECTED.scope(Arc::clone(&collected), job).await;
    let trip = collected
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (output, trip)
}

/// Say that data was handed over which came by `route`. Nothing happens outside [`collect`].
pub fn note(route: Route) {
    note_trip(&Trip {
        route: Some(route),
        ..Trip::default()
    });
}

/// Say that `host` was read over a connection that was not encrypted. Nothing happens outside
/// [`collect`].
pub fn note_in_the_clear(host: &str) {
    note_trip(&Trip {
        route: None,
        in_the_clear: BTreeSet::from([host.to_owned()]),
    });
}

/// Note again what was noted when a kept value was first read.
pub fn note_trip(trip: &Trip) {
    let _ = COLLECTED.try_with(|collected| {
        collected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(trip);
    });
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn the_farthest_route_noted_is_the_one_reported() {
        let (out, trip) = collect(async {
            note(Route::Relay);
            note(Route::Direct);
            7
        })
        .await;
        assert_eq!((out, trip.route), (7, Some(Route::Relay)));

        let (_, trip) = collect(async { note(Route::Direct) }).await;
        assert_eq!(trip.route, Some(Route::Direct));
        let (_, trip) = collect(async {
            note(Route::Copy);
            note(Route::Relay);
        })
        .await;
        assert_eq!(trip.route, Some(Route::Copy));
    }

    #[tokio::test]
    async fn a_call_that_read_nothing_reports_nothing() {
        note(Route::Relay);
        note_in_the_clear("a.example");
        let (_, trip) = collect(async {}).await;
        assert_eq!(trip, Trip::default());
    }

    /// One encrypted read beside an unencrypted one does not hide it, and each site is named
    /// once.
    #[tokio::test]
    async fn every_site_read_in_the_clear_is_named() {
        let (_, trip) = collect(async {
            note_in_the_clear("b.example");
            note(Route::Direct);
            note_in_the_clear("a.example");
            note_in_the_clear("b.example");
        })
        .await;
        assert_eq!(trip.route, Some(Route::Direct));
        let named: Vec<&str> = trip.in_the_clear.iter().map(String::as_str).collect();
        assert_eq!(named, ["a.example", "b.example"]);
        // What a cache kept is noted again whole.
        let (_, again) = collect(async { note_trip(&trip) }).await;
        assert_eq!(again, trip);
    }

    /// Two calls at once do not see each other's routes.
    #[tokio::test]
    async fn each_call_collects_its_own() {
        let first = collect(async {
            tokio::task::yield_now().await;
            note(Route::Relay);
        });
        let second = collect(async {
            note(Route::Direct);
            tokio::task::yield_now().await;
        });
        let ((_, first), (_, second)) = tokio::join!(first, second);
        assert_eq!(
            (first.route, second.route),
            (Some(Route::Relay), Some(Route::Direct))
        );
    }

    #[test]
    fn a_trip_is_stored_in_words_and_an_empty_one_in_none() {
        for route in [Route::Direct, Route::Relay, Route::Copy] {
            let written = serde_json::to_string(&route).unwrap();
            assert_eq!(written, format!("\"{}\"", route.as_str()));
            assert_eq!(serde_json::from_str::<Route>(&written).unwrap(), route);
        }
        assert_eq!(serde_json::to_string(&Trip::default()).unwrap(), "{}");
        let trip = Trip {
            route: Some(Route::Relay),
            in_the_clear: BTreeSet::from(["a.example".to_owned()]),
        };
        let written = serde_json::to_string(&trip).unwrap();
        assert_eq!(written, r#"{"route":"relay","in_the_clear":["a.example"]}"#);
        assert_eq!(serde_json::from_str::<Trip>(&written).unwrap(), trip);
    }
}

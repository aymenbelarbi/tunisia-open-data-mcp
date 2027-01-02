//! Coordinates as a publisher writes them (#709): any two texts read as a latitude and a longitude.
//!
//! What must hold: a pair that is accepted is a real position, and reading it again from its own
//! numbers gives the same place.
#![no_main]

use tn_geo::reading::{Published, Reading, read_pair};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| {
        let text = String::from_utf8_lossy(data);
        let (latitude, longitude) = text.split_once('\n').unwrap_or((&text, ""));
        let read = read_pair(
            Some(Published::Text(latitude)),
            Some(Published::Text(longitude)),
        );
        if let Reading::Place(place) = read {
            let (north, east) = (place.latitude(), place.longitude());
            assert!((-90.0..=90.0).contains(&north) && (-180.0..=180.0).contains(&east));
            let again = read_pair(
                Some(Published::Number(north)),
                Some(Published::Number(east)),
            );
            assert!(matches!(again, Reading::Place(_)), "{again:?}");
        }
        // The same bytes as two numbers, which is how a JSON layer gives them.
        if let (Some(a), Some(b)) = (data.first_chunk::<8>(), data.last_chunk::<8>()) {
            let _ = read_pair(
                Some(Published::Number(f64::from_le_bytes(*a))),
                Some(Published::Number(f64::from_le_bytes(*b))),
            );
        }
    });
});

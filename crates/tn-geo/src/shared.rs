//! Positions that a publisher gives to several records.
//!
//! A list of monuments gives twenty-two of them one point: the site they stand on, or the middle
//! of its town. The point is real and the monuments are not all on it. An answer has to say so,
//! and every program says it from the same number of records.

use std::collections::{HashMap, HashSet};

use crate::{Coordinate, Corner};

/// How many records of one list have to be at a point before it stands for a place around them.
/// Two can be two doors of one building.
pub const SHARED_BY: usize = 3;

/// The points of one list that stand for several of its records.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedPoints(HashSet<Corner>);

impl SharedPoints {
    /// The points that at least [`SHARED_BY`] of `places` have, to the microdegree (11 cm).
    #[must_use]
    pub fn of(places: impl IntoIterator<Item = Coordinate>) -> Self {
        let mut at: HashMap<Corner, usize> = HashMap::new();
        for place in places {
            *at.entry(Corner::nearest(place)).or_default() += 1;
        }
        Self(
            at.into_iter()
                .filter(|(_, records)| *records >= SHARED_BY)
                .map(|(corner, _)| corner)
                .collect(),
        )
    }

    /// Whether `place` is one of them.
    #[must_use]
    pub fn has(&self, place: Coordinate) -> bool {
        self.0.contains(&Corner::nearest(place))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::Degrees;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate::new(Degrees {
            latitude,
            longitude,
        })
        .unwrap()
    }

    #[test]
    fn a_point_of_three_records_is_shared_and_one_of_two_is_not() {
        let site = at(35.687_53, 10.086_53);
        let door = at(36.8, 10.1);
        let shared = SharedPoints::of([site, door, site, at(33.5, 9.0), door, site]);
        assert!(shared.has(site));
        // Less than a microdegree away is the same point: lists write one point in two lengths.
        assert!(shared.has(at(35.687_530_2, 10.086_530_1)));
        assert!(!shared.has(door));
        assert!(!shared.has(at(33.5, 9.0)));
        assert_eq!(SharedPoints::of([]), SharedPoints::default());
    }
}

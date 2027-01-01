//! What counts as inside Tunisia, defined once.
//!
//! [`TUNISIA`] is the one place where the four numbers are written. Checks, refusals, hints and
//! tests take them from here, so what a caller is told is what the code checks (#715).

use crate::coordinate::{Coordinate, Degrees};

/// A box on the map: everything between two latitudes and two longitudes, borders included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    south: f64,
    north: f64,
    west: f64,
    east: f64,
}

/// Tunisia with its waters, and a margin.
///
/// The land lies between about 30.2 and 37.6 north and 7.5 and 11.6 east. The offshore
/// petroleum blocks the national catalogue publishes reach 13.64 east and 38.40 north, and a
/// block is a real feature, so the box goes past them. A point outside it is an exchanged pair,
/// a typing error or another country.
pub const TUNISIA: Extent = Extent {
    south: 29.0,
    north: 38.5,
    west: 6.0,
    east: 13.7,
};

impl Extent {
    /// Whether `point` is in the box.
    #[must_use]
    pub fn contains(&self, point: Coordinate) -> bool {
        self.holds(point.latitude(), point.longitude())
    }

    /// Whether `degrees` is outside the box as given and inside it with the two numbers
    /// exchanged. It is reported, never corrected: a corrected pair is a place nobody stated.
    #[must_use]
    pub fn holds_when_exchanged(&self, degrees: Degrees) -> bool {
        !self.holds(degrees.latitude, degrees.longitude)
            && self.holds(degrees.longitude, degrees.latitude)
    }

    /// The box in words: `latitude 29 to 38.5, longitude 6 to 13.7`.
    #[must_use]
    pub fn wording(&self) -> String {
        format!(
            "latitude {} to {}, longitude {} to {}",
            self.south, self.north, self.west, self.east
        )
    }

    /// The lowest and the highest latitude.
    #[must_use]
    pub const fn latitudes(&self) -> (f64, f64) {
        (self.south, self.north)
    }

    /// The lowest and the highest longitude.
    #[must_use]
    pub const fn longitudes(&self) -> (f64, f64) {
        (self.west, self.east)
    }

    fn holds(&self, latitude: f64, longitude: f64) -> bool {
        (self.south..=self.north).contains(&latitude)
            && (self.west..=self.east).contains(&longitude)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn degrees(latitude: f64, longitude: f64) -> Degrees {
        Degrees {
            latitude,
            longitude,
        }
    }

    #[test]
    fn the_box_holds_the_land_the_islands_and_the_offshore_blocks() {
        for (latitude, longitude) in [
            (36.806, 10.181),
            (30.24, 9.56),
            (37.53, 8.94),
            (34.71, 11.15),
            (38.40, 13.64),
        ] {
            let point = Coordinate::new(degrees(latitude, longitude)).expect("a place");
            assert!(TUNISIA.contains(point), "{latitude}, {longitude}");
        }
        for (latitude, longitude) in [(36.19, 5.41), (41.9, 12.5), (35.9, 14.5)] {
            let point = Coordinate::new(degrees(latitude, longitude)).expect("a place");
            assert!(!TUNISIA.contains(point), "{latitude}, {longitude}");
        }
    }

    #[test]
    fn an_exchanged_pair_is_noticed_and_a_real_one_is_not() {
        assert!(TUNISIA.holds_when_exchanged(degrees(10.181, 36.806)));
        assert!(!TUNISIA.holds_when_exchanged(degrees(36.806, 10.181)));
        assert!(!TUNISIA.holds_when_exchanged(degrees(48.85, 2.35)));
    }

    #[test]
    fn the_wording_states_the_numbers_the_check_uses() {
        assert_eq!(
            TUNISIA.wording(),
            "latitude 29 to 38.5, longitude 6 to 13.7"
        );
    }
}

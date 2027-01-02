//! What counts as inside Tunisia, defined once.
//!
//! [`TUNISIA`] is the one place where the four numbers are written. Checks, refusals, hints and
//! tests take them from here, so what a caller is told is what the code checks (#715).

use serde::Deserialize;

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

/// The part of the country that a source covers, as the tables of sources and layers name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Region {
    /// All of it, with its waters.
    #[default]
    Country,
    /// The city of Sousse, whose own maps end at its four delegations.
    Sousse,
    /// The plain of Ras Jebel, for which a study drew the maps of an aquifer.
    RasJebel,
}

impl Region {
    /// The box around it.
    #[must_use]
    pub const fn extent(self) -> Extent {
        match self {
            Self::Country => TUNISIA,
            // Around the four delegations and everything the city's own maps draw.
            Self::Sousse => Extent {
                south: 35.765,
                north: 35.87,
                west: 10.545,
                east: 10.69,
            },
            Self::RasJebel => Extent {
                south: 37.159,
                north: 37.27,
                west: 10.0136,
                east: 10.2961,
            },
        }
    }

    /// Its name in a sentence.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Country => "Tunisia and its waters",
            Self::Sousse => "the city of Sousse",
            Self::RasJebel => "the plain of Ras Jebel",
        }
    }
}

impl Extent {
    /// The box between two latitudes and two longitudes. `None` when they are not in order.
    #[must_use]
    pub fn between(latitudes: (f64, f64), longitudes: (f64, f64)) -> Option<Self> {
        let ((south, north), (west, east)) = (latitudes, longitudes);
        (south <= north && west <= east).then_some(Self {
            south,
            north,
            west,
            east,
        })
    }

    /// How much of this box `other` covers, from 0 to 1. A box without a surface, such as a
    /// point, is covered when it lies in the other, and not otherwise.
    #[must_use]
    pub fn covered_by(&self, other: &Self) -> f64 {
        let side = |low: f64, high: f64, other_low: f64, other_high: f64| {
            let common = high.min(other_high) - low.max(other_low);
            if common < 0.0 {
                0.0
            } else if high > low {
                common / (high - low)
            } else {
                1.0
            }
        };
        side(self.south, self.north, other.south, other.north)
            * side(self.west, self.east, other.west, other.east)
    }

    /// The box around this one and `other`.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self {
            south: self.south.min(other.south),
            north: self.north.max(other.north),
            west: self.west.min(other.west),
            east: self.east.max(other.east),
        }
    }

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

    /// The boxes of the table are not read from the outlines, so they are checked against them.
    #[test]
    fn the_box_of_sousse_holds_its_four_delegations_and_little_more() {
        let areas = crate::containing::areas().expect("the outlines");
        let around = ["3151", "3152", "3153", "3154"]
            .into_iter()
            .flat_map(|code| areas.of(code))
            .filter_map(crate::Area::extent)
            .reduce(Extent::with)
            .expect("four outlines");
        let city = Region::Sousse.extent();
        assert!(around.covered_by(&city) >= 1.0, "{around:?}");
        assert!(city.covered_by(&around) > 0.8, "{around:?}");
    }

    #[test]
    fn a_box_says_how_much_of_another_it_covers() {
        let of = |s, n, w, e| Extent::between((s, n), (w, e)).expect("a box");
        let asked = of(35.0, 36.0, 10.0, 11.0);
        assert!((asked.covered_by(&TUNISIA) - 1.0).abs() < 1e-12);
        assert!((asked.covered_by(&of(35.5, 37.0, 10.0, 10.5)) - 0.25).abs() < 1e-12);
        assert!(asked.covered_by(&of(33.0, 34.0, 10.0, 11.0)).abs() < 1e-12);
        let point = of(35.8, 35.8, 10.6, 10.6);
        assert!((point.covered_by(&Region::Sousse.extent()) - 1.0).abs() < 1e-12);
        assert!(point.covered_by(&Region::RasJebel.extent()).abs() < 1e-12);
        assert!(Extent::between((36.0, 35.0), (10.0, 11.0)).is_none());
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

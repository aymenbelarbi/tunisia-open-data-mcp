//! A point on the earth: latitude and longitude in degrees on WGS 84.

use std::fmt;

/// Latitude and longitude in degrees, each under its own name.
///
/// The input of [`Coordinate::new`]. Writing the two names out is the point: a pair of bare
/// numbers compiles in either order, and the two orders are two places.
#[derive(Clone, Copy, PartialEq)]
pub struct Degrees {
    /// Degrees north of the equator; negative to the south.
    pub latitude: f64,
    /// Degrees east of Greenwich; negative to the west.
    pub longitude: f64,
}

/// A point with a finite latitude from -90 to 90 and a finite longitude from -180 to 180.
///
/// Its `Debug` form holds no number. A coordinate may be where a caller stands, and a `{:?}`
/// in a log line must not write that down (ADR-0030).
#[derive(Clone, Copy, PartialEq)]
pub struct Coordinate(Degrees);

/// Why two numbers are not a point on the earth.
///
/// The text quotes the value, for the caller who sent it. The `Debug` form and
/// [`CoordinateError::rule`] do not.
#[derive(Clone, Copy, PartialEq, thiserror::Error)]
pub enum CoordinateError {
    /// The latitude is not a number from -90 to 90.
    #[error("latitude must be between -90 and 90 degrees; got {0}")]
    Latitude(f64),
    /// The longitude is not a number from -180 to 180.
    #[error("longitude must be between -180 and 180 degrees; got {0}")]
    Longitude(f64),
}

impl CoordinateError {
    /// The range the value is outside of, in words: `between -90 and 90 degrees`.
    #[must_use]
    pub const fn rule(&self) -> &'static str {
        match self {
            Self::Latitude(_) => "between -90 and 90 degrees",
            Self::Longitude(_) => "between -180 and 180 degrees",
        }
    }
}

impl Coordinate {
    /// A point, if both numbers are finite and in range.
    ///
    /// # Errors
    ///
    /// [`CoordinateError`], for the latitude first.
    pub fn new(degrees: Degrees) -> Result<Self, CoordinateError> {
        // `contains` is false for `NaN`, and no infinity is inside a range.
        if !(-90.0..=90.0).contains(&degrees.latitude) {
            return Err(CoordinateError::Latitude(degrees.latitude));
        }
        if !(-180.0..=180.0).contains(&degrees.longitude) {
            return Err(CoordinateError::Longitude(degrees.longitude));
        }
        Ok(Self(degrees))
    }

    /// Degrees north.
    #[must_use]
    pub const fn latitude(&self) -> f64 {
        self.0.latitude
    }

    /// Degrees east.
    #[must_use]
    pub const fn longitude(&self) -> f64 {
        self.0.longitude
    }
}

impl fmt::Debug for Coordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Coordinate(..)")
    }
}

impl fmt::Debug for CoordinateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Latitude(_) => "Latitude(..)",
            Self::Longitude(_) => "Longitude(..)",
        })
    }
}

impl fmt::Debug for Degrees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Degrees(..)")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn at(latitude: f64, longitude: f64) -> Result<Coordinate, CoordinateError> {
        Coordinate::new(Degrees {
            latitude,
            longitude,
        })
    }

    #[test]
    fn every_number_that_is_not_a_place_is_refused() {
        for bad in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            90.000_001,
            -90.000_001,
        ] {
            assert!(matches!(at(bad, 10.0), Err(CoordinateError::Latitude(_))));
        }
        for bad in [f64::NAN, f64::INFINITY, 180.000_001, -180.000_001] {
            assert!(matches!(at(36.0, bad), Err(CoordinateError::Longitude(_))));
        }
        for (latitude, longitude) in [(90.0, 180.0), (-90.0, -180.0), (0.0, 0.0)] {
            assert!(at(latitude, longitude).is_ok());
        }
    }

    #[test]
    fn no_debug_form_and_no_rule_holds_the_value() {
        let point = at(36.123_45, 10.987_65).expect("a place");
        assert_eq!(format!("{point:?}"), "Coordinate(..)");
        let refused = at(136.123_45, 10.0).expect_err("out of range");
        assert!(refused.to_string().contains("136.12345"));
        assert!(!refused.rule().contains("136"));
        assert_eq!(format!("{refused:?}"), "Latitude(..)");
    }
}

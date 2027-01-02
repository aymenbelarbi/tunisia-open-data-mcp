//! The point a caller asks about.

use tn_geo::{Coordinate, CoordinateError, Degrees, TUNISIA};
use tn_mcp_common::ToolFailure;

/// The point, when it is one and is in Tunisia or its waters.
///
/// A point elsewhere is refused and not answered with an empty list: nothing these tools hold is
/// there, and the usual cause is an exchanged pair (ADR-0034). The refusal quotes what the caller
/// sent, and the line of the log does not ([`tn_mcp_common::instrument`]).
///
/// # Errors
///
/// An `invalid_arguments` failure that says which number is wrong and what would do.
pub(crate) fn in_tunisia(latitude: f64, longitude: f64) -> Result<Coordinate, ToolFailure> {
    let degrees = Degrees {
        latitude,
        longitude,
    };
    let point = Coordinate::new(degrees).map_err(|wrong| {
        let (argument, value) = match wrong {
            CoordinateError::Latitude(value) => ("latitude", value),
            CoordinateError::Longitude(value) => ("longitude", value),
        };
        ToolFailure::invalid_arguments(format!(
            "`{argument}` must be {}; got {value}",
            wrong.rule()
        ))
        .suggesting(format!(
            "Give both in decimal degrees. Tunisia is inside {}.",
            TUNISIA.wording()
        ))
    })?;
    if TUNISIA.contains(point) {
        return Ok(point);
    }
    Err(if TUNISIA.holds_when_exchanged(degrees) {
        ToolFailure::invalid_arguments(
            "the two values look exchanged: the point is in Tunisia only with `latitude` and \
             `longitude` the other way round",
        )
        .suggesting("Call again with the two values exchanged, if that is the place meant.")
    } else {
        ToolFailure::invalid_arguments(format!(
            "the point is outside Tunisia, which is inside {}",
            TUNISIA.wording()
        ))
        .suggesting("This server holds nothing about places outside Tunisia.")
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn a_point_in_tunisia_is_taken_and_every_other_is_refused_with_a_way_on() {
        assert!(in_tunisia(36.8, 10.18).is_ok());
        let exchanged = in_tunisia(10.18, 36.8).expect_err("an exchanged pair");
        assert!(exchanged.message().contains("exchanged"));
        assert!(
            exchanged
                .suggestion()
                .is_some_and(|s| s.contains("exchanged"))
        );
        let paris = in_tunisia(48.85, 2.35).expect_err("a point in France");
        assert!(paris.message().contains("outside Tunisia"));
        let wrong = in_tunisia(136.8, 10.18).expect_err("no such latitude");
        assert!(
            wrong.message().contains("`latitude`"),
            "{}",
            wrong.message()
        );
        assert!(in_tunisia(f64::NAN, 10.0).is_err());
    }
}

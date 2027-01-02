//! The distance between two points.
//!
//! The shortest path along the WGS 84 ellipsoid, computed by GeographicLib's method. Its
//! result is good to about 15 nanometres, so what limits a published distance is the
//! coordinates it starts from and the rounding to [`PRECISION_KM`].

use std::sync::OnceLock;

use geographiclib_rs::{Geodesic, InverseGeodesic as _};

use crate::coordinate::Coordinate;

/// What a published distance is rounded to, in kilometres: ten metres.
pub const PRECISION_KM: f64 = 0.01;

/// The smallest radius of curvature of the ellipsoid, in metres: along the meridian at the
/// equator. A degree of any direction is never shorter than on a sphere of this radius.
pub(crate) const SMALLEST_RADIUS_M: f64 = 6_335_439.0;

/// The distance between two points in metres, along the ellipsoid.
///
/// Finite and not negative for every pair, antipodes and poles included.
#[must_use]
pub fn metres(from: Coordinate, to: Coordinate) -> f64 {
    static WGS84: OnceLock<Geodesic> = OnceLock::new();
    let metres: f64 = WGS84.get_or_init(Geodesic::wgs84).inverse(
        from.latitude(),
        from.longitude(),
        to.latitude(),
        to.longitude(),
    );
    metres.max(0.0)
}

/// Metres as published: kilometres, rounded to [`PRECISION_KM`].
#[must_use]
pub fn published_km(metres: f64) -> f64 {
    (metres / 10.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::coordinate::Degrees;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate::new(Degrees {
            latitude,
            longitude,
        })
        .expect("a place")
    }

    /// Distances GeographicLib's own test suite states for the WGS 84 ellipsoid (`testcases`
    /// and `GeodSolve59`), computed by its authors with extended precision.
    #[test]
    fn the_result_is_the_published_one_to_a_millimetre() {
        for (lat1, lon1, lat2, lon2, expected) in [
            (
                35.60777,
                -139.44815,
                -11.17491,
                -69.95921,
                8_935_244.560_408_18,
            ),
            (
                55.52454,
                106.05087,
                77.03196,
                197.18234,
                4_105_086.171_310_49,
            ),
            (
                -21.97856,
                142.59065,
                41.84138,
                98.56635,
                8_394_328.894_657_671,
            ),
            (
                -66.99028,
                112.2363,
                -12.70631,
                285.90344 - 360.0,
                11_150_344.231_208_016,
            ),
            (
                -17.42761,
                173.34268,
                -15.84784,
                5.93557,
                16_076_603.163_118_068,
            ),
            // A longitude difference a hair under half a turn: GeodSolve59 of the same suite.
            (
                5.0,
                0.000_000_000_000_01,
                10.0,
                180.0,
                18_345_191.174_332_71,
            ),
        ] {
            let (lon1, lon2) = (wrap(lon1), wrap(lon2));
            let got = metres(at(lat1, lon1), at(lat2, lon2));
            assert!((got - expected).abs() < 0.001, "{got} for {expected}");
        }
    }

    fn wrap(longitude: f64) -> f64 {
        if longitude > 180.0 {
            longitude - 360.0
        } else {
            longitude
        }
    }

    /// #712: pairs across Tunisia, from GeographicLib's own Python program. The sphere this
    /// replaced was out by 2,005 m, 820 m, 50 m and 2 m on them.
    #[test]
    fn distances_across_tunisia_are_the_geodesic() {
        for (from, to, expected) in [
            (at(37.5, 9.8), at(30.2, 9.8), 809_717.918_7),
            (at(34.0, 7.6), at(34.0, 11.7), 378_752.343_8),
            (at(36.8065, 10.1815), at(36.5815, 10.1815), 24_968.681_3),
            (at(36.8065, 10.1815), at(36.8155, 10.1815), 998.766_9),
        ] {
            let got = metres(from, to);
            assert!((got - expected).abs() < 0.001, "{got} for {expected}");
        }
    }

    #[test]
    fn hard_pairs_give_a_finite_distance() {
        let half_turn = 20_003_931.458_6;
        for (a, b, expected) in [
            (at(36.0, 10.0), at(36.0, 10.0), 0.0),
            (at(90.0, 0.0), at(-90.0, 0.0), half_turn),
            (at(90.0, -170.0), at(90.0, 12.0), 0.0),
            (at(34.0, 10.0), at(-34.0, -170.0), half_turn),
            (at(0.0, 180.0), at(0.0, -180.0), 0.0),
        ] {
            let got = metres(a, b);
            assert!(got.is_finite() && got >= 0.0);
            assert!((got - expected).abs() < 0.01, "{got} for {expected}");
        }
    }

    #[test]
    fn a_published_distance_has_two_decimals() {
        for (metres, km) in [(0.0, 0.0), (4.9, 0.0), (5.0, 0.01), (1_234.5, 1.23)] {
            assert!((published_km(metres) - km).abs() < 1e-12, "{metres}");
        }
    }
}

//! From latitude and longitude to the metres of a map, for the three projections in which the
//! publishers of this program lay out their grids.
//!
//! All three are on WGS 84, as the coordinates are, so no shift between two models of the earth
//! is involved.

use std::f64::consts::FRAC_PI_4;

use crate::coordinate::Coordinate;

/// Half the longest axis of the WGS 84 ellipsoid, in metres.
const A: f64 = 6_378_137.0;
/// Its flattening.
const F: f64 = 1.0 / 298.257_223_563;

/// A place on a flat map, in metres.
///
/// Its `Debug` form holds no number, for the reason that of [`Coordinate`] gives.
#[derive(Clone, Copy, PartialEq)]
pub struct Metres {
    /// To the east.
    pub east: f64,
    /// To the north.
    pub north: f64,
}

impl std::fmt::Debug for Metres {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Metres(..)")
    }
}

/// Web Mercator, EPSG:3857: the projection of web maps, and of the African soil grids.
///
/// The poles are infinitely far away on it. No place in Tunisia is near one.
#[must_use]
pub fn web_mercator(place: Coordinate) -> Metres {
    Metres {
        east: A * place.longitude().to_radians(),
        north: A * (FRAC_PI_4 + place.latitude().to_radians() / 2.0).tan().ln(),
    }
}

/// The cylindrical equal-area grid of EASE-Grid 2.0, EPSG:6933: the projection of the grids of
/// Digital Earth Africa.
#[must_use]
pub fn equal_area(place: Coordinate) -> Metres {
    let squared = F * (2.0 - F);
    let first = squared.sqrt();
    // True to scale at 30 degrees.
    let parallel = 30.0_f64.to_radians();
    let scale = parallel.cos() / (1.0 - squared * parallel.sin().powi(2)).sqrt();
    let sine = place.latitude().to_radians().sin();
    let authalic = (1.0 - squared)
        * (sine / (1.0 - squared * sine * sine)
            - ((1.0 - first * sine) / (1.0 + first * sine)).ln() / (2.0 * first));
    Metres {
        east: A * scale * place.longitude().to_radians(),
        north: A * authalic / (2.0 * scale),
    }
}

/// Universal Transverse Mercator on the northern half, EPSG:32601 to EPSG:32660.
///
/// All of Tunisia's land lies in zone 32. The series is Krüger's, to the fourth order in the
/// third flattening: exact to less than a millimetre inside a zone and a few degrees around it.
#[must_use]
pub fn utm_north(place: Coordinate, zone: u8) -> Metres {
    let n = F / (2.0 - F);
    let (n2, n3, n4) = (n * n, n.powi(3), n.powi(4));
    let radius = A / (1.0 + n) * (1.0 + n2 / 4.0 + n4 / 64.0);
    let series = [
        n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0 + 41.0 * n4 / 180.0,
        13.0 * n2 / 48.0 - 3.0 * n3 / 5.0 + 557.0 * n4 / 1440.0,
        61.0 * n3 / 240.0 - 103.0 * n4 / 140.0,
        49_561.0 * n4 / 161_280.0,
    ];
    let middle = f64::from(zone).mul_add(6.0, -183.0);
    let away = (place.longitude() - middle).to_radians();
    let sine = place.latitude().to_radians().sin();
    let first = (F * (2.0 - F)).sqrt();
    // The tangent of the latitude on the sphere that keeps angles.
    let conformal = (sine.atanh() - first * (first * sine).atanh()).sinh();
    let (up, across) = (
        conformal.atan2(away.cos()),
        (away.sin() / conformal.hypot(away.cos())).asinh(),
    );
    let (mut northing, mut easting) = (up, across);
    let mut order = 0.0;
    for factor in series {
        order += 2.0;
        northing += factor * (order * up).sin() * (order * across).cosh();
        easting += factor * (order * up).cos() * (order * across).sinh();
    }
    Metres {
        east: 0.9996_f64.mul_add(radius * easting, 500_000.0),
        north: 0.9996 * radius * northing,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use crate::coordinate::Degrees;

    /// What PROJ 9 gives for five places in and around Tunisia, asked through pyproj 3.8.0 on
    /// 2027-01-02. Latitude, longitude, then east and north on each map.
    #[allow(clippy::type_complexity)]
    const PROJ: &[(f64, f64, [(f64, f64); 3])] = &[
        (
            36.806,
            10.181,
            [
                (1_133_343.735_8, 4_412_100.076_5),
                (982_326.819_2, 4_386_152.588_2),
                (605_349.220_3, 4_074_002.204_1),
            ],
        ),
        (
            30.25,
            9.55,
            [
                (1_063_101.137_1, 3_535_725.659_8),
                (921_443.976_4, 3_686_468.142_9),
                (552_913.165_6, 3_346_615.848_7),
            ],
        ),
        (
            33.5,
            11.1,
            [
                (1_235_646.347_8, 3_961_860.217_4),
                (1_070_997.710_8, 4_039_829.283_8),
                (695_076.489_5, 3_708_692.908_3),
            ],
        ),
        (
            36.95,
            8.76,
            [
                (975_158.739_3, 4_432_139.721_7),
                (845_219.815_0, 4_400_918.580_7),
                (478_631.752_1, 4_089_352.633_6),
            ],
        ),
        (
            37.35,
            11.6,
            [
                (1_291_306.093_2, 4_488_005.209_2),
                (1_119_240.850_9, 4_441_791.113_8),
                (730_294.165_2, 4_136_871.441_5),
            ],
        ),
    ];

    #[test]
    fn each_projection_agrees_with_proj_to_a_millimetre() {
        for (latitude, longitude, expected) in PROJ {
            let place = Coordinate::new(Degrees {
                latitude: *latitude,
                longitude: *longitude,
            })
            .expect("a place");
            let ours = [web_mercator(place), equal_area(place), utm_north(place, 32)];
            for (ours, (east, north)) in ours.into_iter().zip(expected) {
                assert!(
                    (ours.east - east).abs() < 0.001 && (ours.north - north).abs() < 0.001,
                    "{latitude} {longitude}: {} {} and {east} {north}",
                    ours.east,
                    ours.north
                );
            }
        }
    }

    #[test]
    fn a_place_on_a_map_is_not_written_into_a_log() {
        let place = Coordinate::new(Degrees {
            latitude: 36.8,
            longitude: 10.2,
        })
        .expect("a place");
        assert_eq!(format!("{:?}", utm_north(place, 32)), "Metres(..)");
    }
}

//! What holds for every input, checked on inputs drawn with a fixed seed.
//!
//! Each fast method is compared with one that is slow and simple enough to read: a radius
//! search with a look at every point, the point-in-area test with a count of turns around the
//! point. The seed is in the source, so a failure is the same failure on every machine.
#![allow(clippy::expect_used, clippy::indexing_slicing)]

use tn_geo::containing::{Relation, areas};
use tn_geo::distance::metres;
use tn_geo::nearby::within;
use tn_geo::{Area, Coordinate, Corner, Degrees, Position, TUNISIA};

/// A generator with no dependency: `SplitMix64`, as published by Steele, Lea and Flood.
struct Draw(u64);

impl Draw {
    const fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from `low` up to `high`.
    #[allow(clippy::cast_precision_loss)]
    fn between(&mut self, low: f64, high: f64) -> f64 {
        let unit = (self.bits() >> 11) as f64 / (1_u64 << 53) as f64;
        unit.mul_add(high - low, low)
    }

    fn on_earth(&mut self) -> Coordinate {
        at(self.between(-90.0, 90.0), self.between(-180.0, 180.0))
    }

    fn in_tunisia(&mut self) -> Coordinate {
        let ((south, north), (west, east)) = (TUNISIA.latitudes(), TUNISIA.longitudes());
        at(self.between(south, north), self.between(west, east))
    }
}

fn at(latitude: f64, longitude: f64) -> Coordinate {
    Coordinate::new(Degrees {
        latitude,
        longitude,
    })
    .expect("a place")
}

#[test]
fn a_distance_is_finite_symmetric_and_zero_for_one_point() {
    let mut draw = Draw(20_270_101);
    for _ in 0..50_000 {
        let (a, b) = (draw.on_earth(), draw.on_earth());
        let there = metres(a, b);
        assert!(there.is_finite() && there >= 0.0);
        // No two points are farther apart than half a meridian.
        assert!(there <= 20_003_932.0, "{there}");
        assert!((there - metres(b, a)).abs() < 1e-6);
        assert!(metres(a, a).abs() < 1e-9);
    }
}

/// The search looks only at a window of degrees. Here every point is looked at, for centres in
/// Tunisia, near the poles and on the date line, and both must find the same points.
#[test]
fn a_radius_search_finds_what_a_look_at_every_point_finds() {
    let mut draw = Draw(7);
    let mut compared = 0_usize;
    let mut found_in_all = 0_usize;
    for round in 0..60 {
        let (centre, points): (Coordinate, Vec<Coordinate>) = match round % 3 {
            0 => (
                draw.in_tunisia(),
                (0..2_000).map(|_| draw.in_tunisia()).collect(),
            ),
            1 => (
                at(draw.between(80.0, 90.0), draw.between(-180.0, 180.0)),
                (0..2_000)
                    .map(|_| at(draw.between(75.0, 90.0), draw.between(-180.0, 180.0)))
                    .collect(),
            ),
            _ => (
                at(draw.between(-60.0, 60.0), 180.0),
                (0..2_000)
                    .map(|_| {
                        let east = draw.between(170.0, 190.0);
                        let longitude = if east > 180.0 { east - 360.0 } else { east };
                        at(draw.between(-60.0, 60.0), longitude)
                    })
                    .collect(),
            ),
        };
        let radius_km = draw.between(0.0, 900.0);
        let mut expected: Vec<usize> = points
            .iter()
            .enumerate()
            .filter(|(_, p)| metres(centre, **p) <= radius_km * 1_000.0)
            .map(|(i, _)| i)
            .collect();
        let found = within(
            centre,
            radius_km,
            points.iter().copied().enumerate(),
            |item| item.1,
            |item| item.0,
        );
        for pair in found.windows(2) {
            if let [a, b] = pair {
                let order = a.distance_km.total_cmp(&b.distance_km);
                assert!(order.then(a.item.0.cmp(&b.item.0)).is_lt());
            }
        }
        let mut got: Vec<usize> = found.iter().map(|near| near.item.0).collect();
        got.sort_unstable();
        expected.sort_unstable();
        assert_eq!(got, expected, "radius {radius_km} km, round {round}");
        compared += points.len();
        found_in_all += got.len();
    }
    assert!(compared >= 100_000);
    assert!(
        found_in_all > 10_000,
        "the search was asked about empty places"
    );
}

#[test]
fn a_radius_that_is_not_one_finds_nothing() {
    let here = at(36.8, 10.2);
    for radius in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(within(here, radius, [here], |p| *p, |_| 0).is_empty());
    }
    assert_eq!(within(here, 0.0, [here], |p| *p, |_| 0).len(), 1);
}

/// A star around a centre: its corners are at growing angles, so no two sides cross.
fn star(draw: &mut Draw, centre: Coordinate, largest: f64) -> Vec<Corner> {
    let corners = 3 + usize::try_from(draw.bits() % 40).expect("below 40");
    let mut ring: Vec<Corner> = (0..corners)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let angle = std::f64::consts::TAU * i as f64 / corners as f64;
            let reach = draw.between(largest * 0.2, largest);
            Corner::nearest(at(
                reach.mul_add(angle.sin(), centre.latitude()),
                reach.mul_add(angle.cos(), centre.longitude()),
            ))
        })
        .collect();
    if let Some(&first) = ring.first() {
        ring.push(first);
    }
    ring
}

/// The reference: how many times a ring turns around a point, in wider integers and with no
/// bounding box. `None` is "on the ring".
fn turns(ring: &[Corner], p: Corner) -> Option<i32> {
    let mut turns = 0;
    for side in ring.windows(2) {
        let [a, b] = side else { continue };
        let (ax, ay) = (i128::from(a.longitude), i128::from(a.latitude));
        let (bx, by) = (i128::from(b.longitude), i128::from(b.latitude));
        let (px, py) = (i128::from(p.longitude), i128::from(p.latitude));
        let cross = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        let dot = (px - ax) * (px - bx) + (py - ay) * (py - by);
        if cross == 0 && dot <= 0 {
            return None;
        }
        if ay <= py && by > py && cross > 0 {
            turns += 1;
        }
        if ay > py && by <= py && cross < 0 {
            turns -= 1;
        }
    }
    Some(turns)
}

#[test]
fn the_area_test_agrees_with_a_count_of_turns() {
    let mut draw = Draw(97);
    let mut seen = [0_usize; 3];
    for _ in 0..300 {
        let centre = at(draw.between(31.0, 36.0), draw.between(8.0, 11.0));
        // A hole as far out as the outline can come in would cross it, so it stays inside.
        let rings = [star(&mut draw, centre, 1.0), star(&mut draw, centre, 0.15)];
        let area = Area::new(rings.iter().map(|ring| ring.iter().copied())).expect("an area");
        for i in 0..400 {
            // Every fourth point is a corner or beside one, where a mistake would be.
            let point = if i % 4 == 0 {
                let ring = &rings[i % 8 / 4];
                let corner = ring[i % ring.len()];
                let nudge = i32::try_from(draw.bits() % 3).expect("below 3") - 1;
                at(
                    f64::from(corner.latitude + nudge) / 1e6,
                    f64::from(corner.longitude) / 1e6,
                )
            } else {
                at(
                    draw.between(-1.1, 1.1) + centre.latitude(),
                    draw.between(-1.1, 1.1) + centre.longitude(),
                )
            };
            let p = Corner::nearest(point);
            let expected = match (turns(&rings[0], p), turns(&rings[1], p)) {
                (None, _) | (_, None) => Position::Border,
                (Some(outline), Some(hole)) if outline != 0 && hole == 0 => Position::Inside,
                _ => Position::Outside,
            };
            assert_eq!(area.position_of(point), expected);
            seen[match expected {
                Position::Inside => 0,
                Position::Border => 1,
                Position::Outside => 2,
            }] += 1;
        }
    }
    assert!(seen.iter().sum::<usize>() >= 100_000);
    assert!(seen.iter().all(|n| *n > 5_000), "{seen:?}");
}

/// The recorded outlines, asked about 100,000 places: each is in the delegations around which a
/// count of turns finds it, and in no more than one.
#[test]
fn the_recorded_outlines_answer_as_a_count_of_turns_does() {
    let areas = areas().expect("the file reads");
    let outlines: Vec<(&str, [i32; 4], &tn_geo::Area)> = areas
        .units()
        .map(|(division, area)| {
            let corners = || area.rings().iter().flatten();
            let latitudes = || corners().map(|c| c.latitude);
            let longitudes = || corners().map(|c| c.longitude);
            let edges = [
                latitudes().min(),
                latitudes().max(),
                longitudes().min(),
                longitudes().max(),
            ]
            .map(|edge| edge.expect("an area has corners"));
            (division.code, edges, area)
        })
        .collect();

    let mut draw = Draw(20_270_102);
    let mut held = 0_usize;
    for round in 0..100_000 {
        let point = at(draw.between(30.2, 37.6), draw.between(7.5, 11.6));
        let p = Corner::nearest(point);
        let expected: Vec<&str> = outlines
            .iter()
            .filter(|(_, [south, north, west, east], _)| {
                (*south..=*north).contains(&p.latitude) && (*west..=*east).contains(&p.longitude)
            })
            .filter(|(_, _, area)| {
                let around: Vec<Option<i32>> =
                    area.rings().iter().map(|ring| turns(ring, p)).collect();
                let holding = around.iter().filter(|n| n.is_some_and(|n| n != 0)).count();
                around.contains(&None) || holding % 2 == 1
            })
            .map(|(code, ..)| *code)
            .collect();
        let got: Vec<&str> = outlines
            .iter()
            .filter(|(.., area)| area.position_of(point) != Position::Outside)
            .map(|(code, ..)| *code)
            .collect();
        assert_eq!(got, expected, "{p:?}");
        assert!(got.len() <= 1, "two delegations hold {p:?}");
        held += got.len();
        // The answer measures distances too, which is slow in a test build.
        if round % 50 == 0 {
            let found = areas.containing(point);
            let inside: Vec<&str> = found
                .delegations
                .iter()
                .filter(|m| m.relation != Relation::Beside)
                .map(|m| m.division.code)
                .collect();
            assert_eq!(inside, expected, "{p:?}");
        }
    }
    assert!(held > 45_000, "{held} of the places are in Tunisia");
}

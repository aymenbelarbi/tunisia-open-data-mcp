//! An area on the map, and whether a point is in it.
//!
//! Corners are whole microdegrees (about 11 centimetres), so the test "which side of this line
//! is the point on" is integer arithmetic and exact: there is no tolerance to choose, and two
//! areas that share a border agree on where it runs.
//!
//! A test reads every corner of the area once, after a check of its bounding box. With the
//! limits below the largest area takes well under a millisecond (`docs/04-ops-reference/PERFORMANCE.md`).

use crate::coordinate::{Coordinate, Degrees};
use crate::distance::metres;
use crate::nearby::Window;

/// The most corners one area may have.
pub const MAX_CORNERS: usize = 250_000;

/// The most rings one area may have: outlines of its parts and of its holes together.
pub const MAX_RINGS: usize = 1_000;

/// Microdegrees in a degree.
const MICRO: f64 = 1_000_000.0;

/// A corner of an area, in microdegrees.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Corner {
    /// Microdegrees north.
    pub latitude: i32,
    /// Microdegrees east.
    pub longitude: i32,
}

impl Corner {
    /// The corner nearest to `point`.
    #[must_use]
    pub fn nearest(point: Coordinate) -> Self {
        Self {
            latitude: micro(point.latitude()),
            longitude: micro(point.longitude()),
        }
    }

    /// The corner as a point. `None` for one that is not on the earth, which no [`Area`] has.
    #[must_use]
    pub fn point(self) -> Option<Coordinate> {
        Coordinate::new(Degrees {
            latitude: f64::from(self.latitude) / MICRO,
            longitude: f64::from(self.longitude) / MICRO,
        })
        .ok()
    }

    fn is_on_earth(self) -> bool {
        self.latitude.unsigned_abs() <= 90_000_000 && self.longitude.unsigned_abs() <= 180_000_000
    }
}

/// Degrees to microdegrees. A [`Coordinate`] is at most 180 degrees, which fits with room.
#[allow(clippy::cast_possible_truncation)]
fn micro(degrees: f64) -> i32 {
    (degrees * MICRO).round() as i32
}

/// Why a list of corners is not an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AreaError {
    /// There is no ring.
    #[error("an area needs at least one ring")]
    Empty,
    /// A ring encloses nothing: fewer than three different corners, or all on one line.
    #[error("ring {ring} encloses no surface")]
    Degenerate {
        /// Its position, counted from 0.
        ring: usize,
    },
    /// The first corner of a ring is not its last.
    #[error("ring {ring} is not closed")]
    Open {
        /// Its position, counted from 0.
        ring: usize,
    },
    /// A corner is not on the earth.
    #[error("ring {ring} has a corner outside latitude -90 to 90 and longitude -180 to 180")]
    OffTheEarth {
        /// Its position, counted from 0.
        ring: usize,
    },
    /// More than [`MAX_RINGS`] rings.
    #[error("an area may have at most {MAX_RINGS} rings")]
    TooManyRings,
    /// More than [`MAX_CORNERS`] corners.
    #[error("an area may have at most {MAX_CORNERS} corners")]
    TooManyCorners,
}

/// Whether a ring encloses anything: it needs a corner off the line through its first corner and
/// another. A publisher's drawing can hold slivers that do not, a few centimetres wide.
#[must_use]
pub fn encloses_a_surface(ring: &[Corner]) -> bool {
    let Some(&first) = ring.first() else {
        return false;
    };
    ring.iter()
        .find(|corner| **corner != first)
        .is_some_and(|second| ring.iter().any(|corner| turn(first, *second, *corner) != 0))
}

/// Where a point is, seen from an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// Inside, and not on its border.
    Inside,
    /// On its border: on a line between two corners, or on a corner.
    Border,
    /// Outside, which includes the inside of a hole.
    Outside,
}

/// An area: one or more outlines, with the holes in them.
///
/// The rings are counted the even-odd way. A point inside one ring is in the area, a point
/// inside that ring and a hole in it is not, and an island in the hole is again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    rings: Vec<Vec<Corner>>,
    south_west: Corner,
    north_east: Corner,
}

impl Area {
    /// An area from its rings. Each ring ends on the corner it starts with.
    ///
    /// Corners are read one at a time and the limits are checked before each is stored, so a
    /// list that is too long costs no more memory than one that is not.
    ///
    /// # Errors
    ///
    /// [`AreaError`], for the first ring that is not one.
    pub fn new<R>(rings: impl IntoIterator<Item = R>) -> Result<Self, AreaError>
    where
        R: IntoIterator<Item = Corner>,
    {
        let mut kept: Vec<Vec<Corner>> = Vec::new();
        let mut corners = 0_usize;
        let mut south_west = Corner {
            latitude: i32::MAX,
            longitude: i32::MAX,
        };
        let mut north_east = Corner {
            latitude: i32::MIN,
            longitude: i32::MIN,
        };
        for (ring, source) in rings.into_iter().enumerate() {
            if ring >= MAX_RINGS {
                return Err(AreaError::TooManyRings);
            }
            let mut line: Vec<Corner> = Vec::new();
            for corner in source {
                corners += 1;
                if corners > MAX_CORNERS {
                    return Err(AreaError::TooManyCorners);
                }
                if !corner.is_on_earth() {
                    return Err(AreaError::OffTheEarth { ring });
                }
                south_west.latitude = south_west.latitude.min(corner.latitude);
                south_west.longitude = south_west.longitude.min(corner.longitude);
                north_east.latitude = north_east.latitude.max(corner.latitude);
                north_east.longitude = north_east.longitude.max(corner.longitude);
                line.push(corner);
            }
            let Some(&first) = line.first() else {
                return Err(AreaError::Degenerate { ring });
            };
            if line.last() != Some(&first) {
                return Err(AreaError::Open { ring });
            }
            if !encloses_a_surface(&line) {
                return Err(AreaError::Degenerate { ring });
            }
            kept.push(line);
        }
        if kept.is_empty() {
            return Err(AreaError::Empty);
        }
        Ok(Self {
            rings: kept,
            south_west,
            north_east,
        })
    }

    /// How many corners the area has, the closing one of each ring included.
    #[must_use]
    pub fn corners(&self) -> usize {
        self.rings.iter().map(Vec::len).sum()
    }

    /// Its rings, each closed by a repeat of its first corner.
    #[must_use]
    pub fn rings(&self) -> &[Vec<Corner>] {
        &self.rings
    }

    /// The south-western and the north-eastern corner of the box around it.
    #[must_use]
    pub const fn bounds(&self) -> (Corner, Corner) {
        (self.south_west, self.north_east)
    }

    /// Where `point` is. The point is taken to the nearest microdegree.
    #[must_use]
    pub fn position_of(&self, point: Coordinate) -> Position {
        let p = Corner::nearest(point);
        let in_box = (self.south_west.latitude..=self.north_east.latitude).contains(&p.latitude)
            && (self.south_west.longitude..=self.north_east.longitude).contains(&p.longitude);
        if !in_box {
            return Position::Outside;
        }
        let mut inside = false;
        for (a, b) in self.sides() {
            let side = turn(a, b, p);
            if side == 0 && is_between(a, b, p) {
                return Position::Border;
            }
            // A ray from the point to the east crosses the side a-b when the side passes the
            // point's latitude and the point is on its western side. The half-open comparison
            // counts a corner once.
            if (a.latitude > p.latitude) != (b.latitude > p.latitude)
                && (side > 0) == (b.latitude > a.latitude)
            {
                inside = !inside;
            }
        }
        if inside {
            Position::Inside
        } else {
            Position::Outside
        }
    }

    /// Whether the area can be within `metres` of `point`: a comparison of boxes, so a quick
    /// "no" is certain and a "yes" is not. An area does not cross the date line.
    #[must_use]
    pub fn may_be_within(&self, point: Coordinate, metres: f64) -> bool {
        let [south, north, west, east] = Window::around(point, metres).edges();
        let degrees = |micro: i32| f64::from(micro) / MICRO;
        degrees(self.south_west.latitude) <= north
            && degrees(self.north_east.latitude) >= south
            && degrees(self.south_west.longitude) <= east
            && degrees(self.north_east.longitude) >= west
    }

    /// Metres from `point` to the nearest place on the area's border, from either side of it.
    ///
    /// The nearest place is found on a flat map around the point and its distance is measured
    /// along the ellipsoid. At the distances this is used for, tens of kilometres, the flat map
    /// picks the right place to within a few metres.
    #[must_use]
    pub fn metres_to_border(&self, point: Coordinate) -> f64 {
        metres_to_lines(point, self.sides())
    }

    /// The lines between neighbouring corners, ring by ring.
    fn sides(&self) -> impl Iterator<Item = (Corner, Corner)> + '_ {
        self.rings
            .iter()
            .flat_map(|ring| ring.iter().copied().zip(ring.iter().copied().skip(1)))
    }
}

/// Metres from `point` to the nearest place on any of `lines`, each from a corner to another.
/// Infinite when there is none.
pub(crate) fn metres_to_lines(
    point: Coordinate,
    lines: impl Iterator<Item = (Corner, Corner)>,
) -> f64 {
    let squeeze = point.latitude().to_radians().cos();
    let (x, y) = (point.longitude() * squeeze, point.latitude());
    let flat = |c: Corner| {
        (
            f64::from(c.longitude) / MICRO * squeeze,
            f64::from(c.latitude) / MICRO,
        )
    };
    let mut nearest: Option<(f64, (f64, f64))> = None;
    for (a, b) in lines {
        let ((ax, ay), (bx, by)) = (flat(a), flat(b));
        let (dx, dy) = (bx - ax, by - ay);
        let length = dx.mul_add(dx, dy * dy);
        let along = if length > 0.0 {
            ((x - ax).mul_add(dx, (y - ay) * dy) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (px, py) = (along.mul_add(dx, ax), along.mul_add(dy, ay));
        let squared = (px - x).mul_add(px - x, (py - y) * (py - y));
        if nearest.is_none_or(|(least, _)| squared < least) {
            nearest = Some((squared, (px, py)));
        }
    }
    let Some((_, (px, py))) = nearest else {
        return f64::INFINITY;
    };
    let longitude = if squeeze > 0.0 { px / squeeze } else { 0.0 };
    Coordinate::new(Degrees {
        latitude: py.clamp(-90.0, 90.0),
        longitude: longitude.clamp(-180.0, 180.0),
    })
    .map_or(f64::INFINITY, |place| metres(point, place))
}

/// On which side of the line from `a` to `b` is `p`: positive to the left (north up, east to
/// the right), negative to the right, zero on the line.
///
/// Exact: a difference of two corners on the earth is below 2^29, so the sum of two products is
/// below 2^59 and fits an `i64`.
fn turn(a: Corner, b: Corner, p: Corner) -> i64 {
    let (ax, ay) = (i64::from(a.longitude), i64::from(a.latitude));
    let (bx, by) = (i64::from(b.longitude), i64::from(b.latitude));
    let (px, py) = (i64::from(p.longitude), i64::from(p.latitude));
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

/// Whether `p`, known to be on the line through `a` and `b`, is between them or on one.
fn is_between(a: Corner, b: Corner, p: Corner) -> bool {
    (a.latitude.min(b.latitude)..=a.latitude.max(b.latitude)).contains(&p.latitude)
        && (a.longitude.min(b.longitude)..=a.longitude.max(b.longitude)).contains(&p.longitude)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    /// Degrees as text, so that a test reads as a map.
    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate::new(Degrees {
            latitude,
            longitude,
        })
        .expect("a place")
    }

    fn ring(corners: &[(f64, f64)]) -> Vec<Corner> {
        corners
            .iter()
            .map(|&(latitude, longitude)| Corner::nearest(at(latitude, longitude)))
            .collect()
    }

    fn square(south: f64, west: f64, size: f64) -> Vec<Corner> {
        ring(&[
            (south, west),
            (south, west + size),
            (south + size, west + size),
            (south + size, west),
            (south, west),
        ])
    }

    #[test]
    fn inside_outside_hole_corner_and_side() {
        let area = Area::new([square(34.0, 9.0, 3.0), square(35.0, 10.0, 1.0)]).expect("an area");
        for (point, expected) in [
            (at(34.5, 9.5), Position::Inside),
            (at(33.9, 9.5), Position::Outside),
            (at(50.0, 9.5), Position::Outside),
            // In the hole, and on its border.
            (at(35.5, 10.5), Position::Outside),
            (at(35.5, 10.0), Position::Border),
            // A corner of the outline, and a side.
            (at(34.0, 9.0), Position::Border),
            (at(35.2, 12.0), Position::Border),
            // Level with a corner of the hole: a corner is counted once.
            (at(35.0, 9.5), Position::Inside),
            (at(36.0, 9.5), Position::Inside),
        ] {
            assert_eq!(area.position_of(point), expected, "{point:?}");
        }
        assert_eq!(area.corners(), 10);
    }

    #[test]
    fn a_point_on_a_shared_border_is_on_the_border_of_both() {
        let west = Area::new([square(35.0, 9.0, 1.0)]).expect("an area");
        let east = Area::new([square(35.0, 10.0, 1.0)]).expect("an area");
        for latitude in [35.0, 35.123_456, 35.5, 36.0] {
            let point = at(latitude, 10.0);
            assert_eq!(west.position_of(point), Position::Border);
            assert_eq!(east.position_of(point), Position::Border);
        }
    }

    #[test]
    fn a_list_that_is_not_an_area_is_refused() {
        let line = ring(&[(35.0, 9.0), (35.0, 10.0), (35.0, 9.0)]);
        let open = ring(&[(35.0, 9.0), (35.0, 10.0), (36.0, 10.0)]);
        let far = vec![
            Corner {
                latitude: 91_000_000,
                longitude: 0,
            };
            4
        ];
        for (rings, expected) in [
            (vec![], AreaError::Empty),
            (vec![vec![]], AreaError::Degenerate { ring: 0 }),
            (vec![line], AreaError::Degenerate { ring: 0 }),
            (
                vec![square(35.0, 9.0, 1.0), open],
                AreaError::Open { ring: 1 },
            ),
            (vec![far], AreaError::OffTheEarth { ring: 0 }),
        ] {
            assert_eq!(Area::new(rings), Err(expected));
        }
    }

    #[test]
    fn the_limits_stop_an_endless_list() {
        let here = Corner {
            latitude: 35_000_000,
            longitude: 9_000_000,
        };
        assert_eq!(
            Area::new([std::iter::repeat(here)]),
            Err(AreaError::TooManyCorners)
        );
        assert_eq!(
            Area::new(std::iter::repeat_with(|| square(35.0, 9.0, 1.0))),
            Err(AreaError::TooManyRings)
        );
    }

    #[test]
    fn the_distance_to_the_border_is_measured_from_both_sides() {
        let area = Area::new([square(35.0, 9.0, 1.0)]).expect("an area");
        // A minute of latitude near 35 north is 1,849 metres.
        for (point, expected) in [
            (at(35.0 + 1.0 / 60.0, 9.5), 1_849.0),
            (at(35.0 - 1.0 / 60.0, 9.5), 1_849.0),
            (at(35.5, 9.0), 0.0),
        ] {
            let got = area.metres_to_border(point);
            assert!((got - expected).abs() < 1.0, "{got} for {expected}");
        }
    }
}

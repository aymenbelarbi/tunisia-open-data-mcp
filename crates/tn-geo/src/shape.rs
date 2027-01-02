//! What a publisher draws for one thing: a point, lines or an area.
//!
//! A tool never returns the drawing. It returns one place for the thing, how far the thing is from
//! the point that was asked about, and whether the point is in it (#749).

use crate::area::{Area, Corner, Position, metres_to_lines};
use crate::coordinate::Coordinate;
use crate::distance::metres;
use crate::nearby::Window;

/// The drawing of one thing.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A point, as published.
    Point(Coordinate),
    /// One or more lines, each through its corners in order.
    Lines(Vec<Vec<Corner>>),
    /// An area.
    Area(Area),
}

impl Shape {
    /// Lines from their corners. `None` when no line has two corners.
    #[must_use]
    pub fn lines(lines: Vec<Vec<Corner>>) -> Option<Self> {
        lines
            .iter()
            .any(|line| line.len() > 1)
            .then_some(Self::Lines(lines))
    }

    /// One place that stands for it: the point itself, a corner half way along the longest line,
    /// or a place inside the area.
    ///
    /// `None` only for a drawing that [`Self::lines`] and [`Area::new`] do not make.
    #[must_use]
    pub fn place(&self) -> Option<Coordinate> {
        match self {
            Self::Point(point) => Some(*point),
            Self::Lines(lines) => {
                let longest = lines.iter().max_by_key(|line| line.len())?;
                longest.get(longest.len() / 2)?.point()
            }
            Self::Area(area) => inside(area),
        }
    }

    /// Whether the place of [`Self::place`] is the publisher's own point.
    #[must_use]
    pub const fn is_a_point(&self) -> bool {
        matches!(self, Self::Point(_))
    }

    /// Whether `point` is in the area or on its border. Never for a point or a line.
    #[must_use]
    pub fn holds(&self, point: Coordinate) -> bool {
        matches!(self, Self::Area(area) if area.position_of(point) != Position::Outside)
    }

    /// Metres from `point` to the nearest place on it: 0 in an area.
    #[must_use]
    pub fn metres_from(&self, point: Coordinate) -> f64 {
        match self {
            Self::Point(at) => metres(point, *at),
            Self::Lines(lines) => metres_to_lines(point, lines.iter().flat_map(|l| sides(l))),
            Self::Area(_) if self.holds(point) => 0.0,
            Self::Area(area) => area.metres_to_border(point),
        }
    }

    /// Metres from `point` when they are at most `metres`: the long computation is done only for
    /// what a rectangle around the point can hold.
    #[must_use]
    pub fn metres_within(&self, point: Coordinate, metres: f64) -> Option<f64> {
        let possible = match self {
            Self::Point(at) => Window::around(point, metres).may_hold(*at),
            Self::Lines(_) => true,
            Self::Area(area) => area.may_be_within(point, metres),
        };
        possible
            .then(|| self.metres_from(point))
            .filter(|distance| *distance <= metres)
    }
}

fn sides(line: &[Corner]) -> impl Iterator<Item = (Corner, Corner)> + '_ {
    line.iter().copied().zip(line.iter().copied().skip(1))
}

/// A place inside `area`: the middle of the widest stretch of the area along one parallel, which
/// is the middle parallel of its box, or one beside it where the middle one only touches a corner.
fn inside(area: &Area) -> Option<Coordinate> {
    let (south_west, north_east) = area.bounds();
    let (south, north) = (
        i64::from(south_west.latitude),
        i64::from(north_east.latitude),
    );
    let mut widest: Option<(i64, Corner)> = None;
    // The middle parallel first, then those beside it, in eighths of the height.
    for eighth in [4, 3, 5, 2, 6, 1, 7] {
        let latitude = i32::try_from(south + (north - south) * eighth / 8).ok()?;
        let mut crossings: Vec<i64> = area
            .rings()
            .iter()
            .flat_map(|ring| sides(ring))
            .filter(|(a, b)| (a.latitude > latitude) != (b.latitude > latitude))
            .map(|(a, b)| {
                let (ay, by) = (i64::from(a.latitude), i64::from(b.latitude));
                let (ax, bx) = (i64::from(a.longitude), i64::from(b.longitude));
                ax + (bx - ax) * (i64::from(latitude) - ay) / (by - ay)
            })
            .collect();
        crossings.sort_unstable();
        // Along a parallel the area is between the first crossing and the second, and so on.
        for stretch in crossings.chunks_exact(2) {
            let &[west, east] = stretch else { continue };
            let middle = Corner {
                latitude,
                longitude: i32::try_from(west.midpoint(east)).ok()?,
            };
            let width = east - west;
            if widest.is_none_or(|(most, _)| width > most)
                && middle
                    .point()
                    .is_some_and(|p| area.position_of(p) != Position::Outside)
            {
                widest = Some((width, middle));
            }
        }
        if widest.is_some() {
            break;
        }
    }
    widest.and_then(|(_, place)| place.point())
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

    fn line(corners: &[(f64, f64)]) -> Vec<Corner> {
        corners
            .iter()
            .map(|&(latitude, longitude)| Corner::nearest(at(latitude, longitude)))
            .collect()
    }

    #[test]
    fn a_point_is_its_own_place_and_holds_nothing() {
        let point = Shape::Point(at(36.0, 10.0));
        assert_eq!(point.place(), Some(at(36.0, 10.0)));
        assert!(point.is_a_point());
        assert!(!point.holds(at(36.0, 10.0)));
        assert!(point.metres_within(at(36.0, 10.01), 1_000.0).is_some());
        assert_eq!(point.metres_within(at(36.0, 10.02), 1_000.0), None);
    }

    /// A horseshoe open to the east: the middle of its box is in the gap.
    #[test]
    fn the_place_of_a_hollow_area_is_in_it_and_not_in_the_gap() {
        let horseshoe = Area::new([line(&[
            (35.0, 9.0),
            (35.0, 10.0),
            (35.2, 10.0),
            (35.2, 9.2),
            (35.8, 9.2),
            (35.8, 10.0),
            (36.0, 10.0),
            (36.0, 9.0),
            (35.0, 9.0),
        ])])
        .expect("an area");
        assert_eq!(horseshoe.position_of(at(35.5, 9.5)), Position::Outside);
        let shape = Shape::Area(horseshoe);
        let place = shape.place().expect("a place");
        assert!(shape.holds(place), "{place:?}");
        assert!(!shape.is_a_point());
        assert!(shape.metres_from(place).abs() < f64::EPSILON);
    }

    #[test]
    fn the_distance_to_an_area_is_to_its_border_and_zero_inside() {
        let square = Shape::Area(
            Area::new([line(&[
                (35.0, 9.0),
                (35.0, 10.0),
                (36.0, 10.0),
                (36.0, 9.0),
                (35.0, 9.0),
            ])])
            .expect("an area"),
        );
        assert!(square.holds(at(35.5, 9.5)));
        assert!(square.metres_from(at(35.5, 9.5)).abs() < f64::EPSILON);
        let beside = square.metres_from(at(35.5, 10.1));
        assert!((9_000.0..9_200.0).contains(&beside), "{beside}");
        assert_eq!(square.metres_within(at(35.5, 10.1), 5_000.0), None);
    }

    #[test]
    fn the_distance_to_a_line_is_to_the_nearest_place_on_it_and_not_to_a_corner() {
        let road = Shape::lines(vec![line(&[(35.0, 9.0), (35.0, 11.0)])]).expect("a line");
        let distance = road.metres_from(at(35.1, 10.0));
        assert!((11_000.0..11_200.0).contains(&distance), "{distance}");
        assert!(!road.holds(at(35.0, 10.0)));
        assert!(road.place().is_some());
        assert_eq!(Shape::lines(vec![line(&[(35.0, 9.0)])]), None);
        assert_eq!(Shape::lines(Vec::new()), None);
    }
}

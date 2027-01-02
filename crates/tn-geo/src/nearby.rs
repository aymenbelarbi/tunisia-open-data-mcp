//! The items within a distance of a point, nearest first.

use crate::coordinate::Coordinate;
use crate::distance::{SMALLEST_RADIUS_M, metres, published_km};

/// The largest radius a tool searches, in kilometres: longer than Tunisia from end to end.
///
/// A wider search is a listing of the country, which the tools offer without a point.
pub const MAX_RADIUS_KM: f64 = 1_000.0;

/// An item and how far it is from the point that was asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near<T> {
    /// The item.
    pub item: T,
    /// Kilometres along the ellipsoid, rounded as published.
    pub distance_km: f64,
}

/// A rectangle in degrees that holds every point within a radius, so that the exact distance is
/// computed for few of them.
///
/// It may hold points outside the radius. It never leaves one out: a degree is measured with
/// the smallest radius of curvature, and the parallel nearest the pole that the circle reaches.
#[derive(Clone, Copy)]
pub(crate) struct Window {
    latitude: f64,
    longitude: f64,
    latitude_span: f64,
    longitude_span: f64,
}

impl Window {
    /// Added to each span for the rounding of the trigonometry: about ten centimetres.
    const SLACK: f64 = 1e-6;

    pub(crate) fn around(centre: Coordinate, radius_m: f64) -> Self {
        let angle = radius_m / SMALLEST_RADIUS_M;
        let latitude_span = angle.to_degrees() + Self::SLACK;
        let farthest = centre.latitude().abs() + latitude_span;
        let longitude_span = if farthest >= 90.0 {
            // The circle reaches a pole, where every longitude meets.
            180.0
        } else {
            (angle / farthest.to_radians().cos()).to_degrees() + Self::SLACK
        };
        Self {
            latitude: centre.latitude(),
            longitude: centre.longitude(),
            latitude_span,
            longitude_span,
        }
    }

    /// The corners of the rectangle as latitudes and longitudes in degrees: south, north, west,
    /// east. They can lie past a pole or the date line.
    pub(crate) fn edges(&self) -> [f64; 4] {
        [
            self.latitude - self.latitude_span,
            self.latitude + self.latitude_span,
            self.longitude - self.longitude_span,
            self.longitude + self.longitude_span,
        ]
    }

    pub(crate) fn may_hold(&self, point: Coordinate) -> bool {
        if (point.latitude() - self.latitude).abs() > self.latitude_span {
            return false;
        }
        let apart = (point.longitude() - self.longitude).abs();
        // Across the date line the short way round is the other one.
        apart.min(360.0 - apart) <= self.longitude_span
    }
}

/// The items whose position is within `radius_km` of `centre`, nearest first.
///
/// Distances are compared before rounding. The order is by the published distance and then by
/// `key`, so equal inputs give one order on every machine; give a `key` that no two items
/// share. A radius that is negative or not a number finds nothing.
pub fn within<T, K: Ord>(
    centre: Coordinate,
    radius_km: f64,
    items: impl IntoIterator<Item = T>,
    position: impl Fn(&T) -> Coordinate,
    key: impl Fn(&T) -> K,
) -> Vec<Near<T>> {
    let radius_m = radius_km * 1_000.0;
    if !(radius_m >= 0.0 && radius_m.is_finite()) {
        return Vec::new();
    }
    let window = Window::around(centre, radius_m);
    let mut found: Vec<Near<T>> = items
        .into_iter()
        .filter_map(|item| {
            let at = position(&item);
            if !window.may_hold(at) {
                return None;
            }
            let distance = metres(centre, at);
            (distance <= radius_m).then(|| Near {
                item,
                distance_km: published_km(distance),
            })
        })
        .collect();
    found.sort_by(|a, b| {
        a.distance_km
            .total_cmp(&b.distance_km)
            .then_with(|| key(&a.item).cmp(&key(&b.item)))
    });
    found
}

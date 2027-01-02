//! The address of the file that holds a cell, from the point and the time step (#754).
//!
//! An address is a template of the table with the number of a tile, a month or a rounded point
//! put into it. Nothing a caller writes reaches an address as text.

use serde::Deserialize;
use tn_geo::Coordinate;
use tn_geo::projection::equal_area;

use super::period::Period;

/// A square of degrees.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Degrees {
    /// Its side.
    pub size: f64,
    /// The width of a cell, where the publisher counts cells from their centres: the outer half
    /// of the first row then lies in the tile of the next square.
    #[serde(default)]
    pub centred: f64,
}

/// A square of metres of the equal-area grid EPSG:6933.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Metres {
    /// Its side.
    pub size: f64,
    /// What the publisher adds to the number of the square, counted east.
    pub east: i32,
    /// And counted north.
    pub north: i32,
}

/// How the files of a layer divide the earth.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Tile {
    /// By degrees.
    Degrees(Degrees),
    /// By zone of the Mercator grid.
    Zone {},
    /// By metres of the equal-area grid.
    Metres(Metres),
}

/// The number of the square that holds `value`, where a value on the line between two squares
/// belongs to the higher one.
fn from_below(value: f64, size: f64) -> i32 {
    whole((value / size).floor())
}

/// The same, where it belongs to the lower one. Rows of a grid are counted from the north, so the
/// northern edge of a square is its own and the southern one is its neighbour's.
fn from_above(value: f64, size: f64) -> i32 {
    whole((value / size).ceil()) - 1
}

/// A small whole number out of a division of a coordinate.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    value as i32
}

impl Tile {
    /// The parts of the file's name that follow from `place`.
    fn names(&self, place: Coordinate) -> Vec<(&'static str, String)> {
        match self {
            Self::Degrees(square) => {
                let half = square.centred / 2.0;
                let west = from_below(place.longitude() + half, square.size);
                let south = from_above(place.latitude() - half, square.size);
                let size = whole(square.size);
                vec![
                    ("west", (west * size).to_string()),
                    ("south", (south * size).to_string()),
                    ("north", ((south + 1) * size).to_string()),
                ]
            }
            Self::Zone {} => {
                let zone = from_below(place.longitude() + 180.0, 6.0) + 1;
                // The letters of the bands of 8 degrees: R is 24 to 32 north, S is 32 to 40.
                let band = if place.latitude() < 32.0 { "R" } else { "S" };
                vec![("zone", zone.to_string()), ("band", band.to_owned())]
            }
            Self::Metres(square) => {
                let at = equal_area(place);
                vec![
                    (
                        "x",
                        (from_below(at.east, square.size) + square.east).to_string(),
                    ),
                    (
                        "y",
                        (from_above(at.north, square.size) + square.north).to_string(),
                    ),
                ]
            }
        }
    }
}

/// `template` with each `{name}` replaced by its value, and each `{name:3}` by its value with
/// zeros before it up to three signs.
fn fill(template: &str, names: &[(&'static str, String)]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        filled.push_str(before);
        let Some((slot, tail)) = after.split_once('}') else {
            break;
        };
        let (name, width) = slot.split_once(':').unwrap_or((slot, "0"));
        let width = width.parse().unwrap_or(0);
        if let Some((_, value)) = names.iter().find(|(known, _)| *known == name) {
            filled.push_str(&format!("{value:0>width$}"));
        }
        rest = tail;
    }
    filled.push_str(rest);
    filled
}

/// The address of `template` for a place and a time step. `decimals` is how finely a service for
/// one point is told where it is.
pub(crate) fn address(
    template: &str,
    tile: Option<&Tile>,
    decimals: usize,
    place: Coordinate,
    period: Option<Period>,
) -> String {
    let mut names = tile.map(|tile| tile.names(place)).unwrap_or_default();
    names.push(("latitude", format!("{:.decimals$}", place.latitude())));
    names.push(("longitude", format!("{:.decimals$}", place.longitude())));
    if let Some(period) = period {
        names.push(("year", period.year().to_string()));
        names.push(("month", period.month().unwrap_or(1).to_string()));
        names.push(("last", period.last_day().to_string()));
    }
    fill(template, &names)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    fn at(latitude: f64, longitude: f64) -> Coordinate {
        Coordinate::new(tn_geo::Degrees {
            latitude,
            longitude,
        })
        .expect("a place")
    }

    fn named(tile: &Tile, template: &str, latitude: f64, longitude: f64) -> String {
        address(template, Some(tile), 0, at(latitude, longitude), None)
    }

    #[test]
    fn a_square_of_degrees_is_named_after_its_edges() {
        let one = Tile::Degrees(Degrees {
            size: 1.0,
            centred: 0.0,
        });
        let name = "N{south:2}E{west:3}";
        assert_eq!(named(&one, name, 36.806, 10.181), "N36E010");
        // The northern edge belongs to the square, the southern to the next one south.
        assert_eq!(named(&one, name, 37.0, 10.0), "N36E010");
        assert_eq!(named(&one, name, 36.0, 10.999), "N35E010");
        let ten = Tile::Degrees(Degrees {
            size: 10.0,
            centred: 0.0,
        });
        let name = "{north:2}N_{west:3}E {west}E_{north}N";
        assert_eq!(named(&ten, name, 36.8, 9.9), "40N_000E 0E_40N");
        assert_eq!(named(&ten, name, 29.9, 10.0), "30N_010E 10E_30N");
        let three = Tile::Degrees(Degrees {
            size: 3.0,
            centred: 0.0,
        });
        assert_eq!(named(&three, "N{south:2}E{west:3}", 33.5, 10.18), "N33E009");
    }

    /// The first row of such a tile is centred on its northern edge, so its outer half lies north
    /// of it and the same half of the next tile's first row lies in this one.
    #[test]
    fn a_tile_with_centred_cells_reaches_half_a_cell_over_its_edges() {
        let cell = 1.0 / 3600.0;
        let tile = Tile::Degrees(Degrees {
            size: 1.0,
            centred: cell,
        });
        let name = "N{south:2}E{west:3}";
        assert_eq!(named(&tile, name, 37.0 + cell * 0.4, 10.5), "N36E010");
        assert_eq!(named(&tile, name, 37.0 + cell * 0.6, 10.5), "N37E010");
        assert_eq!(named(&tile, name, 36.5, 11.0 - cell * 0.4), "N36E011");
        assert_eq!(named(&tile, name, 36.5, 11.0 - cell * 0.6), "N36E010");
    }

    #[test]
    fn a_zone_and_a_square_of_metres_are_numbered_as_the_publishers_number_them() {
        let name = "{zone}{band}";
        assert_eq!(named(&Tile::Zone {}, name, 36.8, 10.18), "32S");
        assert_eq!(named(&Tile::Zone {}, name, 31.9, 10.18), "32R");
        assert_eq!(named(&Tile::Zone {}, name, 32.0, 12.0), "33S");
        let metres = Tile::Metres(Metres {
            size: 96_000.0,
            east: 181,
            north: 77,
        });
        // Tunis and Kairouan, whose files were found under these names on 2027-01-02.
        assert_eq!(named(&metres, "x{x}y{y}", 36.806, 10.181), "x191y122");
        assert_eq!(named(&metres, "x{x}y{y}", 35.678, 10.096), "x191y121");
    }

    #[test]
    fn a_month_and_a_rounded_point_are_put_in_their_places() {
        let november = Period::read("2026-11").expect("a month");
        let place = at(36.806_49, 10.181_51);
        assert_eq!(
            address(
                "data_{year}{month:2}01_{year}{month:2}{last:2}?loc={latitude},{longitude}",
                None,
                3,
                place,
                Some(november)
            ),
            "data_20261101_20261130?loc=36.806,10.182"
        );
    }
}

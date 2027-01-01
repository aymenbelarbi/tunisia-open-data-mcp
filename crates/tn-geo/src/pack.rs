//! Recorded areas: the file format, and its reader.
//!
//! One line per area, two columns: the code, and the rings. A ring is the latitude and longitude
//! of its first corner in microdegrees and then, for each next corner, the two differences from
//! the corner before; the corner that closes it is the first again and is not written. Rings are
//! separated by `;`. Above the lines is the head every recorded file has ([`crate::recorded`]).
//!
//! ```text
//! 1151<TAB>36850000 10320000 1500 -200 -300 900;36851000 10321000 10 0 0 10
//! ```
//!
//! It is text, so a change of the data is a change a reviewer can see. The files are written by
//! `examples/pack_areas.rs`.

use std::cell::Cell;

use crate::area::{Area, AreaError, Corner};
use crate::recorded::rows;

/// The most areas one file may hold.
pub const MAX_AREAS: usize = 10_000;

/// The most corners the areas of one file may have together.
pub const MAX_CORNERS: usize = 2_500_000;

/// An area and the code of the division it is drawn for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit<'a> {
    /// The statistics institute's code.
    pub code: &'a str,
    /// Its shape.
    pub area: Area,
}

/// Why a file of areas cannot be used. Each form names the line, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    /// A line is not a code, a tab and rings of whole numbers in pairs.
    #[error("line {line} is not a code, a tab and rings of pairs of whole numbers")]
    Malformed {
        /// The line.
        line: usize,
    },
    /// A line's rings are not an area.
    #[error("line {line}: {cause}")]
    NotAnArea {
        /// The line.
        line: usize,
        /// What is wrong with the rings.
        cause: AreaError,
    },
    /// A code is not greater than the one on the line before: out of order, or a second time.
    #[error("line {line}: the codes are not in rising order")]
    Order {
        /// The line.
        line: usize,
    },
    /// More than [`MAX_AREAS`] areas or [`MAX_CORNERS`] corners.
    #[error("line {line}: a file may have at most {MAX_AREAS} areas and {MAX_CORNERS} corners")]
    TooLarge {
        /// The line.
        line: usize,
    },
}

/// Read a file of areas.
///
/// Every limit is checked while reading, before the memory it bounds is used.
///
/// # Errors
///
/// [`PackError`], for the first line that is wrong. No part of a wrong file is returned.
pub fn read(text: &str) -> Result<Vec<Unit<'_>>, PackError> {
    let mut units: Vec<Unit<'_>> = Vec::new();
    let mut corners = 0_usize;
    for (line, row) in rows(text) {
        if units.len() >= MAX_AREAS {
            return Err(PackError::TooLarge { line });
        }
        let (code, rings) = row
            .split_once('\t')
            .filter(|(code, _)| !code.is_empty())
            .ok_or(PackError::Malformed { line })?;
        if units.last().is_some_and(|before| before.code >= code) {
            return Err(PackError::Order { line });
        }
        let broken = Cell::new(false);
        let area = Area::new(rings.split(';').map(|ring| Ring::new(ring, &broken)));
        if broken.get() {
            return Err(PackError::Malformed { line });
        }
        let area = area.map_err(|cause| PackError::NotAnArea { line, cause })?;
        corners += area.corners();
        if corners > MAX_CORNERS {
            return Err(PackError::TooLarge { line });
        }
        units.push(Unit { code, area });
    }
    Ok(units)
}

/// The corners of one written ring, the closing one added.
///
/// An iterator, so that [`Area::new`] stops reading at its limit. A number that is missing or is
/// not one ends the ring and sets `broken`.
struct Ring<'a> {
    numbers: std::str::SplitAsciiWhitespace<'a>,
    first: Option<Corner>,
    last: Option<Corner>,
    broken: &'a Cell<bool>,
}

impl<'a> Ring<'a> {
    fn new(text: &'a str, broken: &'a Cell<bool>) -> Self {
        Self {
            numbers: text.split_ascii_whitespace(),
            first: None,
            last: None,
            broken,
        }
    }

    fn next_written(&mut self, latitude: &str) -> Option<Corner> {
        let (latitude, longitude): (i32, i32) =
            (latitude.parse().ok()?, self.numbers.next()?.parse().ok()?);
        Some(match self.last {
            None => Corner {
                latitude,
                longitude,
            },
            Some(before) => Corner {
                latitude: before.latitude.checked_add(latitude)?,
                longitude: before.longitude.checked_add(longitude)?,
            },
        })
    }
}

impl Iterator for Ring<'_> {
    type Item = Corner;

    fn next(&mut self) -> Option<Corner> {
        if self.broken.get() {
            return None;
        }
        let Some(latitude) = self.numbers.next() else {
            return self.first.take();
        };
        let corner = self.next_written(latitude);
        if corner.is_none() {
            self.broken.set(true);
        }
        self.first = self.first.or(corner);
        self.last = corner;
        corner
    }
}

/// The line for one area: the reverse of [`read`].
#[must_use]
pub fn line(code: &str, rings: &[Vec<Corner>]) -> String {
    use std::fmt::Write as _;
    let mut text = format!("{code}\t");
    for (n, ring) in rings.iter().enumerate() {
        if n > 0 {
            text.push(';');
        }
        let mut before = Corner {
            latitude: 0,
            longitude: 0,
        };
        let written = ring.split_last().map_or(&[][..], |(_, rest)| rest);
        for (i, corner) in written.iter().enumerate() {
            let _ = write!(
                text,
                "{}{} {}",
                if i > 0 { " " } else { "" },
                corner.latitude - before.latitude,
                corner.longitude - before.longitude
            );
            before = *corner;
        }
    }
    text
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    use crate::{Coordinate, Degrees, Position};

    const TWO: &str = "# a head\n\
        1151\t36850000 10320000 0 10000 10000 0 0 -10000;36852000 10322000 0 2000 2000 0 0 -2000\n\
        1152\t36850000 10330000 0 10000 10000 0 0 -10000\n";

    #[test]
    fn a_file_is_read_and_written_back_the_same() {
        let units = read(TWO).expect("two areas");
        assert_eq!(units.len(), 2);
        let point = Coordinate::new(Degrees {
            latitude: 36.853,
            longitude: 10.323,
        })
        .expect("a place");
        let hole = units.first().map(|u| u.area.position_of(point));
        assert_eq!(hole, Some(Position::Outside));
        let again: Vec<String> = units
            .iter()
            .map(|unit| line(unit.code, unit.area.rings()))
            .collect();
        assert_eq!(format!("# a head\n{}\n", again.join("\n")), TWO);
    }

    #[test]
    fn a_wrong_line_is_named_and_nothing_is_returned() {
        let malformed = PackError::Malformed { line: 1 };
        for (text, expected) in [
            ("1151", malformed),
            ("\t1 2 3 4 5 6", malformed),
            ("1151\t1 2 3", malformed),
            ("1151\t1 2 x 4 5 6", malformed),
            ("1151\t1 2 1.5 4 5 6", malformed),
            ("1151\t1 2 2147483647 4 5 6", malformed),
            (
                "1151\t",
                PackError::NotAnArea {
                    line: 1,
                    cause: AreaError::Degenerate { ring: 0 },
                },
            ),
            (
                "1151\t0 0 0 9 9 0;0 0 0 9 0 9",
                PackError::NotAnArea {
                    line: 1,
                    cause: AreaError::Degenerate { ring: 1 },
                },
            ),
            (
                "1151\t91000000 0 0 9 9 0",
                PackError::NotAnArea {
                    line: 1,
                    cause: AreaError::OffTheEarth { ring: 0 },
                },
            ),
            (
                "1152\t0 0 0 9 9 0\n1151\t0 0 0 9 9 0",
                PackError::Order { line: 2 },
            ),
            (
                "1152\t0 0 0 9 9 0\n1152\t0 0 0 9 9 0",
                PackError::Order { line: 2 },
            ),
        ] {
            assert_eq!(read(text), Err(expected), "{text:?}");
        }
    }

    #[test]
    fn a_file_with_too_many_areas_is_refused() {
        let text: String = (0..=MAX_AREAS)
            .map(|n| format!("{n:06}\t0 0 0 9 9 0\n"))
            .collect();
        assert_eq!(
            read(&text),
            Err(PackError::TooLarge {
                line: MAX_AREAS + 1
            })
        );
    }
}

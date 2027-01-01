//! Reading a coordinate as a portal wrote it.
//!
//! The files of the portals write a coordinate as a number, as a decimal text with a point, a
//! comma or the Arabic separator `٫`, or as degrees, minutes and seconds. Some hold the pair in
//! the wrong order, or metres on a map projection under a heading that says latitude. This is
//! the one reader for all of them (#708). It repairs nothing: what is not a place in Tunisia
//! comes back as the reason.

use crate::coordinate::{Coordinate, Degrees};
use crate::extent::TUNISIA;

/// One published value: the two forms a cell has in the files and in the portals' answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Published<'a> {
    /// A number.
    Number(f64),
    /// A text.
    Text(&'a str),
}

/// What a published pair is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// A point inside [`TUNISIA`].
    Place(Coordinate),
    /// One of the two values is missing or is not a coordinate in any form read here.
    NotACoordinate,
    /// Inside Tunisia only with the two values exchanged. Reported and not corrected.
    Exchanged,
    /// Too large to be degrees: metres of a map projection, whose zone the file does not state.
    ProjectedMetres,
    /// A place on earth outside [`TUNISIA`].
    OutsideTunisia,
}

/// The smallest value read as metres of a projection. Eastings and northings over Tunisia have
/// six or seven digits; no angle in any form passes 360.
const METRES_FROM: f64 = 10_000.0;

/// Read a published pair.
#[must_use]
pub fn read_pair(latitude: Option<Published<'_>>, longitude: Option<Published<'_>>) -> Reading {
    let (Some(latitude), Some(longitude)) = (
        latitude.and_then(read_angle),
        longitude.and_then(read_angle),
    ) else {
        return Reading::NotACoordinate;
    };
    if latitude.abs() >= METRES_FROM && longitude.abs() >= METRES_FROM {
        return Reading::ProjectedMetres;
    }
    let degrees = Degrees {
        latitude,
        longitude,
    };
    if TUNISIA.holds_when_exchanged(degrees) {
        return Reading::Exchanged;
    }
    match Coordinate::new(degrees) {
        Ok(point) if TUNISIA.contains(point) => Reading::Place(point),
        _ => Reading::OutsideTunisia,
    }
}

/// One latitude or longitude in degrees, in any form the portals use, or `None`.
///
/// The value is not checked against a range here: a projected coordinate comes back as the large
/// number it is, so that [`read_pair`] can name it.
#[must_use]
pub fn read_angle(value: Published<'_>) -> Option<f64> {
    match value {
        Published::Number(number) => number.is_finite().then_some(number),
        Published::Text(text) => {
            // `٫` (U+066B) is the decimal separator of Arabic numerals.
            let text = text.trim().replace('\u{066B}', ".");
            // A coordinate is a decimal by its nature, so a comma is the point.
            tn_mcp_common::number::parse_decimal(&text).or_else(|| parse_dms(&text))
        }
    }
}

/// Parse `36°55'3.90"N` into decimal degrees.
///
/// Tolerant of the spacing the portals use (`10° 9'27.93"E`) and of minutes or seconds left off
/// at the end (`36°`, `36°30'`). Strict about everything else, because a lenient reading is a
/// wrong place that still falls inside Tunisia (#284): every component present is a number, in
/// the order degrees, minutes, seconds, each closed by its own symbol, so `36°'3.9"N` (minutes
/// left out) is refused instead of reading the seconds as minutes. Minutes and seconds are
/// below 60. At most one hemisphere letter is accepted, at the end; `S`, `W` and the French `O`
/// (Ouest) negate.
fn parse_dms(text: &str) -> Option<f64> {
    let (body, hemisphere) = match text.chars().last() {
        Some(last) if last.is_ascii_alphabetic() => {
            let letter = last.to_ascii_uppercase();
            if !matches!(letter, 'N' | 'S' | 'E' | 'W' | 'O') {
                return None;
            }
            // A space before the letter (`3.90" N`) is the portal's spacing, not a component.
            let body = text.get(..text.len() - last.len_utf8())?.trim_end();
            (body, Some(letter))
        }
        _ => (text, None),
    };
    let negative_hemisphere = matches!(hemisphere, Some('S' | 'W' | 'O'));

    // The symbol closing each component, in order.
    let closers: [&[char]; 3] = [&['°'], &['\'', '\u{2032}'], &['"', '\u{2033}']];
    let mut values = [0.0_f64; 3];
    let mut seen = 0;
    for segment in body.split_inclusive(['°', '\'', '"', '\u{2032}', '\u{2033}']) {
        let slot = closers.get(seen)?;
        let number = match segment.chars().last() {
            Some(last) if slot.contains(&last) => segment.strip_suffix(last)?,
            // The last segment may carry no closing symbol: `36°55'3.9`.
            Some(last) if !closers.iter().any(|c| c.contains(&last)) => segment,
            _ => return None,
        };
        let number = number.trim();
        let allowed =
            |c: char| c.is_ascii_digit() || c == '.' || c == ',' || (seen == 0 && c == '-');
        if number.is_empty() || !number.chars().all(allowed) {
            return None;
        }
        *values.get_mut(seen)? = tn_mcp_common::number::parse_decimal(number)?;
        seen += 1;
    }
    if seen == 0 {
        return None;
    }
    let [degrees, minutes, seconds] = values;
    if minutes >= 60.0 || seconds >= 60.0 {
        return None;
    }
    let decimal = degrees.abs() + minutes / 60.0 + seconds / 3600.0;
    Some(if negative_hemisphere || degrees < 0.0 {
        -decimal
    } else {
        decimal
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn text(latitude: &str, longitude: &str) -> Reading {
        read_pair(
            Some(Published::Text(latitude)),
            Some(Published::Text(longitude)),
        )
    }

    /// Every form below is in a file of a portal this repository reads; the last column says
    /// where it was seen.
    #[test]
    fn every_form_the_portals_publish_is_read() {
        for (latitude, longitude, expected, seen_in) in [
            ("36.8065", "10.1815", (36.8065, 10.1815), "most files"),
            (" 36,8065 ", "10,1815", (36.8065, 10.1815), "decimal comma"),
            (
                "36\u{066B}8065",
                "10\u{066B}1815",
                (36.8065, 10.1815),
                "Arabic separator",
            ),
            (
                "36°55'3.90\"N",
                "10° 9'27.93\"E",
                (36.917_75, 10.157_758),
                "monuments of 2020",
            ),
            ("36°30'", "10°", (36.5, 10.0), "parts left off"),
            (
                "36\u{00B0}55\u{2032}3.90\u{2033} N",
                "8°46'W",
                (36.917_75, -8.766_667),
                "typographic marks",
            ),
        ] {
            let read = (
                read_angle(Published::Text(latitude)).expect(seen_in),
                read_angle(Published::Text(longitude)).expect(seen_in),
            );
            assert!(
                (read.0 - expected.0).abs() < 1e-5 && (read.1 - expected.1).abs() < 1e-5,
                "{seen_in}: {read:?}"
            );
        }
        assert!(matches!(
            read_pair(Some(Published::Number(36.8)), Some(Published::Number(10.2))),
            Reading::Place(_)
        ));
    }

    #[test]
    fn what_is_not_a_place_in_tunisia_says_why() {
        for (latitude, longitude, expected) in [
            ("10.1815", "36.8065", Reading::Exchanged),
            ("48.85", "2.35", Reading::OutsideTunisia),
            ("4073456.2", "604321.9", Reading::ProjectedMetres),
            ("136.8", "10.1", Reading::OutsideTunisia),
            ("", "10.1", Reading::NotACoordinate),
            ("NaN", "10.1", Reading::NotACoordinate),
            ("36°'3.9\"N", "10.1", Reading::NotACoordinate),
            ("36°75'", "10.1", Reading::NotACoordinate),
            ("near Tunis", "10.1", Reading::NotACoordinate),
        ] {
            assert_eq!(
                text(latitude, longitude),
                expected,
                "{latitude} | {longitude}"
            );
        }
        assert_eq!(
            read_pair(None, Some(Published::Number(10.0))),
            Reading::NotACoordinate
        );
    }

    /// #284: a lenient reading is a wrong place that still falls inside Tunisia. A part left out
    /// is refused, never shifted into its neighbour's place: the seconds of `10°'27.93"E` used to
    /// be read as minutes, which is 10.4655 for 10.0077.
    #[test]
    fn a_garbled_angle_is_refused_and_a_hemisphere_is_honoured() {
        for garbled in [
            "36°'3.9\"N",
            "10°'27.93\"E",
            "36°x'3.9\"N",
            "36°55'\"N",
            "36°75'3.9\"N",
            "36°55'61\"N",
            "36'55°3\"",
            "N36°55'3.9\"",
            "36°55'3.9\"NE",
            "36°55'3.9\"X",
            "36°55'3.9\"1°",
            "36°55'3.9\"'",
            "36%",
            "inf",
        ] {
            assert_eq!(read_angle(Published::Text(garbled)), None, "{garbled}");
        }
        for (written, expected) in [
            ("36°55'3.9", 36.917_75),
            ("36° 55' 3.90\" N", 36.917_75),
            ("36°05'03,5\"N", 36.084_306),
            // South and west are errors in a file of Tunisian places. Read as what they say,
            // they fall outside the country instead of landing at a mirrored place inside it.
            ("36°55'3.90\"S", -36.917_75),
            ("10°17'7.12\"W", -10.285_311),
            ("10°17'7.12\"O", -10.285_311),
            ("36,123", 36.123),
        ] {
            let read = read_angle(Published::Text(written)).expect(written);
            assert!((read - expected).abs() < 1e-5, "{written}: {read}");
        }
    }
}

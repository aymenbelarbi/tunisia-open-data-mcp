//! Compares the recorded outlines with what two Tunisian public bodies say, and prints counts.
//!
//! ```sh
//! cargo run --release -p tn-geo --example compare_areas -- schools path/to/workbook.xls
//! cargo run --release -p tn-geo --example compare_areas -- sousse path/to/layer.geojson
//! ```
//!
//! - `schools`: the ministry of education's workbook gives each school a position and the name of
//!   its delegation. The outlines put the position in a delegation too. How often do they agree?
//! - `sousse`: the city of Sousse publishes the limits of its four delegations. How much of the
//!   ground do both put in the same one?
//!
//! Neither side is the legal limit, so a difference is called a difference and not an error. Both
//! files are local: this program makes no request. The results, with the address and the checksum
//! of each file, are in `docs/07-reference/GEO-BOUNDARY-CHECK-2027-01-02.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use calamine::{Data, Reader as _, Xls};
use serde_json::Value;
use tn_geo::containing::{Areas, NEAR_A_BORDER_M, Relation, areas};
use tn_geo::divisions::{Division, Level, division, resolve};
use tn_geo::reading::{Published, Reading, read_pair};
use tn_geo::{Area, Coordinate, Corner, Degrees, Position, TUNISIA};

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    let (Some(what), Some(path)) = (arguments.next(), arguments.next()) else {
        eprintln!("usage: compare_areas schools <workbook.xls> | sousse <layer.geojson>");
        return ExitCode::from(2);
    };
    let counts = match what.as_str() {
        "schools" => schools(&path),
        "sousse" => std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| sousse(&bytes)),
        other => Err(format!("`{other}` is neither `schools` nor `sousse`")),
    };
    match counts {
        Ok(lines) => {
            for (what, count) in lines {
                println!("{count:>9}  {what}");
            }
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

type Lines = Vec<(String, String)>;

// --------------------------------------------------------------------------------- schools

/// The columns read, by the heading the workbook gives them. The names of the schools and of
/// their staff are not among them.
const COLUMNS: [&str; 5] = [
    "cre_ar",
    "delagation_ar",
    "delegation",
    "Latitude initiale",
    "Longitude initiale",
];

/// A school: what the ministry says of it.
struct School {
    /// The office of the ministry it belongs to: a governorate, with a number where there are
    /// two offices.
    office: String,
    /// Its delegation, in Arabic and in French.
    delegation: [String; 2],
    position: Option<Coordinate>,
}

fn schools(path: &str) -> Result<Lines, String> {
    let mut workbook: Xls<_> =
        calamine::open_workbook(path).map_err(|e| format!("the workbook cannot be read: {e}"))?;
    let sheet = workbook
        .worksheet_range_at(0)
        .ok_or("the workbook has no sheet")?
        .map_err(|e| format!("the sheet cannot be read: {e}"))?;
    let mut rows = sheet.rows();
    let head: Vec<String> = rows
        .next()
        .into_iter()
        .flatten()
        .map(|cell| cell.to_string().trim().to_owned())
        .collect();
    let mut at = [0_usize; 5];
    for (place, name) in at.iter_mut().zip(COLUMNS) {
        *place = head
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("the sheet has no column `{name}`"))?;
    }
    let [office, arabic, french, latitude, longitude] = at;
    let text = |row: &[Data], i: usize| {
        row.get(i)
            .map(|cell| cell.to_string().trim().to_owned())
            .unwrap_or_default()
    };
    let schools: Vec<School> = rows
        .filter(|row| row.iter().any(|cell| *cell != Data::Empty))
        .map(|row| School {
            office: text(row, office),
            delegation: [text(row, arabic), text(row, french)],
            position: match read_pair(
                Some(Published::Text(&text(row, latitude))),
                Some(Published::Text(&text(row, longitude))),
            ) {
                Reading::Place(at) => Some(at),
                _ => None,
            },
        })
        .collect();
    let outlines = areas().ok_or("the recorded outlines could not be read")?;
    Ok(compare_schools(outlines, &schools))
}

/// The census delegation a school's row names, if the names say which.
fn stated(school: &School) -> Option<&'static Division> {
    let governorate = school.office.trim_end_matches(|c: char| !c.is_alphabetic());
    let governorate = single(governorate, None, Level::Governorate)?;
    school
        .delegation
        .iter()
        .find_map(|name| single(name, Some(governorate.code), Level::Delegation))
}

fn single(name: &str, within: Option<&str>, level: Level) -> Option<&'static Division> {
    let found = resolve(name, within, Some(level))?;
    match found.divisions.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

fn compare_schools(outlines: &Areas, schools: &[School]) -> Lines {
    /// How the two agree, for the points near a border and for the others.
    #[derive(Default)]
    struct Tally {
        points: usize,
        same: usize,
        stated_is_beside: usize,
        divided_since: usize,
        same_governorate: usize,
        other_governorate: usize,
        in_no_outline: usize,
    }
    let mut tallies = [Tally::default(), Tally::default()];
    let mut unmatched: BTreeMap<String, usize> = BTreeMap::new();
    let mut without_position = 0;
    for school in schools {
        let Some(position) = school.position else {
            without_position += 1;
            continue;
        };
        let Some(named) = stated(school) else {
            *unmatched
                .entry(format!(
                    "{} / {}",
                    school.office,
                    school.delegation.join(" / ")
                ))
                .or_default() += 1;
            continue;
        };
        let found = outlines.containing(position);
        let near = found
            .delegations
            .iter()
            .any(|m| m.relation != Relation::Inside || m.to_border_m <= NEAR_A_BORDER_M);
        let [near_a_border, elsewhere] = &mut tallies;
        let tally = if near { near_a_border } else { elsewhere };
        tally.points += 1;
        let inside = found
            .delegations
            .iter()
            .find(|m| m.relation == Relation::Inside);
        let beside = found
            .delegations
            .iter()
            .any(|m| m.relation != Relation::Inside && m.division.code == named.code);
        let divided = inside
            .and_then(|m| m.division.created.as_ref())
            .is_some_and(|created| created.taken_from.contains(&named.code));
        match inside {
            Some(m) if m.division.code == named.code => tally.same += 1,
            _ if beside => tally.stated_is_beside += 1,
            _ if divided => tally.divided_since += 1,
            Some(m) if m.division.governorate() == named.governorate() => {
                tally.same_governorate += 1;
            }
            Some(_) => tally.other_governorate += 1,
            None => tally.in_no_outline += 1,
        }
    }
    let mut lines: Lines = vec![
        ("schools in the workbook".into(), schools.len().to_string()),
        (
            "have no usable position in Tunisia".into(),
            without_position.to_string(),
        ),
        (
            "name a delegation that no single census name matches".into(),
            unmatched.values().sum::<usize>().to_string(),
        ),
    ];
    for (where_, tally) in ["within 1 km of a border", "farther from every border"]
        .iter()
        .zip(&tallies)
    {
        lines.extend([
            (format!("{where_}: compared"), tally.points.to_string()),
            (format!("{where_}: same delegation"), tally.same.to_string()),
            (
                format!("{where_}: the stated one is beside the point"),
                tally.stated_is_beside.to_string(),
            ),
            (
                format!("{where_}: the stated one was divided since 2015"),
                tally.divided_since.to_string(),
            ),
            (
                format!("{where_}: another delegation of the governorate"),
                tally.same_governorate.to_string(),
            ),
            (
                format!("{where_}: another governorate"),
                tally.other_governorate.to_string(),
            ),
            (
                format!("{where_}: in no outline"),
                tally.in_no_outline.to_string(),
            ),
        ]);
    }
    for (name, count) in unmatched {
        lines.push((format!("unmatched: {name}"), count.to_string()));
    }
    lines
}

// ---------------------------------------------------------------------------------- Sousse

/// A cell of the grid laid over the city, in millionths of a degree: about 20 m.
const STEP: i32 = 200;

fn sousse(bytes: &[u8]) -> Result<Lines, String> {
    let layer: Value = serde_json::from_slice(bytes).map_err(|e| format!("not JSON: {e}"))?;
    let mut city: Vec<(&'static Division, Area)> = Vec::new();
    for feature in layer
        .get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let code = |name: &str| {
            feature
                .pointer(&format!("/properties/{name}"))
                .and_then(Value::as_u64)
        };
        let code = code("Id_Gouvern")
            .zip(code("Id_Delegat"))
            .map(|(governorate, delegation)| format!("{governorate}{delegation}"))
            .and_then(|code| division(&code))
            .ok_or("an outline has no census code")?;
        let rings = feature
            .pointer("/geometry/coordinates")
            .and_then(Value::as_array)
            .ok_or("an outline has no rings")?;
        let rings: Vec<Vec<Corner>> = rings.iter().map(ring).collect::<Result<_, _>>()?;
        let area = Area::new(rings.iter().map(|r| r.iter().copied()))
            .map_err(|e| format!("{}: {e}", code.code))?;
        city.push((code, area));
    }
    let outlines = areas().ok_or("the recorded outlines could not be read")?;
    Ok(compare_outlines(outlines, &city))
}

fn ring(ring: &Value) -> Result<Vec<Corner>, String> {
    let mut corners: Vec<Corner> = Vec::new();
    for pair in ring.as_array().into_iter().flatten() {
        let number = |i: usize| pair.get(i).and_then(Value::as_f64);
        let corner = number(1)
            .zip(number(0))
            .and_then(|(latitude, longitude)| {
                Coordinate::new(Degrees {
                    latitude,
                    longitude,
                })
                .ok()
            })
            .filter(|point| TUNISIA.contains(*point))
            .map(Corner::nearest)
            .ok_or("a corner is not in Tunisia")?;
        if corners.last() != Some(&corner) {
            corners.push(corner);
        }
    }
    Ok(corners)
}

/// For each outline of the city, how its cells fall in the recorded outlines.
fn compare_outlines(outlines: &Areas, city: &[(&'static Division, Area)]) -> Lines {
    let mut lines = Lines::new();
    for (unit, area) in city {
        let corners: Vec<Corner> = area.rings().iter().flatten().copied().collect();
        let (Some(south), Some(north), Some(west), Some(east)) = (
            corners.iter().map(|c| c.latitude).min(),
            corners.iter().map(|c| c.latitude).max(),
            corners.iter().map(|c| c.longitude).min(),
            corners.iter().map(|c| c.longitude).max(),
        ) else {
            continue;
        };
        let mut cells = 0_usize;
        let mut in_unit: BTreeMap<String, usize> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let steps = |from: i32, to: i32| (from..=to).step_by(STEP as usize);
        for latitude in steps(south, north) {
            for longitude in steps(west, east) {
                let Ok(point) = Coordinate::new(Degrees {
                    latitude: f64::from(latitude) / 1e6,
                    longitude: f64::from(longitude) / 1e6,
                }) else {
                    continue;
                };
                if area.position_of(point) != Position::Inside {
                    continue;
                }
                cells += 1;
                let holder = outlines
                    .units()
                    .find(|(_, a)| {
                        a.may_be_within(point, 0.0) && a.position_of(point) == Position::Inside
                    })
                    .map_or("no outline".to_owned(), |(d, _)| {
                        seen.insert(d.code);
                        format!("{} {}", d.code, d.french_name())
                    });
                *in_unit.entry(holder).or_default() += 1;
            }
        }
        lines.push((
            format!("cells in the city's {} {}", unit.code, unit.french_name()),
            cells.to_string(),
        ));
        for (holder, count) in in_unit {
            #[allow(clippy::cast_precision_loss)]
            let share = 100.0 * count as f64 / cells.max(1) as f64;
            lines.push((
                format!("  are in the recorded {holder}"),
                format!("{share:.1} %"),
            ));
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn count(lines: &Lines, what: &str) -> String {
        lines
            .iter()
            .find(|(name, _)| name.contains(what))
            .map(|(_, count)| count.clone())
            .unwrap_or_default()
    }

    fn school(office: &str, delegation: &str, latitude: f64, longitude: f64) -> School {
        School {
            office: office.to_owned(),
            delegation: [String::new(), delegation.to_owned()],
            position: Coordinate::new(Degrees {
                latitude,
                longitude,
            })
            .ok()
            .filter(|point| TUNISIA.contains(*point)),
        }
    }

    #[test]
    fn a_school_is_counted_once_and_by_where_it_lies() {
        let outlines = areas().expect("outlines");
        let lines = compare_schools(
            outlines,
            &[
                school("Mahdia", "EL JEM", 35.2964, 10.7068),
                school("Mahdia", "MAHDIA", 35.2964, 10.7068),
                school("Sfax 1", "SFAX SUD", 35.2964, 10.7068),
                school("Mahdia", "nowhere", 35.2964, 10.7068),
                school("Mahdia", "EL JEM", 48.0, 2.0),
            ],
        );
        for (what, expected) in [
            ("schools in the workbook", "5"),
            ("no usable position", "1"),
            ("no single census name", "1"),
            ("farther from every border: compared", "3"),
            ("farther from every border: same", "1"),
            ("farther from every border: another delegation", "1"),
            ("farther from every border: another governorate", "1"),
            ("within 1 km of a border: compared", "0"),
        ] {
            assert_eq!(count(&lines, what), expected, "{what}: {lines:?}");
        }
    }

    #[test]
    fn an_outline_compared_with_itself_is_all_in_one_unit() {
        let outlines = areas().expect("outlines");
        let own: Vec<(&'static Division, Area)> = outlines
            .units()
            .filter(|(d, _)| d.code == "3152")
            .map(|(d, a)| (d, a.clone()))
            .collect();
        let lines = compare_outlines(outlines, &own);
        assert_eq!(count(&lines, "recorded 3152"), "100.0 %", "{lines:?}");
    }
}

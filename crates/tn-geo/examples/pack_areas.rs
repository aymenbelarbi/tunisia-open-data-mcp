//! Writes `data/delegations.tsv` from the World Bank's layer of administrative divisions.
//!
//! ```sh
//! cargo run -p tn-geo --example pack_areas -- path/to/layer.geojson
//! ```
//!
//! The layer is a local file: this program makes no request. The address to download it from is
//! in the head of the file it writes. It writes only when the file is the one named in
//! [`EXPECTED`] and every check passes; otherwise it says which check failed and leaves the
//! committed file as it is. The same layer gives the same bytes.
//!
//! For a new edition, change [`EXPECTED`] and the head in the same commit as the file
//! (`docs/06-runbooks/geo-data.md`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::ExitCode;

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use tn_geo::{Area, Coordinate, Corner, Degrees, TUNISIA};

/// What the layer must be for the file to be written.
struct Expected {
    sha256: &'static str,
    /// Layer code to layer name and institute code, from `data/boundary-names.tsv`.
    names: BTreeMap<&'static str, (&'static str, &'static str)>,
}

const SHA256: &str = "08d2639f78c9002c925a5f8db4d740fa7ab3aaaede9abbccc65bd3ee35b09056";

const NAMES: &str = include_str!("../data/boundary-names.tsv");

const HEADER: &str = "\
# The delegations of Tunisia as areas, according to the World Bank.
#
# Written by crates/tn-geo/examples/pack_areas.rs. Do not edit by hand: that program rebuilds
# this file byte for byte.
#
# title        World Bank Global Administrative Divisions, second level (ADM2), Tunisia
# publisher    World Bank
# address      https://services.arcgis.com/iQ1dY19aHwbSDYIF/arcgis/rest/services/World_Bank_Global_Administrative_Divisions/FeatureServer/3/query?where=ISO_A3%3D%27TUN%27&outFields=*&outSR=4326&f=geojson
# edition      service data of 2026-08-28; 279 delegations, the list of the 2024 census
# retrieved    2027-01-01
# terms        Creative Commons Attribution 4.0, stated at
#              https://datacatalog.worldbank.org/search/dataset/0038272/world-bank-official-boundaries
#              and read 2027-01-01. The service adds: \"National borders and administrative
#              boundaries are for illustrative purposes only and do not reflect a policy or
#              legal position regarding Non-Determined Legal Status Areas on the part of the
#              World Bank Group.\"
";

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: pack_areas <layer.geojson>");
        return ExitCode::from(2);
    };
    let written = std::fs::read(&path)
        .map_err(|e| vec![format!("the layer cannot be read: {e}")])
        .and_then(|bytes| {
            let sha256 = hex(&Sha256::digest(&bytes));
            if sha256 != SHA256 {
                return Err(vec![format!(
                    "the file's SHA-256 is {sha256}; the recorded layer's is {SHA256}"
                )]);
            }
            pack(
                &bytes,
                &Expected {
                    sha256: SHA256,
                    names: names(NAMES),
                },
            )
        })
        .and_then(|text| {
            let to = concat!(env!("CARGO_MANIFEST_DIR"), "/data/delegations.tsv");
            std::fs::write(to, text).map_err(|e| vec![format!("the file cannot be written: {e}")])
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(problems) => {
            eprintln!("nothing was written:");
            for problem in problems.iter().take(20) {
                eprintln!("  {problem}");
            }
            ExitCode::FAILURE
        }
    }
}

fn names(text: &'static str) -> BTreeMap<&'static str, (&'static str, &'static str)> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut cells = line.split('\t');
            Some((cells.next()?, (cells.next()?, cells.next()?)))
        })
        .collect()
}

/// The file's text, or everything that is wrong with the layer.
fn pack(bytes: &[u8], expected: &Expected) -> Result<String, Vec<String>> {
    let layer: Value =
        serde_json::from_slice(bytes).map_err(|e| vec![format!("the layer is not JSON: {e}")])?;
    if layer.get("exceededTransferLimit") == Some(&Value::Bool(true)) {
        return Err(vec!["the service cut the answer short".to_owned()]);
    }
    let mut problems = Vec::new();
    let mut units: BTreeMap<&str, Vec<Vec<Corner>>> = BTreeMap::new();
    for feature in layer
        .get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let property = |name: &str| {
            feature
                .pointer(&format!("/properties/{name}"))
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let (code, name) = (property("ADM2CD_c"), property("NAM_2"));
        let institute = match expected.names.get(code) {
            Some((known, institute)) if *known == name => *institute,
            _ => {
                problems.push(format!("{code} `{name}` is not in boundary-names.tsv"));
                continue;
            }
        };
        match rings(feature.get("geometry").unwrap_or(&Value::Null)) {
            Ok(rings) => {
                if let Err(cause) = Area::new(rings.iter().map(|ring| ring.iter().copied())) {
                    problems.push(format!("{code} `{name}`: {cause}"));
                } else if units.insert(institute, rings).is_some() {
                    problems.push(format!("{code} `{name}` is in the layer twice"));
                }
            }
            Err(cause) => problems.push(format!("{code} `{name}`: {cause}")),
        }
    }
    for (code, (name, institute)) in &expected.names {
        if problems.is_empty() && !units.contains_key(institute) {
            problems.push(format!("{code} `{name}` is not in the layer"));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut text = format!(
        "{HEADER}\
         # sha256       {}\n\
         # steps        each corner rounded to a millionth of a degree (11 cm); the layer's own\n\
         #              codes replaced by the institute's through boundary-names.tsv; corners\n\
         #              written as differences. No corner was removed\n\
         # columns      institute code, rings (crates/tn-geo/src/pack.rs)\n",
        expected.sha256
    );
    for (code, rings) in &units {
        let _ = writeln!(text, "{}", tn_geo::pack::line(code, rings));
    }
    Ok(text)
}

/// The rings of a `Polygon` or `MultiPolygon`. Any other geometry is refused.
fn rings(geometry: &Value) -> Result<Vec<Vec<Corner>>, String> {
    let coordinates = geometry.get("coordinates").unwrap_or(&Value::Null);
    let polygons: Vec<&Value> = match geometry.get("type").and_then(Value::as_str) {
        Some("Polygon") => vec![coordinates],
        Some("MultiPolygon") => coordinates.as_array().into_iter().flatten().collect(),
        other => return Err(format!("the geometry is {other:?}, not a polygon")),
    };
    let mut kept = Vec::new();
    for ring in polygons.into_iter().filter_map(Value::as_array).flatten() {
        let n = kept.len();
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
                .ok_or_else(|| format!("ring {n} has a corner that is not in Tunisia"))?;
            // Two corners can meet once they are rounded.
            if corners.last() != Some(&corner) {
                corners.push(corner);
            }
        }
        if crosses_itself(&corners) {
            return Err(format!("ring {n} crosses itself"));
        }
        kept.push(corners);
    }
    Ok(kept)
}

/// Whether two sides of a ring that are not neighbours touch. Every pair is compared: the
/// largest ring has a few hundred corners.
///
/// Which way round a ring runs is not checked, because an area counts its rings and does not
/// look at their direction.
fn crosses_itself(ring: &[Corner]) -> bool {
    let sides: Vec<(Corner, Corner)> = ring
        .iter()
        .copied()
        .zip(ring.iter().copied().skip(1))
        .collect();
    let last = sides.len().saturating_sub(1);
    sides.iter().enumerate().any(|(i, one)| {
        sides
            .iter()
            .enumerate()
            .skip(i + 2)
            .filter(|(j, _)| !(i == 0 && *j == last))
            .any(|(_, other)| touch(*one, *other))
    })
}

/// Whether two sides have a point in common, in whole numbers.
fn touch((a, b): (Corner, Corner), (c, d): (Corner, Corner)) -> bool {
    let side = |p: Corner, q: Corner, r: Corner| {
        let (px, py) = (i64::from(p.longitude), i64::from(p.latitude));
        ((i64::from(q.longitude) - px) * (i64::from(r.latitude) - py)
            - (i64::from(q.latitude) - py) * (i64::from(r.longitude) - px))
            .signum()
    };
    let beside = |p: Corner, q: Corner, r: Corner| {
        (p.latitude.min(q.latitude)..=p.latitude.max(q.latitude)).contains(&r.latitude)
            && (p.longitude.min(q.longitude)..=p.longitude.max(q.longitude)).contains(&r.longitude)
    };
    let (abc, abd, cda, cdb) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    (abc != abd && cda != cdb && abc * abd <= 0 && cda * cdb <= 0)
        || (abc == 0 && beside(a, b, c))
        || (abd == 0 && beside(a, b, d))
        || (cda == 0 && beside(c, d, a))
        || (cdb == 0 && beside(c, d, b))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]
    use super::*;

    fn layer(rings: &str) -> String {
        format!(
            r#"{{"features":[{{"properties":{{"ADM2CD_c":"TUN1","NAM_2":"Carthage"}},
                "geometry":{{"type":"Polygon","coordinates":{rings}}}}}]}}"#
        )
    }

    fn expected() -> Expected {
        Expected {
            sha256: "none",
            names: names("# a head\nTUN1\tCarthage\t1151"),
        }
    }

    const SOUND: &str = "[[[10.0,36.0],[10.1,36.0],[10.1,36.1],[10.0,36.0]]]";

    #[test]
    fn a_sound_layer_gives_one_line_per_delegation() {
        let pack =
            |text: &str| pack(text.as_bytes(), &expected()).unwrap_or_else(|p| panic!("{p:?}"));
        let text = pack(&layer(SOUND));
        assert_eq!(text, pack(&layer(SOUND)));
        let body: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(body, ["1151\t36000000 10000000 0 100000 100000 0"]);
    }

    #[test]
    fn a_layer_with_one_thing_wrong_gives_no_file() {
        let bow_tie = "[[[10.0,36.0],[10.1,36.1],[10.1,36.0],[10.0,36.1],[10.0,36.0]]]";
        let open = "[[[10.0,36.0],[10.1,36.0],[10.1,36.1]]]";
        let abroad = "[[[2.0,48.0],[2.1,48.0],[2.1,48.1],[2.0,48.0]]]";
        let second = SOUND.replace("]]]", "]],[[10.0,36.0],[10.1,36.1],[10.0,36.0]]]");
        for (text, problem) in [
            (layer(bow_tie), "ring 0 crosses itself"),
            (layer(open), "ring 0 is not closed"),
            (layer(abroad), "ring 0 has a corner that is not in Tunisia"),
            (layer(&second), "ring 1"),
            (
                layer(SOUND).replace("Carthage", "Cartage"),
                "is not in boundary-names.tsv",
            ),
            (layer(SOUND).replace("Polygon", "Point"), "not a polygon"),
            (r#"{"features":[]}"#.to_owned(), "is not in the layer"),
            (
                r#"{"features":[],"exceededTransferLimit":true}"#.to_owned(),
                "cut the answer short",
            ),
        ] {
            let problems = pack(text.as_bytes(), &expected()).expect_err(problem);
            assert!(
                problems.iter().any(|p| p.contains(problem)),
                "{problem}: {problems:?}"
            );
        }
    }
}

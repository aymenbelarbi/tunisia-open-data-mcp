//! The answers that `scripts/record-grid-parts.py` keeps in `fixtures/geo/grid-parts`, as they
//! came. The conformance suite reads them through this file too.

#![allow(dead_code, unreachable_pub)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;

/// The recordings at the test points, for `read_grid_values`.
pub const AT_THE_TEST_POINTS: &str = "grid-parts";
/// The recordings for the questions of `fixtures/geo/use-cases.json`. A part of a file that both
/// folders have is cut to other rows in each, so a test reads one of them.
pub const OF_THE_USE_CASES: &str = "use-case-parts";

/// Where the recordings at the test points are.
pub fn folder() -> PathBuf {
    folder_of(AT_THE_TEST_POINTS)
}

fn folder_of(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/geo")
        .join(name)
}

/// One recorded answer.
#[derive(Debug, Clone)]
pub struct Answer {
    pub status: u16,
    pub content_range: Option<String>,
    pub edition: Option<String>,
    pub last_modified: Option<String>,
    pub body: Arc<Vec<u8>>,
}

/// Every answer, by the path and the range that were asked for.
pub type Answers = HashMap<(String, Option<String>), Answer>;

fn text(entry: &Value, field: &str) -> Option<String> {
    entry[field].as_str().map(str::to_owned)
}

fn number(value: &Value) -> usize {
    usize::try_from(value.as_u64().expect("a number")).expect("a size")
}

/// The recordings at the test points. What was cut from an answer is zeros again.
pub fn recorded() -> Answers {
    recorded_in(AT_THE_TEST_POINTS)
}

/// The recordings of one folder.
pub fn recorded_in(name: &str) -> Answers {
    let folder = folder_of(name);
    let index = std::fs::read(folder.join("index.json")).expect("the index");
    let entries: Vec<Value> = serde_json::from_slice(&index).expect("a list");
    let mut packs: HashMap<String, Vec<u8>> = HashMap::new();
    let mut answers = HashMap::new();
    for entry in entries {
        let layer = text(&entry, "layer").expect("a layer");
        let pack = packs.entry(layer.clone()).or_insert_with(|| {
            std::fs::read(folder.join(format!("{layer}.bin"))).unwrap_or_default()
        });
        let mut body = vec![0_u8; number(&entry["bytes"])];
        for piece in entry["pieces"].as_array().expect("pieces") {
            let (at, from, length) = (number(&piece[0]), number(&piece[1]), number(&piece[2]));
            body[at..at + length].copy_from_slice(&pack[from..from + length]);
        }
        answers.insert(
            (text(&entry, "path").expect("a path"), text(&entry, "range")),
            Answer {
                status: u16::try_from(entry["status"].as_u64().expect("a status"))
                    .expect("a status"),
                content_range: text(&entry, "content_range"),
                edition: text(&entry, "etag"),
                last_modified: text(&entry, "last_modified"),
                body: Arc::new(body),
            },
        );
    }
    answers
}

/// One line of the comparison with another reader: what it has for one number at one place.
#[derive(Debug, Clone)]
pub struct Compared {
    pub layer: String,
    pub measure: String,
    /// The month or the year, or nothing.
    pub period: String,
    pub place: String,
    /// The number, or why there is none.
    pub theirs: String,
    pub same: String,
    pub address: String,
}

impl Compared {
    /// Whether `value`, one of `data.values`, is what the other reader has.
    pub fn is(&self, value: &Value) -> bool {
        match self.theirs.parse::<f64>() {
            Ok(theirs) => {
                let near = theirs.abs().mul_add(1e-6, 1e-9);
                let ours = value["value"].as_f64();
                ours.is_some_and(|ours| (ours - theirs).abs() <= near)
                    && value.get("absent").is_none()
            }
            Err(_) => value["absent"] == self.theirs.as_str() && value.get("value").is_none(),
        }
    }
}

/// The comparison of 2027-01-02, line by line.
pub fn compared() -> Vec<Compared> {
    let text = std::fs::read_to_string(folder().join("compared.tsv")).expect("the comparison");
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .skip(1)
        .map(|line| {
            let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            let [layer, measure, period, place, _, theirs, same, address] =
                fields.try_into().expect("eight fields");
            Compared {
                layer,
                measure,
                period,
                place,
                theirs,
                same,
                address,
            }
        })
        .collect()
}

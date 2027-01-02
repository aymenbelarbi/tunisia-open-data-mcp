//! Every cell of every test grid reads as GDAL reads it.
//!
//! The grids and GDAL's readings are in `fixtures/geo/grids/`, written by
//! `scripts/make-test-grids.py`. The tests fetch bytes of them the way a program fetches them
//! from a publisher, so they also count what an answer costs.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use sha2::Digest as _;
use tn_geo_grid::{
    Anchor, Cell, FIRST_READ, Grid, GridError, MAX_BLOCK_BYTES, Parts, Reading, Reference, Span,
    Step,
};

const COLUMNS: u32 = 40;
const ROWS: u32 = 24;

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/geo/grids")
}

fn bytes_of(name: &str) -> Vec<u8> {
    std::fs::read(folder().join(format!("{name}.tif"))).expect("a test grid")
}

/// What GDAL reads: for each value of a cell, row by row; `None` where there is none.
fn expected() -> BTreeMap<String, Vec<Vec<Option<f64>>>> {
    let text = std::fs::read_to_string(folder().join("expected.json")).expect("the readings");
    serde_json::from_str(&text).expect("JSON")
}

/// A file somewhere else, and what was fetched of it.
struct Remote {
    file: Vec<u8>,
    parts: Parts<Vec<u8>>,
    fetched: Vec<Span>,
}

impl Remote {
    fn new(file: Vec<u8>) -> Self {
        Self {
            file,
            parts: Parts::default(),
            fetched: Vec::new(),
        }
    }

    fn named(name: &str) -> Self {
        Self::new(bytes_of(name))
    }

    /// Ask until there is an answer, as a caller does.
    fn until<T>(
        &mut self,
        ask: impl Fn(&Parts<Vec<u8>>) -> Result<Step<T>, GridError>,
    ) -> Result<T, GridError> {
        for _ in 0..12 {
            match ask(&self.parts)? {
                Step::Ready(answer) => return Ok(answer),
                Step::Needs(span) => {
                    let end = self.file.len();
                    let first = usize::try_from(span.first).map_or(end, |at| at.min(end));
                    let last = usize::try_from(span.length)
                        .ok()
                        .and_then(|length| first.checked_add(length))
                        .map_or(end, |at| at.min(end));
                    self.fetched.push(span);
                    self.parts.add(span, self.file[first..last].to_vec());
                }
            }
        }
        panic!("still asking after {:?}", self.fetched);
    }

    fn grid(&mut self) -> Result<Grid, GridError> {
        self.until(Grid::read)
    }

    fn at(&mut self, grid: &Grid, cell: Cell, sample: u32) -> Result<Reading, GridError> {
        self.until(|parts| grid.look_up(parts, cell, sample))
    }
}

/// The value at a place, in the units of the grid's reference system.
fn value_at(name: &str, x: f64, y: f64) -> Option<Reading> {
    let mut remote = Remote::named(name);
    let grid = remote.grid().expect("a grid");
    let cell = grid.cell(x, y)?;
    Some(remote.at(&grid, cell, 0).expect("a reading"))
}

#[test]
fn every_cell_reads_as_gdal_reads_it() {
    for (name, rows) in expected() {
        let mut remote = Remote::named(&name);
        let grid = remote
            .grid()
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(grid.size(), (COLUMNS, ROWS), "{name}");
        assert_eq!(rows.len() as u32, grid.samples() * ROWS, "{name}");
        for (line, values) in rows.iter().enumerate() {
            let (sample, row) = (line as u32 / ROWS, line as u32 % ROWS);
            for (column, value) in values.iter().enumerate() {
                let cell = Cell {
                    column: column as u32,
                    row,
                };
                let ours = remote
                    .at(&grid, cell, sample)
                    .unwrap_or_else(|error| panic!("{name} {cell:?} {sample}: {error}"));
                let same = match (ours, value) {
                    (Reading::NoData, None) => true,
                    // Exact, but for the grid with a scale of a tenth.
                    (Reading::Number(ours), Some(gdal)) => {
                        ours == *gdal || (name == "lzw-scaled" && (ours - gdal).abs() < 1e-9)
                    }
                    _ => false,
                };
                assert!(same, "{name} {cell:?} {sample}: {ours:?} and {value:?}");
            }
        }
    }
}

/// On 2026-12-29 the geoid height at Tunis (36.806, 10.181) in the grid EGM2008 read 42.161 m with
/// the cells as points, which is what the file states, and 42.226 m with the same bytes read as
/// areas. Here the statement of a test grid is changed, and nothing else.
#[test]
fn the_same_bytes_read_as_points_and_as_areas_give_two_cells() {
    let as_points = bytes_of("centres");
    // The key 1025 of GeoTIFF: one number, in the entry itself, 2 for a point and 1 for an area.
    let statement: Vec<u8> = [1025_u16, 0, 1, 2]
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect();
    let at = as_points
        .windows(8)
        .position(|bytes| bytes == statement)
        .expect("the statement");
    let mut as_areas = as_points.clone();
    as_areas[at + 6] = 1;

    let (mut points, mut areas) = (Remote::new(as_points), Remote::new(as_areas));
    let (point_grid, area_grid) = (
        points.grid().expect("a grid"),
        areas.grid().expect("a grid"),
    );
    assert_eq!(point_grid.anchor(), Anchor::Centre);
    assert_eq!(area_grid.anchor(), Anchor::Corner);

    // The first point of the grid is at 9.025 and 36.975. This is a hair before the sixth point
    // of the third row.
    let (x, y) = (9.275 - 0.0001, 36.875 + 0.0001);
    let (point, area) = (point_grid.cell(x, y), area_grid.cell(x, y));
    assert_eq!(point, Some(Cell { column: 5, row: 2 }));
    assert_eq!(area, Some(Cell { column: 4, row: 1 }));
    let expected = &expected()["centres"];
    assert_eq!(
        points.at(&point_grid, point.unwrap(), 0).unwrap(),
        Reading::Number(expected[2][5].unwrap())
    );
    assert_eq!(
        areas.at(&area_grid, area.unwrap(), 0).unwrap(),
        Reading::Number(expected[1][4].unwrap())
    );
}

#[test]
fn a_ten_thousandth_of_a_degree_on_each_side_of_a_block_is_two_cells() {
    // Blocks of 16 cells of 0.05 degrees: the second starts at 9.8 degrees east.
    let readings = expected();
    let row = &readings["deflate-tiles"][3];
    for (x, column) in [(9.8 - 0.0001, 15), (9.8 + 0.0001, 16)] {
        assert_eq!(
            value_at("deflate-tiles", x, 37.0 - 0.17),
            Some(Reading::Number(row[column].unwrap())),
            "{x}"
        );
    }
}

#[test]
fn a_ten_thousandth_of_a_degree_on_each_side_of_a_file_is_a_cell_of_each() {
    let readings = expected();
    let (west, east) = (10.0 - 0.0001, 10.0 + 0.0001);
    assert_eq!(
        value_at("west", west, 36.99),
        Some(Reading::Number(readings["west"][0][39].unwrap()))
    );
    assert_eq!(value_at("west", east, 36.99), None);
    assert_eq!(
        value_at("east", east, 36.99),
        Some(Reading::Number(readings["east"][0][0].unwrap()))
    );
    assert_eq!(value_at("east", west, 36.99), None);
}

#[test]
fn a_place_outside_and_a_cell_without_a_value_are_never_a_number() {
    for (x, y) in [
        (8.99, 36.9),
        (11.01, 36.9),
        (9.5, 37.01),
        (9.5, 35.7),
        (f64::NAN, 36.9),
        (9.5, f64::INFINITY),
    ] {
        assert_eq!(value_at("deflate-tiles", x, y), None, "{x} {y}");
    }
    // The diagonal of the test grids has no value.
    for name in ["deflate-tiles", "big-tiles", "lzw-scaled", "palette"] {
        assert_eq!(
            value_at(name, 9.0 + 0.05 * 3.5, 37.0 - 0.05 * 3.5),
            Some(Reading::NoData),
            "{name}"
        );
    }
}

#[test]
fn a_block_that_was_never_written_has_no_value_and_is_not_fetched() {
    let mut remote = Remote::named("sparse");
    let grid = remote.grid().expect("a grid");
    let before = remote.fetched.len();
    let cell = Cell { column: 20, row: 3 };
    assert_eq!(remote.at(&grid, cell, 0), Ok(Reading::NoData));
    assert_eq!(remote.fetched.len(), before);
}

#[test]
fn the_reference_system_and_the_cell_size_are_those_of_the_file() {
    for (name, reference, size) in [
        ("deflate-tiles", Reference::Degrees, (0.05, 0.05)),
        ("four-values", Reference::WebMercator, (30.0, 30.0)),
        ("equal-area", Reference::EqualArea, (30.0, 30.0)),
        ("utm", Reference::UtmNorth { zone: 32 }, (10.0, 10.0)),
    ] {
        let grid = Remote::named(name).grid().expect("a grid");
        assert_eq!(
            (grid.reference(), grid.cell_size()),
            (reference, size),
            "{name}"
        );
    }
}

#[test]
fn what_is_not_read_is_refused_by_name() {
    for (name, reason) in [
        (
            "refused-packbits",
            "the compression of the grid is code 32773, which this program does not read",
        ),
        (
            "refused-carthage",
            "the reference system of the grid is EPSG:22332, which this program does not read",
        ),
        (
            "refused-rotated",
            "the placement of the cells of the grid is a rotation, which this program does not read",
        ),
        (
            "refused-complex",
            "the storage of the values of the grid is 64 bits of kind 6, which this program does \
             not read",
        ),
    ] {
        let refused = Remote::named(name).grid().expect_err(name);
        assert_eq!(refused.to_string(), reason);
    }
    for other in [&b"%PDF-1.7 and more than sixteen bytes"[..], b"II*", b""] {
        assert_eq!(
            Remote::new(other.to_vec()).grid(),
            Err(GridError::NotAGrid),
            "{other:?}"
        );
    }
}

#[test]
fn one_small_file_costs_one_request_and_the_first_read_is_bounded() {
    let mut remote = Remote::named("big-tiles");
    let grid = remote.grid().expect("a grid");
    remote
        .at(&grid, Cell { column: 9, row: 9 }, 0)
        .expect("a reading");
    assert_eq!(
        remote.fetched,
        [Span {
            first: 0,
            length: FIRST_READ
        }]
    );
}

/// A file cut anywhere gives the right answer or a refusal, and never another number.
#[test]
fn a_file_cut_anywhere_gives_its_value_or_a_refusal() {
    let cell = Cell {
        column: 38,
        row: 22,
    };
    for name in [
        "deflate-tiles",
        "big-tiles",
        "lzw-rows",
        "lzw-scaled",
        "plain",
    ] {
        let whole = bytes_of(name);
        let mut remote = Remote::new(whole.clone());
        let grid = remote.grid().expect("a grid");
        let right = remote.at(&grid, cell, 0).expect("a reading");
        let mut refused = 0;
        for length in 0..whole.len() {
            let mut cut = Remote::new(whole[..length].to_vec());
            match cut.grid().and_then(|grid| cut.at(&grid, cell, 0)) {
                Ok(read) => assert_eq!(read, right, "{name} cut at {length}"),
                Err(_) => refused += 1,
            }
        }
        assert!(refused > whole.len() / 4, "{name}: {refused}");
    }
}

/// Any one byte changed gives an answer or a refusal, without a panic and without a long wait.
#[test]
fn a_file_with_one_byte_changed_is_read_or_refused() {
    for name in ["big-tiles", "lzw-scaled", "centres"] {
        let whole = bytes_of(name);
        for at in 0..whole.len() {
            for value in [0x00, 0x7f, 0x80, 0xff] {
                let mut changed = whole.clone();
                changed[at] = value;
                let mut remote = Remote::new(changed);
                let _ = remote
                    .grid()
                    .and_then(|grid| remote.at(&grid, Cell { column: 7, row: 7 }, 0));
            }
        }
    }
}

/// The place in a small little-endian grid where the number of entry `tag` stands.
fn place_of(file: &[u8], tag: u16) -> usize {
    let number = |at: usize, length: usize| {
        file[at..at + length]
            .iter()
            .rev()
            .fold(0_usize, |sum, byte| sum << 8 | usize::from(*byte))
    };
    let table = number(4, 4);
    (0..number(table, 2))
        .map(|entry| table + 2 + 12 * entry)
        .find(|entry| number(*entry, 2) == usize::from(tag))
        .expect("the entry")
        + 8
}

#[test]
fn a_size_over_a_limit_is_refused_before_anything_is_fetched_for_it() {
    // Columns, rows, the two sides of a block, each as large as four bytes can say.
    for tag in [256, 257, 322, 323] {
        let mut file = bytes_of("utm");
        let at = place_of(&file, tag);
        // The entry says "two bytes": make it "four", then the largest number.
        file[at - 6..at - 4].copy_from_slice(&4_u16.to_le_bytes());
        file[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut remote = Remote::new(file);
        assert!(
            matches!(remote.grid(), Err(GridError::TooLarge { .. })),
            "{tag}"
        );
        assert_eq!(remote.fetched.len(), 1, "{tag}");
    }

    // A block that claims to be longer than any is read.
    let mut file = bytes_of("plain");
    let at = place_of(&file, 279);
    file[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut remote = Remote::new(file);
    let grid = remote.grid().expect("a grid");
    assert_eq!(
        remote.at(&grid, Cell { column: 0, row: 0 }, 0),
        Err(GridError::TooLarge {
            property: "a block",
            found: u64::from(u32::MAX),
            limit: MAX_BLOCK_BYTES
        })
    );
    assert_eq!(remote.fetched.len(), 1);
}

#[test]
fn the_grids_are_those_that_the_script_wrote() {
    let sums = std::fs::read_to_string(folder().join("SHA256SUMS")).expect("the sums");
    let mut counted = 0;
    for line in sums.lines() {
        let (sum, name) = line.split_once("  ").expect("a sum and a name");
        let bytes = std::fs::read(folder().join(name)).expect(name);
        let found: String = sha2::Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(found, sum, "{name}");
        counted += 1;
    }
    let files = std::fs::read_dir(folder())
        .expect("the folder")
        .filter(|entry| {
            entry
                .as_ref()
                .is_ok_and(|entry| entry.path().extension().is_some_and(|end| end == "tif"))
        })
        .count();
    assert_eq!(counted, files, "every grid has its sum");
}

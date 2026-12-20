//! Source columns come back unchanged apart from the documented changes (#357, ADR-0001).
//!
//! The boundary rule of ADR-0001 says a tool that reads source data returns source values
//! verbatim, apart from the documented sanitisation. This test states that as a property of
//! the path every raw-reading tool of the CKAN server and the interior ministry's server
//! takes: `tn_tabular::parse`, then `tn_tabular::mcp::cell_to_json` through a `Sanitiser`.
//!
//! No property-test crate is a dependency of the repository, so the cells come from a small
//! deterministic generator (a fixed-seed linear congruential generator), and a failure names
//! the seed's row and column.
//!
//! The changes the documentation allows, and nothing else, are named here:
//!
//! 1. `CONTROL_AND_HIDDEN`: control and invisible formatting characters are removed from
//!    text (`TOOL-REFERENCE.md`, "What is removed from portal text").
//! 2. `WORKBOOK_NUMBERS`: a number stored in a workbook is returned as a number, whole
//!    numbers as integers (`2011`, not `2011.0`); the display format is not consulted
//!    (`value-conventions.md`). A CSV or TSV cell is never retyped: `2011`, `007` and `1,234`
//!    all come back as the text the file holds, and only the column's type reflects them.
//! 3. `EMPTY_IS_NULL`: a cell with no text is `null`.
//! 4. `CELL_CUT`: a cell over `max_cell_bytes` is cut, with a caveat (not generated here; it
//!    is asserted in `ingest.rs`).
//!
//! The test needs the `mcp` feature (`cargo test -p tn-tabular --features mcp`; a workspace
//! test run enables it).
//!
//! Everything else, including accents, Arabic script, quotes, commas, line breaks, tabs and
//! the spaces around a value, must come back byte for byte.

#![cfg(feature = "mcp")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;
use tn_mcp_security::{Budget, Sanitiser};
use tn_tabular::{IngestLimits, TabularFormat, mcp::cell_to_json, parse};

/// Characters the sanitiser removes (change 1).
const CONTROL_AND_HIDDEN: [u32; 7] = [
    0x0007,  // bell
    0x001b,  // escape
    0x200b,  // zero-width space
    0x202e,  // right-to-left override
    0x2066,  // left-to-right isolate
    0xfeff,  // byte-order mark
    0xe0041, // tag letter
];

/// One of the characters above, by index. They are code points, not `char` literals, so
/// that this file does not hold a second list of hidden characters (`one_implementation.rs`).
fn hidden(index: usize) -> char {
    char::from_u32(CONTROL_AND_HIDDEN[index]).expect("a valid code point")
}

/// Text that must come back exactly (accents, Arabic, punctuation, spaces, line breaks).
const VERBATIM: [&str; 14] = [
    "Tunis",
    "Béja – Zaghouan",
    "ولاية صفاقس",
    "say \"hello\"",
    "a, b; c|d",
    "two\nlines",
    "tab\there",
    "  padded  ",
    "ΑΒΓ éàü ñ 日本",
    "O'Brien",
    "item 12",
    "2011-03",
    "x=1,5y",
    "(مثال)",
];

/// Text that looks like a number but is not one (or is a number a CSV leaves as text).
const NUMBER_LIKE: [&str; 12] = [
    "2011",
    "-17",
    "30.5",
    "12,5",
    "4 069 681",
    "007",
    "1,234",
    "12%",
    "1E3",
    "NaN",
    "00",
    "1.2.3",
];

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }
}

/// The text a verbatim cell may hold, with junk inserted when `junk` is set: the junk is
/// what the sanitiser removes, the second value is what must come back.
fn verbatim(rng: &mut Lcg, junk: bool) -> (String, Value) {
    let base = VERBATIM[rng.next(VERBATIM.len())];
    if !junk {
        return (base.to_owned(), Value::from(base));
    }
    let mut source = String::new();
    for ch in base.chars() {
        if rng.next(4) == 0 {
            source.push(hidden(rng.next(CONTROL_AND_HIDDEN.len())));
        }
        source.push(ch);
    }
    source.push(hidden(rng.next(CONTROL_AND_HIDDEN.len())));
    (source, Value::from(base))
}

/// One generated cell: the text the file holds and the JSON a tool must return for it.
fn cell(rng: &mut Lcg) -> (String, Value) {
    match rng.next(6) {
        0 => (String::new(), Value::Null),
        1 => {
            let text = NUMBER_LIKE[rng.next(NUMBER_LIKE.len())];
            (text.to_owned(), Value::from(text))
        }
        2 | 3 => verbatim(rng, true),
        _ => verbatim(rng, false),
    }
}

/// A CSV field, quoted when it needs to be.
fn field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r', ';', '|', '\t']) || text != text.trim() {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

#[test]
fn csv_cells_come_back_unchanged_apart_from_the_documented_changes() {
    const COLUMNS: usize = 4;
    const ROWS: usize = 400;
    let mut rng = Lcg(0x5eed_0357);
    let mut expected: Vec<Vec<Value>> = Vec::new();
    let mut csv = String::from("name,place,count,note\n");
    for _ in 0..ROWS {
        let mut line = Vec::new();
        let mut row = Vec::new();
        for _ in 0..COLUMNS {
            let (source, value) = cell(&mut rng);
            line.push(field(&source));
            row.push(value);
        }
        csv.push_str(&line.join(","));
        csv.push('\n');
        expected.push(row);
    }

    let table = parse(csv.as_bytes(), TabularFormat::Csv, &IngestLimits::default())
        .expect("the generated file parses");
    assert_eq!(table.rows.len(), ROWS, "every row is returned");
    let mut clean = Sanitiser::new(Budget::default());
    for (r, row) in table.rows.iter().enumerate() {
        assert_eq!(row.len(), COLUMNS, "row {r} keeps its columns");
        for (c, cell) in row.iter().enumerate() {
            let got = cell_to_json(cell, &mut |s| clean.text(s));
            assert_eq!(got, expected[r][c], "row {r}, column {c}");
        }
    }
}

#[test]
fn the_column_names_of_the_header_are_the_files_own() {
    let csv = "Gouvernorat,ولاية,Nombre d'habitants (2014),\"a, b\"\nTunis,تونس,1056247,x\n";
    let table = parse(csv.as_bytes(), TabularFormat::Csv, &IngestLimits::default()).unwrap();
    let names: Vec<&str> = table.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ["Gouvernorat", "ولاية", "Nombre d'habitants (2014)", "a, b"]
    );
}

/// A workbook of one sheet: a header row, then rows of cells that are inline text or numbers.
fn workbook(rows: &[Vec<XCell>]) -> Vec<u8> {
    use std::io::Write as _;
    let escape = |t: &str| {
        t.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut data = String::new();
    for (r, row) in rows.iter().enumerate() {
        data.push_str(&format!(r#"<row r="{}">"#, r + 1));
        for (c, cell) in row.iter().enumerate() {
            let at = format!("{}{}", char::from(b'A' + u8::try_from(c).unwrap()), r + 1);
            match cell {
                XCell::Text(t) => data.push_str(&format!(
                    r#"<c r="{at}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                    escape(t)
                )),
                XCell::Number(v) => data.push_str(&format!(r#"<c r="{at}"><v>{v}</v></c>"#)),
            }
        }
        data.push_str("</row>");
    }
    let parts: [(&str, String); 5] = [
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_owned()),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned()),
        ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned()),
        ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_owned()),
        ("xl/worksheets/sheet1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{data}</sheetData></worksheet>"#)),
    ];
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

enum XCell {
    Text(String),
    Number(&'static str),
}

/// Workbook numbers as written in the sheet XML, and what must come back (change 2).
const WORKBOOK_NUMBERS: [(&str, i64, Option<f64>); 4] = [
    ("2011", 2011, None),
    ("-17", -17, None),
    ("0", 0, None),
    ("30.5", 0, Some(30.5)),
];

#[test]
fn workbook_cells_come_back_unchanged_apart_from_the_documented_changes() {
    const ROWS: usize = 200;
    let mut rng = Lcg(0x5eed_0358);
    let mut sheet = vec![vec![
        XCell::Text("name".into()),
        XCell::Text("note".into()),
        XCell::Text("count".into()),
    ]];
    let mut expected: Vec<Vec<Value>> = Vec::new();
    for _ in 0..ROWS {
        let (name, name_out) = verbatim(&mut rng, true);
        let (note, note_out) = {
            let text = NUMBER_LIKE[rng.next(NUMBER_LIKE.len())];
            (text.to_owned(), Value::from(text))
        };
        let (number, number_out) = {
            let (v, whole, fractional) = WORKBOOK_NUMBERS[rng.next(WORKBOOK_NUMBERS.len())];
            (
                v,
                fractional.map_or_else(|| Value::from(whole), Value::from),
            )
        };
        sheet.push(vec![
            XCell::Text(name),
            // Text in a workbook that looks like a number is still text.
            XCell::Text(note),
            XCell::Number(number),
        ]);
        expected.push(vec![name_out, note_out, number_out]);
    }
    let bytes = workbook(&sheet);
    let table = parse(&bytes, TabularFormat::Xlsx, &IngestLimits::default())
        .expect("the generated workbook parses");
    assert_eq!(table.rows.len(), ROWS);
    let mut clean = Sanitiser::new(Budget::default());
    for (r, row) in table.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            let got = cell_to_json(cell, &mut |s| clean.text(s));
            assert_eq!(got, expected[r][c], "row {r}, column {c}");
        }
    }
}

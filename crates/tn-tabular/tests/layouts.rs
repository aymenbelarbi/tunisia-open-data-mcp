//! Workbook layouts that used to be read confidently and wrongly (#194).
//!
//! A label merged over three rows came back with the label on one row and a null on the
//! other two, header confidence High. A hidden first sheet was the default read with no
//! word said. A sheet whose part could not be opened was skipped and the next one
//! presented as the first with rows. A header row of year labels was returned as data.
//! Each fixture is built here so the one property it tests is visible in source.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic
)]

use std::io::Write as _;

use tn_tabular::{
    Cell, HeaderConfidence, IngestLimits, TabularError, TabularFormat, TabularTable, parse,
    parse_sheet,
};

/// One cell of a fixture sheet.
#[derive(Clone, Copy)]
enum V {
    T(&'static str),
    N(f64),
}

/// One sheet of a fixture workbook.
struct Sheet {
    name: &'static str,
    /// `hidden` or `veryHidden`; empty is visible.
    state: &'static str,
    rows: Vec<Vec<V>>,
    merges: Vec<&'static str>,
    /// The worksheet part is left out of the archive, as a damaged file might.
    omit_part: bool,
}

fn sheet(name: &'static str, rows: Vec<Vec<V>>) -> Sheet {
    Sheet {
        name,
        state: "",
        rows,
        merges: Vec::new(),
        omit_part: false,
    }
}

fn workbook(sheets: &[Sheet], macro_enabled: bool) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let main = if macro_enabled {
            "application/vnd.ms-excel.sheet.macroEnabled.main+xml"
        } else {
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"
        };
        let overrides: String = (1..=sheets.len())
            .map(|i| format!(r#"<Override PartName="/xl/worksheets/sheet{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#))
            .collect();
        let entries: String = sheets
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let state = if s.state.is_empty() {
                    String::new()
                } else {
                    format!(r#" state="{}""#, s.state)
                };
                format!(
                    r#"<sheet name="{}" sheetId="{n}"{state} r:id="rId{n}"/>"#,
                    s.name,
                    n = i + 1
                )
            })
            .collect();
        let rels: String = (1..=sheets.len())
            .map(|i| format!(r#"<Relationship Id="rId{i}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{i}.xml"/>"#))
            .collect();
        let mut parts: Vec<(String, Vec<u8>)> = vec![
            (
                "[Content_Types].xml".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{main}"/>{overrides}</Types>"#).into_bytes(),
            ),
            (
                "_rels/.rels".to_owned(),
                br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_vec(),
            ),
            (
                "xl/workbook.xml".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{entries}</sheets></workbook>"#).into_bytes(),
            ),
            (
                "xl/_rels/workbook.xml.rels".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#).into_bytes(),
            ),
        ];
        if macro_enabled {
            // The macro project is carried and never run.
            parts.push(("xl/vbaProject.bin".to_owned(), vec![0xD0, 0xCF, 0x11, 0xE0]));
        }
        for (i, s) in sheets.iter().enumerate() {
            if s.omit_part {
                continue;
            }
            let data: String = s
                .rows
                .iter()
                .enumerate()
                .map(|(r, cells)| {
                    let cells: String = cells
                        .iter()
                        .enumerate()
                        .map(|(c, v)| {
                            let column = char::from(b'A' + u8::try_from(c).unwrap());
                            let at = format!("{column}{}", r + 1);
                            match v {
                                V::T(text) => format!(
                                    r#"<c r="{at}" t="inlineStr"><is><t>{text}</t></is></c>"#
                                ),
                                V::N(n) => format!(r#"<c r="{at}"><v>{n}</v></c>"#),
                            }
                        })
                        .collect();
                    format!(r#"<row r="{}">{cells}</row>"#, r + 1)
                })
                .collect();
            let merges = if s.merges.is_empty() {
                String::new()
            } else {
                let each: String = s
                    .merges
                    .iter()
                    .map(|m| format!(r#"<mergeCell ref="{m}"/>"#))
                    .collect();
                format!(
                    r#"<mergeCells count="{}">{each}</mergeCells>"#,
                    s.merges.len()
                )
            };
            parts.push((
                format!("xl/worksheets/sheet{}.xml", i + 1),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{data}</sheetData>{merges}</worksheet>"#).into_bytes(),
            ));
        }
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(&body).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

fn read(bytes: &[u8]) -> Result<TabularTable, TabularError> {
    parse(bytes, TabularFormat::Xlsx, &IngestLimits::default())
}

fn named(bytes: &[u8], sheet: &str) -> Result<TabularTable, TabularError> {
    parse_sheet(
        bytes,
        TabularFormat::Xlsx,
        &IngestLimits::default(),
        Some(sheet),
    )
}

// ------------------------------------------------------------- merged label cells

/// `Tunis` merged over A2:A4, `Sfax` over A5:A6: only the top-left cell holds a value.
fn merged_labels() -> Vec<u8> {
    let mut s = sheet(
        "Data",
        vec![
            vec![V::T("Gouvernorat"), V::T("Annee"), V::T("Valeur")],
            vec![V::T("Tunis"), V::N(2020.0), V::N(10.0)],
            vec![V::T(""), V::N(2021.0), V::N(11.0)],
            vec![V::T(""), V::N(2022.0), V::N(12.0)],
            vec![V::T("Sfax"), V::N(2020.0), V::N(7.0)],
            vec![V::T(""), V::N(2021.0), V::N(8.0)],
        ],
    );
    s.merges = vec!["A2:A4", "A5:A6"];
    workbook(&[s], false)
}

#[test]
fn merged_label_cells_are_flagged_and_the_header_is_not_trusted() {
    let table = read(&merged_labels()).unwrap();
    // Row count unchanged by either choice.
    assert_eq!(table.row_count(), 5);
    // The labels are not propagated: source values stay as the source holds them.
    assert!(table.rows[1][0].is_null());
    assert_eq!(table.merged_regions, 2);
    assert_ne!(
        table.header_confidence,
        HeaderConfidence::High,
        "a table with unpropagated merged labels must not read as a clean one"
    );
}

#[test]
fn a_workbook_without_merges_reports_none() {
    let plain = workbook(
        &[sheet(
            "S",
            vec![vec![V::T("a"), V::T("b")], vec![V::T("x"), V::N(1.0)]],
        )],
        false,
    );
    let table = read(&plain).unwrap();
    assert_eq!(table.merged_regions, 0);
    assert_eq!(table.header_confidence, HeaderConfidence::High);
}

#[test]
fn a_one_cell_merge_is_not_a_merged_label() {
    let mut s = sheet(
        "S",
        vec![vec![V::T("a"), V::T("b")], vec![V::T("x"), V::N(1.0)]],
    );
    s.merges = vec!["A2:A2"];
    let table = read(&workbook(&[s], false)).unwrap();
    assert_eq!(table.merged_regions, 0);
}

// ------------------------------------------------------------------ hidden sheets

fn hidden_first() -> Vec<u8> {
    let mut working = sheet(
        "Calcul",
        vec![vec![V::T("x"), V::T("y")], vec![V::T("1"), V::T("2")]],
    );
    working.state = "hidden";
    let shown = sheet(
        "Publie",
        vec![
            vec![V::T("Gouvernorat"), V::T("Valeur")],
            vec![V::T("Tunis"), V::N(5.0)],
        ],
    );
    workbook(&[working, shown], false)
}

#[test]
fn a_hidden_first_sheet_is_not_the_default_and_is_still_listed() {
    let table = read(&hidden_first()).unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("Publie"));
    assert_eq!(table.sheet_names, ["Calcul", "Publie"]);
    assert_eq!(table.hidden_sheets, ["Calcul"]);
    assert!(!table.sheet_hidden);
}

#[test]
fn a_hidden_sheet_can_be_read_by_name_and_says_it_is_hidden() {
    let table = named(&hidden_first(), "Calcul").unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("Calcul"));
    assert!(table.sheet_hidden);
}

#[test]
fn a_workbook_whose_only_data_is_on_a_hidden_sheet_reads_it_and_says_so() {
    let mut only = sheet("Seule", vec![vec![V::T("a")], vec![V::T("1")]]);
    only.state = "veryHidden";
    let table = read(&workbook(&[sheet("Vide", vec![]), only], false)).unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("Seule"));
    assert!(table.sheet_hidden);
}

// ------------------------------------------------------------- unopenable sheets

fn broken_first() -> Vec<u8> {
    let mut first = sheet("S1", vec![vec![V::T("a")], vec![V::T("1")]]);
    first.omit_part = true;
    let second = sheet("S2", vec![vec![V::T("b")], vec![V::T("2")]]);
    workbook(&[first, second], false)
}

#[test]
fn a_sheet_that_cannot_be_opened_is_named_when_the_default_read_passes_over_it() {
    let table = read(&broken_first()).unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("S2"));
    assert_eq!(table.unreadable_sheets, ["S1"]);
}

#[test]
fn a_named_sheet_that_cannot_be_opened_is_a_malformed_file_not_an_empty_sheet() {
    let err = named(&broken_first(), "S1").unwrap_err();
    let TabularError::Malformed { detail, .. } = &err else {
        panic!("expected Malformed, got {err:?}");
    };
    assert!(detail.contains("S1"), "{detail}");
    assert!(!detail.contains("holds no rows"), "{detail}");
}

// ------------------------------------------------------------- year-label headers

#[test]
fn year_labels_are_a_header_in_a_workbook() {
    let year_sheet = sheet(
        "S",
        vec![
            vec![V::T("Gouvernorat"), V::N(2019.0), V::N(2020.0)],
            vec![V::T("Tunis"), V::N(10.0), V::N(11.0)],
            vec![V::T("Sfax"), V::N(7.0), V::N(8.0)],
        ],
    );
    let table = read(&workbook(&[year_sheet], false)).unwrap();
    let names: Vec<&str> = table.column_names().collect();
    assert_eq!(names, ["Gouvernorat", "2019", "2020"]);
    assert_eq!(table.row_count(), 2);
    assert_ne!(table.header_confidence, HeaderConfidence::None);
    assert_eq!(table.rows[0][0], Cell::Text("Tunis".into()));
}

#[test]
fn year_labels_are_a_header_in_a_csv() {
    let csv = b"Gouvernorat,2019,2020\nTunis,10,11\nSfax,7,8\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    let names: Vec<&str> = table.column_names().collect();
    assert_eq!(names, ["Gouvernorat", "2019", "2020"]);
    assert_eq!(table.row_count(), 2);
    assert_ne!(table.header_confidence, HeaderConfidence::None);
}

#[test]
fn a_numeric_first_row_without_a_label_column_is_still_data() {
    let csv = b"2019,2020\n10,11\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::None);
    assert_eq!(table.row_count(), 2);
}

#[test]
fn a_first_row_of_plain_numbers_is_still_data() {
    // Four-digit numbers are year labels only after a text label and only as a whole row.
    let csv = b"Tunis,10,11\nSfax,7,8\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::None);
    assert_eq!(table.row_count(), 2);
}

#[test]
fn thousands_separators_with_spaces_read_as_numbers() {
    for text in ["1 234", "1\u{a0}234", "12 345,5", "1\u{202f}234"] {
        assert!(Cell::Text(text.into()).as_f64().is_some(), "{text:?}");
    }
    assert!(Cell::Text("1 2 x".into()).as_f64().is_none());
    // A header made of such figures is data, whatever the separator.
    let csv = "1\u{a0}234,5 678\nx,y\n";
    let table = parse(csv.as_bytes(), TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::None);
}

#[test]
fn the_year_label_range_has_its_edges_at_1900_and_2100() {
    for (years, header) in [
        ("1900,2100", true),
        ("1899,2020", false),
        ("2020,2101", false),
        ("12345,2020", false),
        ("2020,Total", true),
    ] {
        let csv = format!("Gouvernorat,{years}\nTunis,10,11\nSfax,7,8\n");
        let table = parse(csv.as_bytes(), TabularFormat::Csv, &IngestLimits::default()).unwrap();
        assert_eq!(
            table.header_confidence != HeaderConfidence::None,
            header,
            "{years}: {:?}",
            table.header_confidence
        );
    }
}

#[test]
fn a_label_row_with_a_plain_number_among_the_years_is_data() {
    let csv = b"Gouvernorat,2019,15\nTunis,10,11\n";
    let table = parse(csv, TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert_eq!(table.header_confidence, HeaderConfidence::None);
}

#[test]
fn thousands_groups_must_be_exactly_three_digits() {
    for text in [
        "2020 2021",
        "1 23",
        "1  234",
        "1234 567",
        " 1 2345",
        "1 234 5",
    ] {
        assert!(Cell::Text(text.into()).as_f64().is_none(), "{text:?}");
    }
    for (text, want) in [
        ("-1 234", -1234.0),
        ("12 345 678", 12_345_678.0),
        (" 1 234,5 ", 1234.5),
    ] {
        assert_eq!(Cell::Text(text.into()).as_f64(), Some(want), "{text:?}");
    }
}

#[test]
fn a_very_hidden_first_sheet_is_not_the_default_either() {
    let mut working = sheet(
        "Calcul",
        vec![vec![V::T("x"), V::T("y")], vec![V::T("a"), V::N(1.0)]],
    );
    working.state = "veryHidden";
    let shown = sheet(
        "Public",
        vec![vec![V::T("n"), V::T("v")], vec![V::T("b"), V::N(2.0)]],
    );
    let table = read(&workbook(&[working, shown], false)).unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("Public"));
    assert_eq!(table.hidden_sheets, ["Calcul"]);
    assert!(!table.sheet_hidden);
}

// ----------------------------------------------------------------- TSV and XLSM

#[test]
fn a_tsv_keeps_quoted_tabs_and_arabic_text() {
    let tsv = "الولاية\tالوصف\tقيمة\n\"تونس\"\t\"سطر\tبعلامة جدولة\"\t10\nصفاقس\tعادي\t7\n";
    let table = parse(tsv.as_bytes(), TabularFormat::Tsv, &IngestLimits::default()).unwrap();
    let names: Vec<&str> = table.column_names().collect();
    assert_eq!(names, ["الولاية", "الوصف", "قيمة"]);
    assert_eq!(table.row_count(), 2);
    assert_eq!(table.rows[0][1], Cell::Text("سطر\tبعلامة جدولة".to_owned()));
    assert_eq!(table.rows[1][0], Cell::Text("صفاقس".to_owned()));
    assert_eq!(table.header_confidence, HeaderConfidence::High);
}

#[test]
fn a_tsv_resolves_from_its_hints_and_has_no_sheets() {
    for hint in ["tsv", ".TSV", "text/tab-separated-values"] {
        assert_eq!(
            TabularFormat::parse(hint).unwrap(),
            TabularFormat::Tsv,
            "{hint}"
        );
    }
    let err = parse_sheet(
        b"a\tb\n1\t2\n",
        TabularFormat::Tsv,
        &IngestLimits::default(),
        Some("S"),
    )
    .unwrap_err();
    assert!(matches!(err, TabularError::NoSuchSheet { .. }), "{err:?}");
}

#[test]
fn a_macro_enabled_workbook_reads_as_a_workbook_and_runs_nothing() {
    let book = workbook(
        &[sheet(
            "S",
            vec![vec![V::T("a"), V::T("b")], vec![V::T("x"), V::N(1.0)]],
        )],
        true,
    );
    let format = TabularFormat::parse("xlsm").unwrap();
    assert_eq!(format, TabularFormat::Xlsx);
    let table = parse(&book, format, &IngestLimits::default()).unwrap();
    assert_eq!(table.row_count(), 1);
    assert_eq!(table.rows[0][0], Cell::Text("x".to_owned()));
}

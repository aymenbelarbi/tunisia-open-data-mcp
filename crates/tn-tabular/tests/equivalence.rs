//! The XLS, XLSX and CSV readers apply the same caps to the same content (#270).
//!
//! The column cap counts from column A in every reader, the row cap counts row positions
//! from the first occupied row, and a cell is cut at the cell cap. A sheet whose data lies
//! only past the column cap is a cut sheet, reported as such, not an empty one. Each
//! fixture is built three ways from one list of cells.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{Cursor, Write as _};

use tn_tabular::{Cell, IngestLimits, TabularFormat, TabularTable, parse, read_grid};

/// One cell of a fixture: row, column, value.
#[derive(Clone)]
struct At(u16, u16, V);

#[derive(Clone)]
enum V {
    T(String),
    N(f64),
}

fn t(row: u16, column: u16, text: &str) -> At {
    At(row, column, V::T(text.to_owned()))
}

fn n(row: u16, column: u16, number: f64) -> At {
    At(row, column, V::N(number))
}

// ------------------------------------------------------------------- XLSX

fn column_letters(column: u16) -> String {
    let mut out = String::new();
    let mut c = u32::from(column) + 1;
    while c > 0 {
        let r = u8::try_from((c - 1) % 26).unwrap();
        out.insert(0, char::from(b'A' + r));
        c = (c - 1) / 26;
    }
    out
}

fn xlsx(cells: &[At]) -> Vec<u8> {
    let mut rows: std::collections::BTreeMap<u16, Vec<&At>> = std::collections::BTreeMap::new();
    for cell in cells {
        rows.entry(cell.0).or_default().push(cell);
    }
    let data: String = rows
        .iter()
        .map(|(row, cells)| {
            let cells: String = cells
                .iter()
                .map(|At(_, column, v)| {
                    let at = format!("{}{}", column_letters(*column), row + 1);
                    match v {
                        V::T(text) => {
                            format!(r#"<c r="{at}" t="inlineStr"><is><t>{text}</t></is></c>"#)
                        }
                        V::N(number) => format!(r#"<c r="{at}"><v>{number}</v></c>"#),
                    }
                })
                .collect();
            format!(r#"<row r="{}">{cells}</row>"#, row + 1)
        })
        .collect();
    let mut buf = Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        let parts: [(&str, String); 4] = [
            ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#.to_owned()),
            ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned()),
            ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned()),
            ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#.to_owned()),
        ];
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        w.write_all(
            format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{data}</sheetData></worksheet>"#).as_bytes(),
        )
        .unwrap();
        w.finish().unwrap();
    }
    buf.into_inner()
}

// -------------------------------------------------------------------- XLS

fn record(id: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&u16::try_from(data.len()).unwrap().to_le_bytes());
    out.extend_from_slice(data);
    out
}

fn bof(kind: u16) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&0x0600_u16.to_le_bytes());
    data.extend_from_slice(&kind.to_le_bytes());
    data.extend_from_slice(&0x0DBB_u16.to_le_bytes());
    data.extend_from_slice(&0x07CC_u16.to_le_bytes());
    data.extend_from_slice(&0_u32.to_le_bytes());
    data.extend_from_slice(&6_u32.to_le_bytes());
    record(0x0809, &data)
}

fn xls(cells: &[At]) -> Vec<u8> {
    let strings: Vec<&str> = cells
        .iter()
        .filter_map(|At(_, _, v)| match v {
            V::T(s) => Some(s.as_str()),
            V::N(_) => None,
        })
        .collect();
    let mut sst = Vec::new();
    sst.extend_from_slice(&u32::try_from(strings.len()).unwrap().to_le_bytes());
    sst.extend_from_slice(&u32::try_from(strings.len()).unwrap().to_le_bytes());
    for s in &strings {
        sst.extend_from_slice(&u16::try_from(s.len()).unwrap().to_le_bytes());
        sst.push(0);
        sst.extend_from_slice(s.as_bytes());
    }
    let boundsheet = |position: u32| {
        let mut data = Vec::new();
        data.extend_from_slice(&position.to_le_bytes());
        data.extend_from_slice(&[0, 0, 4, 0]);
        data.extend_from_slice(b"Data");
        data
    };
    let globals = |position: u32| {
        let mut out = bof(0x0005);
        out.extend(record(0x0042, &1252_u16.to_le_bytes()));
        out.extend(record(0x0085, &boundsheet(position)));
        out.extend(record(0x00FC, &sst));
        out.extend(record(0x000A, &[]));
        out
    };
    let position = u32::try_from(globals(0).len()).unwrap();
    let mut stream = globals(position);

    let last_row = cells.iter().map(|c| c.0).max().unwrap_or(0);
    let last_column = cells.iter().map(|c| c.1).max().unwrap_or(0);
    let mut dimensions = Vec::new();
    dimensions.extend_from_slice(&0_u32.to_le_bytes());
    dimensions.extend_from_slice(&(u32::from(last_row) + 1).to_le_bytes());
    dimensions.extend_from_slice(&0_u16.to_le_bytes());
    dimensions.extend_from_slice(&(last_column + 1).to_le_bytes());
    dimensions.extend_from_slice(&0_u16.to_le_bytes());
    stream.extend(bof(0x0010));
    stream.extend(record(0x0200, &dimensions));
    let mut ordered: Vec<&At> = cells.iter().collect();
    ordered.sort_by_key(|c| (c.0, c.1));
    let mut next_string = 0_u32;
    // The shared-string indexes follow the order the strings were listed in, which is the
    // order of `cells`, so number them in that order first.
    let mut index_of: std::collections::HashMap<(u16, u16), u32> = std::collections::HashMap::new();
    for At(row, column, v) in cells {
        if matches!(v, V::T(_)) {
            index_of.insert((*row, *column), next_string);
            next_string += 1;
        }
    }
    for At(row, column, v) in ordered {
        let mut cell = Vec::new();
        cell.extend_from_slice(&row.to_le_bytes());
        cell.extend_from_slice(&column.to_le_bytes());
        cell.extend_from_slice(&0_u16.to_le_bytes());
        match v {
            V::T(_) => {
                cell.extend_from_slice(&index_of[&(*row, *column)].to_le_bytes());
                stream.extend(record(0x00FD, &cell));
            }
            V::N(number) => {
                cell.extend_from_slice(&number.to_le_bytes());
                stream.extend(record(0x0203, &cell));
            }
        }
    }
    stream.extend(record(0x000A, &[]));

    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let mut out = file.create_stream("/Workbook").unwrap();
    out.write_all(&stream).unwrap();
    drop(out);
    file.flush().unwrap();
    file.into_inner().into_inner()
}

// -------------------------------------------------------------------- CSV

fn csv(cells: &[At]) -> Vec<u8> {
    let last_row = cells.iter().map(|c| c.0).max().unwrap_or(0);
    let last_column = cells.iter().map(|c| c.1).max().unwrap_or(0);
    let mut out = String::new();
    for row in 0..=last_row {
        let line: Vec<String> = (0..=last_column)
            .map(|column| {
                cells
                    .iter()
                    .find(|c| c.0 == row && c.1 == column)
                    .map_or_else(String::new, |At(_, _, v)| match v {
                        V::T(s) => s.clone(),
                        V::N(number) => number.to_string(),
                    })
            })
            .collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out.into_bytes()
}

// ------------------------------------------------------------- comparison

fn limits() -> IngestLimits {
    IngestLimits {
        max_columns: 4,
        max_rows: 3,
        max_cell_bytes: 8,
        ..IngestLimits::default()
    }
}

fn read(bytes: &[u8], format: TabularFormat) -> TabularTable {
    parse(bytes, format, &limits()).expect("the fixture reads")
}

fn caveat_kinds(table: &TabularTable) -> Vec<String> {
    #[cfg(feature = "mcp")]
    {
        tn_tabular::mcp::caveats(table, &limits())
            .iter()
            .map(|c| format!("{c:?}"))
            .collect()
    }
    #[cfg(not(feature = "mcp"))]
    {
        let _ = table;
        Vec::new()
    }
}

/// A CSV has no number type: its cells are compared as the text they display.
fn same_as_text(book: &TabularTable, text: &TabularTable, what: &str) {
    let shown = |t: &TabularTable| -> Vec<Vec<String>> {
        t.rows
            .iter()
            .map(|r| r.iter().map(tn_tabular::Cell::as_display).collect())
            .collect()
    };
    assert_eq!(shown(book), shown(text), "{what}: rows");
    assert_eq!(book.truncated, text.truncated, "{what}: truncated");
    assert_eq!(
        book.dropped_columns, text.dropped_columns,
        "{what}: dropped_columns"
    );
    // Not the caveats: a CSV also says how it was decoded and which cells it cut.
}

/// What the readers must agree on.
fn same(a: &TabularTable, b: &TabularTable, what: &str) {
    assert_eq!(a.rows, b.rows, "{what}: rows");
    assert_eq!(a.truncated, b.truncated, "{what}: truncated");
    assert_eq!(
        a.dropped_columns, b.dropped_columns,
        "{what}: dropped_columns"
    );
    let names = |t: &TabularTable| t.column_names().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(names(a), names(b), "{what}: columns");
    assert_eq!(caveat_kinds(a), caveat_kinds(b), "{what}: caveats");
}

/// A header and three rows, seven columns wide.
fn wide() -> Vec<At> {
    let mut cells: Vec<At> = (0..7).map(|c| t(0, c, &format!("h{c}"))).collect();
    for r in 1..=2 {
        cells.extend((0..7).map(|c| n(r, c, f64::from(r * 10 + c))));
    }
    cells
}

/// Data from column C to column G: the first used column is not column A.
fn offset() -> Vec<At> {
    let mut cells: Vec<At> = (2..7).map(|c| t(0, c, &format!("h{c}"))).collect();
    cells.extend((2..7).map(|c| n(1, c, f64::from(c))));
    cells
}

/// Blank rows between the rows of data, and more rows than the cap.
fn gaps() -> Vec<At> {
    let mut cells = vec![t(0, 0, "a"), t(0, 1, "b")];
    for r in [1, 4, 7, 8, 9] {
        cells.push(n(r, 0, f64::from(r)));
        cells.push(n(r, 1, f64::from(r) + 0.5));
    }
    cells
}

fn long_cell() -> Vec<At> {
    vec![
        t(0, 0, "a"),
        t(0, 1, "b"),
        t(1, 0, "a very long piece of text indeed"),
        n(1, 1, 7.0),
    ]
}

fn far() -> Vec<At> {
    vec![t(0, 6, "h6"), t(0, 7, "h7"), n(1, 6, 1.0), n(1, 7, 2.0)]
}

#[test]
fn the_readers_agree_on_a_row_wider_than_the_column_cap() {
    let cells = wide();
    let book = read(&xlsx(&cells), TabularFormat::Xlsx);
    assert!(book.dropped_columns);
    assert_eq!(book.columns.len(), 4);
    same(
        &book,
        &read(&xls(&cells), TabularFormat::Xls),
        "xlsx vs xls",
    );
    same_as_text(
        &book,
        &read(&csv(&cells), TabularFormat::Csv),
        "xlsx vs csv",
    );
}

#[test]
fn the_column_cap_counts_from_column_a_in_every_reader() {
    // Data in columns C to G, a cap of four: columns C and D are kept, E to G are not. The
    // XLS reader used to count from the first used column and kept C to F.
    let cells = offset();
    let book = read(&xlsx(&cells), TabularFormat::Xlsx);
    assert!(book.dropped_columns);
    assert_eq!(book.rows[0].len(), 2, "{:?}", book.rows);
    same(
        &book,
        &read(&xls(&cells), TabularFormat::Xls),
        "xlsx vs xls",
    );
    // A CSV keeps the two empty columns in front of the data that a workbook's used range
    // leaves out; what is dropped, and the flag, are the same.
    let text = read(&csv(&cells), TabularFormat::Csv);
    assert_eq!(text.rows[0].len(), 4);
    assert!(text.dropped_columns);
}

#[test]
fn the_row_cap_counts_row_positions_in_the_workbook_readers() {
    let cells = gaps();
    let book = read(&xlsx(&cells), TabularFormat::Xlsx);
    assert!(book.truncated);
    same(
        &book,
        &read(&xls(&cells), TabularFormat::Xls),
        "xlsx vs xls",
    );
}

#[test]
fn a_long_cell_is_cut_at_the_cell_cap_in_every_reader() {
    let cells = long_cell();
    let book = read(&xlsx(&cells), TabularFormat::Xlsx);
    assert_eq!(
        book.rows[0][0],
        tn_tabular::Cell::Text("a very l".to_owned())
    );
    same(
        &book,
        &read(&xls(&cells), TabularFormat::Xls),
        "xlsx vs xls",
    );
    same_as_text(
        &book,
        &read(&csv(&cells), TabularFormat::Csv),
        "xlsx vs csv",
    );
}

#[test]
fn a_sheet_whose_data_lies_only_past_the_column_cap_is_cut_not_empty() {
    // Used to read as an empty sheet in XLSX, after which the next sheet was returned.
    let cells = far();
    for (format, bytes) in [
        (TabularFormat::Xlsx, xlsx(&cells)),
        (TabularFormat::Xls, xls(&cells)),
        (TabularFormat::Csv, csv(&cells)),
    ] {
        let table = read(&bytes, format);
        assert!(table.dropped_columns, "{format:?}");
        assert!(table.rows.is_empty(), "{format:?}");
        assert!(table.needs_caveat(), "{format:?}");
    }
    #[cfg(feature = "mcp")]
    {
        let table = read(&xlsx(&cells), TabularFormat::Xlsx);
        let said = tn_tabular::mcp::caveats(&table, &limits());
        assert!(
            said.iter()
                .any(|c| matches!(c, tn_mcp_common::Caveat::PartialCoverage { .. })),
            "{said:?}"
        );
    }
}

#[test]
fn the_documented_caps_are_the_ones_in_the_code() {
    let limits = IngestLimits::default();
    let doc = include_str!("../../../docs/04-ops-reference/KNOWN-LIMITATIONS.md");
    let stated = format!(
        "default {} rows,\n  {} columns, {} bytes a cell",
        "100,000", limits.max_columns, limits.max_cell_bytes
    );
    assert_eq!(limits.max_rows, 100_000);
    assert!(
        doc.contains(&stated.replace("\n  ", "\n")),
        "KNOWN-LIMITATIONS.md must state `{stated}`"
    );
}

#[test]
fn a_workbook_cell_cut_at_the_text_cap_is_counted_and_named() {
    // #382: a CSV said so through `text_read`; a workbook cell was cut silently.
    let cells = long_cell();
    for (format, bytes) in [
        (TabularFormat::Xlsx, xlsx(&cells)),
        (TabularFormat::Xls, xls(&cells)),
    ] {
        let table = read(&bytes, format);
        assert_eq!(table.workbook_cells_cut, 1, "{format:?}");
        assert!(table.needs_caveat(), "{format:?}");
        #[cfg(feature = "mcp")]
        {
            let said = tn_tabular::mcp::caveats(&table, &limits());
            assert!(
                said.iter().any(|c| matches!(c,
                    tn_mcp_common::Caveat::PartialCoverage { detail }
                        if detail.contains("1 cell(s) of the workbook were cut at 8 bytes"))),
                "{format:?}: {said:?}"
            );
        }
    }
    // A cell inside the cap is not counted.
    let short = [t(0, 0, "a"), t(1, 0, "short"), t(2, 0, "b")];
    assert_eq!(
        read(&xlsx(&short), TabularFormat::Xlsx).workbook_cells_cut,
        0
    );
    assert_eq!(read(&xls(&short), TabularFormat::Xls).workbook_cells_cut, 0);
}

/// Read in place, a cell has the address the workbook gives it, in both formats (#576): not
/// from `A1` when the sheet starts lower, and not moved up by a blank row in between.
#[test]
fn a_grid_keeps_the_address_of_a_cell_in_both_workbook_formats() {
    let cells = [
        t(4, 3, "Rubriques"),
        n(4, 5, 2025.0),
        // Row 6 is blank.
        t(6, 3, "Total"),
        n(6, 5, -9_249.06),
    ];
    for (format, file) in [
        (TabularFormat::Xls, xls(&cells)),
        (TabularFormat::Xlsx, xlsx(&cells)),
    ] {
        let grid = read_grid(&file, format, &IngestLimits::default(), None).unwrap();
        assert_eq!((grid.first_row, grid.first_column), (4, 3), "{format:?}");
        assert_eq!(
            grid.at("D5"),
            Some(&Cell::Text("Rubriques".into())),
            "{format:?}"
        );
        assert_eq!(grid.at("F5"), Some(&Cell::Integer(2025)), "{format:?}");
        assert_eq!(grid.at("D6"), Some(&Cell::Null), "{format:?}");
        assert_eq!(grid.at("F7"), Some(&Cell::Float(-9_249.06)), "{format:?}");
        for outside in ["D4", "C5", "G5", "D8", "5D", "", "D", "d5", "D0"] {
            assert_eq!(grid.at(outside), None, "{format:?} {outside}");
        }
    }
}

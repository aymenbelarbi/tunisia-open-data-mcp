//! Numbers and dates in spreadsheets are not silently misread (#196).
//!
//! `1,234` read as 1.234, a year came back as `2011.0` from a workbook and `2011` from a CSV,
//! and a typed-in number in a date-formatted cell became `9999-12-31`. Each workbook here is
//! built in source so the one property under test is visible.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::Write as _;

use tn_tabular::{Cell, ColumnType, IngestLimits, TabularFormat, TabularTable, parse};

/// A workbook of one sheet. Each row is a list of `(style, raw value)`: style 0 is General,
/// style 1 is a date (`numFmtId` 14). Raw values are written as numbers.
fn workbook(header: &str, rows: &[Vec<(u8, &str)>]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let data: String = std::iter::once(format!(
            r#"<row r="1"><c r="A1" t="inlineStr"><is><t>{header}</t></is></c></row>"#
        ))
        .chain(rows.iter().enumerate().map(|(r, cells)| {
            let cells: String = cells
                .iter()
                .enumerate()
                .map(|(c, (style, v))| {
                    let column = char::from(b'A' + u8::try_from(c).unwrap());
                    format!(r#"<c r="{column}{}" s="{style}"><v>{v}</v></c>"#, r + 2)
                })
                .collect();
            format!(r#"<row r="{}">{cells}</row>"#, r + 2)
        }))
        .collect();
        let parts: [(&str, String); 6] = [
            ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#.to_owned()),
            ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned()),
            ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#.to_owned()),
            ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#.to_owned()),
            ("xl/styles.xml", r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="1"><font><sz val="11"/></font></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>"#.to_owned()),
            ("xl/worksheets/sheet1.xml", format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{data}</sheetData></worksheet>"#)),
        ];
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

fn read(bytes: &[u8], format: TabularFormat) -> TabularTable {
    parse(bytes, format, &IngestLimits::default()).expect("fixture parses")
}

fn column(table: &TabularTable) -> Vec<Cell> {
    table.rows.iter().map(|r| r[0].clone()).collect()
}

#[test]
fn an_xlsx_whole_number_is_an_integer_like_the_csv_of_the_same_data() {
    let xlsx = read(
        &workbook(
            "Year",
            &[vec![(0, "2011")], vec![(0, "2012")], vec![(0, "2013")]],
        ),
        TabularFormat::Xlsx,
    );
    let csv = read(b"Year\n2011\n2012\n2013\n", TabularFormat::Csv);

    assert_eq!(
        column(&xlsx),
        vec![
            Cell::Integer(2011),
            Cell::Integer(2012),
            Cell::Integer(2013)
        ]
    );
    assert_eq!(xlsx.columns[0].inferred_type, ColumnType::Integer);
    assert_eq!(xlsx.columns[0].inferred_type, csv.columns[0].inferred_type);
}

#[test]
fn an_xlsx_number_with_a_fraction_stays_a_float() {
    let t = read(
        &workbook("Rate", &[vec![(0, "2011.5")], vec![(0, "3")]]),
        TabularFormat::Xlsx,
    );
    assert_eq!(column(&t), vec![Cell::Float(2011.5), Cell::Integer(3)]);
    assert_eq!(t.columns[0].inferred_type, ColumnType::Float);
}

#[test]
fn a_date_formatted_cell_holding_an_impossible_serial_is_no_date_and_raises_a_caveat() {
    let t = read(
        &workbook(
            "When",
            &[vec![(1, "1e15")], vec![(1, "-5")], vec![(1, "45000")]],
        ),
        TabularFormat::Xlsx,
    );
    let cells = column(&t);
    let Cell::Text(first) = &cells[0] else {
        panic!("{cells:?}")
    };
    let Cell::Text(second) = &cells[1] else {
        panic!("{cells:?}")
    };
    for text in [first, second] {
        assert!(text.starts_with("#INVALID_DATE:"), "{text}");
        assert!(text != "9999-12-31" && text != "1899-12-31");
    }
    assert_eq!(cells[2], Cell::Text("2023-03-15".to_owned()));
    assert_eq!(t.invalid_dates, 2);
    assert!(t.needs_caveat());
    assert_eq!(t.columns[0].inferred_type, ColumnType::Text);
}

#[cfg(feature = "mcp")]
#[test]
fn the_caveats_name_ambiguous_numbers_and_invalid_dates() {
    let t = read(b"Total\n\"1,234\"\n5\n", TabularFormat::Csv);
    let said = tn_tabular::mcp::caveats(&t, &IngestLimits::default());
    assert!(
        said.iter().any(|c| format!("{c:?}").contains("two ways")),
        "{said:?}"
    );
}

#[test]
fn a_csv_comma_number_is_text_with_a_count_and_never_a_decimal() {
    let t = read(
        b"Total\n\"1,234\"\n\"4 069 681\"\n\"12,5\"\n",
        TabularFormat::Csv,
    );
    assert_eq!(t.ambiguous_numbers, 1);
    assert!(t.needs_caveat());
    assert_eq!(t.columns[0].inferred_type, ColumnType::Text);
    assert_eq!(t.rows[0][0].as_f64(), None);
    assert_eq!(t.rows[1][0].as_f64(), Some(4_069_681.0));
    assert_eq!(t.rows[2][0].as_f64(), Some(12.5));
}

/// The column types of the files in `fixtures/`, as read. The only change from before #196
/// is the two year columns of the ANGED workbook, `2005.0`-style floats that are now
/// integers, which is the intent.
#[test]
fn the_fixture_files_keep_their_column_types() {
    use ColumnType::{Float, Integer, Text};
    let types = |bytes: &[u8], format| {
        read(bytes, format)
            .columns
            .iter()
            .map(|c| c.inferred_type)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        types(
            include_bytes!("../../../fixtures/xlsx/inventaire_ANGED.xlsx"),
            TabularFormat::Xlsx
        ),
        [
            Text, Text, Text, Text, Text, Text, Text, Text, Text, Integer, Integer, Text
        ]
    );
    assert_eq!(
        types(
            include_bytes!("../../../fixtures/csv/agridata_sample.csv"),
            TabularFormat::Csv
        ),
        [Text, Text, Text, Text, Float]
    );
    assert_eq!(
        types(
            include_bytes!("../../../fixtures/tsv/arabic_quoted_tabs.tsv"),
            TabularFormat::Tsv
        ),
        [Text, Text, Integer]
    );
}

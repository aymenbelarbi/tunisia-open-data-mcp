//! A workbook's other sheets are named, and any one of them can be read (TOOL-05).
//!
//! The reader took the first sheet with rows and dropped the other names. Ministry
//! workbooks keep one sheet per year or per governorate, so a file came back as one year
//! of several, and nothing said there were others.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Write as _;

use tn_tabular::{IngestLimits, TabularError, TabularFormat, parse, parse_sheet};

/// An XLSX whose sheets are `(name, rows)`, each row a list of inline strings; a sheet
/// with no rows is written empty.
fn workbook(sheets: &[(&str, &[&[&str]])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let overrides: String = (1..=sheets.len())
            .map(|i| format!(r#"<Override PartName="/xl/worksheets/sheet{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#))
            .collect();
        let entries: String = sheets
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                format!(
                    r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#,
                    n = i + 1
                )
            })
            .collect();
        let rels: String = (1..=sheets.len())
            .map(|i| format!(r#"<Relationship Id="rId{i}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{i}.xml"/>"#))
            .collect();
        let mut parts: Vec<(String, String)> = vec![
            (
                "[Content_Types].xml".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>{overrides}</Types>"#),
            ),
            (
                "_rels/.rels".to_owned(),
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#.to_owned(),
            ),
            (
                "xl/workbook.xml".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets>{entries}</sheets></workbook>"#),
            ),
            (
                "xl/_rels/workbook.xml.rels".to_owned(),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#),
            ),
        ];
        for (i, (_, rows)) in sheets.iter().enumerate() {
            let data: String = rows
                .iter()
                .enumerate()
                .map(|(r, cells)| {
                    let cells: String = cells
                        .iter()
                        .enumerate()
                        .map(|(c, text)| {
                            let column = char::from(b'A' + u8::try_from(c).unwrap());
                            format!(
                                r#"<c r="{column}{row}" t="inlineStr"><is><t>{text}</t></is></c>"#,
                                row = r + 1
                            )
                        })
                        .collect();
                    format!(r#"<row r="{}">{cells}</row>"#, r + 1)
                })
                .collect();
            parts.push((
                format!("xl/worksheets/sheet{}.xml", i + 1),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{data}</sheetData></worksheet>"#),
            ));
        }
        for (name, body) in parts {
            w.start_file(name, opts).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

/// A cover sheet, then a year per sheet: the shape ministry workbooks take.
fn by_year() -> Vec<u8> {
    workbook(&[
        ("Notice", &[]),
        (
            "2022",
            &[
                &["Gouvernorat", "Valeur"],
                &["Tunis", "10"],
                &["Sfax", "12"],
            ],
        ),
        ("2023", &[&["Gouvernorat", "Valeur"], &["Tunis", "11"]]),
    ])
}

#[test]
fn every_sheet_is_named_and_the_first_with_rows_is_read() {
    let table = parse(&by_year(), TabularFormat::Xlsx, &IngestLimits::default()).unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("2022"));
    assert_eq!(table.sheet_names, ["Notice", "2022", "2023"]);
    assert_eq!(table.row_count(), 2);
}

#[test]
fn a_named_sheet_is_read_whatever_its_case() {
    for asked in ["2023", " 2023 "] {
        let table = parse_sheet(
            &by_year(),
            TabularFormat::Xlsx,
            &IngestLimits::default(),
            Some(asked),
        )
        .unwrap();
        assert_eq!(table.sheet_name.as_deref(), Some("2023"), "{asked:?}");
        assert_eq!(table.row_count(), 1);
        assert_eq!(table.sheet_names.len(), 3);
    }
    let named = workbook(&[
        ("Données", &[&["a"], &["1"]]),
        ("Résumé", &[&["b"], &["2"]]),
    ]);
    let table = parse_sheet(
        &named,
        TabularFormat::Xlsx,
        &IngestLimits::default(),
        Some("résumé"),
    )
    .unwrap();
    assert_eq!(table.sheet_name.as_deref(), Some("Résumé"));
}

#[test]
fn a_sheet_that_is_not_there_is_refused_with_the_ones_that_are() {
    let err = parse_sheet(
        &by_year(),
        TabularFormat::Xlsx,
        &IngestLimits::default(),
        Some("2024"),
    )
    .unwrap_err();
    assert!(
        matches!(&err, TabularError::NoSuchSheet { requested: Some(r), available } if r == "2024" && available.len() == 3),
        "{err:?}"
    );
    let message = err.to_string();
    assert!(
        message.contains("`2024`") && message.contains("`2023`"),
        "{message}"
    );

    // The cover sheet exists but holds nothing; asking for it says so.
    let empty = parse_sheet(
        &by_year(),
        TabularFormat::Xlsx,
        &IngestLimits::default(),
        Some("Notice"),
    )
    .unwrap_err();
    assert!(
        empty.to_string().contains("`Notice` holds no rows"),
        "{empty}"
    );

    // A CSV has no sheets to ask for.
    let csv = parse_sheet(
        b"a,b\n1,2\n",
        TabularFormat::Csv,
        &IngestLimits::default(),
        Some("x"),
    )
    .unwrap_err();
    assert!(csv.to_string().contains("no sheets"), "{csv}");
    let plain = parse(b"a,b\n1,2\n", TabularFormat::Csv, &IngestLimits::default()).unwrap();
    assert!(plain.sheet_names.is_empty());
}

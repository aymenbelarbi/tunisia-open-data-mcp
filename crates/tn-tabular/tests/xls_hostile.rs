//! Legacy XLS files built to hurt the reader (#208).
//!
//! calamine copies a shared string into every cell that names it while it opens the file,
//! before any cap here can apply, so a small file can ask for gigabytes. The files below are
//! written by the generator in this test: a BIFF8 workbook inside a compound file.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::{Cursor, Write as _};

use tn_tabular::{IngestLimits, TabularError, TabularFormat, parse};

/// One BIFF record: id, length, data.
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

/// A shared string table holding `strings`, each of 8-bit characters.
fn shared_strings(strings: &[String], references: usize) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&u32::try_from(references).unwrap().to_le_bytes());
    data.extend_from_slice(&u32::try_from(strings.len()).unwrap().to_le_bytes());
    for string in strings {
        data.extend_from_slice(&u16::try_from(string.len()).unwrap().to_le_bytes());
        data.push(0);
        data.extend_from_slice(string.as_bytes());
    }
    record(0x00FC, &data)
}

/// A workbook of one sheet whose cells, 200 to a row, name the shared strings in
/// `references` (an index into `strings` for each cell).
fn workbook_stream(strings: &[String], references: &[u32]) -> Vec<u8> {
    let name = b"Data";
    let boundsheet = |position: u32| {
        let mut data = Vec::new();
        data.extend_from_slice(&position.to_le_bytes());
        data.extend_from_slice(&[0, 0, u8::try_from(name.len()).unwrap(), 0]);
        data.extend_from_slice(name);
        data
    };

    let globals = |position: u32| {
        let mut out = bof(0x0005);
        out.extend(record(0x0042, &1252_u16.to_le_bytes()));
        out.extend(record(0x0085, &boundsheet(position)));
        out.extend(shared_strings(strings, references.len()));
        out.extend(record(0x000A, &[]));
        out
    };
    let position = u32::try_from(globals(0).len()).unwrap();
    let mut stream = globals(position);

    let rows = u32::try_from(references.len() / 200 + 1).unwrap();
    let mut dimensions = Vec::new();
    dimensions.extend_from_slice(&0_u32.to_le_bytes());
    dimensions.extend_from_slice(&rows.to_le_bytes());
    dimensions.extend_from_slice(&0_u16.to_le_bytes());
    dimensions.extend_from_slice(&200_u16.to_le_bytes());
    dimensions.extend_from_slice(&0_u16.to_le_bytes());
    stream.extend(bof(0x0010));
    stream.extend(record(0x0200, &dimensions));
    for (n, string) in references.iter().enumerate() {
        let mut cell = Vec::new();
        cell.extend_from_slice(&u16::try_from(n / 200).unwrap().to_le_bytes());
        cell.extend_from_slice(&u16::try_from(n % 200).unwrap().to_le_bytes());
        cell.extend_from_slice(&0_u16.to_le_bytes());
        cell.extend_from_slice(&string.to_le_bytes());
        stream.extend(record(0x00FD, &cell));
    }
    stream.extend(record(0x000A, &[]));
    stream
}

/// An XLS: the workbook stream inside a compound file.
fn xls(strings: &[String], references: &[u32]) -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let mut stream = file.create_stream("/Workbook").unwrap();
    stream
        .write_all(&workbook_stream(strings, references))
        .unwrap();
    drop(stream);
    file.flush().unwrap();
    file.into_inner().into_inner()
}

/// 8,000 characters, the longest string one BIFF record holds without a continuation.
fn long_string() -> String {
    "Ministry of Agriculture report. ".repeat(300)[..8_000].to_owned()
}

#[test]
fn the_generator_writes_a_workbook_that_reads() {
    let bytes = xls(
        &["header".to_owned(), "value".to_owned()],
        &[0, 0, 1, 1, 1, 1],
    );
    let table = parse(&bytes, TabularFormat::Xls, &IngestLimits::default()).expect("it reads");
    assert!(!table.columns.is_empty());
}

/// CR U06-F02: one 8,000-character string named by many cells. The file holds the string
/// once and each cell costs 14 bytes; calamine copies the string into every cell while it
/// opens the file, so 60,000 cells (a 900 KB file) are 480 MB of text, and the reviewer
/// measured 1.2 MB and 7.7 GB. The text a workbook would be copied into is measured from the
/// shared strings and the cells that name them, before calamine opens it.
#[test]
fn one_long_shared_string_named_by_many_cells_is_refused_before_it_is_copied() {
    let bytes = xls(&[long_string()], &vec![0; 60_000]);
    assert!(bytes.len() < 2 << 20, "the file is {} bytes", bytes.len());

    let error = parse(&bytes, TabularFormat::Xls, &IngestLimits::default()).unwrap_err();
    match error {
        TabularError::TextTooLarge { sheet, limit } => {
            assert_eq!(sheet, "Data");
            assert_eq!(limit, IngestLimits::default().max_uncompressed_bytes);
        }
        other => panic!("expected TextTooLarge, got {other}"),
    }

    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let peak_kib: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .unwrap();
        assert!(
            peak_kib < 300 * 1024,
            "refusing it peaked at {peak_kib} KiB"
        );
    }
}

/// The same shape under a small budget, so the refusal is cheap to see.
#[test]
fn the_budget_is_the_one_the_limits_set() {
    let limits = IngestLimits {
        max_uncompressed_bytes: 1 << 20,
        ..IngestLimits::default()
    };
    let bytes = xls(&[long_string()], &vec![0; 200]);

    assert!(matches!(
        parse(&bytes, TabularFormat::Xls, &limits),
        Err(TabularError::TextTooLarge { .. })
    ));
}

/// The control: a long string named a few times, and many short strings, read.
#[test]
fn a_workbook_whose_text_fits_the_budget_still_reads() {
    let bytes = xls(&[long_string(), "court".to_owned()], &[0, 0, 0, 1, 1, 1]);
    let table = parse(&bytes, TabularFormat::Xls, &IngestLimits::default()).expect("it reads");
    assert!(!table.columns.is_empty());
}

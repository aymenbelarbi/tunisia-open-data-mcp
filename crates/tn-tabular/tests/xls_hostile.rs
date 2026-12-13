//! Legacy XLS files built to hurt the reader (#208).
//!
//! calamine copies a shared string into every cell that names it while it opens the file,
//! before any cap here can apply, so a small file can ask for gigabytes. The files below are
//! written by the generator in this test: a BIFF8 workbook inside a compound file.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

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

// --- the scan reads the workbook as calamine does (#208, review) -------------------------
//
// calamine reads the globals up to their first EOF, reads every string the shared string
// table holds whatever its header says, refuses only a FILEPASS that is not XOR obfuscation,
// and reads each sheet from the offset its BOUNDSHEET gives, once per BOUNDSHEET. Each test
// below is a workbook that calamine copies past the budget but that a scan reading the
// records in order, or trusting the table's header, would pass. The budget is small so a
// scan that misses one costs megabytes, not gigabytes.

/// A sheet substream whose cells name the shared strings in `references`.
fn sheet_body(references: &[u32]) -> Vec<u8> {
    let mut body = bof(0x0010);
    for (n, string) in references.iter().enumerate() {
        body.extend(label_sst(n, *string));
    }
    body.extend(record(0x000A, &[]));
    body
}

/// A `LabelSst` record for cell `n` (200 to a row) naming string `string`.
fn label_sst(n: usize, string: u32) -> Vec<u8> {
    let mut cell = Vec::new();
    cell.extend_from_slice(&u16::try_from(n / 200).unwrap().to_le_bytes());
    cell.extend_from_slice(&u16::try_from(n % 200).unwrap().to_le_bytes());
    cell.extend_from_slice(&0_u16.to_le_bytes());
    cell.extend_from_slice(&string.to_le_bytes());
    record(0x00FD, &cell)
}

/// The workbook globals: BOF, code page, `extra`, a BOUNDSHEET for each `(position, name)`,
/// `sst` and EOF.
fn globals(extra: &[u8], sheets: &[(u32, &str)], sst: &[u8]) -> Vec<u8> {
    let mut out = bof(0x0005);
    out.extend(record(0x0042, &1252_u16.to_le_bytes()));
    out.extend_from_slice(extra);
    for (position, name) in sheets {
        let mut data = Vec::new();
        data.extend_from_slice(&position.to_le_bytes());
        data.extend_from_slice(&[0, 0, u8::try_from(name.len()).unwrap(), 0]);
        data.extend_from_slice(name.as_bytes());
        out.extend(record(0x0085, &data));
    }
    out.extend_from_slice(sst);
    out.extend(record(0x000A, &[]));
    out
}

/// A compound file holding `stream` as its workbook stream.
fn compound(stream: &[u8]) -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let mut out = file.create_stream("/Workbook").unwrap();
    out.write_all(stream).unwrap();
    drop(out);
    file.flush().unwrap();
    file.into_inner().into_inner()
}

/// Globals naming `sheets`, then `between`, then the sheet bodies in order: each
/// BOUNDSHEET points at the body its index names.
fn book(
    extra: &[u8],
    sst: &[u8],
    between: &[u8],
    sheets: &[(&str, usize)],
    bodies: &[Vec<u8>],
) -> Vec<u8> {
    let placeholder: Vec<(u32, &str)> = sheets.iter().map(|&(name, _)| (0, name)).collect();
    let start = globals(extra, &placeholder, sst).len() + between.len();
    let mut offsets = Vec::new();
    let mut at = start;
    for body in bodies {
        offsets.push(u32::try_from(at).unwrap());
        at += body.len();
    }
    let named: Vec<(u32, &str)> = sheets
        .iter()
        .map(|&(name, body)| (offsets[body], name))
        .collect();
    let mut stream = globals(extra, &named, sst);
    stream.extend_from_slice(between);
    for body in bodies {
        stream.extend_from_slice(body);
    }
    compound(&stream)
}

fn one_mib() -> IngestLimits {
    IngestLimits {
        max_uncompressed_bytes: 1 << 20,
        ..IngestLimits::default()
    }
}

/// `strings` as a shared string table whose header says `unique`.
fn shared_strings_saying(strings: &[String], unique: u32) -> Vec<u8> {
    let mut table = shared_strings(strings, 0);
    table[8..12].copy_from_slice(&unique.to_le_bytes());
    table
}

fn expect_text_too_large(bytes: &[u8], sheet: &str) {
    match parse(bytes, TabularFormat::Xls, &one_mib()) {
        Err(TabularError::TextTooLarge { sheet: named, .. }) => assert_eq!(named, sheet),
        Err(other) => panic!("expected TextTooLarge, got {other}"),
        Ok(_) => panic!("calamine copied past the budget and the read succeeded"),
    }
}

fn two_strings() -> Vec<String> {
    vec![long_string(), "court".to_owned()]
}

/// The control for the tests below: a small first sheet, which is the one read, and a
/// second whose 200 cells name the long string (4.8 MB of text against 1 MiB). Only the
/// scan sees the second sheet; the count of kept text does not.
#[test]
fn a_second_sheet_past_the_budget_is_refused_by_name() {
    let bytes = book(
        &[],
        &shared_strings(&two_strings(), 201),
        &[],
        &[("Small", 0), ("Big", 1)],
        &[sheet_body(&[1]), sheet_body(&[0; 200])],
    );
    expect_text_too_large(&bytes, "Big");
}

/// calamine reads strings until the table ends, whatever `cstUnique` says.
#[test]
fn a_shared_string_table_whose_header_says_it_is_empty_is_still_measured() {
    let bytes = book(
        &[],
        &shared_strings_saying(&two_strings(), 0),
        &[],
        &[("Small", 0), ("Big", 1)],
        &[sheet_body(&[1]), sheet_body(&[0; 200])],
    );
    expect_text_too_large(&bytes, "Big");
}

/// calamine reads the globals up to their EOF; a table after it is never read.
#[test]
fn a_shared_string_table_after_the_globals_does_not_replace_the_real_one() {
    let bytes = book(
        &[],
        &shared_strings(&two_strings(), 201),
        &shared_strings(&["x".to_owned()], 1),
        &[("Small", 0), ("Big", 1)],
        &[sheet_body(&[1]), sheet_body(&[0; 200])],
    );
    expect_text_too_large(&bytes, "Big");
}

/// A FILEPASS of type 0 is XOR obfuscation, which calamine does not refuse: it reads on.
#[test]
fn a_filepass_calamine_reads_past_does_not_stop_the_scan() {
    let bytes = book(
        &record(0x002F, &[0, 0, 0, 0, 0, 0]),
        &shared_strings(&two_strings(), 201),
        &[],
        &[("Small", 0), ("Big", 1)],
        &[sheet_body(&[1]), sheet_body(&[0; 200])],
    );
    expect_text_too_large(&bytes, "Big");
}

/// calamine reads a sheet once for each BOUNDSHEET that points at it: three names for one
/// sheet of 40 long cells are three copies (2.9 MB), though the sheet alone is under 1 MiB.
/// The second copy is the one past the budget.
#[test]
fn a_sheet_named_by_several_boundsheets_is_counted_for_each() {
    let bytes = book(
        &[],
        &shared_strings(&two_strings(), 40),
        &[],
        &[("A", 0), ("B", 0), ("C", 0)],
        &[sheet_body(&[0; 40])],
    );
    expect_text_too_large(&bytes, "B");
}

/// A BOUNDSHEET may point inside another record. Read in order, the stream is a few opaque
/// records; read from that offset, as calamine reads it, it is 200 cells naming the long
/// string: each opaque record ends with a record whose length swallows the next one's
/// header.
#[test]
fn a_sheet_hidden_inside_other_records_is_found_at_its_offset() {
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    let mut cells = (0..200).peekable();
    let mut first = true;
    while cells.peek().is_some() {
        let mut data = if first { bof(0x0010) } else { Vec::new() };
        first = false;
        for n in cells.by_ref().take(50) {
            data.extend(label_sst(n, 0));
        }
        if cells.peek().is_some() {
            // Its four bytes are the next opaque record's header.
            data.extend_from_slice(&0x1235_u16.to_le_bytes());
            data.extend_from_slice(&4_u16.to_le_bytes());
        } else {
            data.extend(record(0x000A, &[]));
        }
        chunks.push(record(0x1234, &data));
    }
    let hidden: Vec<u8> = chunks.concat();

    // The sheet starts four bytes into the hidden body, past the first opaque header.
    let small = sheet_body(&[1]);
    let sst = shared_strings(&two_strings(), 201);
    let placeholder = [(0, "Small"), (0, "Big")];
    let start = globals(&[], &placeholder, &sst).len();
    let small_at = u32::try_from(start).unwrap();
    let big_at = u32::try_from(start + small.len() + 4).unwrap();
    let mut stream = globals(&[], &[(small_at, "Small"), (big_at, "Big")], &sst);
    stream.extend(small);
    stream.extend(hidden);

    expect_text_too_large(&compound(&stream), "Big");
}

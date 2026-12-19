//! A BIFF8 workbook inside a compound file, written byte by byte so each test reads its own input
//! (#208). Shared by the hostile-XLS tests and the worker-process tests (#369).

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use std::io::{Cursor, Write as _};

/// One BIFF record: id, length, data.
pub(crate) fn record(id: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&u16::try_from(data.len()).unwrap().to_le_bytes());
    out.extend_from_slice(data);
    out
}

pub(crate) fn bof(kind: u16) -> Vec<u8> {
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
pub(crate) fn shared_strings(strings: &[String], references: usize) -> Vec<u8> {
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
pub(crate) fn workbook_stream(strings: &[String], references: &[u32]) -> Vec<u8> {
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
pub(crate) fn xls(strings: &[String], references: &[u32]) -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let mut stream = file.create_stream("/Workbook").unwrap();
    stream
        .write_all(&workbook_stream(strings, references))
        .unwrap();
    drop(stream);
    file.flush().unwrap();
    file.into_inner().into_inner()
}

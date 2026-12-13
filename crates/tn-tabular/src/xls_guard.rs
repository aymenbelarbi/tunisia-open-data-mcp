//! What a legacy XLS would be copied into, measured before calamine opens it (#208).
//!
//! calamine copies a shared string into every cell that names it while it opens the file,
//! for every sheet, before any cap of this crate can apply. A cell that names a string costs
//! 14 bytes in the file whatever the string's length, so a 1.2 MB workbook of one long string
//! named by every cell was a 2.6 GB table and 7.7 GB resident memory.
//!
//! The workbook stream is read once here, out of the compound file, and walked as calamine
//! walks it: the globals to their first EOF, then each sheet from the offset its BOUNDSHEET
//! gives, once per BOUNDSHEET. The shared string table gives each string's length, each
//! `LabelSst` record names one, and the sum is what calamine would copy. Past the budget the
//! file is refused as [`TabularError::TextTooLarge`], unopened.
//!
//! This duplicates the part of the BIFF layout that matters and nothing else. It is a model
//! of calamine 0.40, and the tests in `tests/xls_hostile.rs` are what keep it true across
//! an upgrade. A file this scan cannot follow is left to calamine, which refuses it or reads
//! it as it would have; the scan only ever adds a refusal.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use crate::error::TabularError;
use crate::format::TabularFormat;

/// BIFF record ids this scan reads.
const BOUNDSHEET: u16 = 0x0085;
const SST: u16 = 0x00FC;
const CONTINUE: u16 = 0x003C;
const LABEL_SST: u16 = 0x00FD;
const BOF: u16 = 0x0809;
const EOF: u16 = 0x000A;
const FILEPASS: u16 = 0x002F;

/// What one character of a string becomes at most when calamine decodes it to UTF-8: three
/// bytes, for a UTF-16 unit in the Basic Multilingual Plane or a euro sign in a 8-bit code
/// page.
const BYTES_PER_CHAR: u64 = 3;

/// Refuse a workbook whose cells would be copied into more than `budget` bytes of text.
///
/// # Errors
///
/// [`TabularError::TextTooLarge`] naming the sheet in which the running total passed the
/// budget, or [`TabularError::Malformed`] for a workbook stream larger than the file that
/// holds it, which no honest compound file has.
pub(crate) fn check(data: &[u8], budget: u64) -> Result<(), TabularError> {
    let Ok(mut file) = cfb::CompoundFile::open(Cursor::new(data)) else {
        return Ok(());
    };
    let Ok(mut stream) = file
        .open_stream("Workbook")
        .or_else(|_| file.open_stream("Book"))
    else {
        return Ok(());
    };
    // Every stream's sectors belong to it alone, so an honest stream is smaller than its
    // file. One that claims more shares sectors with itself, and is not read further.
    let limit = u64::try_from(data.len()).unwrap_or(u64::MAX);
    let mut workbook = Vec::new();
    if stream
        .by_ref()
        .take(limit.saturating_add(1))
        .read_to_end(&mut workbook)
        .is_err()
    {
        return Ok(());
    }
    if u64::try_from(workbook.len()).unwrap_or(u64::MAX) > limit {
        return Err(TabularError::Malformed {
            format: TabularFormat::Xls,
            detail: "the workbook stream is larger than the file that holds it".to_owned(),
        });
    }
    scan(&workbook, budget)
}

/// Walk a workbook stream as calamine 0.40 reads it.
///
/// calamine reads the globals from the start of the stream to their first EOF: the shared
/// string table it keeps is the last one before that EOF, and a FILEPASS stops it only when
/// it is not XOR obfuscation (type 0). It then reads each sheet from the offset its
/// BOUNDSHEET gives, once for each BOUNDSHEET, to the sheet's EOF, skipping the cells of
/// substreams nested in it (embedded charts). A walk of the records in stream order would
/// see neither a sheet two BOUNDSHEETs share nor one that starts inside another record, so
/// this follows the offsets too.
fn scan(stream: &[u8], budget: u64) -> Result<(), TabularError> {
    let mut at = 0_usize;
    let mut strings: Vec<u32> = Vec::new();
    let mut sheets: Vec<(usize, String)> = Vec::new();
    while let Some((id, data, end)) = record_at(stream, at) {
        at = end;
        match id {
            // Encrypted, which calamine refuses unread; type 0 it reads on.
            FILEPASS if le16(Some(data)) != Some(0) => return Ok(()),
            BOUNDSHEET => {
                if let Some(position) = le32(Some(data)) {
                    let position = usize::try_from(position).unwrap_or(usize::MAX);
                    sheets.push((position, sheet_name(data)));
                }
            }
            SST => {
                let mut parts: Vec<&[u8]> = vec![data];
                while let Some((CONTINUE, more, after)) = record_at(stream, at) {
                    parts.push(more);
                    at = after;
                }
                strings = string_lengths(&parts);
            }
            EOF => break,
            _ => {}
        }
    }

    // A sheet named by several BOUNDSHEETs is copied once for each; it is walked once.
    let mut walked: HashMap<usize, u64> = HashMap::new();
    let mut total: u64 = 0;
    for (position, name) in sheets {
        let text = *walked
            .entry(position)
            .or_insert_with(|| sheet_text(stream, position, &strings, budget));
        total = total.saturating_add(text);
        if total > budget {
            return Err(TabularError::TextTooLarge {
                sheet: name,
                limit: budget,
            });
        }
    }
    Ok(())
}

/// The text calamine copies into the cells of the sheet that starts at `position`, at
/// [`BYTES_PER_CHAR`] a character; the walk stops once it is past `budget`.
fn sheet_text(stream: &[u8], position: usize, strings: &[u32], budget: u64) -> u64 {
    let mut at = position;
    let mut text: u64 = 0;
    let mut seen_bof = false;
    let mut nested = 0_usize;
    while let Some((id, data, end)) = record_at(stream, at) {
        at = end;
        if nested > 0 {
            match id {
                BOF => nested += 1,
                EOF => nested -= 1,
                _ => {}
            }
            continue;
        }
        match id {
            BOF if seen_bof => nested += 1,
            BOF => seen_bof = true,
            EOF => break,
            LABEL_SST => {
                let chars = le32(data.get(6..))
                    .and_then(|index| usize::try_from(index).ok())
                    .and_then(|index| strings.get(index))
                    .copied()
                    .unwrap_or(0);
                text = text.saturating_add(u64::from(chars) * BYTES_PER_CHAR);
                if text > budget {
                    break;
                }
            }
            _ => {}
        }
    }
    text
}

/// The record at `at`: its id, its data and where the next begins; `None` at the end, or at
/// a record the stream is too short to hold.
fn record_at(stream: &[u8], at: usize) -> Option<(u16, &[u8], usize)> {
    let header = stream.get(at..)?;
    let id = le16(Some(header))?;
    let length = usize::from(le16(header.get(2..))?);
    let start = at + 4;
    let end = start.checked_add(length)?;
    Some((id, stream.get(start..end)?, end))
}

/// The little-endian `u16` at the start of `bytes`.
fn le16(bytes: Option<&[u8]>) -> Option<u16> {
    let pair: [u8; 2] = bytes?.get(..2)?.try_into().ok()?;
    Some(u16::from_le_bytes(pair))
}

/// The little-endian `u32` at the start of `bytes`.
fn le32(bytes: Option<&[u8]>) -> Option<u32> {
    let quad: [u8; 4] = bytes?.get(..4)?.try_into().ok()?;
    Some(u32::from_le_bytes(quad))
}

/// A `BoundSheet8` record's sheet name.
fn sheet_name(data: &[u8]) -> String {
    let chars = usize::from(data.get(6).copied().unwrap_or(0));
    let wide = data.get(7).is_some_and(|f| f & 1 == 1);
    let text = data.get(8..).unwrap_or_default();
    if wide {
        let units: Vec<u16> = text
            .chunks_exact(2)
            .take(chars)
            .filter_map(|c| le16(Some(c)))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        text.iter().take(chars).map(|&b| char::from(b)).collect()
    }
}

/// The length in characters of each string of a shared string table, whose text may run on
/// into `CONTINUE` records (`parts`; the first is the table's own record).
///
/// A string that stops at the end of a record resumes in the next with one more byte: the
/// flag that says whether the characters that follow are 8-bit or 16-bit. Anything else the
/// table holds crosses a record boundary without it. A table the scan cannot follow ends the
/// list where it was; the strings read so far are still counted.
fn string_lengths(parts: &[&[u8]]) -> Vec<u32> {
    let mut reader = Parts::new(parts);
    let mut lengths = Vec::new();
    // cstTotal and cstUnique, which calamine skips: it reads strings until the table ends,
    // whatever the header says, so the scan does too.
    if !reader.skip(8) {
        return lengths;
    }
    while reader.current().is_some() {
        let Some(chars) = reader.u16() else { break };
        let Some(flags) = reader.u8() else { break };
        let runs = if flags & 0x08 == 0 {
            0
        } else {
            match reader.u16() {
                Some(runs) => usize::from(runs),
                None => break,
            }
        };
        let extension = if flags & 0x04 == 0 {
            0
        } else {
            match reader.u32() {
                Some(size) => usize::try_from(size).unwrap_or(usize::MAX),
                None => break,
            }
        };
        if !reader.characters(usize::from(chars), flags & 0x01 == 1) {
            break;
        }
        if !reader.skip(runs.saturating_mul(4)) || !reader.skip(extension) {
            break;
        }
        lengths.push(u32::from(chars));
    }
    lengths
}

/// A cursor over the data of consecutive records.
struct Parts<'a> {
    parts: &'a [&'a [u8]],
    part: usize,
    at: usize,
}

impl<'a> Parts<'a> {
    fn new(parts: &'a [&'a [u8]]) -> Self {
        Self {
            parts,
            part: 0,
            at: 0,
        }
    }

    /// The bytes left in the current record, moving on past a finished one.
    fn current(&mut self) -> Option<&'a [u8]> {
        loop {
            let part = self.parts.get(self.part)?;
            if self.at < part.len() {
                return part.get(self.at..);
            }
            self.part += 1;
            self.at = 0;
        }
    }

    fn u8(&mut self) -> Option<u8> {
        let byte = *self.current()?.first()?;
        self.at += 1;
        Some(byte)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes([self.u8()?, self.u8()?]))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes([
            self.u8()?,
            self.u8()?,
            self.u8()?,
            self.u8()?,
        ]))
    }

    /// Step over `count` bytes, across records. False when the table ends first.
    fn skip(&mut self, mut count: usize) -> bool {
        while count > 0 {
            let Some(rest) = self.current() else {
                return false;
            };
            let step = rest.len().min(count);
            self.at += step;
            count -= step;
        }
        true
    }

    /// Step over `count` characters, 16-bit when `wide`. A record that ends inside them is
    /// continued by one flag byte, which also says whether the rest are 8-bit or 16-bit.
    fn characters(&mut self, count: usize, wide: bool) -> bool {
        let mut left = count;
        let mut wide = wide;
        loop {
            if left == 0 {
                return true;
            }
            let width = if wide { 2 } else { 1 };
            if let Some(part) = self.parts.get(self.part)
                && self.at < part.len()
            {
                let step = ((part.len() - self.at) / width).min(left);
                self.at += step * width;
                left -= step;
                if left == 0 {
                    return true;
                }
            }
            // Characters remain and this record is spent: the next begins with the flag.
            self.part += 1;
            self.at = 0;
            let Some(flag) = self.parts.get(self.part).and_then(|p| p.first()) else {
                return false;
            };
            wide = flag & 0x01 == 1;
            self.at = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn header(total: u32, unique: u32) -> Vec<u8> {
        [total.to_le_bytes(), unique.to_le_bytes()].concat()
    }

    fn string(chars: u16, flags: u8) -> Vec<u8> {
        let mut out = chars.to_le_bytes().to_vec();
        out.push(flags);
        out
    }

    #[test]
    fn strings_within_one_record_are_measured_by_their_characters() {
        let mut table = header(3, 2);
        table.extend(string(5, 0));
        table.extend_from_slice(b"hello");
        table.extend(string(2, 1));
        table.extend_from_slice(&[0x41, 0, 0x42, 0]);
        assert_eq!(string_lengths(&[&table]), vec![5, 2]);
    }

    #[test]
    fn a_string_that_runs_into_the_next_record_resumes_after_its_flag() {
        // Ten 8-bit characters, six in the first record; the continuation says the other
        // four are 16-bit, which takes eight bytes; a second string follows.
        let mut first = header(2, 2);
        first.extend(string(10, 0));
        first.extend_from_slice(b"abcdef");
        let mut second = vec![1];
        second.extend_from_slice(&[0x41, 0, 0x42, 0, 0x43, 0, 0x44, 0]);
        second.extend(string(3, 0));
        second.extend_from_slice(b"xyz");
        assert_eq!(string_lengths(&[&first, &second]), vec![10, 3]);
    }

    #[test]
    fn a_record_that_ends_exactly_where_the_next_string_begins_has_no_flag() {
        let mut first = header(2, 2);
        first.extend(string(2, 0));
        first.extend_from_slice(b"ab");
        let mut second = string(4, 0);
        second.extend_from_slice(b"wxyz");
        assert_eq!(string_lengths(&[&first, &second]), vec![2, 4]);
    }

    #[test]
    fn rich_text_runs_and_phonetic_data_are_stepped_over() {
        let mut table = header(2, 2);
        // Rich (0x08) and phonetic (0x04): run count, extension size, characters, runs, data.
        table.extend(string(3, 0x0C));
        table.extend_from_slice(&2_u16.to_le_bytes());
        table.extend_from_slice(&5_u32.to_le_bytes());
        table.extend_from_slice(b"abc");
        table.extend_from_slice(&[0; 8]);
        table.extend_from_slice(&[9; 5]);
        table.extend(string(1, 0));
        table.extend_from_slice(b"z");
        assert_eq!(string_lengths(&[&table]), vec![3, 1]);
    }

    #[test]
    fn a_table_that_stops_short_keeps_the_strings_read_so_far() {
        let mut table = header(3, 3);
        table.extend(string(2, 0));
        table.extend_from_slice(b"ab");
        table.extend(string(9, 0));
        table.extend_from_slice(b"short");
        assert_eq!(string_lengths(&[&table]), vec![2]);
    }

    #[test]
    fn a_workbook_stream_that_is_not_biff_is_left_to_calamine() {
        assert!(scan(&[0xFF; 64], 1).is_ok());
        assert!(scan(&[], 1).is_ok());
    }
}

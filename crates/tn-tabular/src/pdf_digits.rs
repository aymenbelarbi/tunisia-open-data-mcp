//! Digits that a font's character map names wrongly, named by their codes instead.
//!
//! Word 2007 and 2013 can write the map of a composite font from the text of a line in Arabic, which
//! runs the other way than its glyphs. A page then shows `2017`, and the map says that the glyph of
//! `2` is a `7` and that of `0` a `1`. One map serves the whole document, so every other number in that
//! font is wrong too, and nothing in the text tells. The ministry of finance's half-yearly budget
//! reports of 2017 to 2020 are such files (#578).
//!
//! These fonts keep the glyph numbers of the fonts they come from, and use them as codes. There the
//! signs of ASCII stand side by side from the space on, so `0` is 16 codes after the space: at 19 in
//! nearly every font, because the space is at 3. Calibri has its digits from 1004 on. In 188 PDFs
//! measured on 2026-12-28, the codes 19 to 28 of 1,379 composite fonts were `0` to `9` in this order.
//! In 64 others the map had them in no order, and the pages show that the codes are right.
//!
//! The document is corrected in memory, before any page is read.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId};

use crate::pdf_guard::{Meter, Refusal};

/// The code of the space in most fonts: the first three glyphs are not drawn.
const SPACE: u32 = 3;

/// How many signs of ASCII have a glyph, from the space to `~`.
const ASCII_SIGNS: u32 = 95;

/// The codes of a composite font are two bytes long.
const LAST_CODE: u32 = 0xFFFF;

/// The code of `0` in Calibri.
const ZERO_IN_CALIBRI: u32 = 1004;

/// The most codes one map may name, by ranges or one by one: four times as many as a font can have.
/// A few bytes name 65,536 codes, so a map with more is left as it is.
const MAX_ENTRIES: usize = 262_144;

/// How deep in one object a font is looked for.
const MAX_DEPTH: usize = 8;

/// Correct the maps of the document's composite fonts that name digits in the wrong order.
pub(crate) fn name_by_code(doc: &mut Document, meter: &mut Meter) -> Result<(), Refusal> {
    let mut maps = BTreeSet::new();
    for object in doc.objects.values() {
        composite_fonts(object, 0, &mut |_, map| {
            maps.insert(map);
        });
    }
    for id in maps {
        let Some(Object::Stream(stream)) = doc.objects.get_mut(&id) else {
            continue;
        };
        let map = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        let corrected = corrections(&entries(&map));
        if corrected.is_empty() {
            continue;
        }
        let Some(end) = map.windows(7).rposition(|word| word == b"endcmap") else {
            continue;
        };
        let mut more = format!("{} beginbfchar\n", corrected.len());
        for (code, sign) in corrected {
            more.push_str(&format!("<{code:04X}> <{sign:04X}>\n"));
        }
        more.push_str("endbfchar\n");
        meter.charge(map.len().saturating_add(more.len()))?;
        // A later entry for a code replaces an earlier one.
        let mut map = map;
        map.splice(end..end, more.into_bytes());
        stream.set_plain_content(map);
    }
    Ok(())
}

/// Find the composite fonts inside one object: each with the map from its glyph numbers to signs.
pub(crate) fn composite_fonts(
    object: &Object,
    depth: usize,
    found: &mut impl FnMut(&Dictionary, ObjectId),
) {
    if depth > MAX_DEPTH {
        return;
    }
    let entries = match object {
        Object::Dictionary(entries) => entries,
        Object::Stream(stream) => &stream.dict,
        Object::Array(items) => {
            for item in items {
                composite_fonts(item, depth + 1, found);
            }
            return;
        }
        _ => return,
    };
    let named = |key: &[u8], name: &[u8]| {
        entries
            .get(key)
            .and_then(Object::as_name)
            .is_ok_and(|n| n == name)
    };
    if named(b"Subtype", b"Type0")
        && named(b"Encoding", b"Identity-H")
        && let Ok(Object::Reference(map)) = entries.get(b"ToUnicode")
    {
        found(entries, *map);
    }
    for (_, value) in entries {
        composite_fonts(value, depth + 1, found);
    }
}

/// The codes whose sign the map has wrong, each with the right one. Empty when the map is right, or
/// when the codes are not known to be the glyph numbers of an ordinary font.
fn corrections(map: &BTreeMap<u32, u32>) -> Vec<(u32, u32)> {
    let space = map
        .iter()
        .find(|(_, sign)| **sign == 0x20)
        .map(|(code, _)| *code);
    let first = space.unwrap_or(SPACE);
    let zero = first + 0x10;
    // The signs of ASCII the map has for these codes, each with the one its code stands for.
    let signs: Vec<(u32, u32, u32)> = map
        .range(first..first + ASCII_SIGNS)
        .filter(|(_, sign)| **sign < 0x80)
        .map(|(code, sign)| (*code, *sign, code - first + 0x20))
        .collect();
    let beside: Vec<bool> = signs
        .iter()
        .filter(|(code, ..)| !(zero..zero + 10).contains(code))
        .map(|(_, sign, right)| sign == right)
        .collect();
    let in_place = beside.iter().filter(|right| **right).count();
    let common_order = (in_place > 1 && in_place * 2 > beside.len())
        // Few signs beside the digits: then ten codes with digits alone are the ten digits, unless
        // there is no space to tell where they begin and other codes have digits too.
        || (only_digits(map, zero)
            && (space.is_some()
                || signs
                    .iter()
                    .all(|(code, sign, _)| !is_digit(*sign) || (zero..zero + 10).contains(code))));
    let mut corrected = Vec::new();
    let misnamed = |(_, sign, right): &(u32, u32, u32)| is_digit(*right) && sign != right;
    if common_order && signs.iter().any(misnamed) {
        // Every sign of ASCII has its place, so the comma is put right as well.
        corrected.extend(
            signs
                .iter()
                .filter(|(_, sign, right)| sign != right)
                .map(|(code, _, right)| (*code, *right)),
        );
    }
    if first == SPACE && only_digits(map, ZERO_IN_CALIBRI) {
        corrected.extend(
            (0..10)
                .map(|n| (ZERO_IN_CALIBRI + n, 0x30 + n))
                .filter(|(code, sign)| map.get(code).is_some_and(|named| named != sign)),
        );
    }
    corrected
}

fn is_digit(sign: u32) -> bool {
    (0x30..=0x39).contains(&sign)
}

/// Whether the map has at least two of the ten codes from `zero` on, all of them as digits.
fn only_digits(map: &BTreeMap<u32, u32>, zero: u32) -> bool {
    let ten = map.range(zero..zero + 10);
    ten.clone().count() > 1 && ten.clone().all(|(_, sign)| is_digit(*sign))
}

/// The entries of a map that give one sign to a code. What cannot be read is passed over.
pub(crate) fn entries(map: &[u8]) -> BTreeMap<u32, u32> {
    let mut found = BTreeMap::new();
    let mut named: usize = 0;
    let mut words = Words(map);
    while let Some(word) = words.next() {
        match word {
            Word::Name(b"beginbfchar") => {
                while let (Some(Word::Hex(code)), Some(Word::Hex(sign))) =
                    (words.next(), words.next())
                {
                    note(&mut found, number(code), sign);
                }
            }
            Word::Name(b"beginbfrange") => {
                while let (Some(Word::Hex(first)), Some(Word::Hex(last))) =
                    (words.next(), words.next())
                {
                    let codes = number(first)..=number(last).min(LAST_CODE);
                    named = named.saturating_add(codes.clone().count());
                    if named > MAX_ENTRIES {
                        return BTreeMap::new();
                    }
                    match words.next() {
                        Some(Word::Hex(sign)) if sign.len() == 4 => {
                            for (n, code) in codes.enumerate() {
                                let next = u32::try_from(n).unwrap_or(0);
                                found.insert(code, number(sign).saturating_add(next));
                            }
                        }
                        Some(Word::Name(b"[")) => {
                            for code in codes {
                                match words.next() {
                                    Some(Word::Hex(sign)) => note(&mut found, code, sign),
                                    _ => break,
                                }
                            }
                            // The bracket that closes the list, unless the list was too short.
                            words.skip_past(b']');
                        }
                        _ => break,
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// One sign for one code. A glyph for two letters is no digit, and no code of ASCII.
fn note(found: &mut BTreeMap<u32, u32>, code: u32, sign: &[u8]) {
    if code > LAST_CODE {
        return;
    }
    if sign.len() == 4 {
        found.insert(code, number(sign));
    } else {
        found.remove(&code);
    }
}

fn number(hex: &[u8]) -> u32 {
    std::str::from_utf8(hex)
        .ok()
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .unwrap_or(u32::MAX)
}

enum Word<'a> {
    Hex(&'a [u8]),
    Name(&'a [u8]),
}

/// The words of a character map, as far as its entries need them.
struct Words<'a>(&'a [u8]);

impl<'a> Words<'a> {
    fn next(&mut self) -> Option<Word<'a>> {
        let bytes = self.0.trim_ascii_start();
        let (word, rest) = match bytes.first()? {
            b'<' => {
                let end = bytes.iter().position(|b| *b == b'>')?;
                (Word::Hex(bytes.get(1..end)?), bytes.get(end + 1..)?)
            }
            b'[' | b']' | b'>' => (Word::Name(bytes.get(..1)?), bytes.get(1..)?),
            _ => {
                let end = bytes
                    .iter()
                    .position(|b| b.is_ascii_whitespace() || b"<>[]".contains(b))
                    .unwrap_or(bytes.len());
                (Word::Name(bytes.get(..end)?), bytes.get(end..)?)
            }
        };
        self.0 = rest;
        Some(word)
    }

    fn skip_past(&mut self, mark: u8) {
        if let Some(at) = self.0.iter().position(|b| *b == mark) {
            self.0 = self.0.get(at + 1..).unwrap_or_default();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::{MAX_ENTRIES, corrections, entries};

    /// The four forms of an entry, and signs of two letters, which name no digit.
    #[test]
    fn the_entries_of_a_map_are_read() {
        let map = b"/CIDInit /ProcSet findresource begin << /Registry (Adobe) >> def\n\
            1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
            3 beginbfchar <0003> <0020> <0014><00660069> <0015> <0032>\nendbfchar\n\
            2 beginbfrange <0016> <0018> <0033>\n<0019> <001A> [<0036> <00370037>] endbfrange\n\
            endcmap";
        let found: Vec<(u32, u32)> = entries(map).into_iter().collect();
        let expected = [
            (3, 0x20),
            (0x15, 0x32),
            (0x16, 0x33),
            (0x17, 0x34),
            (0x18, 0x35),
            (0x19, 0x36),
        ];
        assert_eq!(found, expected);
        assert!(corrections(&entries(map)).is_empty());
    }

    /// Broken maps end the reading and nothing else.
    #[test]
    fn a_broken_map_is_passed_over() {
        for map in [
            &b"beginbfchar"[..],
            b"beginbfchar <0013",
            b"beginbfchar <0013> <0031> <00",
            b"beginbfrange <0013> <0014> [<0030>",
            b"beginbfrange <0013> <0014> <0030> <0015> >",
            b"beginbfrange <FFFFFFFFFF> <FFFFFFFFFF> <0031> endbfrange",
            b"beginbfchar <FFFFFFFF> <0020> <zz> <0031> endbfchar",
            b"beginbfrange <FFFE> <FFFFFF> <0020> endbfrange",
        ] {
            assert!(corrections(&entries(map)).is_empty());
        }
    }

    /// A few bytes can name every code there is, again and again.
    #[test]
    fn a_map_that_names_too_many_codes_is_left_alone() {
        let mut map = String::from("9 beginbfrange ");
        for _ in 0..=MAX_ENTRIES / 0x1_0000 {
            let _ = write!(map, "<0000> <FFFF> <0031> ");
        }
        assert!(entries(map.as_bytes()).is_empty());
    }
}

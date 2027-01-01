//! Arabic letters of the Sultan fonts, whose character maps name Latin signs instead (#657).
//!
//! These fonts keep the shapes of Arabic letters under the codes of Latin ones, so a page shows
//! `الهوارية` and its text is `íè…]çã]`. In 2026 the agriculture observatory drew the names
//! of the stations with them in 96 of its rainfall reports.
//!
//! What the maps say differs from file to file: one glyph is `…` in most of them and `Ñ` in five. The
//! glyph numbers do not differ. In the 122 fonts of these reports, read on 2026-12-29, a
//! number draws one shape in every normal font and the same letters in every bold one. The table
//! was read from those shapes, and the names it gives were compared with the reports that have the
//! same names in other fonts.
//!
//! The document is corrected in memory, before any page is read.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use tn_mcp_common::MISSING_LETTER;

use crate::pdf_digits::{composite_fonts, entries};
use crate::pdf_guard::{Meter, Refusal};

/// The names of these fonts, without the tag of a subset.
const FONTS: [&[u8]; 4] = [
    b"Sultannormal",
    b"Sultanbold",
    b"Sultan-normal",
    b"Sultan-bold",
];

/// The glyphs seen, each with its letters in the order they are read.
const LETTERS: [(u32, &str); 118] = [
    (3, " "),
    (4, "لله"),
    (8, "لم"),
    (15, "لمح"),
    (20, "بر"),
    (21, "تر"),
    (22, "ير"),
    (25, "له"),
    (29, "ني"),
    (30, " "),
    (38, "("),
    (39, ")"),
    (43, "-"),
    (63, "ا"),
    (64, "ا"),
    (65, "أ"),
    (71, "ب"),
    (72, "ب"),
    (73, "ب"),
    (74, "ب"),
    (75, "ت"),
    (76, "ت"),
    (77, "ت"),
    (78, "ت"),
    (79, "ث"),
    (80, "ث"),
    (82, "ث"),
    (83, "ج"),
    (84, "ج"),
    (86, "ج"),
    (87, "ح"),
    (88, "ح"),
    (90, "ح"),
    (92, ","),
    (93, "ـ"),
    (95, "خ"),
    (96, "خ"),
    (97, "خ"),
    (98, "د"),
    (99, "د"),
    (100, "ذ"),
    (101, "ذ"),
    (102, "ر"),
    (103, "ر"),
    (104, "ز"),
    (105, "ز"),
    (106, "س"),
    (107, "س"),
    (108, "س"),
    (109, "س"),
    (110, "ش"),
    (111, "ش"),
    (112, "ش"),
    (113, "ش"),
    (114, "ص"),
    (115, "ص"),
    (116, "ص"),
    (117, "ص"),
    (119, "ض"),
    (124, "ط"),
    (126, "بح"),
    (131, "لج"),
    (132, "لح"),
    (133, "لخ"),
    (134, "مج"),
    (136, "مخ"),
    (145, "ين"),
    (148, "تم"),
    (152, "حم"),
    (153, "خم"),
    (154, "لم"),
    (158, "ط"),
    (160, "ظ"),
    (163, "ع"),
    (164, "ع"),
    (167, "غ"),
    (168, "غ"),
    (171, "ف"),
    (172, "ف"),
    (173, "ف"),
    (174, "ف"),
    (175, "ق"),
    (176, "ق"),
    (177, "ق"),
    (178, "ق"),
    (179, "ك"),
    (180, "ك"),
    (181, "ك"),
    (183, "ل"),
    (184, "ل"),
    (185, "ل"),
    (186, "ل"),
    (187, "م"),
    (188, "م"),
    (189, "م"),
    (190, "م"),
    (191, "ن"),
    (192, "ن"),
    (193, "ن"),
    (194, "ن"),
    (195, "ه"),
    (196, "ه"),
    (199, "و"),
    (200, "و"),
    (201, "ي"),
    (202, "ي"),
    (203, "ي"),
    (204, "ي"),
    (205, "ة"),
    (206, "ة"),
    (208, "ى"),
    (209, "ء"),
    (210, "ئ"),
    (211, "ئ"),
    (216, "لا"),
    (217, "لا"),
    (218, "لأ"),
    (237, "ط"),
];

/// Give the fonts of this family a map to the letters they draw.
///
/// A font whose map already names an Arabic letter is left as it is, and so is a map that a font of
/// another name uses too. A glyph the table lacks becomes a gap in its word.
pub(crate) fn name_letters(doc: &mut Document, meter: &mut Meter) -> Result<(), Refusal> {
    let mut maps: BTreeSet<ObjectId> = BTreeSet::new();
    let mut of_others: BTreeSet<ObjectId> = BTreeSet::new();
    for object in doc.objects.values() {
        composite_fonts(object, 0, &mut |font, map| {
            if is_sultan(font) {
                maps.insert(map);
            } else {
                of_others.insert(map);
            }
        });
    }
    for id in maps.difference(&of_others) {
        let Some(Object::Stream(stream)) = doc.objects.get_mut(id) else {
            continue;
        };
        let map = stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone());
        let named = entries(&map);
        if named.values().any(|sign| is_arabic(*sign)) {
            continue;
        }
        let letters = map_of(&named);
        meter.charge(map.len().saturating_add(letters.len()))?;
        *stream = Stream::new(Dictionary::new(), letters.into_bytes());
    }
    Ok(())
}

/// Whether a font is of this family by its name.
fn is_sultan(font: &Dictionary) -> bool {
    font.get(b"BaseFont")
        .and_then(Object::as_name)
        .is_ok_and(|name| {
            let name = match name.get(6) {
                Some(b'+') => name.get(7..).unwrap_or_default(),
                _ => name,
            };
            FONTS.contains(&name)
        })
}

fn is_arabic(sign: u32) -> bool {
    matches!(sign, 0x0600..=0x06FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFC)
}

/// The table as a character map, with a gap for each glyph that only the font's own map names.
fn map_of(named: &BTreeMap<u32, u32>) -> String {
    let mut signs: BTreeMap<u32, String> = named
        .keys()
        .map(|code| (*code, MISSING_LETTER.to_string()))
        .collect();
    signs.extend(LETTERS.map(|(code, letters)| (code, letters.to_owned())));
    let mut map = format!(
        "begincmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
         {} beginbfchar\n",
        signs.len()
    );
    for (code, letters) in signs {
        map.push_str(&format!("<{code:04X}> <"));
        for unit in letters.encode_utf16() {
            map.push_str(&format!("{unit:04X}"));
        }
        map.push_str(">\n");
    }
    map.push_str("endbfchar\nendcmap\n");
    map
}

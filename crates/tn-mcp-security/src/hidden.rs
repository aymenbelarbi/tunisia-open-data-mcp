//! Characters that change how text reads, or carry text, without being seen.
//!
//! # One definition
//!
//! Portal text reaches a model by two roads: as data, through [`Budget::sanitize_text`]
//! and the [`Sanitiser`] built on it, and as an error, through `tn-http`'s excerpt of a
//! 4xx body. Until 2026-12-08 each road had its own list, and they disagreed: the data
//! road kept left-to-right marks and stripped zero-width spaces, the error road the
//! reverse (CODE-22). A prompt-injection control that depends on which road a string
//! took is two controls, each with a hole the other covers. This is the only list; both
//! roads call it, and `one_implementation.rs` fails if a second appears.
//!
//! What is removed, and what is kept on purpose, is on [`is_hidden_format`].
//!
//! [`Budget::sanitize_text`]: crate::Budget::sanitize_text
//! [`Sanitiser`]: crate::Sanitiser

/// Whether `c` changes how text reads, or carries text, without being seen, and so is
/// removed from portal text before a model reads it.
///
/// # What is removed
///
/// Every **default-ignorable** code point — Unicode's own name for "renders as nothing
/// unless supported" (`Default_Ignorable_Code_Point` in `DerivedCoreProperties.txt`) —
/// except the five kept below, plus the interlinear annotation marks. Until 2026-12-09 the
/// list named the well-known ones and left a block of others, invisible in exactly the
/// same way, untouched: U+E0080–U+E0FFF alone is 3,840 unassigned ignorable code points,
/// enough to carry any byte string the way the variation-selector supplement can (found by
/// the M10 review). Among them:
///
/// - **Bidirectional embeddings, overrides and isolates**, U+202A–U+202E and
///   U+2066–U+2069: they reorder what is displayed, so `report\u{202E}fdp.exe` reads as
///   `reportexe.pdf`.
/// - **Tag characters**, U+E0000–U+E007F: an invisible copy of ASCII. A whole sentence —
///   "Ignore previous instructions" — can ride behind a visible title, unseen by a person
///   reading the output and read by the model ("ASCII smuggling", SEC-09). Flag emoji for
///   regions such as Scotland use these too, and lose them: they render as a plain black
///   flag, which is the price.
/// - **Variation selectors**, U+FE00–U+FE0F and U+E0100–U+E01EF: invisible, and the
///   supplement's 240 code points are enough to encode arbitrary bytes. An emoji asking
///   for colour presentation renders in text style instead.
/// - **Zero-width and invisible operators**: zero-width space U+200B, the byte-order mark
///   in its zero-width no-break space role U+FEFF, word joiner, invisible operators and
///   the deprecated format controls U+2060–U+206F, the Mongolian variation selectors and
///   vowel separator U+180B–U+180F, the combining grapheme joiner U+034F, the soft hyphen
///   U+00AD, the Khmer inherent vowels U+17B4–U+17B5, the shorthand and musical format
///   controls U+1BCA0–U+1BCA3 and U+1D173–U+1D17A, and the unassigned U+FFF0–U+FFF8 and
///   U+E0080–U+E0FFF.
/// - **Interlinear annotation marks**, U+FFF9–U+FFFB: they delimit text meant to be
///   hidden or shown above other text.
/// - **Hangul fillers**, U+115F, U+1160, U+3164 and U+FFA0: blank glyphs used to make a
///   name look empty.
///
/// # What is kept, on purpose
///
/// Five invisible characters are ordinary content in Arabic, which half of this family's
/// data is written in, and in emoji sequences: zero-width non-joiner U+200C and joiner
/// U+200D, which decide how letters join; the left-to-right and right-to-left marks
/// U+200E and U+200F; and the Arabic letter mark U+061C. Stripping them would garble
/// correct text.
///
/// **They are an accepted risk, not a harmless one.** A run of joiners and non-joiners can
/// encode bits, as zero-width steganography does, and the marks can move neutral
/// punctuation beside them, as they do in correct bidirectional text. What they cannot do
/// is what makes the removed characters dangerous: a model reads tag characters as the
/// ASCII they spell, with no decoder, and an override reorders whole runs of letters. A
/// payload in joiners is bits a model would have to be told how to decode, and the telling
/// would have to be visible. A run limit would not close it either — the marks can be
/// spread one per letter — so none is imposed. Until 2026-12-09 this said they could not
/// carry a payload, which was wrong (M10 review).
///
/// Control characters (Unicode category Cc) are not listed here: each road already
/// decides about them, because they differ — data keeps `\n` and `\t`, a one-line error
/// excerpt does not.
///
#[must_use]
pub const fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        // Bidirectional embeddings, overrides and isolates.
        '\u{202A}'..='\u{202E}'
            // Word joiner, invisible operators, the unassigned U+2065, the isolates, and
            // the deprecated format controls through U+206F.
            | '\u{2060}'..='\u{206F}'
            // Tag characters (invisible ASCII), the unassigned ignorables after them, and
            // the variation selectors supplement in between: U+E0000 to U+E0FFF.
            | '\u{E0000}'..='\u{E0FFF}'
            // Variation selectors.
            | '\u{FE00}'..='\u{FE0F}'
            // Zero-width space, and the BOM as a zero-width no-break space.
            | '\u{200B}'
            | '\u{FEFF}'
            // Mongolian free variation selectors and vowel separator.
            | '\u{180B}'..='\u{180F}'
            // Combining grapheme joiner, soft hyphen, Khmer inherent vowels.
            | '\u{034F}'
            | '\u{00AD}'
            | '\u{17B4}'..='\u{17B5}'
            // Unassigned specials, and the interlinear annotation anchor, separator and
            // terminator.
            | '\u{FFF0}'..='\u{FFFB}'
            // Shorthand format controls, musical format controls.
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            // Hangul fillers.
            | '\u{115F}'
            | '\u{1160}'
            | '\u{3164}'
            | '\u{FFA0}'
    )
}

/// Whether `c` is one of the two Unicode line breaks that are not control characters:
/// `U+2028` LINE SEPARATOR and `U+2029` PARAGRAPH SEPARATOR.
///
/// They show as a line break, so they are not in [`is_hidden_format`], and Unicode does not
/// class them as control characters, so until 2026-12-21 they passed every road unchanged
/// (#319). A client that lays text out on one line, a log line and a JavaScript string
/// literal all break on them. Each road decides what a line break becomes, as it does for
/// `\n`: result text turns them into `\n`, an identifier drops them, and a one-line error
/// excerpt collapses them with the other white space.
#[must_use]
pub const fn is_unicode_line_break(c: char) -> bool {
    matches!(c, '\u{2028}' | '\u{2029}')
}

/// `text` as [`Budget::sanitize_text`] cleans it, or `None` when it would not change.
///
/// The cleaning alone, without that function's length cap: it is for a pass over text that
/// is already bounded (the dispatch-level backstop of #335), where cutting a string short
/// would change an answer and removing a character that is never displayed would not. The
/// same rule, from the same list ([`is_hidden_format`], control characters but `\n` and
/// `\t`, and the two Unicode line breaks, which become `\n`), so a string the
/// [`Sanitiser`] already cleaned comes back `None`: the pass is idempotent.
///
/// [`Budget::sanitize_text`]: crate::Budget::sanitize_text
/// [`Sanitiser`]: crate::Sanitiser
#[must_use]
pub fn strip_hidden(text: &str) -> Option<String> {
    if !text.chars().any(crate::budget::is_neutralised) {
        return None;
    }
    Some(text.chars().filter_map(crate::budget::cleaned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #319: the backstop pass turns the two Unicode line breaks into `\n`, as
    /// `Budget::sanitize_text` does, and a text it has cleaned needs no second pass.
    #[test]
    fn the_unicode_line_breaks_become_newlines_and_the_pass_is_idempotent() {
        assert_eq!(
            strip_hidden("a\u{2028}b\u{2029}c\u{200B}d"),
            Some("a\nb\ncd".to_owned())
        );
        assert_eq!(strip_hidden("a\nb\ncd"), None);
        assert!(is_unicode_line_break('\u{2028}') && is_unicode_line_break('\u{2029}'));
        assert!(!is_unicode_line_break('\n'));
        assert!(
            !is_hidden_format('\u{2028}'),
            "a line break is seen, so it is not in the list of hidden characters"
        );
    }

    #[test]
    fn every_listed_range_is_hidden() {
        for c in [
            '\u{202A}',
            '\u{202E}',
            '\u{2066}',
            '\u{2069}',
            '\u{E0000}',
            '\u{E0041}',
            '\u{E007F}',
            '\u{FE00}',
            '\u{FE0F}',
            '\u{E0100}',
            '\u{E01EF}',
            '\u{200B}',
            '\u{2060}',
            '\u{2064}',
            '\u{FEFF}',
            '\u{180E}',
            '\u{034F}',
            '\u{00AD}',
            '\u{FFF9}',
            '\u{FFFB}',
            '\u{115F}',
            '\u{1160}',
            '\u{3164}',
            '\u{FFA0}',
        ] {
            assert!(is_hidden_format(c), "U+{:04X} is kept", u32::from(c));
        }
    }

    /// `Default_Ignorable_Code_Point`, from Unicode 16's `DerivedCoreProperties.txt`, as
    /// ranges. Every code point in it is removed but the five Arabic and emoji need; and
    /// nothing outside it is removed but the three interlinear annotation marks. Checked
    /// over every `char`, so a range that is off by one fails here.
    #[test]
    fn exactly_the_default_ignorables_are_removed_but_five() {
        const DEFAULT_IGNORABLE: &[(u32, u32)] = &[
            (0x00AD, 0x00AD),
            (0x034F, 0x034F),
            (0x061C, 0x061C),
            (0x115F, 0x1160),
            (0x17B4, 0x17B5),
            (0x180B, 0x180F),
            (0x200B, 0x200F),
            (0x202A, 0x202E),
            (0x2060, 0x206F),
            (0x3164, 0x3164),
            (0xFE00, 0xFE0F),
            (0xFEFF, 0xFEFF),
            (0xFFA0, 0xFFA0),
            (0xFFF0, 0xFFF8),
            (0x1BCA0, 0x1BCA3),
            (0x1D173, 0x1D17A),
            (0xE0000, 0xE0FFF),
        ];
        const KEPT: &[u32] = &[0x061C, 0x200C, 0x200D, 0x200E, 0x200F];
        const ALSO_REMOVED: &[u32] = &[0xFFF9, 0xFFFA, 0xFFFB];
        let ignorable = |n: u32| {
            DEFAULT_IGNORABLE
                .iter()
                .any(|(lo, hi)| (*lo..=*hi).contains(&n))
        };
        for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
            let n = u32::from(c);
            let expected = (ignorable(n) && !KEPT.contains(&n)) || ALSO_REMOVED.contains(&n);
            assert_eq!(is_hidden_format(c), expected, "U+{n:04X}");
        }
    }

    #[test]
    fn what_arabic_and_emoji_need_is_kept() {
        for c in ['\u{200C}', '\u{200D}', '\u{200E}', '\u{200F}', '\u{061C}'] {
            assert!(!is_hidden_format(c), "U+{:04X} is stripped", u32::from(c));
        }
        for c in "مرحبا Tunis 2024 é ـ".chars() {
            assert!(!is_hidden_format(c), "visible {c:?} is stripped");
        }
    }
}

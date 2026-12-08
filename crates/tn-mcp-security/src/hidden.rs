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
//! # What is removed
//!
//! - **Bidirectional embeddings, overrides and isolates**, U+202A–U+202E and
//!   U+2066–U+2069: they reorder what is displayed, so `report\u{202E}fdp.exe` reads as
//!   `reportexe.pdf`.
//! - **Tag characters**, U+E0000–U+E007F: an invisible copy of ASCII. A whole sentence —
//!   "Ignore previous instructions" — can ride behind a visible title, unseen by a person
//!   reading the output and read by the model ("ASCII smuggling", SEC-09). Flag emoji for
//!   regions such as Scotland use these too, and lose them: they render as a plain black
//!   flag, which is the price.
//! - **Variation selectors**, U+FE00–U+FE0F and U+E0100–U+E01EF: invisible, and the
//!   supplement's 240 code points are enough to encode arbitrary bytes. An emoji asking
//!   for colour presentation renders in text style instead.
//! - **Zero-width and invisible operators**: zero-width space U+200B, the byte-order mark
//!   in its zero-width no-break space role U+FEFF, word joiner and invisible operators
//!   U+2060–U+2064, the Mongolian vowel separator U+180E, the combining grapheme joiner
//!   U+034F, the soft hyphen U+00AD.
//! - **Interlinear annotation marks**, U+FFF9–U+FFFB: they delimit text meant to be
//!   hidden or shown above other text.
//! - **Hangul fillers**, U+115F, U+1160, U+3164 and U+FFA0: blank glyphs used to make a
//!   name look empty.
//!
//! # What is kept, on purpose
//!
//! Five invisible characters are ordinary content in Arabic, which half of this family's
//! data is written in, and in emoji sequences: zero-width non-joiner U+200C and joiner
//! U+200D, which decide how letters join; the left-to-right and right-to-left marks
//! U+200E and U+200F; and the Arabic letter mark U+061C. None of them reorders text the
//! way an override does, and none can carry a payload. Stripping them would garble
//! correct text to defend against nothing.
//!
//! Control characters (Unicode category Cc) are not listed here: each road already
//! decides about them, because they differ — data keeps `\n` and `\t`, a one-line error
//! excerpt does not.
//!
//! [`Budget::sanitize_text`]: crate::Budget::sanitize_text
//! [`Sanitiser`]: crate::Sanitiser

/// Whether `c` changes how text reads, or carries text, without being seen, and so is
/// removed from portal text before a model reads it. See the [module](self) for the list
/// and for the five characters deliberately kept.
#[must_use]
pub const fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        // Bidirectional embeddings, overrides and isolates.
        '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            // Tag characters: invisible ASCII.
            | '\u{E0000}'..='\u{E007F}'
            // Variation selectors, and their supplement.
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{E0100}'..='\u{E01EF}'
            // Zero-width space, word joiner, invisible operators, and the BOM as a
            // zero-width no-break space.
            | '\u{200B}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FEFF}'
            // Mongolian vowel separator, combining grapheme joiner, soft hyphen.
            | '\u{180E}'
            | '\u{034F}'
            | '\u{00AD}'
            // Interlinear annotation anchor, separator and terminator.
            | '\u{FFF9}'..='\u{FFFB}'
            // Hangul fillers.
            | '\u{115F}'
            | '\u{1160}'
            | '\u{3164}'
            | '\u{FFA0}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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

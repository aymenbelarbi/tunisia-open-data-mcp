//! Where a text may be cut without separating a letter from what belongs to it (#319).
//!
//! [`Budget::sanitize_text`] cuts an over-long text at a character limit. A limit counted
//! in Unicode scalar values can fall inside what a reader sees as one character: between
//! an Arabic letter and its vowel marks, inside a family emoji, between the two halves of
//! a flag. The cut then shows a different character from the one the source wrote.
//!
//! # The rule, and its limit
//!
//! This is a short rule, written by hand, and it is narrower than Unicode's grapheme
//! clusters (Standard Annex #29). No crate in the workspace segments graphemes, and adding
//! one to the crate every program links was judged too much for a cosmetic defect. A cut
//! never falls:
//!
//! - before a combining mark of the scripts in [`is_combining_mark`];
//! - before or after a zero-width joiner, which ties two characters into one;
//! - before an emoji skin-tone modifier;
//! - between the two regional indicators of a flag.
//!
//! What it does not know: the marks of the scripts that list leaves out (the Indic scripts,
//! Thai, Lao, Tibetan and others), conjoining Hangul jamo, conjuncts formed with a virama,
//! and prepended signs such as the Arabic number sign. A cut can still split a character
//! there. `docs/04-ops-reference/KNOWN-LIMITATIONS.md` says the same to an operator.
//!
//! [`Budget::sanitize_text`]: crate::Budget::sanitize_text

/// The zero-width joiner. [`crate::is_hidden_format`] keeps it on purpose.
const ZERO_WIDTH_JOINER: char = '\u{200D}';

/// The most characters a cut steps back to reach a boundary.
///
/// A character made of more than 30 marks is not text any language writes; Unicode's
/// Stream-Safe Text Format (Standard Annex #15) draws the line at the same number. Without
/// a bound, a letter followed by thousands of marks would empty the whole text.
pub(crate) const LONGEST_STEP_BACK: usize = 30;

/// Whether `c` is a combining mark of a script this family's portals write, or of a
/// script-independent combining block.
///
/// Covered: the diacritics of Latin, Greek and Cyrillic text; Hebrew points; the vowel
/// marks, Koranic marks and extended marks of Arabic; Syriac, Thaana and N'Ko marks; the
/// Tifinagh consonant joiner; and the combining blocks that belong to no script (extended,
/// supplement, for symbols, half marks). The ranges are General_Category `Mn`, `Mc` and
/// `Me` in the Unicode Character Database, read on 2026-12-21.
pub(crate) const fn is_combining_mark(c: char) -> bool {
    matches!(
        c,
        // Combining Diacritical Marks: Latin and Greek accents.
        '\u{0300}'..='\u{036F}'
            // Cyrillic.
            | '\u{0483}'..='\u{0489}'
            // Hebrew points and accents, without the punctuation between them.
            | '\u{0591}'..='\u{05BD}'
            | '\u{05BF}'
            | '\u{05C1}'..='\u{05C2}'
            | '\u{05C4}'..='\u{05C5}'
            | '\u{05C7}'
            // Arabic: honorifics, the vowel marks from fathatan on, the superscript alef,
            // and the Koranic annotation signs that combine.
            | '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
            // Syriac, Thaana, N'Ko.
            | '\u{0711}'
            | '\u{0730}'..='\u{074A}'
            | '\u{07A6}'..='\u{07B0}'
            | '\u{07EB}'..='\u{07F3}'
            | '\u{07FD}'
            // Arabic Extended-B and Extended-A, without the disputed end of ayah.
            | '\u{0897}'..='\u{089F}'
            | '\u{08CA}'..='\u{08E1}'
            | '\u{08E3}'..='\u{08FF}'
            // Combining Diacritical Marks Extended, and Supplement.
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            // Combining Diacritical Marks for Symbols: the keycap is one of them.
            | '\u{20D0}'..='\u{20FF}'
            // Tifinagh consonant joiner.
            | '\u{2D7F}'
            // Combining Half Marks.
            | '\u{FE20}'..='\u{FE2F}'
            // Arabic Extended-C.
            | '\u{10EFC}'..='\u{10EFF}'
    )
}

/// An emoji skin-tone modifier, which colours the emoji before it.
const fn is_emoji_modifier(c: char) -> bool {
    matches!(c, '\u{1F3FB}'..='\u{1F3FF}')
}

/// A regional indicator: two of them make a flag.
const fn is_regional_indicator(c: char) -> bool {
    matches!(c, '\u{1F1E6}'..='\u{1F1FF}')
}

/// Whether cutting between the end of `kept` and `next` would separate what a reader sees
/// as one character.
pub(crate) fn splits_a_character(kept: &str, next: char) -> bool {
    let Some(last) = kept.chars().next_back() else {
        return false;
    };
    if is_combining_mark(next) || is_emoji_modifier(next) || next == ZERO_WIDTH_JOINER {
        return true;
    }
    if last == ZERO_WIDTH_JOINER {
        return true;
    }
    if is_regional_indicator(last) && is_regional_indicator(next) {
        // Flags pair from the start of a run of indicators, so an odd count behind the cut
        // means `last` is the first half of one.
        let run = kept
            .chars()
            .rev()
            .take_while(|c| is_regional_indicator(*c))
            .count();
        return run % 2 == 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_a_joiner_and_a_modifier_belong_to_the_character_before_them() {
        // Arabic beh, then fatha.
        assert!(splits_a_character("ب", '\u{064E}'));
        // e, then a combining acute accent.
        assert!(splits_a_character("e", '\u{0301}'));
        // A man, then the joiner of a family emoji; and the joiner, then a woman.
        assert!(splits_a_character("👨", ZERO_WIDTH_JOINER));
        assert!(splits_a_character("👨\u{200D}", '👩'));
        // A thumbs-up, then a skin tone.
        assert!(splits_a_character("👍", '\u{1F3FD}'));
        // A digit, then the keycap.
        assert!(splits_a_character("1", '\u{20E3}'));
    }

    #[test]
    fn two_letters_are_two_characters() {
        assert!(!splits_a_character("ب", 'ت'));
        assert!(!splits_a_character("a", 'b'));
        assert!(
            !splits_a_character("", '\u{064E}'),
            "nothing is kept to protect"
        );
        // The zero-width non-joiner keeps two letters apart; the end of a text does the same.
        assert!(!splits_a_character("می", '\u{200C}'));
    }

    #[test]
    fn a_flag_is_two_indicators_and_a_cut_falls_between_flags_only() {
        let tn_t = '\u{1F1F9}';
        let tn_n = '\u{1F1F3}';
        // Half of the Tunisian flag is kept: the cut would split it.
        assert!(splits_a_character(&tn_t.to_string(), tn_n));
        // A whole flag is kept and another follows: the cut is between two flags.
        let one_flag: String = [tn_t, tn_n].iter().collect();
        assert!(!splits_a_character(&one_flag, tn_t));
    }

    #[test]
    fn the_punctuation_between_hebrew_points_and_the_arabic_digits_are_not_marks() {
        for c in [
            '\u{05BE}', '\u{05C0}', '\u{05C3}', '\u{0660}', '\u{06DD}', '\u{08E2}', 'ـ',
        ] {
            assert!(!is_combining_mark(c), "U+{:04X}", c as u32);
        }
        for c in ['\u{064B}', '\u{0651}', '\u{0670}', '\u{0301}', '\u{2D7F}'] {
            assert!(is_combining_mark(c), "U+{:04X}", c as u32);
        }
    }
}

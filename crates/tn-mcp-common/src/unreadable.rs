//! Words that no one can read, because their font does not say which letters it draws (#570).
//!
//! A PDF's font can carry a map from its signs to letters, and the map can be missing or wrong.
//! The page looks right and its text is `íè÷çÖ]l^` for the name of a town, or a row of zero bytes.
//! Passed on, such a word reads as a fault of the reader's own, or worse: with its zero bytes
//! taken out, what is left of it looks like a short Arabic word. A map can also lack a few letters
//! only: then the rest of the word tells which word it is, and the gap must show.

use std::borrow::Cow;

/// What stands in a page's text for words that cannot be read. Neighbours share one.
pub const UNREADABLE: &str = "[unreadable]";

/// What stands in a word for a letter that the font draws and does not name.
pub const MISSING_LETTER: char = '\u{FFFD}';

/// A page's text with what cannot be read marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readable<'a> {
    /// The text.
    pub text: Cow<'a, str>,
    /// How many words [`UNREADABLE`] stands for.
    pub unreadable: usize,
    /// How many words lack a letter, with [`MISSING_LETTER`] in its place.
    pub with_gaps: usize,
}

/// A page's text with [`UNREADABLE`] in place of the words that cannot be read, and
/// [`MISSING_LETTER`] for a letter that is missing in a word that can.
///
/// A word cannot be read when
///
/// - signs without any letter make up more than half of it, or a third when it is not Arabic;
/// - or its page is one where a font has a wrong map, and it has a letter that neither Arabic,
///   nor French, nor English writes, or a sign such as `‡` or `^` beside Latin letters. Such a
///   page has at least three words with both. A name in another language has the letter and not
///   the sign, and a formula has the sign and not the letter.
///
/// One sign without a letter on its own is a bullet, which is left out, and one between two digits is the space
/// that separates thousands.
#[must_use]
pub fn readable(page: &str) -> Readable<'_> {
    let page = spaced_thousands(page);
    let wrong_map = page
        .split_whitespace()
        .filter(|word| is_garbled(word))
        .count()
        >= 3;
    let unreadable = |word: &str| lacks_letters(word) || (wrong_map && has_wrong_codes(word));
    if !page
        .split_whitespace()
        .any(|word| word.contains(is_missing) || unreadable(word))
    {
        return Readable {
            text: page,
            unreadable: 0,
            with_gaps: 0,
        };
    }
    let mut text = String::with_capacity(page.len());
    let (mut words, mut with_gaps) = (0, 0);
    // Where the last mark ends, while nothing but blanks has followed it.
    let mut mark: Option<usize> = None;
    for piece in page.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        if word.is_empty() {
            text.push_str(piece);
        } else if unreadable(word) {
            words += 1;
            let same_line = mark.filter(|end| {
                text.get(*end..)
                    .is_some_and(|blanks| !blanks.contains('\n'))
            });
            match same_line {
                Some(end) => text.truncate(end),
                None => text.push_str(UNREADABLE),
            }
            mark = Some(text.len());
            text.push_str(piece.get(word.len()..).unwrap_or_default());
        } else {
            mark = None;
            if word.chars().all(is_missing) {
                text.push_str(piece.get(word.len()..).unwrap_or_default());
            } else if word.contains(is_missing) && word.contains(char::is_alphabetic) {
                with_gaps += 1;
                let mark = MISSING_LETTER.to_string();
                text.push_str(&piece.replace(is_missing, &mark));
            } else {
                text.push_str(piece);
            }
        }
    }
    Readable {
        text: Cow::Owned(text),
        unreadable: words,
        with_gaps,
    }
}

/// Arabic words of two letters or more on a page, and how many of them hold a sign where Arabic
/// never puts it: `ة` or `ى` before another letter, or a digit of `٠` to `٩` in the word.
///
/// A few words have an ending inside because the producer ran two words together. Many have when
/// the font's map gives other letters than it draws, and then its figures can be wrong as well:
/// the finance law of 2019 has `10 702 000 000` on the page and `111 111 219 01` in its text.
#[must_use]
pub fn letters_out_of_place(page: &str) -> (usize, usize) {
    let letter = |c: char| matches!(c, '\u{0621}'..='\u{063A}' | '\u{0640}'..='\u{064A}');
    let mark = |c: char| matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}');
    let digit = |c: char| matches!(c, '\u{0660}'..='\u{0669}');
    let (mut words, mut wrong) = (0, 0);
    for word in page.split(|c: char| !letter(c) && !mark(c) && !digit(c)) {
        let letters: Vec<char> = word.chars().filter(|c| letter(*c)).collect();
        let Some((_, inside)) = letters.split_last().filter(|_| letters.len() > 1) else {
            continue;
        };
        words += 1;
        let ending = inside.iter().any(|c| matches!(c, 'ة' | 'ى'));
        wrong += usize::from(ending || word.contains(digit));
    }
    (words, wrong)
}

/// A sign that its font gives no letter: as such a font has it, or as this project marks it.
fn is_missing(c: char) -> bool {
    matches!(c, '\0' | MISSING_LETTER)
}

/// `2�800` as `2 800`: some fonts do not name the thin space between thousands.
fn spaced_thousands(page: &str) -> Cow<'_, str> {
    let digit = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
    if !page.contains(is_missing) {
        return Cow::Borrowed(page);
    }
    let signs: Vec<char> = page.chars().collect();
    let mut text = String::with_capacity(page.len());
    for (at, &sign) in signs.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|at| signs.get(at));
        let between = digit(before) && digit(signs.get(at + 1));
        text.push(if is_missing(sign) && between {
            ' '
        } else {
            sign
        });
    }
    Cow::Owned(text)
}

/// Whether too few letters of a word are left to tell it.
fn lacks_letters(word: &str) -> bool {
    let missing = word.chars().filter(|c| is_missing(*c)).count();
    let signs = word.chars().count();
    let arabic = word.chars().any(|c| matches!(c, '\u{0621}'..='\u{064A}'));
    let too_many = if arabic {
        missing * 2 > signs
    } else {
        missing * 3 >= signs
    };
    missing > 0 && signs > 1 && too_many
}

/// Whether a word of a page with a wrong map comes from it.
fn has_wrong_codes(word: &str) -> bool {
    let latin = |c: char| c.is_alphabetic() && c < '\u{0250}';
    word.chars().any(is_foreign_letter)
        || (word.chars().any(is_stray_sign) && word.chars().any(latin))
}

/// Whether a word mixes letters and signs as only a wrong map does.
fn is_garbled(word: &str) -> bool {
    word.chars().any(is_foreign_letter) && word.chars().any(is_stray_sign)
}

/// A letter from the upper half of the Western code pages that French does not use. A font with a
/// wrong map draws Arabic with these codes.
fn is_foreign_letter(c: char) -> bool {
    matches!(
        c,
        'Á' | 'Ã'
            | 'Å'
            | 'Ì'
            | 'Í'
            | 'Ð'
            | 'Ñ'
            | 'Ò'
            | 'Ó'
            | 'Õ'
            | 'Ö'
            | 'Ø'
            | 'Ú'
            | 'Ý'
            | 'Þ'
            | 'ß'
            | 'á'
            | 'ã'
            | 'å'
            | 'ì'
            | 'í'
            | 'ð'
            | 'ñ'
            | 'ò'
            | 'ó'
            | 'õ'
            | 'ö'
            | 'ø'
            | 'ú'
            | 'ý'
            | 'þ'
            | 'Ş'
            | 'ş'
            | 'Š'
            | 'š'
            | 'Ž'
            | 'ž'
            | 'ƒ'
    )
}

/// A sign from the same codes that no language writes inside a word.
fn is_stray_sign(c: char) -> bool {
    matches!(
        c,
        '^' | ']'
            | '['
            | '{'
            | '}'
            | '<'
            | '>'
            | '|'
            | '‡'
            | '†'
            | 'ˆ'
            | '‰'
            | '‚'
            | '„'
            | '…'
            | '÷'
            | '×'
            | '¢'
            | '¤'
            | '¥'
            | '¬'
            | '¶'
            | '·'
            | '¦'
            | '¸'
    ) || matches!(c, '\u{F100}'..='\u{F8FF}')
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{Readable, letters_out_of_place, readable};

    fn read(page: &str) -> (String, usize) {
        let read = readable(page);
        (read.text.into_owned(), read.unreadable)
    }

    /// Two lines of the rainfall list of 6 November 2026: the towns in a font with a wrong map,
    /// the millimetres and the governorate in others.
    #[test]
    fn the_names_of_a_font_with_a_wrong_map_are_left_out() {
        assert_eq!(
            read("‡]ˆÇÖ]<Ý^· 31 <íéfé×Î 28 <íè…]ç] 1 باجة\ná^ßr‰ 4,1 <‚·_<ë‚é‰ 1,6 بنزرت"),
            (
                "[unreadable] 31 [unreadable] 28 [unreadable] 1 باجة\n[unreadable] 4,1 \
                 [unreadable] 1,6 بنزرت"
                    .to_owned(),
                5
            )
        );
    }

    #[test]
    fn a_sign_where_arabic_never_puts_it_is_counted() {
        assert_eq!(
            letters_out_of_place("موارد ميزانية الدولة على مستوى"),
            (5, 0)
        );
        assert_eq!(letters_out_of_place("ةلمتعلق بقانون ةلمـالية"), (3, 2));
        // One letter alone, a vowel mark after the ending, and the lines of a page.
        assert_eq!(letters_out_of_place("ة ى سنةٍ\nسنة\nكما"), (3, 0));
        assert_eq!(letters_out_of_place("ميزانية2027الدولة loi"), (2, 0));
        assert_eq!(letters_out_of_place("مصطفىالطيب"), (1, 1));
        // The finance law of 2016: `المالية لسنة 2016 أحكام الميزانية`.
        assert_eq!(letters_out_of_place("اٌّب١ٌخ ٌغٕخ 2016 أزىبَ ا١ٌّضا١ٔخ"), (4, 3));
        // A figure of its own beside a word is none.
        assert_eq!(letters_out_of_place("سنة ٢٠١٦ (٣) مليون"), (2, 0));
    }

    /// A name of several words is one gap. The next line is another.
    #[test]
    fn neighbours_share_one_mark() {
        assert_eq!(
            read("íè÷çÖ] l^Þ] ‚ŠÒ 12\nl^éÛÒ °Þ‚Ú\náæ‚ÛÂ"),
            ("[unreadable] 12\n[unreadable]\n[unreadable]".to_owned(), 6)
        );
    }

    /// The budget report of a year ago has letters without a code between letters that have one.
    /// Without the zero bytes the first word would read `ات`.
    #[test]
    fn a_word_with_missing_codes_is_left_out() {
        assert_eq!(
            read("ا\0\0\0\0ت 14 390,0 \0\0\0\0"),
            ("[unreadable] 14 390,0 [unreadable]".to_owned(), 2)
        );
    }

    /// Many fonts give no code to the one sign for `ff` or `ffi`. The word can still be told.
    #[test]
    fn a_french_word_that_lacks_one_sign_stays() {
        let read = readable("L'e\0ectif des e\0acements");
        assert_eq!(read.text, "L'e�ectif des e�acements");
        assert_eq!((read.unreadable, read.with_gaps), (0, 2));
    }

    /// The half-yearly report of the end of 2022: its fonts do not name the forms of `ي`, `ب` and
    /// other letters inside a word. The word can be told, and that a letter is missing shows.
    #[test]
    fn an_arabic_word_that_lacks_a_letter_shows_the_gap() {
        let read = readable("مصادر الب�انات: ما تحسن عجز الم�زان�ة إ� ���ة");
        assert_eq!(
            read.text,
            "مصادر الب�انات: ما تحسن عجز الم�زان�ة إ� [unreadable]"
        );
        assert_eq!((read.unreadable, read.with_gaps), (1, 3));
    }

    /// The monthly energy report of 2019 separates thousands with a thin space without a name.
    #[test]
    fn a_nameless_sign_between_digits_is_a_space() {
        let read = readable("2�800 1�933 7");
        assert_eq!(read.text, "2 800 1 933 7");
        assert_eq!((read.unreadable, read.with_gaps), (0, 0));
    }

    /// The monthly energy reports before 2020 begin a list's entries with such a sign.
    #[test]
    fn a_bullet_without_a_code_is_no_word() {
        let line = "  Champ Hasdrubal : baisse de la production de 27%.";
        for bullet in ["\0", "�"] {
            assert_eq!(read(&format!("{bullet}{line}")), (line.to_owned(), 0));
        }
    }

    #[test]
    fn a_page_that_can_be_read_is_not_touched() {
        for page in [
            "Recettes fiscales (1) 14 390,0 -12,5 % <3> {a} n° 5 — « Œuvre »",
            "كميات الأمطار (مم) 31",
            // Letters of other languages, without the signs.
            "Köln, Übergröße, Łódź, İstanbul, Señor Ibáñez, São Tomé, Århus, Þingvellir",
            // The signs, without the letters.
            "x^2 + y^2 = z^2 ‡ a^b‡ {x}^{n} 5‰ 3×4 n÷2",
            // Both, in fewer than three words.
            "Þ^·x Ý^·y",
        ] {
            assert!(
                matches!(
                    readable(page),
                    Readable { text: Cow::Borrowed(same), unreadable: 0, with_gaps: 0 }
                        if same == page
                ),
                "{page}"
            );
        }
    }
}

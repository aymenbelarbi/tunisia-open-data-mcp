//! Arabic from a PDF, in the order it is read (#570).
//!
//! A PDF says where each character stands and not which one comes next. A producer that draws
//! an Arabic line draws it like any other, from the left edge to the right one, so the first
//! character in the file is the last one a reader comes to: `ةيئاملا دراوملل ةماعلا ةرادﻹا` for
//! `الإدارة العامة للموارد المائية`. No search finds such a word, and no assistant should have
//! to guess that it is written backwards.
//!
//! The Unicode bidirectional algorithm lays a text out: from the order it is read it gives the
//! order it stands on the line. Run on the line as it stands, it gives the other one back.
//! Every reader of a PDF calls this one function.

use std::borrow::Cow;

use unicode_bidi::{BidiClass, Level, ParagraphBidiInfo, bidi_class};
use unicode_normalization::UnicodeNormalization as _;

/// One line of a page, or a part of one, in the order it is read.
///
/// `drawn` is the text as it stands on the page, from left to right. Text without an Arabic
/// letter is returned as it is.
///
/// - Arabic is turned round, and the digits of a number and the letters of a Latin word are
///   not. An amount whose thousands are set apart by spaces is one number.
/// - A line that begins and ends in one script is read as that script is. One with a script at
///   each end is read as the one with more words, and as Arabic when they have as many.
/// - A letter's drawn form becomes the letter: `ﻼ` is `لا`. Some fonts name the shapes that Arabic
///   shares with Persian by their Persian letters; these become the Arabic ones.
/// - A sign with a private code inside an Arabic word is left out. In the fonts of the ministries
///   it is a vowel mark, which Arabic is usually written without.
/// - Characters that override or mark the direction are dropped: the place on the page has
///   already decided it.
#[must_use]
pub fn reading_order(drawn: &str) -> Cow<'_, str> {
    if !drawn.chars().any(is_arabic) {
        return Cow::Borrowed(drawn);
    }
    let there: Vec<char> = drawn.chars().filter(|c| !marks_direction(*c)).collect();
    let arabic = |at: Option<usize>| {
        at.and_then(|at| there.get(at))
            .is_some_and(|c| is_arabic(*c))
    };
    let shown: Vec<char> = there
        .iter()
        .enumerate()
        .filter(|(at, c)| {
            !is_private(**c) || !(arabic(at.checked_sub(1)) || arabic(at.checked_add(1)))
        })
        .map(|(_, c)| *c)
        .collect();
    let side = side(drawn);
    // What each character counts as when the order is worked out.
    let mut after_latin = false;
    let line: String = shown
        .iter()
        .enumerate()
        .map(|(at, c)| {
            let class = bidi_class(*c);
            match class {
                BidiClass::L if !is_private(*c) => after_latin = true,
                BidiClass::R | BidiClass::AL => after_latin = false,
                _ => {}
            }
            match class {
                // The thousands of `54 280 000`: a space that joins.
                BidiClass::WS
                    if digit(&shown, at.checked_sub(1)) && digit(&shown, at.checked_add(1)) =>
                {
                    '\u{A0}'
                }
                // A bullet has no direction.
                BidiClass::L if is_private(*c) => '•',
                // A break is a space, so that a line has one direction from end to end.
                BidiClass::B | BidiClass::S => ' ',
                // A number after an Arabic word follows other rules than one after a Latin
                // word: its percent sign stands on its left. From the left edge that word is
                // still to come, so the number says it itself.
                BidiClass::EN if side.is_rtl() && !after_latin => '\u{0660}',
                _ => *c,
            }
        })
        .collect();
    let levels = ParagraphBidiInfo::new(&line, Some(side)).reordered_levels_per_char(0..line.len());
    let mut read: Vec<(char, bool)> = Vec::with_capacity(shown.len());
    for at in ParagraphBidiInfo::reorder_visual(&levels) {
        let (Some(c), Some(level)) = (shown.get(at), levels.get(at)) else {
            continue;
        };
        if is_drawn_form(*c) {
            let letters = std::iter::once(*c).nfkc().filter(|c| !c.is_whitespace());
            read.extend(letters.map(|letter| (letter, false)));
        } else {
            read.push((*c, level.is_rtl()));
        }
    }
    let letter = |at: usize| read.get(at).is_some_and(|(c, _)| is_arabic(*c));
    let read: String = read
        .iter()
        .enumerate()
        .map(|(at, (c, turned))| match c {
            // The shapes Arabic shares with Persian, by the letters Persian has for them.
            '\u{06A9}' => 'ك',
            '\u{06BE}' => 'ه',
            '\u{06CC}' if letter(at + 1) => 'ي',
            '\u{06CC}' => 'ى',
            c if *turned => mirrored(*c),
            c => *c,
        })
        .collect();
    Cow::Owned(facing_brackets(&read).into_owned())
}

/// More brackets than any line of the reports read so far has.
const MOST_BRACKETS: usize = 128;

/// An Arabic line in which every bracket faces the word it touches.
///
/// Most producers give a bracket as it is drawn, the mirror image of the one that is meant, and
/// some give the one that is meant. A list's `1)` and a heading's `(%)` can come from both. The
/// spaces tell: an opening bracket stands before a word and a closing one after it. A bracket is
/// changed only when the line does not have more brackets without a partner afterwards, so the
/// `Dette( 1 )` of a careless typist stays as it is. One with a space on each side, or on none,
/// is changed when that gives a bracket its partner.
#[must_use]
pub fn facing_brackets(line: &str) -> Cow<'_, str> {
    // Each change is weighed against the whole line, so a line made of brackets is left alone.
    if !(1..=MOST_BRACKETS).contains(&line.chars().filter(|c| is_bracket(*c)).count()) {
        return Cow::Borrowed(line);
    }
    let mut signs: Vec<char> = line.chars().collect();
    let mut alone = without_partner(&signs);
    let mut changed = false;
    for by_spaces in [true, false] {
        for at in 0..signs.len() {
            let Some(bracket) = signs.get(at).copied().filter(|c| is_bracket(*c)) else {
                continue;
            };
            let faces = faces_a_word(&signs, at, bracket);
            if by_spaces && faces != Some(false) || !by_spaces && faces.is_some() {
                continue;
            }
            put(&mut signs, at, mirrored(bracket));
            let then = without_partner(&signs);
            if then < alone || (by_spaces && then == alone) {
                alone = then;
                changed = true;
            } else {
                put(&mut signs, at, bracket);
            }
        }
    }
    if changed {
        Cow::Owned(signs.into_iter().collect())
    } else {
        Cow::Borrowed(line)
    }
}

/// Whether a bracket faces the word beside it, when it stands beside one word only.
fn faces_a_word(signs: &[char], at: usize, bracket: char) -> Option<bool> {
    let sign = |at: Option<usize>| at.and_then(|at| signs.get(at)).copied();
    let before = sign(at.checked_sub(1)).is_none_or(char::is_whitespace);
    let after = sign(at.checked_add(1))
        .is_none_or(|c| c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | '،' | '؛'));
    (before != after).then_some(opens(bracket) == before)
}

fn put(signs: &mut [char], at: usize, sign: char) {
    if let Some(place) = signs.get_mut(at) {
        *place = sign;
    }
}

fn is_bracket(c: char) -> bool {
    matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '«' | '»')
}

fn opens(bracket: char) -> bool {
    matches!(bracket, '(' | '[' | '{' | '«')
}

/// How many brackets of a line have no partner.
fn without_partner(signs: &[char]) -> usize {
    let mut waiting: Vec<char> = Vec::new();
    let mut alone = 0;
    for bracket in signs.iter().copied().filter(|c| is_bracket(*c)) {
        if opens(bracket) {
            waiting.push(bracket);
        } else if waiting.last() == Some(&mirrored(bracket)) {
            waiting.pop();
        } else {
            alone += 1;
        }
    }
    alone + waiting.len()
}

/// Signs that stand on their own in an Arabic line, such as a bracket, in the order they are
/// read. `drawn` is as for [`reading_order`], which cannot know that the line is Arabic.
#[must_use]
pub fn signs_in_arabic(drawn: &str) -> String {
    drawn.chars().rev().map(mirrored).collect()
}

/// The side on which a line with Arabic in it begins.
fn side(drawn: &str) -> Level {
    let mut letters = drawn.chars().filter(|c| is_arabic(*c) || is_latin(*c));
    let ends = (
        letters.next().is_some_and(is_arabic),
        letters.next_back().is_none_or(is_arabic),
    );
    let words = |script: fn(char) -> bool| {
        drawn
            .split_whitespace()
            .filter(|word| word.chars().any(script))
            .count()
    };
    match ends {
        (false, false) => Level::ltr(),
        (false, true) if words(is_latin) > words(is_arabic) => Level::ltr(),
        _ => Level::rtl(),
    }
}

fn digit(line: &[char], at: Option<usize>) -> bool {
    at.and_then(|at| line.get(at))
        .is_some_and(|c| matches!(bidi_class(*c), BidiClass::EN | BidiClass::AN))
}

/// Characters that say how a text is to be laid out, not what it is.
fn marks_direction(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}') || tn_mcp_security::is_hidden_format(c)
}

fn is_latin(c: char) -> bool {
    bidi_class(c) == BidiClass::L && !is_private(c)
}

/// A code whose meaning is left to whoever made the font.
fn is_private(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}')
}

fn is_arabic(c: char) -> bool {
    bidi_class(c) == BidiClass::AL
}

/// The shapes a letter takes by its place in a word, which have code points of their own.
fn is_drawn_form(c: char) -> bool {
    matches!(c, '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

/// A bracket is drawn as its mirror image in a line read from the right.
fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        '≤' => '≥',
        '≥' => '≤',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{facing_brackets, reading_order, signs_in_arabic};

    /// The words a heading of the daily rainfall report shows, typed by hand.
    #[test]
    fn a_heading_is_read_from_right_to_left() {
        assert_eq!(
            reading_order("ةيئاملا دراوملل ةماعلا ةرادﻹا"),
            "الإدارة العامة للموارد المائية"
        );
    }

    #[test]
    fn a_number_keeps_its_digits_in_order() {
        assert_eq!(
            reading_order("2026 ربمفون 6 ةعمجلا موي"),
            "يوم الجمعة 6 نوفمبر 2026"
        );
        assert_eq!(
            reading_order("رانيد 54.280.000.000 : ةلودلا ةينازيم ليخادم"),
            "مداخيل ميزانية الدولة : 54.280.000.000 دينار"
        );
        assert_eq!(reading_order("%8,6 ةبسنب"), "بنسبة 8,6%");
    }

    /// The thousands of an amount are set apart by a space, as in French.
    #[test]
    fn the_thousands_of_an_amount_stay_together() {
        assert_eq!(
            reading_order("رانيد 54 280 000 غلبم"),
            "مبلغ 54 280 000 دينار"
        );
    }

    #[test]
    fn a_bracket_is_turned_with_its_line() {
        assert_eq!(reading_order("(مم) راطمألا تايمك"), "كميات الأمطار (مم)");
        assert_eq!(reading_order("«ةيادبلا» هناونع"), "عنوانه «البداية»");
    }

    /// Word gives the bracket that is meant, not the one it draws.
    #[test]
    fn a_bracket_that_is_already_the_one_meant_is_left_alone() {
        assert_eq!(
            reading_order("يف (تابهلا رابتعا نود) ةينازيملا"),
            "الميزانية (دون اعتبار الهبات) في"
        );
        assert_eq!(
            reading_order("يف )تابهلا رابتعا نود( ةينازيملا"),
            "الميزانية (دون اعتبار الهبات) في"
        );
    }

    /// Lines of the rainfall reports, the budget bulletins and the finance laws.
    #[test]
    fn a_bracket_faces_the_word_it_touches() {
        for (line, meant) in [
            ("النسبة )%( سلبي )-( اليوم", "النسبة (%) سلبي (-) اليوم"),
            (")عدد 15 لسنة 2019 )", "(عدد 15 لسنة 2019 )"),
            (")قديم)", "(قديم)"),
            ("1( يضاف إلى المرسوم", "1) يضاف إلى المرسوم"),
            ("التنمية ) 2023 - 2025( الذي", "التنمية ( 2023 - 2025) الذي"),
        ] {
            assert_eq!(facing_brackets(line), meant);
        }
        let hostile = "ا )".repeat(10_000);
        for line in [
            hostile.as_str(),
            "البيانات (شهرية ).",
            "Financement( Intérêts de la Dette) /(فائدة الدين)",
            "الفصل (1) و(2) أو ( 3 )",
            "بلا أقواس",
        ] {
            assert!(
                matches!(facing_brackets(line), Cow::Borrowed(same) if same == line),
                "{line}"
            );
        }
    }

    #[test]
    fn a_sign_on_its_own_is_turned_like_the_line_around_it() {
        assert_eq!(signs_in_arabic(")"), "(");
        assert_eq!(signs_in_arabic(".) "), " (.");
    }

    #[test]
    fn a_latin_name_inside_an_arabic_line_stays_whole() {
        assert_eq!(
            reading_order(".Microsoft Word جمانرب لمعتسي"),
            "يستعمل برنامج Microsoft Word."
        );
    }

    #[test]
    fn a_number_after_a_latin_word_stays_behind_it() {
        assert_eq!(reading_order("Word 2016 جمانرب"), "برنامج Word 2016");
    }

    /// A French sentence that quotes an Arabic word goes on being read from the left.
    #[test]
    fn a_french_line_keeps_its_direction() {
        assert_eq!(
            reading_order("Le mot سنوت désigne la capitale"),
            "Le mot تونس désigne la capitale"
        );
        assert_eq!(reading_order("la ville de سنوت"), "la ville de تونس");
    }

    #[test]
    fn a_letter_form_becomes_the_letter() {
        assert_eq!(reading_order("ﺔﻟﻭﺪﻟﺍ ﺔﻴﻧﺍﺰﻴﻣ"), "ميزانية الدولة");
        // Lam and alef drawn as one sign are two letters, in their order.
        assert_eq!(reading_order("ﻞﻴﺠﺴﺘﻟﺍ ﻝﻼﺧ"), "خلال التسجيل");
    }

    /// Some fonts of Word name the shapes that Arabic shares with Persian by their Persian letters.
    /// No one who looks for `الدين` would find `الد\u{6CC}ن`.
    #[test]
    fn a_shape_shared_with_persian_is_the_arabic_letter() {
        assert_eq!(reading_order("ن\u{6CC}دلا"), "الدين");
        assert_eq!(
            reading_order("ﻲﻓﺎﻘﺛﻟا طﺎﺷﻧﻟا رﯾرﻘﺗ"),
            "تقرير النشاط الثقافي"
        );
        assert_eq!(reading_order("فتا\u{6BE}لا"), "الهاتف");
        assert_eq!(reading_order("\u{6CC}لإ"), "إلى");
        assert_eq!(reading_order("بات\u{6A9}"), "كتاب");
    }

    /// A vowel mark follows its letter, whichever side it was drawn on.
    #[test]
    fn a_vowel_mark_follows_its_letter() {
        assert_eq!(reading_order("\u{0651}ممألا"), "الأمم\u{0651}");
    }

    /// The finance law's font draws `المختصّة` with a mark that has a code of its own, which no one
    /// else knows. The word is found without it. A list's bullet has such a code too, and stays.
    #[test]
    fn a_mark_with_a_private_code_is_left_out_of_its_word() {
        assert_eq!(reading_order("ة\u{E825}صتخملا"), "المختصة");
        assert_eq!(
            reading_order("7 لصفلا فاض\u{E821}ي \u{F0B7}"),
            "\u{F0B7} يضاف الفصل 7"
        );
    }

    #[test]
    fn text_without_arabic_is_not_touched() {
        for text in ["Recettes fiscales (1) 14 390,0 -12,5 %", "", "(2) > 31/12"] {
            assert!(matches!(reading_order(text), Cow::Borrowed(same) if same == text));
        }
    }

    /// A character that overrides the direction would otherwise decide the order.
    #[test]
    fn a_direction_override_has_no_say() {
        assert_eq!(
            reading_order("\u{202D}سنوت\u{202C} \u{200F}ةنيدم"),
            "مدينة تونس"
        );
        assert_eq!(reading_order("\u{2067}سنوت\u{2069}"), "تونس");
    }

    /// A line break inside a run is not a new paragraph with an order of its own.
    #[test]
    fn a_control_character_changes_nothing() {
        assert_eq!(reading_order("سنوت\tةنيدم"), "مدينة\tتونس");
        assert_eq!(reading_order("سنوت\u{2029}ةنيدم\n"), "\nمدينة\u{2029}تونس");
    }
}

//! Finding words on the pages of a document, and in the names of a table's rows.
//!
//! A PDF breaks words: a law has `الأن واع` for `الأنواع`. Spaces are therefore left out on both
//! sides of a comparison, except between two numbers. Accents, vowel signs and the forms of alef
//! do not count either ([`fold`]).

use tn_mcp_common::fold;

/// The pages, counted from 1, that have the words as they were asked for, side by side. When there
/// is none, the pages that have each word somewhere.
pub(super) fn pages_with(words: &str, pages: &[String]) -> Vec<u32> {
    let pages: Vec<String> = pages.iter().map(|page| joined(&fold(page))).collect();
    let on = |wanted: &[String]| -> Vec<u32> {
        (1..)
            .zip(&pages)
            .filter(|(_, page)| wanted.iter().all(|one| has(page, one)))
            .map(|(number, _)| number)
            .collect()
    };
    let asked = fold(words);
    let phrase = joined(without_article(asked.trim()));
    if phrase.is_empty() {
        return Vec::new();
    }
    let side_by_side = on(&[phrase]);
    if !side_by_side.is_empty() {
        return side_by_side;
    }
    let every: Vec<String> = asked
        .split_whitespace()
        .map(|word| joined(without_article(word)))
        // `de`, `la`, `من`: on every page.
        .filter(|word| word.chars().count() > 2 || word.chars().any(|c| c.is_ascii_digit()))
        .collect();
    if every.is_empty() {
        return Vec::new();
    }
    on(&every)
}

/// The names, counted from 0, that have the words. Whole words come first: `سد` is a dam, and not a
/// part of `السدرية`. When no name has them whole, a part will do, so that `tomate` finds `Tomates`.
/// `None` when nothing is asked for.
pub(super) fn names_with(words: &str, names: &[String]) -> Option<Vec<usize>> {
    let split = |text: &str| -> Vec<String> {
        fold(text)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| without_article(word).to_owned())
            .collect()
    };
    let asked = split(words);
    if asked.is_empty() {
        return None;
    }
    let whole: Vec<usize> = (0..)
        .zip(names)
        .filter(|(_, name)| {
            let name = split(name);
            asked.iter().all(|word| name.contains(word))
        })
        .map(|(index, _)| index)
        .collect();
    if !whole.is_empty() {
        return Some(whole);
    }
    let parts = pages_with(words, names).into_iter();
    Some(parts.map(|number| number as usize - 1).collect())
}

/// Whether most letters are Arabic.
pub(super) fn in_arabic(pages: &[String]) -> bool {
    let (mut arabic, mut others) = (0_usize, 0_usize);
    for c in pages.iter().flat_map(|page| page.chars()) {
        if ('\u{0600}'..='\u{06FF}').contains(&c) {
            arabic += 1;
        } else if c.is_alphabetic() {
            others += 1;
        }
    }
    arabic > others
}

/// The Arabic article is written with its noun, and `للفصل` drops its first letter.
fn without_article(word: &str) -> &str {
    word.strip_prefix("ال")
        .filter(|rest| rest.chars().take(3).filter(|c| c.is_alphabetic()).count() == 3)
        .unwrap_or(word)
}

/// Letters and figures alone, with a space between two numbers that stand apart.
fn joined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut apart = false;
    for c in text.chars() {
        if !c.is_alphanumeric() {
            apart |= c.is_whitespace();
            continue;
        }
        if apart && c.is_ascii_digit() && out.ends_with(|last: char| last.is_ascii_digit()) {
            out.push(' ');
        }
        out.push(c);
        apart = false;
    }
    out
}

/// Whether the page has it. A number is found whole: `18` is not in `2018`.
fn has(page: &str, wanted: &str) -> bool {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    page.match_indices(wanted).any(|(at, found)| {
        let before = page.get(..at).and_then(|text| text.chars().next_back());
        let after = page
            .get(at + found.len()..)
            .and_then(|text| text.chars().next());
        !(digit(wanted.chars().next()) && digit(before)
            || digit(wanted.chars().next_back()) && digit(after))
    })
}

#[cfg(test)]
mod tests {
    use super::{in_arabic, names_with, pages_with};

    fn on(words: &str, pages: &[&str]) -> Vec<u32> {
        let pages: Vec<String> = pages.iter().map(|page| (*page).to_owned()).collect();
        pages_with(words, &pages)
    }

    #[test]
    fn a_number_is_found_whole() {
        let pages = [
            "القانون عدد 118 لسنة 2018",
            "الفصل 18 ـ يحدث",
            "الفصل 1 8.000 دينار",
        ];
        assert_eq!(on("18", &pages), [2]);
        assert_eq!(on("الفصل 18", &pages), [2]);
        assert_eq!(on("8000", &pages), [3]);
        assert_eq!(on("2018", &pages), [1]);
    }

    #[test]
    fn side_by_side_wins_over_apart() {
        let pages = [
            "la taxe sur la valeur",
            "valeur de la taxe",
            "Taxe\nsur la valeur ajoutée",
        ];
        assert_eq!(on("taxe sur la valeur", &pages), [1, 3]);
        assert_eq!(on("valeur taxe", &pages), [1, 2, 3]);
        assert!(on("taxe carbone", &pages).is_empty());
    }

    #[test]
    fn a_word_that_the_file_breaks_is_found() {
        assert_eq!(on("الأنواع", &["جميع الأن واع", "نوع"]), [1]);
        assert_eq!(on("Exonération", &["l'exoné ration des droits"]), [1]);
    }

    #[test]
    fn nothing_is_asked_with_signs_or_small_words_alone() {
        assert!(on(" ، ", &["نص"]).is_empty());
        assert!(on("و من", &["كتاب"]).is_empty());
        assert!(on("", &["نص"]).is_empty());
        assert!(on("نص", &[]).is_empty());
    }

    #[test]
    fn a_name_is_found_by_whole_words_first() {
        let names = ["سد ملاق", "برج السدرية", "Tomates", "TVA à l'import"].map(str::to_owned);
        let found = |words| names_with(words, &names);
        assert_eq!(found("سد"), Some(vec![0]));
        assert_eq!(found("السدريه"), Some(vec![1]));
        assert_eq!(found("tomate"), Some(vec![2]));
        assert_eq!(found("import tva"), Some(vec![3]));
        assert_eq!(found("lait"), Some(vec![]));
        assert_eq!(found(" ، "), None);
    }

    #[test]
    fn the_language_is_that_of_most_letters() {
        assert!(in_arabic(&["قانون TVA".to_owned()]));
        assert!(!in_arabic(&["Loi de finances (قانون)".to_owned()]));
        assert!(!in_arabic(&[]));
    }
}

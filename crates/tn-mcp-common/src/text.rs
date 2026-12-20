//! Comparing text that three portals spell three ways.
//!
//! # Why this is shared
//!
//! Every portal in this family publishes French with accents and searches
//! without them. A caller asking for `precipitation` must reach
//! `Précipitation`, a caller asking for `ministere` must reach `Ministère`, and
//! the only way to do that is to fold both sides before comparing.
//!
//! Three crates worked that out separately and wrote three functions, and the
//! three did not agree:
//!
//! | Where | Accents | CP850 mojibake | Trims |
//! |---|---|---|---|
//! | `tn-ckan-server`'s `columns.rs` | missing `ì` and `ò` | yes | no |
//! | `tn-html-crawl`'s `interieur_server.rs` | complete | no | no |
//! | `tn-ins-client`'s `elements.rs` | complete | no | yes |
//!
//! So `Òasis` folded to `òasis` on the CKAN portals and `oasis` on the other
//! two, and a station whose name a spreadsheet had mangled into CP850 was
//! reachable through one crate and not the others. Each had its own test, each
//! test passed, and a fix in one could never reach the others — which is the
//! shape of duplication that matters: not the repetition, the divergence.
//!
//! # Why the union is right rather than a compromise
//!
//! The three corpora differ, and each behaviour was added for a real reason:
//! CKAN column names come out of spreadsheets exported without a codepage, so
//! they carry CP850 bytes; INS indicator names arrive padded, so they need
//! trimming. Neither harms the others — a portal title has no CP850 bytes to
//! map and no padding to trim — so taking every rule is strictly better for all
//! three rather than a lowest common denominator.
//!
//! # Why `tn-mcp-common`
//!
//! It is the one crate all three already depend on. `tn-tabular` would suit the
//! spreadsheet half but `tn-ins-client` does not use it and should not start;
//! `tn-mcp-security` owns text handling but only where the decision is a
//! security one, and folding for a *match* is not. A twelfth crate for one
//! function costs more than it explains.

/// The two things a caller is owed about portal-authored strings.
///
/// `portal_sourced_text` always, because untrusted is the resting state of
/// anything a publisher typed; and the stronger, rarer statement only when text
/// actually had to be altered to be safe to return.
///
/// # Why here
///
/// Three copies existed. `tn-ckan-server`'s `rows.rs` and `tn-html-crawl`'s
/// `server.rs` were byte-identical but for the `pub(crate)` keyword;
/// `climate.rs` had the same logic in envelope-builder shape. They are two
/// sentences about one event, and `sanitisation.rs` already guards against a
/// module inventing a third — one of nine sites had.
///
/// It cannot live in `tn-mcp-security` beside [`tn_mcp_security::Sanitiser`]: that crate holds
/// `REMOVED` as a plain `&str` precisely so it need not depend on this one, and
/// inverting that to share nine lines would be the wrong trade. This crate
/// already depends on `tn-mcp-security`, so it is the one place both halves are
/// in scope.
#[must_use]
pub fn text_caveats(clean: &tn_mcp_security::Sanitiser) -> Vec<crate::Caveat> {
    let mut caveats = vec![crate::Caveat::PortalSourcedText];
    if clean.changed() {
        caveats.push(crate::Caveat::PartialCoverage {
            detail: tn_mcp_security::Sanitiser::REMOVED.to_owned(),
        });
    }
    caveats
}

/// Whether `text` contains a letter of the Arabic script.
#[must_use]
pub fn has_arabic_letters(text: &str) -> bool {
    text.chars()
        .any(|c| ('\u{600}'..='\u{6FF}').contains(&c) || ('\u{750}'..='\u{77F}').contains(&c))
}

/// The script of a returned string, from its letters (ADR-0003, #257).
///
/// The rule: count the letters (`char::is_alphabetic`) in the Arabic ranges U+0600 to U+06FF,
/// U+0750 to U+077F, U+FB50 to U+FDFF and U+FE70 to U+FEFF, and in the Latin ranges (ASCII letters and U+00C0
/// to U+024F). Both present gives `mixed`; only Arabic `arabic`; only Latin `latin`; neither
/// (digits, punctuation, another script) `other`. The label states the script of the text,
/// not its language, and never rests on the name of the field that carried it.
#[must_use]
pub fn script_label(text: &str) -> &'static str {
    let (mut arabic, mut latin) = (false, false);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        match c {
            '\u{600}'..='\u{6FF}'
            | '\u{750}'..='\u{77F}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}' => {
                arabic = true;
            }
            'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{24F}' => latin = true,
            _ => {}
        }
    }
    match (arabic, latin) {
        (true, true) => "mixed",
        (true, false) => "arabic",
        (false, true) => "latin",
        (false, false) => "other",
    }
}

/// Whether a field named for Arabic holds no Arabic letter: its script is `latin` or `other`.
#[must_use]
pub fn lacks_arabic_letters(text: &str) -> bool {
    matches!(script_label(text), "latin" | "other")
}

/// The caveat for fields named for Arabic (`title_ar`, `notes_ar`) whose text has no Arabic
/// letter, given the field names; `None` when every one has Arabic letters (ADR-0003, #257).
///
/// A portal fills these fields with French on some records. The text is returned as
/// published and the caveat says so, so a reader does not take it for an Arabic title.
#[must_use]
pub fn no_arabic_letters_caveat(fields: &[&str]) -> Option<crate::Caveat> {
    if fields.is_empty() {
        return None;
    }
    let named = fields
        .iter()
        .map(|f| format!("`{f}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(crate::Caveat::PartialCoverage {
        detail: format!(
            "{named}: named for Arabic, but the text holds no Arabic letters. The portal filled \
             it with text in another script; it is shown as published. Check the matching \
             `_script` field before presenting it as Arabic."
        ),
    })
}

/// The sentence a free-text search that matched nothing carries, naming the other language
/// to try (ADR-0003, #360); `None` for a blank query, which is not a free-text search.
///
/// The catalogues are in French and Arabic and match words, not meanings, and the calling
/// model translates: a query with Arabic letters is told to try French, any other query
/// French and Arabic, with the note that English must be translated first. There is no
/// dictionary behind it. The query itself is not echoed.
#[must_use]
pub fn no_match_hint(query: &str) -> Option<String> {
    if query.trim().is_empty() {
        return None;
    }
    let advice = if has_arabic_letters(query) {
        "This query is in Arabic; try the French wording."
    } else {
        "Try the French wording and the Arabic wording. An English query matches almost \
         nothing here and must be translated first."
    };
    Some(format!(
        "No rows matched the text. The catalogues are written in French and Arabic and a \
         query matches words, not meanings, so an empty answer may only mean the other \
         language. {advice}"
    ))
}

/// [`no_match_hint`] as a caveat, for an enveloped answer.
#[must_use]
pub fn no_match_caveat(query: &str) -> Option<crate::Caveat> {
    no_match_hint(query).map(|detail| crate::Caveat::PartialCoverage { detail })
}

/// Lowercase, strip accents, repair CP850 mojibake, unify Arabic spelling, and trim.
///
/// For comparison only — never for display. The result is not the text the
/// portal published and must not be returned as if it were.
///
/// # Lowercase *first*
///
/// Carried over from `tn-ckan-server`'s copy, which is where it was learned.
/// The obvious implementation matches `'é' | 'è' | …` and calls
/// `to_ascii_lowercase` on everything else. It has a hole, and the hole shipped:
/// `to_ascii_lowercase` leaves `É` alone because `É` is not ASCII, so an
/// uppercase accent never reaches the match arms. `Évapotranspiration Horaire`
/// is a real agridata measurement, and a caller typing `evapotranspiration`
/// could not reach it.
///
/// Lowercasing before the accent map closes it. `char::to_lowercase` yields an
/// iterator because some characters lowercase to several — none here do, but
/// taking the whole iterator is correct rather than merely adequate.
///
/// # Arabic
///
/// Arabic has no case, but it has spelling variance a reader does not see and a byte
/// comparison does (TOOL-17). The same governorate is written `أريانة` and `اريانة`, a
/// word may carry its vowel marks or not, and a title may be stretched with tatweel. So:
///
/// - vowel marks (U+064B–U+065F), the superscript alef (U+0670) and tatweel (U+0640)
///   are dropped;
/// - `أ` `إ` `آ` `ٱ` become `ا`; `ة` becomes `ه`; `ى` and `ئ` become `ي`; `ؤ` becomes `و`;
///   the Persian `ی` and `ک`, which Arabic text typed on another keyboard carries, become
///   `ي` and `ك`;
/// - Arabic-Indic digits, both sets, become ASCII digits.
///
/// And the French ligatures `œ` and `æ` become `oe` and `ae`, so `cœur` meets `coeur`.
///
/// # Unicode normalisation (#229)
///
/// Before those rules, input is normalised: decomposed accents (a base letter and a combining
/// mark) lose the mark like their precomposed forms do; no-break, thin, narrow and ideographic
/// spaces become a space; hidden format characters (zero-width space, soft hyphen) are dropped; full-width
/// ASCII becomes ASCII; Arabic Presentation Forms-B become their letters (the lam-alef
/// ligatures two letters); the modifier apostrophe and both single quotation marks become
/// `'`; and the Tunisian gaf `ڨ` (U+06A8) becomes `ق`, a lossy merge that makes `ڨابس` Gabès.
/// Every rule, whether it is lossy and why is in `docs/07-reference/fold-rules.md`.
///
/// None of this is a spelling correction; it is the variance a French or Arabic reader
/// would not call a different word. Both sides of a comparison go through it.
///
/// # Examples
///
/// ```
/// use tn_mcp_common::fold;
///
/// // What every caller of this actually wants: an unaccented query reaching
/// // accented data.
/// assert_eq!(fold("Précipitation"), "precipitation");
/// assert_eq!(fold("Ministère"), fold("ministere"));
///
/// // The two the CKAN copy was missing.
/// assert_eq!(fold("Òasis"), "oasis");
/// assert_eq!(fold("Kaìrouan"), "kairouan");
///
/// // A spreadsheet exported without a codepage: `\x82` is CP850 for `é`.
/// assert_eq!(fold("Pr\u{82}cipitation"), "precipitation");
///
/// // And padding, which the INS portal's element names arrive with.
/// assert_eq!(fold("  Population  "), "population");
///
/// // Arabic spelling variance: hamza on the alef, vowel marks, tatweel.
/// assert_eq!(fold("أريانة"), fold("اريانة"));
/// assert_eq!(fold("مَدِينَة"), fold("مدينة"));
/// assert_eq!(fold("تــونس"), fold("تونس"));
/// // Ligatures and Arabic-Indic digits.
/// assert_eq!(fold("Cœur"), "coeur");
/// assert_eq!(fold("٢٠٢٤"), "2024");
/// ```
#[must_use]
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Spaces from the pre-pass can lead or trail: trimmed here, as the original did. One
    // intermediate string, borrowed when trimmed: `fold` runs twice per element on every
    // indicator search (#198).
    let normalised: String = text.chars().flat_map(normalise).collect();
    for c in normalised.trim().chars().flat_map(char::to_lowercase) {
        let mapped = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'ñ' => 'n',
            'ç' => 'c',
            // CP850 bytes that leaked in when a spreadsheet was exported
            // without a codepage. `\x82` is `é`, `\x8a` is `è`. These are the C1
            // control characters U+0082 and U+008A, which text reaches only when a
            // CP850 byte was read as ISO 8859-1 (or as a JSON `\u0082`). Windows-1252
            // turns the same bytes into `‚` and `Š`, so it never produces them, and
            // `tn-tabular` decodes a DOS-codepage CSV as IBM850 itself, so its cells
            // never carry them (#195).
            '\u{82}' | '\u{8a}' => 'e',
            'œ' => {
                out.push_str("oe");
                continue;
            }
            'æ' => {
                out.push_str("ae");
                continue;
            }
            // A combining mark that lowercasing itself makes: `İ` lowercases to `i` and U+0307.
            // Dropped here too so that a second fold changes nothing.
            '\u{0300}'..='\u{036F}' => continue,
            // Arabic vowel marks, the superscript alef and tatweel carry no letter.
            '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => continue,
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ة' => 'ه',
            'ى' | 'ئ' | 'ی' => 'ي',
            'ؤ' => 'و',
            'ک' => 'ك',
            // Arabic-Indic and Extended Arabic-Indic digits.
            '\u{0660}'..='\u{0669}' => digit(c, '\u{0660}'),
            '\u{06F0}'..='\u{06F9}' => digit(c, '\u{06F0}'),
            other => other,
        };
        out.push(mapped);
    }
    out
}

/// The Unicode normalisation `fold` applies before its letter rules (#229), one character in,
/// zero or more out. Each rule is in `docs/07-reference/fold-rules.md`, marked lossless or
/// lossy. Written by hand rather than with a normalisation crate: the cases a Tunisian caller
/// meets are few, and a dependency would add supply-chain surface for the rest of Unicode.
fn normalise(c: char) -> impl Iterator<Item = char> {
    let one = |c: char| -> (Option<char>, Option<char>) { (Some(c), None) };
    let (first, second) = match c {
        // Combining marks (U+0300-U+036F): a decomposed accent folds as the precomposed
        // letter does, which loses the accent. The same loss `é` to `e` already has.
        '\u{0300}'..='\u{036F}' => (None, None),
        // Invisible format characters (zero-width space, the BOM, the soft hyphen, bidirectional
        // overrides and the rest of the family's one list) are not part of a name.
        c if tn_mcp_security::is_hidden_format(c) => (None, None),
        // Space variants: no-break, en and em spaces, thin, narrow no-break, ideographic.
        '\u{00A0}'
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{202F}'
        | '\u{205F}'
        | '\u{3000}' => one(' '),
        // Full-width ASCII (U+FF01-U+FF5E) is the ASCII character 0xFEE0 below.
        '\u{FF01}'..='\u{FF5E}' => {
            one(char::from_u32(u32::from(c).saturating_sub(0xFEE0)).unwrap_or(c))
        }
        // Apostrophes: the modifier letter and both single quotation marks.
        '\u{02BC}' | '\u{2018}' | '\u{2019}' => one('\''),
        // The Tunisian gaf is written with the qaf's letter in the national spelling.
        '\u{06A8}' => one('\u{0642}'),
        '\u{FB8E}'..='\u{FB91}' => one('\u{0643}'),
        '\u{FBFC}'..='\u{FBFF}' => one('\u{064A}'),
        '\u{FE70}'..='\u{FEFC}' => presentation(c),
        other => one(other),
    };
    first.into_iter().chain(second)
}

/// The letters an Arabic Presentation Forms-B character stands for (U+FE70-U+FEFC): the
/// isolated, final, initial and medial shapes of one letter, and the lam-alef ligatures,
/// which are two letters. The letter rules of `fold` then unify hamza and alef variants.
fn presentation(c: char) -> (Option<char>, Option<char>) {
    // Lam-alef ligatures (U+FEF5-U+FEFC) are lam plus an alef.
    let lam_alef = |alef: char| (Some('\u{0644}'), Some(alef));
    let code = u32::from(c);
    let letter = |u: u32| (char::from_u32(u), None);
    match code {
        0xFE70..=0xFE7F => (None, None), // spacing vowel marks: dropped like the combining ones
        0xFE80 => letter(0x0621),
        0xFE81..=0xFE82 => letter(0x0622),
        0xFE83..=0xFE84 => letter(0x0623),
        0xFE85..=0xFE86 => letter(0x0624),
        0xFE87..=0xFE88 => letter(0x0625),
        0xFE89..=0xFE8C => letter(0x0626),
        0xFE8D..=0xFE8E => letter(0x0627),
        0xFE8F..=0xFE92 => letter(0x0628),
        0xFE93..=0xFE94 => letter(0x0629),
        0xFE95..=0xFE98 => letter(0x062A),
        0xFE99..=0xFE9C => letter(0x062B),
        0xFE9D..=0xFEA0 => letter(0x062C),
        0xFEA1..=0xFEA4 => letter(0x062D),
        0xFEA5..=0xFEA8 => letter(0x062E),
        0xFEA9..=0xFEAA => letter(0x062F),
        0xFEAB..=0xFEAC => letter(0x0630),
        0xFEAD..=0xFEAE => letter(0x0631),
        0xFEAF..=0xFEB0 => letter(0x0632),
        0xFEB1..=0xFEB4 => letter(0x0633),
        0xFEB5..=0xFEB8 => letter(0x0634),
        0xFEB9..=0xFEBC => letter(0x0635),
        0xFEBD..=0xFEC0 => letter(0x0636),
        0xFEC1..=0xFEC4 => letter(0x0637),
        0xFEC5..=0xFEC8 => letter(0x0638),
        0xFEC9..=0xFECC => letter(0x0639),
        0xFECD..=0xFED0 => letter(0x063A),
        0xFED1..=0xFED4 => letter(0x0641),
        0xFED5..=0xFED8 => letter(0x0642),
        0xFED9..=0xFEDC => letter(0x0643),
        0xFEDD..=0xFEE0 => letter(0x0644),
        0xFEE1..=0xFEE4 => letter(0x0645),
        0xFEE5..=0xFEE8 => letter(0x0646),
        0xFEE9..=0xFEEC => letter(0x0647),
        0xFEED..=0xFEEE => letter(0x0648),
        0xFEEF..=0xFEF0 => letter(0x0649),
        0xFEF1..=0xFEF4 => letter(0x064A),
        0xFEF5..=0xFEF6 => lam_alef('\u{0622}'),
        0xFEF7..=0xFEF8 => lam_alef('\u{0623}'),
        0xFEF9..=0xFEFA => lam_alef('\u{0625}'),
        0xFEFB..=0xFEFC => lam_alef('\u{0627}'),
        _ => (Some(c), None),
    }
}

/// The ASCII digit at `c`'s distance from `zero`, which callers keep within 0–9.
fn digit(c: char, zero: char) -> char {
    char::from_digit(u32::from(c).saturating_sub(u32::from(zero)), 10).unwrap_or(c)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::{fold, no_match_caveat, no_match_hint, script_label, text_caveats};

    /// #257: the script label follows the letters, not the field name.
    #[test]
    fn the_script_label_follows_the_letters() {
        assert_eq!(script_label("Statistiques des musées en 2018"), "latin");
        assert_eq!(script_label("إحصائيات زيارات المتاحف"), "arabic");
        assert_eq!(script_label("Musées - متاحف"), "mixed");
        assert_eq!(script_label("2018 - 12"), "other");
        assert_eq!(script_label(""), "other");
        // Arabic-Indic digits are not letters; Cyrillic is neither script.
        assert_eq!(script_label("٢٠١٨"), "other");
        assert_eq!(script_label("Москва"), "other");
        // The Arabic Supplement block counts as Arabic, as `has_arabic_letters` does.
        assert_eq!(script_label("\u{0750}"), "arabic");
        // Presentation forms count as Arabic.
        assert_eq!(script_label("\u{FEFB}"), "arabic");
    }

    /// #360: an Arabic query is sent to French; anything else to French and Arabic, with the
    /// note that English is translated first; a blank query gets no hint.
    #[test]
    fn the_zero_result_hint_names_the_other_language() {
        let arabic = no_match_hint("مياه").expect("a hint");
        assert!(arabic.contains("try the French wording"), "{arabic}");
        assert!(!arabic.contains("English"), "{arabic}");

        let english = no_match_hint("water").expect("a hint");
        assert!(
            english.contains("French wording and the Arabic wording"),
            "{english}"
        );
        assert!(english.contains("translated first"), "{english}");
        assert!(
            no_match_hint("eau")
                .expect("a hint")
                .contains("translated first")
        );

        assert!(no_match_hint("   ").is_none());
        assert!(no_match_caveat("eau").is_some());
    }
    use crate::Caveat;
    use tn_mcp_security::{Budget, Sanitiser};

    /// `sanitisation.rs` now accepts a call to `text_caveats` as proof that a
    /// tool labels its portal text, so what it emits has to be checked here —
    /// otherwise widening that guard would have let a helper that emitted
    /// nothing satisfy nine tools at once.
    #[test]
    fn portal_text_is_always_labelled_and_alterations_are_reported_separately() {
        let untouched = Sanitiser::new(Budget::default());
        let caveats = text_caveats(&untouched);
        assert!(
            matches!(caveats.as_slice(), [Caveat::PortalSourcedText]),
            "clean text still gets the label and nothing more: {caveats:?}"
        );

        // Something that has to be stripped: a bidi override, which is the
        // attack the label exists for.
        let mut altered = Sanitiser::new(Budget::default());
        let _ = altered.text("Tunis\u{202e}sinuT");
        assert!(altered.changed(), "the sanitiser did not report a change");

        let caveats = text_caveats(&altered);
        match caveats.as_slice() {
            [
                Caveat::PortalSourcedText,
                Caveat::PartialCoverage { detail },
            ] => assert_eq!(
                detail,
                Sanitiser::REMOVED,
                "the shared sentence, not a rewrite of it"
            ),
            other => panic!("expected the label then the alteration, got {other:?}"),
        }
    }

    /// The divergence, named. Each of these is a case one copy got right and
    /// at least one other got wrong.
    #[test]
    fn every_copy_this_replaces_now_gives_the_same_answer() {
        // `ì` and `ò` — absent from the CKAN copy, so `Òasis` stayed `òasis`
        // there and became `oasis` everywhere else.
        assert_eq!(fold("Òasis"), "oasis");
        assert_eq!(fold("Kaìrouan"), "kairouan");

        // CP850 — only the CKAN copy repaired it, so a mangled station name was
        // reachable through one crate and not the other two.
        assert_eq!(fold("Pr\u{82}cipitation"), "precipitation");
        assert_eq!(fold("Gab\u{8a}s"), "gabes");

        // Trimming — only the INS copy did it.
        assert_eq!(fold("  Sfax "), "sfax");
    }

    /// #229: decomposed accents, space variants, full-width Latin, Arabic presentation forms
    /// and apostrophe variants fold to the key of their canonical form.
    #[test]
    fn unicode_variants_fold_to_their_canonical_form() {
        for (variant, canonical) in [
            // NFD: base letter and combining accent.
            ("Gabe\u{0300}s", "Gabès"),
            ("Be\u{0301}ja", "Béja"),
            ("Ke\u{0301}bili", "Kébili"),
            ("c\u{0327}a", "ça"),
            // Non-breaking and other spaces inside a name.
            ("Sidi\u{00A0}Bouzid", "Sidi Bouzid"),
            ("Sidi\u{2009}Bouzid", "Sidi Bouzid"),
            ("Sidi\u{202F}Bouzid", "Sidi Bouzid"),
            ("Sidi\u{3000}Bouzid", "Sidi Bouzid"),
            ("\u{00A0}Sfax\u{00A0}", "Sfax"),
            // Zero-width space and the soft hyphen.
            ("Sf\u{200B}ax", "Sfax"),
            ("Sf\u{00AD}ax", "Sfax"),
            // Full-width Latin and digits.
            ("\u{FF33}\u{FF46}\u{FF41}\u{FF58}", "Sfax"),
            ("\u{FF12}\u{FF10}\u{FF12}\u{FF14}", "2024"),
            // Arabic presentation forms: the lam-alef ligature and isolated and medial letters.
            ("\u{FEFB}", "\u{0644}\u{0627}"),
            ("\u{FEF5}", "\u{0644}\u{0627}"),
            ("\u{FED5}\u{FE92}\u{FEE6}", "\u{0642}\u{0628}\u{0646}"),
            ("\u{FEB3}\u{FEE8}\u{FE92}", "\u{0633}\u{0646}\u{0628}"),
            // Apostrophes: the modifier letter, the right and left single quotation marks.
            ("L\u{02BC}Ariana", "L'Ariana"),
            ("L\u{2019}Ariana", "L'Ariana"),
            ("L\u{2018}Ariana", "L'Ariana"),
            // The Tunisian gaf is folded to qaf, a lossy merge (docs/07-reference/fold-rules.md).
            (
                "\u{06A8}\u{0627}\u{0628}\u{0633}",
                "\u{0642}\u{0627}\u{0628}\u{0633}",
            ),
        ] {
            assert_eq!(
                fold(variant),
                fold(canonical),
                "{variant:?} vs {canonical:?}"
            );
        }
        assert_eq!(fold("Gabe\u{0300}s"), "gabes");
        assert_eq!(fold("\u{FEFB}"), "\u{0644}\u{0627}");
    }

    /// #229: display text is never altered, and the new rules are idempotent.
    #[test]
    fn the_new_rules_are_idempotent() {
        for input in [
            "Gabe\u{0300}s",
            "Sidi\u{00A0}Bouzid",
            "\u{FF33}fax",
            "\u{FEFB}\u{FED5}",
            "L\u{02BC}Ariana",
            "\u{06A8}\u{0627}\u{0628}\u{0633}",
            "e\u{0301}\u{0301}",
            "\u{FDF2}",
        ] {
            let once = fold(input);
            assert_eq!(fold(&once), once, "{input:?}");
        }
    }

    #[test]
    fn folding_is_idempotent() {
        // It is applied to both sides of a comparison, sometimes to a value
        // that has already been through it. A second pass must change nothing.
        for input in [
            "Précipitation",
            "  Òasis ",
            "Pr\u{82}cipitation",
            "SFAX",
            "أريانة",
            "مَدِينَة",
            "Cœur",
            "٢٠٢٤",
            // #229: decomposed accents, NBSP, full-width, presentation forms, apostrophes, gaf.
            "Gabe\u{0300}s",
            "Sidi\u{00A0}Bouzid",
            "\u{FF33}\u{FF46}\u{FF41}\u{FF58}",
            "\u{FEFB}",
            "L\u{02BC}Ariana",
            "\u{06A8}\u{0627}\u{0628}\u{0633}",
        ] {
            let once = fold(input);
            assert_eq!(fold(&once), once, "folding {input:?} twice changed it");
        }
    }

    #[test]
    fn arabic_letters_are_kept_and_only_their_variance_unified() {
        // A plain word is unchanged: nothing here maps one Arabic letter onto a
        // different one a reader would call another word.
        for word in ["تونس", "صفاقس", "قابس", "مدنين"] {
            assert_eq!(fold(word), word);
        }
        // Spelling variance a reader does not see (TOOL-17).
        assert_eq!(fold("أريانة"), fold("اريانة"));
        assert_eq!(fold("أريانة"), fold("اريانه"));
        assert_eq!(fold("إحصاء"), fold("احصاء"));
        assert_eq!(fold("مَدِينَة"), fold("مدينة"));
        assert_eq!(fold("تــونس"), "تونس");
        assert_eq!(fold("مستشفى"), fold("مستشفي"));
        assert_eq!(fold("رئيس"), fold("رييس"));
        assert_eq!(fold("مؤسسة"), fold("موسسة"));
        assert_eq!(fold("سنة ٢٠٢٤"), "سنه 2024");
        assert_eq!(fold("۱۴۰۲"), "1402");
        // The rest of the arms, each held (review TEST-05): alef madda and wasla, the
        // superscript alef, and the Persian yeh and kaf a Persian keyboard types.
        assert_eq!(fold("آمنة"), fold("امنه"));
        assert_eq!(fold("ٱلله"), fold("الله"));
        assert_eq!(fold("هٰذا"), fold("هذا"));
        assert_eq!(fold("علی"), fold("علي"));
        assert_eq!(fold("کتاب"), fold("كتاب"));
        // And the French ligatures.
        assert_eq!(fold("Cœur"), "coeur");
        assert_eq!(fold("ÆQUO"), "aequo");
    }

    #[test]
    fn folding_is_for_matching_and_not_for_display() {
        // Not a behaviour test — a statement of the contract, so that a change
        // making `fold` lossless enough to display would have to argue with it.
        assert_ne!(
            fold("Précipitation"),
            "Précipitation",
            "the folded form is deliberately not the published text"
        );
    }
}

/// French accents, per plain letter — the fact [`fold`] discards.
///
/// Not every accent in the language: the ones that appear in Tunisian
/// open-data titles, which are French administrative prose. `ç` is here for the
/// same reason as the acutes — *services* and *française* are everywhere and a
/// cedilla is the same class of trap.
const ACCENTS: [(char, &[char]); 6] = [
    ('e', &['é', 'è', 'ê', 'ë']),
    ('a', &['à', 'â']),
    ('u', &['ù', 'û', 'ü']),
    ('i', &['î', 'ï']),
    ('o', &['ô']),
    ('c', &['ç']),
];

/// Every single-accent respelling of one word — [`fold`] run backwards.
///
/// # Why this lives next to `fold` rather than where it is used
///
/// It was first written inside `decisions_live.rs`, and
/// `one_implementation.rs` failed the build for it: *"these files carry their
/// own accent map"*. That guard exists because three copies of accent
/// **folding** once disagreed, and the heuristic that catches a copy cannot
/// tell a copy from an inverse. It was right anyway — the accent table is one
/// fact about French, and a project that keeps its folding in one place should
/// keep its unfolding there too.
///
/// # One substitution at a time
///
/// The full accent neighbourhood of a word is exponential and mostly nonsense.
/// The defect this exists for — a subject counted under `cooperative` when the
/// portal indexes `coopérative` — needs exactly one letter, and one letter is
/// what a French writer actually differs by.
///
/// ```
/// let variants = tn_mcp_common::accent_variants("cooperative");
/// assert!(variants.contains(&"coopérative".to_owned()));
/// assert!(variants.contains(&"cooperàtive".to_owned()));
/// // Never the word itself, and never two accents at once.
/// assert!(!variants.contains(&"cooperative".to_owned()));
/// assert!(!variants.contains(&"coopérativé".to_owned()));
/// // Every variant folds back to what it came from, which is the invariant
/// // that makes this `fold`'s inverse rather than a second opinion about it.
/// assert!(variants.iter().all(|v| tn_mcp_common::fold(v) == "cooperative"));
/// ```
#[must_use]
pub fn accent_variants(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (position, letter) in word.char_indices() {
        let Some((_, accented)) = ACCENTS.iter().find(|(plain, _)| *plain == letter) else {
            continue;
        };
        for variant in *accented {
            let mut respelt = String::with_capacity(word.len() + 2);
            respelt.push_str(word.get(..position).unwrap_or_default());
            respelt.push(*variant);
            respelt.push_str(word.get(position + letter.len_utf8()..).unwrap_or_default());
            out.push(respelt);
        }
    }
    out
}

/// Accented words the catalogues use, spelled as they use them (TOOL-16).
///
/// CKAN's full-text search does not treat accents consistently. On 2026-12-11 the national
/// catalogue found 14 datasets for `pétrole` and 8 for `petrole`, and agridata 78 for
/// `pêche`, 66 for `peche` and 86 for both, while `évolution` and `evolution` found the
/// same. A model usually types without accents. So a query word listed here, under any
/// spelling, is searched under every spelling below that folds to the same word, and
/// under its unaccented form ([`catalogue_spellings`]).
///
/// Taken from the data, not from a dictionary: every accented word of four letters or
/// more in at least 10 of the 4,438 datasets on the national catalogue, agridata and
/// openculture (titles, descriptions and tags, 2026-12-11), less words nobody searches
/// for (`présente`, `auprès`, `être`), plus common query terms the audit named
/// (`électricité`, `coopérative`, `hôpital`). Where the catalogue uses two accented
/// spellings, both are here: `maraîchères` in 31 datasets and `maraichères` in 44.
pub const CATALOGUE_SPELLINGS: &[&str] = &[
    "accès",
    "activité",
    "activités",
    "adhérents",
    "aménagement",
    "année",
    "années",
    "archéologique",
    "archéologiques",
    "arrêté",
    "atmosphérique",
    "août",
    "bibliothèque",
    "bibliothèques",
    "budgétaires",
    "bénéficiaires",
    "béja",
    "capacité",
    "catégorie",
    "catégories",
    "cinéma",
    "coopérative",
    "coopératives",
    "cotière",
    "création",
    "crédits",
    "céréales",
    "céréaliculture",
    "côtière",
    "décembre",
    "décret",
    "délégation",
    "délégations",
    "dépenses",
    "développement",
    "données",
    "donnée",
    "économie",
    "école",
    "écoles",
    "édition",
    "éducation",
    "électricité",
    "électrique",
    "élection",
    "élections",
    "élevage",
    "élèves",
    "énergie",
    "équipements",
    "espèce",
    "espèces",
    "établissement",
    "établissements",
    "état",
    "étudiants",
    "événements",
    "évolution",
    "février",
    "forestière",
    "forestières",
    "forêt",
    "forêts",
    "fourragères",
    "gabès",
    "géographique",
    "géographiques",
    "hôpital",
    "hôpitaux",
    "humidité",
    "irrigué",
    "irriguée",
    "irriguées",
    "irrigués",
    "kassérine",
    "kébili",
    "kélibia",
    "légumes",
    "légumineuses",
    "maraichères",
    "maraîchage",
    "maraîchère",
    "maraîchères",
    "marchés",
    "matériel",
    "médenine",
    "météo",
    "météorologiques",
    "ministère",
    "municipalité",
    "municipalités",
    "musée",
    "musées",
    "numérique",
    "pâturages",
    "période",
    "périmètres",
    "pétrole",
    "pétrolier",
    "pétroliers",
    "pêche",
    "phréatique",
    "phréatiques",
    "pluviométrie",
    "précipitation",
    "précipitations",
    "prélèvement",
    "propriétaire",
    "quantité",
    "quantités",
    "référence",
    "région",
    "régional",
    "régionale",
    "régionales",
    "régionaux",
    "régions",
    "répartition",
    "réseau",
    "réseaux",
    "résultats",
    "salinité",
    "santé",
    "scéniques",
    "sécheresse",
    "sécurité",
    "société",
    "sociétés",
    "societés",
    "système",
    "température",
    "températures",
    "unité",
    "unités",
    "université",
    "universités",
    "variétés",
    "végétale",
    "végétales",
    "véhicules",
    "vétérinaire",
    "vétérinaires",
    "œufs",
    "œuvre",
    "œuvres",
];

/// Every spelling of `word` the catalogues use, with its unaccented form first, when
/// [`CATALOGUE_SPELLINGS`] lists it; empty otherwise.
///
/// Only a word made of letters is looked up: anything carrying search syntax (`:`,
/// quotes, parentheses, `*`) is the caller's own query and is left alone.
///
/// ```
/// let spellings = tn_mcp_common::catalogue_spellings("petrole");
/// assert_eq!(spellings, ["petrole", "pétrole"]);
/// assert_eq!(tn_mcp_common::catalogue_spellings("Maraîchères"), ["maraicheres", "maraichères", "maraîchères"]);
/// assert!(tn_mcp_common::catalogue_spellings("tunis").is_empty());
/// assert!(tn_mcp_common::catalogue_spellings("text:pétrole").is_empty());
/// ```
#[must_use]
pub fn catalogue_spellings(word: &str) -> Vec<String> {
    // Defensive: a word with syntax in it folds to no entry anyway, since every entry is
    // letters only (held by `the_lexicon_holds_accented_lowercase_words_once`).
    if word.is_empty() || !word.chars().all(char::is_alphabetic) {
        return Vec::new();
    }
    let key = fold(word);
    let mut spellings: Vec<String> = CATALOGUE_SPELLINGS
        .iter()
        .filter(|spelling| fold(spelling) == key)
        .map(|spelling| (*spelling).to_owned())
        .collect();
    if spellings.is_empty() {
        return spellings;
    }
    spellings.sort();
    spellings.insert(0, key);
    spellings.dedup();
    spellings
}

#[cfg(test)]
mod catalogue_spelling_tests {
    use super::{CATALOGUE_SPELLINGS, catalogue_spellings, fold};

    /// Every entry is an accented spelling, lowercase, listed once: a plain word here
    /// would expand into itself, and a capital would never equal a folded lookup.
    #[test]
    fn the_lexicon_holds_accented_lowercase_words_once() {
        let mut seen = std::collections::BTreeSet::new();
        for spelling in CATALOGUE_SPELLINGS {
            assert!(!spelling.is_ascii(), "`{spelling}` carries no accent");
            // Letters only: the search sends these unquoted inside `text:( … OR … )`,
            // where any other character would be query syntax.
            assert!(
                spelling.chars().all(char::is_alphabetic),
                "`{spelling}` is not letters only"
            );
            assert_eq!(
                spelling.to_lowercase(),
                *spelling,
                "`{spelling}` is not lowercase"
            );
            assert!(seen.insert(*spelling), "`{spelling}` is listed twice");
            assert_ne!(fold(spelling), *spelling);
        }
    }

    #[test]
    fn a_word_is_searched_under_every_spelling_the_catalogues_use() {
        assert_eq!(catalogue_spellings("petrole"), ["petrole", "pétrole"]);
        assert_eq!(catalogue_spellings("PÊCHE"), ["peche", "pêche"]);
        assert_eq!(
            catalogue_spellings("maraicheres"),
            ["maraicheres", "maraichères", "maraîchères"]
        );
        assert_eq!(catalogue_spellings("oeufs"), ["oeufs", "œufs"]);
        // Not listed, or not a plain word: left alone.
        assert!(catalogue_spellings("tunis").is_empty());
        assert!(catalogue_spellings("text:petrole").is_empty());
        assert!(catalogue_spellings("\"petrole\"").is_empty());
        assert!(catalogue_spellings("petrole*").is_empty());
        assert!(catalogue_spellings("").is_empty());
    }
}

#[cfg(test)]
mod accent_variant_tests {
    use super::{accent_variants, fold};

    /// The invariant that makes this the inverse of `fold` rather than a second
    /// opinion about accents.
    ///
    /// If a variant folded to something else, the two tables would have drifted
    /// — which is the failure `one_implementation.rs` was written for, and the
    /// reason this function sits in this file.
    #[test]
    fn every_variant_folds_back_to_the_word_it_came_from() {
        for word in [
            "cooperative",
            "petrole",
            "energie",
            "securite",
            "adresse",
            "mutuelle",
            "francaise",
        ] {
            let variants = accent_variants(word);
            assert!(!variants.is_empty(), "`{word}` has accentable letters");
            for variant in &variants {
                assert_eq!(
                    fold(variant),
                    word,
                    "`{variant}` does not fold back to `{word}`, so the accent table and \
                     `fold` disagree"
                );
                assert_ne!(variant, word, "a variant that changes nothing");
            }
        }
    }

    #[test]
    fn a_word_with_no_accentable_letter_has_no_variants() {
        assert!(accent_variants("").is_empty());
        assert!(accent_variants("SMSA").is_empty());
    }

    /// #229: no single character, alone or between letters or before a combining accent, changes
    /// when folded a second time (`İ` lowercases to a letter and a combining dot).
    #[test]
    fn every_char_folds_idempotently() {
        let mut bad = Vec::new();
        for u in 0u32..0x2FFFF {
            if let Some(c) = char::from_u32(u) {
                for s in [c.to_string(), format!("a{c}b"), format!("{c}\u{0301}")] {
                    let once = fold(&s);
                    if fold(&once) != once {
                        bad.push(format!("U+{u:04X}"));
                        break;
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} {:?}",
            bad.len(),
            bad.iter().take(30).collect::<Vec<_>>()
        );
    }
}

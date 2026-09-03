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

/// Lowercase, strip accents, repair CP850 mojibake, and trim.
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
/// Arabic is left alone: it has no case, and its names are matched whole.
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
/// ```
#[must_use]
pub fn fold(text: &str) -> String {
    text.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'ñ' => 'n',
            'ç' => 'c',
            // CP850 bytes that leaked in when a spreadsheet was exported
            // without a codepage. `\x82` is `é`, `\x8a` is `è`.
            '\u{82}' | '\u{8a}' => 'e',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::{fold, text_caveats};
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

    #[test]
    fn folding_is_idempotent() {
        // It is applied to both sides of a comparison, sometimes to a value
        // that has already been through it. A second pass must change nothing.
        for input in ["Précipitation", "  Òasis ", "Pr\u{82}cipitation", "SFAX"] {
            let once = fold(input);
            assert_eq!(fold(&once), once, "folding {input:?} twice changed it");
        }
    }

    #[test]
    fn arabic_is_left_alone() {
        // Half this family's data is Arabic, and none of these rules apply to
        // it. Mapping anything there would silently break matching on the
        // script that has no accents to strip.
        let arabic = "تونس";
        assert_eq!(fold(arabic), arabic);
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
}

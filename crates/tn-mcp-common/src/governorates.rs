//! Tunisia's 24 governorates, under every name a caller or a portal uses for them.
//!
//! The portals name a governorate in French, in Arabic, or in a Latin spelling of the
//! Arabic, and rarely the same way twice: the transport portal's taxi resources say
//! `gouvernorat de Beja`, the interior ministry's datasets say `Béja`, `Kef`, `ElKef` and
//! `Le kef`, and the national catalogue's `spatial_geoName` held, on 2026-12-11, mostly
//! French names in each publisher's own spelling (`Kbelli`, `Bizert`, `Mednine`) and
//! Arabic only for nationwide scope. A caller writes whichever they know. Folding (see [`crate::fold`]) closes the accent and case gaps; it
//! cannot take `صفاقس` to `Sfax`. This table does (TOOL-17).
//!
//! The rows live in `data/gazetteer-governorates.tsv`, whose header names the source of the
//! codes, the edition, the institute's stated terms and the update procedure (#224). Each row
//! carries the institute's code and the ISO 3166-2:TN code as separate fields.
//!
//! The names are the governorates' official French and Arabic names, with the Latin
//! spellings in common use beside them. They are matched folded and without spaces,
//! hyphens or apostrophes, so `Sidi-Bouzid`, `sidi bouzid` and `SIDI BOUZID` are one key,
//! and without the Arabic article or a leading `ولاية` ("governorate of"), so `الكاف`,
//! `كاف` and `ولاية الكاف` are one key too.

use crate::fold;

/// The gazetteer file: its header records the source, the edition, the institute's stated
/// terms and the update procedure. Compiled in, so a build holds exactly the reviewed rows.
const GAZETTEER: &str = include_str!("../data/gazetteer-governorates.tsv");

/// What a validity field holds when no source read states the date: never filled in.
pub const NOT_ESTABLISHED: &str = "not established";

/// One governorate: its codes, its names, and where and when they were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Governorate {
    /// The institute's code for the governorate (its region dimension's key), a string
    /// because it is a code and not a quantity.
    pub ins_code: &'static str,
    /// The ISO 3166-2:TN code. It differs from `ins_code` for 17 of the 24 governorates, so a
    /// result names which system a code belongs to.
    pub iso_code: &'static str,
    /// The French name (Latin script), as the interior ministry writes it.
    pub french: &'static str,
    /// The Arabic name.
    pub arabic: &'static str,
    /// Other spellings a caller may write: with or without the article,
    /// transliterations. Used to recognise a name, never sent to a portal.
    pub also: &'static [&'static str],
    /// The national catalogue's own spellings, where they differ from `french`: what
    /// its `spatial_geoName` held on 2026-12-11. That field is matched exactly, so these
    /// are what a filter has to send.
    pub published: &'static [&'static str],
    /// When the governorate began, or [`NOT_ESTABLISHED`].
    pub valid_from: &'static str,
    /// When it ended, or [`NOT_ESTABLISHED`]. Not a statement that it is current.
    pub valid_to: &'static str,
    /// The `ins_code` of the entry that replaces this one, when a source records one.
    pub replaced_by: Option<&'static str>,
    /// The institute's own date for the dimension the codes were read from.
    pub edition: &'static str,
    /// The dimension the codes were read from.
    pub source: &'static str,
}

impl Governorate {
    /// Every name this governorate goes by.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        [self.french, self.arabic]
            .into_iter()
            .chain(self.published.iter().copied())
            .chain(self.also.iter().copied())
    }

    /// The names a portal's exact-match field may hold: French, Arabic, and the
    /// catalogue's own spellings. Not the transliterations in `also`.
    ///
    /// Kept to these on purpose. On 2026-12-11 the national catalogue's web firewall
    /// answered `spatial_geoName:("Sfax" OR "Safaqis")` with HTTP 500 and a "Web Page
    /// Blocked" page, while every governorate's group of these names passed: a longer
    /// list sends more text for the firewall to object to and finds nothing more,
    /// since no dataset is filed under a transliteration.
    pub fn filed_as(&self) -> impl Iterator<Item = &'static str> {
        [self.french, self.arabic]
            .into_iter()
            .chain(self.published.iter().copied())
    }
}

/// The gazetteer's rows, in the file's order, which is the institute's code order: `11`
/// Tunis to `63` Kébili. That is not the order of the ISO codes, which end with `TN-83`
/// Tataouine; the two numbering systems are separate fields on purpose.
///
/// Read once from the compiled-in file. A row that does not have its eleven columns is left
/// out, and `the_gazetteer_file_holds_24_complete_rows` fails if that ever happens.
#[must_use]
pub fn governorates() -> &'static [Governorate] {
    static ROWS: std::sync::OnceLock<Vec<Governorate>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| GAZETTEER.lines().filter_map(row).collect())
}

/// The governorate whose institute code is `ins_code`, if it is one.
#[must_use]
pub fn governorate_by_ins_code(ins_code: &str) -> Option<&'static Governorate> {
    governorates().iter().find(|g| g.ins_code == ins_code)
}

/// The gazetteer's edition, the institute's date for the dimension: one value for the file.
#[must_use]
pub fn gazetteer_edition() -> Option<&'static str> {
    governorates().first().map(|g| g.edition)
}

/// One gazetteer line, or `None` for a comment, a blank line or a short row.
fn row(line: &'static str) -> Option<Governorate> {
    if line.trim().is_empty() || line.starts_with('#') {
        return None;
    }
    let mut c = line.split('\t');
    let list = |s: &'static str| -> &'static [&'static str] {
        // Leaked once per row at load: the table lives for the whole process.
        Box::leak(
            s.split(';')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        )
    };
    let (ins_code, iso_code, french, arabic) = (c.next()?, c.next()?, c.next()?, c.next()?);
    let (also, published) = (list(c.next()?), list(c.next()?));
    let (valid_from, valid_to) = (c.next()?, c.next()?);
    let replaced_by = c.next()?;
    let (edition, source) = (c.next()?, c.next()?);
    Some(Governorate {
        ins_code,
        iso_code,
        french,
        arabic,
        also,
        published,
        valid_from,
        valid_to,
        replaced_by: (!replaced_by.is_empty()).then_some(replaced_by),
        edition,
        source,
    })
}

/// A name as a key: folded, without the spaces, hyphens and apostrophes that the
/// portals put in and leave out at random. `fold` has already turned the space and apostrophe
/// variants (no-break space, `’`, `ʼ`) into the ASCII ones listed here.
///
/// For comparing two names of places, at any level; never for showing one.
#[must_use]
pub fn place_key(name: &str) -> String {
    let joined: String = fold(name)
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_' | '\'' | '.'))
        .collect();
    // `ولاية`, "governorate of", folded: its `ة` is `ه` by now.
    let bare = joined.strip_prefix("ولايه").unwrap_or(&joined);
    // The article, where a name remains after it: `الكاف` is `كاف`. Every Arabic
    // name in the table that starts with `ال` starts with the article.
    match bare.strip_prefix("ال") {
        Some(rest) if rest.chars().count() >= 3 => rest.to_owned(),
        _ => bare.to_owned(),
    }
}

/// How a place name was matched. Written into results beside the match (#228).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    /// The input is a gazetteer code: the institute's (`34`) or the ISO one (`TN-61`).
    Code,
    /// The input is a governorate's French, Arabic or catalogue name, in any case and accent.
    Name,
    /// The input is one of the recorded alternative spellings (`Safaqis`, `Tatouine`).
    Alias,
    /// Neither text is a governorate and every word of the needle is a whole word of the text.
    /// Containment inside a word never counts: `Tunisie` is not `Tunis`.
    Words,
}

impl MatchKind {
    /// The label as written in results.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Name => "name",
            Self::Alias => "alias",
            Self::Words => "words",
        }
    }
}

/// What resolving a place name through the gazetteer gives: one record, several, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution<'a> {
    /// One record, and how the input matched it.
    Match {
        /// The record.
        governorate: &'a Governorate,
        /// How the input matched.
        kind: MatchKind,
    },
    /// The input names more than one record. Nothing is picked: the candidates are listed
    /// with their validity dates, so the caller can say which one is meant.
    Ambiguous {
        /// Every record the input names.
        candidates: Vec<&'a Governorate>,
    },
    /// No record. Never a guess.
    None,
}

/// Resolve `name` against `rows`: by code, then by name, then by alias.
///
/// More than one record under one name is [`Resolution::Ambiguous`], which is what two
/// vintages of one unit sharing a name look like.
#[must_use]
pub fn resolve_in<'a>(rows: &'a [Governorate], name: &str) -> Resolution<'a> {
    let code = name.trim().to_ascii_uppercase();
    if !code.is_empty() {
        let coded: Vec<&Governorate> = rows
            .iter()
            .filter(|g| g.ins_code == code || g.iso_code == code)
            .collect();
        if let Some(found) = settle(coded, MatchKind::Code) {
            return found;
        }
    }
    let wanted = place_key(name);
    if wanted.is_empty() {
        return Resolution::None;
    }
    let by_name: Vec<&Governorate> = rows
        .iter()
        .filter(|g| g.filed_as().any(|n| place_key(n) == wanted))
        .collect();
    if let Some(found) = settle(by_name, MatchKind::Name) {
        return found;
    }
    let by_alias: Vec<&Governorate> = rows
        .iter()
        .filter(|g| g.also.iter().any(|n| place_key(n) == wanted))
        .collect();
    settle(by_alias, MatchKind::Alias).unwrap_or(Resolution::None)
}

fn settle(found: Vec<&Governorate>, kind: MatchKind) -> Option<Resolution<'_>> {
    match found.as_slice() {
        [] => None,
        [one] => Some(Resolution::Match {
            governorate: one,
            kind,
        }),
        _ => Some(Resolution::Ambiguous { candidates: found }),
    }
}

/// Resolve `name` against the gazetteer.
#[must_use]
pub fn resolve_place(name: &str) -> Resolution<'static> {
    resolve_in(governorates(), name)
}

/// The governorate `name` names, under any of its names.
///
/// `None` for anything else — a delegation, a city, a typo. Never a guess. A gazetteer
/// code is not a name here: [`resolve_place`] reads those.
#[must_use]
pub fn governorate(name: &str) -> Option<&'static Governorate> {
    match resolve_place(name) {
        Resolution::Match {
            governorate,
            kind: MatchKind::Name | MatchKind::Alias,
        } => Some(governorate),
        _ => None,
    }
}

/// The typed result of comparing a name a portal published with the place a caller asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceMatch {
    /// They are the same place, and how that was established.
    Match(MatchKind),
    /// The asked-for name names several records; nothing was compared.
    Ambiguous {
        /// The records it names.
        candidates: Vec<&'static Governorate>,
    },
    /// They are not the same place.
    None,
}

/// Whether `text`, a name a portal published, is the place `needle` names.
///
/// - If either is a governorate, both must be, and the same one: `صفاقس` is `Sfax`, and
///   `Tunisie`, `Sfax Sud` and `Arous` are not governorates, so they match neither `Tunis`,
///   `Sfax` nor `Ben Arous`.
/// - If neither is, every word of the needle must be a whole word of the text
///   ([`MatchKind::Words`]): `Djerba Houmt Souk` is `djerba`. Containment inside a word never
///   matches, and nothing is fuzzy.
#[must_use]
pub fn match_place(text: &str, needle: &str) -> PlaceMatch {
    let (asked, published) = (resolve_place(needle), resolve_place(text));
    match (asked, published) {
        (Resolution::Ambiguous { candidates }, _) => PlaceMatch::Ambiguous { candidates },
        (
            Resolution::Match {
                governorate: a,
                kind,
            },
            Resolution::Match { governorate: b, .. },
        ) => {
            if a == b {
                PlaceMatch::Match(kind)
            } else {
                PlaceMatch::None
            }
        }
        (Resolution::None, Resolution::None) => {
            let words = |s: &str| -> Vec<String> {
                fold(s)
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect()
            };
            let (wanted, have) = (words(needle), words(text));
            if !wanted.is_empty() && wanted.iter().all(|w| have.contains(w)) {
                PlaceMatch::Match(MatchKind::Words)
            } else {
                PlaceMatch::None
            }
        }
        _ => PlaceMatch::None,
    }
}

/// Whether `text` is the place `needle` names: [`match_place`] reduced to a yes or no.
#[must_use]
pub fn same_place(text: &str, needle: &str) -> bool {
    matches!(match_place(text, needle), PlaceMatch::Match(_))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #224: the file holds the 24 governorates, each row complete, each code unique, and the
    /// institute's code and the ISO code differ for 17 of them, as the dimension states.
    #[test]
    fn the_gazetteer_file_holds_24_complete_rows() {
        let data_rows = GAZETTEER
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .count();
        assert_eq!(
            data_rows, 24,
            "a row that does not parse is dropped silently"
        );
        assert_eq!(governorates().len(), 24);
        let mut ins: Vec<_> = governorates().iter().map(|g| g.ins_code).collect();
        // The file's order is the institute's code order (11 Tunis to 63 Kébili).
        assert!(ins.is_sorted());
        let mut iso: Vec<_> = governorates().iter().map(|g| g.iso_code).collect();
        ins.sort_unstable();
        ins.dedup();
        iso.sort_unstable();
        iso.dedup();
        assert_eq!((ins.len(), iso.len()), (24, 24));
        let differing = governorates()
            .iter()
            .filter(|g| g.iso_code.strip_prefix("TN-") != Some(g.ins_code))
            .count();
        assert_eq!(differing, 17);
        assert_eq!(gazetteer_edition(), Some("2024-02-26"));
        for g in governorates() {
            assert_eq!(g.valid_from, NOT_ESTABLISHED, "{}", g.french);
            assert_eq!(g.valid_to, NOT_ESTABLISHED, "{}", g.french);
            assert_eq!(g.replaced_by, None, "{}", g.french);
            assert!(g.source.starts_with("ins:"), "{}", g.french);
        }
    }

    /// #224: French, Arabic and a Latin spelling each reach one INS code and one ISO code.
    #[test]
    fn every_governorate_resolves_from_french_arabic_and_latin_to_one_pair_of_codes() {
        for g in governorates() {
            let latin = g.also.first().copied().unwrap_or(g.french);
            for spelling in [g.french, g.arabic, latin] {
                let found = governorate(spelling).unwrap_or_else(|| panic!("{spelling}"));
                assert_eq!(
                    (found.ins_code, found.iso_code),
                    (g.ins_code, g.iso_code),
                    "{spelling}"
                );
            }
        }
        let sfax = governorate("صفاقس").unwrap();
        assert_eq!((sfax.ins_code, sfax.iso_code), ("34", "TN-61"));
        let tunis = governorate("Tunis").unwrap();
        assert_eq!((tunis.ins_code, tunis.iso_code), ("11", "TN-11"));
        // The interior ministry's capitals dataset spells Tataouine `Tatouine`.
        assert_eq!(governorate("Tatouine").map(|g| g.ins_code), Some("53"));
        assert_eq!(
            governorate_by_ins_code("63").map(|g| g.french),
            Some("Kébili")
        );
        assert_eq!(governorate_by_ins_code("83"), None);
    }

    /// #224: the file's header names its source, edition, terms and update procedure.
    #[test]
    fn the_gazetteer_header_records_source_terms_and_procedure() {
        for needed in [
            "RDS_DICT_REGIONS_NSO",
            "LastUpdated 2024-02-26",
            "read on 2026-12-19 at https://www.ins.tn/conditions-utilisation",
            "mention préalable de la paternité",
            "Update procedure",
        ] {
            assert!(GAZETTEER.contains(needed), "{needed}");
        }
    }

    #[test]
    fn every_name_finds_its_own_governorate_and_no_other() {
        for g in governorates() {
            for name in g.names() {
                assert_eq!(governorate(name), Some(g), "{name}");
            }
        }
        // No key names two governorates.
        let mut seen: std::collections::BTreeMap<String, &str> = Default::default();
        for g in governorates() {
            for name in g.names() {
                if let Some(other) = seen.insert(place_key(name), g.french) {
                    assert_eq!(other, g.french, "`{name}` names {other} and {}", g.french);
                }
            }
        }
    }

    #[test]
    fn a_name_matches_across_scripts_spellings_and_articles() {
        assert!(same_place("Sfax", "صفاقس"));
        assert!(same_place("Beja", "باجة"));
        assert!(same_place("Kef", "الكاف"));
        assert!(same_place("Le kef", "El Kef"));
        assert!(same_place("Sidi-Bouzid", "SIDI BOUZID"));
        assert!(same_place("Médenine", "medenine"));
        // Arabic spelling variants fold together, so either finds it.
        assert!(same_place("Ariana", "اريانة"));
        assert!(same_place("Ariana", "أريانه"));
        // The Arabic article and "governorate of" are not part of the name (review
        // CORR-05): `منستير` and `كاف` were matched to nothing.
        assert!(same_place("Monastir", "منستير"));
        assert!(same_place("Le Kef", "كاف"));
        assert!(same_place("Kairouan", "قيروان"));
        assert!(same_place("Mahdia", "مهدية"));
        assert!(same_place("Sfax", "ولاية صفاقس"));
        assert!(same_place("Le Kef", "ولاية الكاف"));
        assert_eq!(governorate("كاف").map(|g| g.french), Some("Le Kef"));
        // Two governorates never match, whatever the script.
        assert!(!same_place("Sfax", "سوسة"));
        assert!(!same_place("Kebili", "قابس"));
    }

    /// #229: the gaf spelling of Gabès, decomposed accents and a modifier apostrophe resolve.
    #[test]
    fn the_gaf_spelling_and_unicode_variants_resolve_to_their_governorate() {
        let gabes = governorate("قابس").unwrap();
        assert_eq!(governorate("\u{06A8}ابس"), Some(gabes));
        assert_eq!(governorate("Gabe\u{0300}s"), Some(gabes));
        assert_eq!(
            governorate("L\u{02BC}Ariana").map(|g| g.french),
            Some("Ariana")
        );
        assert_eq!(
            governorate("Sidi\u{00A0}Bouzid").map(|g| g.french),
            Some("Sidi Bouzid")
        );
        // The gaf merge is lossy and stays inside fold: no other governorate changes.
        assert_eq!(governorate("\u{06A8}فصة").map(|g| g.french), Some("Gafsa"));
    }

    #[test]
    fn a_name_that_is_not_a_governorate_matches_by_whole_words_only() {
        assert_eq!(governorate("Djerba"), None);
        assert!(same_place("Djerba Houmt Souk", "djerba"));
        assert!(!same_place("Djerba", "Zarzis"));
        assert_eq!(governorate(""), None);
    }

    /// #228: pairs that must never match in the default mode, and pairs that must.
    #[test]
    fn the_must_not_match_and_must_match_pairs() {
        for (text, needle) in [
            ("Tunis", "Tunisie"),
            ("Tunisie", "Tunis"),
            ("Ben Arous", "Arous"),
            ("Arous", "Ben Arous"),
            ("Sfax Sud", "Sfax"),
            ("Sfax", "Sfax Sud"),
            ("Carthage", "Tunis"),
            ("Ariana", "Ariana Ville"),
            ("Djerba Midoun", "Djerba Houmt Souk"),
            ("Tunisie", "Tunis Nord"),
            ("Kasserine", "Kasserin"),
        ] {
            assert!(!same_place(text, needle), "{text} must not match {needle}");
        }
        for (text, needle, kind) in [
            ("Sfax", "صفاقس", MatchKind::Name),
            ("Sfax", "safaqis", MatchKind::Alias),
            ("Sfax", "TN-61", MatchKind::Code),
            ("Djerba Houmt Souk", "Houmt Souk", MatchKind::Words),
        ] {
            assert_eq!(
                match_place(text, needle),
                PlaceMatch::Match(kind),
                "{text} / {needle}"
            );
        }
        assert_eq!(
            match_place("Sfax", "34"),
            PlaceMatch::Match(MatchKind::Code)
        );
        assert_eq!(
            match_place("Béja", "TN-31"),
            PlaceMatch::Match(MatchKind::Code)
        );
        assert_eq!(MatchKind::Words.as_str(), "words");
    }

    /// Two records sharing a name are ambiguous, with both candidates and their dates; an
    /// unknown name is none (#228).
    #[test]
    fn two_vintages_of_one_unit_are_ambiguous_and_carry_their_dates() {
        const TWO: &str = "11\tTN-11\tTunis\tتونس\t\t\t1956-03-20\t2000-01-01\t12\t2012\ttest\n12\tTN-12\tTunis\tتونس\t\t\t2000-01-01\tnot established\t\t2012\ttest\n";
        let rows: Vec<Governorate> = TWO.lines().filter_map(row).collect();
        assert_eq!(rows.len(), 2);
        match resolve_in(&rows, "Tunis") {
            Resolution::Ambiguous { candidates } => {
                let dates: Vec<_> = candidates
                    .iter()
                    .map(|g| (g.valid_from, g.valid_to, g.replaced_by))
                    .collect();
                assert_eq!(
                    dates,
                    [
                        ("1956-03-20", "2000-01-01", Some("12")),
                        ("2000-01-01", NOT_ESTABLISHED, None)
                    ]
                );
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            resolve_in(&rows, "12"),
            Resolution::Match {
                governorate: rows.get(1).unwrap(),
                kind: MatchKind::Code
            }
        );
        assert_eq!(resolve_place("Atlantis"), Resolution::None);
        assert_eq!(resolve_place(""), Resolution::None);
    }
}

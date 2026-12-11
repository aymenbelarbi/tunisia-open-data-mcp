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
//! The names are the governorates' official French and Arabic names, with the Latin
//! spellings in common use beside them. They are matched folded and without spaces,
//! hyphens or apostrophes, so `Sidi-Bouzid`, `sidi bouzid` and `SIDI BOUZID` are one key,
//! and without the Arabic article or a leading `ولاية` ("governorate of"), so `الكاف`,
//! `كاف` and `ولاية الكاف` are one key too.

use crate::fold;

/// One governorate and its names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Governorate {
    /// The French name, as the interior ministry writes it.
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

/// The 24, in the order of their official codes (11 Tunis to 83 Tataouine).
///
/// `published` holds the national catalogue's own spellings as of 2026-12-11 (`Kbelli`,
/// `Bizert`, `Mednine`, `Sidi bouzid`, `gouvernorat de Zaghouan`), because its
/// `spatial_geoName` is matched exactly, case and accents included.
pub const GOVERNORATES: [Governorate; 24] = [
    governorate_entry("Tunis", "تونس", &[], &[]),
    governorate_entry("Ariana", "أريانة", &["L'Ariana", "Aryana"], &[]),
    governorate_entry("Ben Arous", "بن عروس", &[], &[]),
    governorate_entry("Manouba", "منوبة", &["La Manouba", "Mannouba"], &[]),
    governorate_entry("Nabeul", "نابل", &[], &[]),
    governorate_entry("Zaghouan", "زغوان", &[], &["gouvernorat de Zaghouan"]),
    governorate_entry("Bizerte", "بنزرت", &["Bizerta", "Banzart"], &["Bizert"]),
    governorate_entry("Béja", "باجة", &["Baja"], &["Beja"]),
    governorate_entry("Jendouba", "جندوبة", &[], &[]),
    governorate_entry("Le Kef", "الكاف", &["El Kef", "Al Kaf"], &["Kef"]),
    governorate_entry("Siliana", "سليانة", &[], &[]),
    governorate_entry("Sousse", "سوسة", &["Susa"], &[]),
    governorate_entry("Monastir", "المنستير", &[], &[]),
    governorate_entry("Mahdia", "المهدية", &[], &[]),
    governorate_entry("Sfax", "صفاقس", &["Safaqis"], &[]),
    governorate_entry("Kairouan", "القيروان", &["Qairouan", "Kairwan"], &[]),
    governorate_entry("Kasserine", "القصرين", &[], &[]),
    governorate_entry("Sidi Bouzid", "سيدي بوزيد", &[], &["Sidi bouzid"]),
    governorate_entry("Gabès", "قابس", &["Qabis"], &["Gabes"]),
    governorate_entry("Médenine", "مدنين", &["Medenine"], &["Mednine"]),
    governorate_entry("Tataouine", "تطاوين", &["Tatawin"], &[]),
    governorate_entry("Gafsa", "قفصة", &[], &[]),
    governorate_entry("Tozeur", "توزر", &[], &[]),
    governorate_entry("Kébili", "قبلي", &["Kebili", "Qibili"], &["Kbelli"]),
];

/// A table row; a function so the table above fits one row per governorate.
const fn governorate_entry(
    french: &'static str,
    arabic: &'static str,
    also: &'static [&'static str],
    published: &'static [&'static str],
) -> Governorate {
    Governorate {
        french,
        arabic,
        also,
        published,
    }
}

/// A name as a key: folded, without the spaces, hyphens and apostrophes that the
/// portals put in and leave out at random.
fn key(name: &str) -> String {
    let joined: String = fold(name)
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_' | '\'' | '’' | '.'))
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

/// The governorate `name` names, under any of its names.
///
/// `None` for anything else — a delegation, a city, a typo. Never a guess: a caller
/// that gets `None` falls back to comparing the text itself.
#[must_use]
pub fn governorate(name: &str) -> Option<&'static Governorate> {
    let wanted = key(name);
    if wanted.is_empty() {
        return None;
    }
    GOVERNORATES
        .iter()
        .find(|g| g.names().any(|n| key(n) == wanted))
}

/// Whether `text`, a name a portal published, is the place `needle` names.
///
/// When both name a governorate, they match if it is the same one, whatever language
/// or spelling either is in: `صفاقس` matches `Sfax`. Otherwise, the folded text must
/// contain the folded needle, which is what every matcher in this family did before.
#[must_use]
pub fn same_place(text: &str, needle: &str) -> bool {
    match (governorate(text), governorate(needle)) {
        (Some(a), Some(b)) => a == b,
        _ => fold(text).contains(&fold(needle)),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn every_name_finds_its_own_governorate_and_no_other() {
        for g in &GOVERNORATES {
            for name in g.names() {
                assert_eq!(governorate(name), Some(g), "{name}");
            }
        }
        // No key names two governorates.
        let mut seen: std::collections::BTreeMap<String, &str> = Default::default();
        for g in &GOVERNORATES {
            for name in g.names() {
                if let Some(other) = seen.insert(key(name), g.french) {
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

    #[test]
    fn a_name_that_is_not_a_governorate_falls_back_to_the_text() {
        assert_eq!(governorate("Djerba"), None);
        assert!(same_place("Djerba Houmt Souk", "djerba"));
        assert!(!same_place("Djerba", "Zarzis"));
        assert_eq!(governorate(""), None);
    }
}

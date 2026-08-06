//! Finding a known field in a column name nobody normalised.
//!
//! # Why this exists
//!
//! `RESOURCE-MAP-WORKFLOW.md` asks for a `resources.toml` mapping raw column
//! names to normalised fields. Surveying the culture portal to write one showed
//! why the mapping cannot be a plain table: **87 queryable resources returned 87
//! different schemas**, and the same logical field is spelled several ways.
//!
//! Latitude, across the 20 resources that carry coordinates:
//!
//! | Spelling | Resources |
//! |---|---|
//! | `Latitude` | 8 |
//! | `Lattitude` | 6 |
//! | `lattitude` | 5 |
//! | `Y` | 2 |
//!
//! Longitude is `Longitude` (16), `longitude` (6) and `X` (2). Names are worse:
//! `Non_ de _ festivals`, `Nom-de-festival`, `Non_de_festival_ete_2024`,
//! `Nom_Site_musée`, `المهرجان` — including the `Non`-for-`Nom` typo in the
//! column name itself, irregular spacing around separators, and at least one
//! mojibake header (`Nombres d'activit\x82s 2023`, a CP850 `é` that leaked in).
//!
//! Hand-writing 87 mappings would be a maintenance burden that goes stale the
//! first time a resource is republished. So `resources.toml` pins *which*
//! resources a tool uses, and this module resolves *which column is which*
//! inside them — from variants measured on the live portal, recorded in
//! `fixtures/ckan/openculture_datastore_schemas.json`.
//!
//! # The trap this module is mostly about
//!
//! `Nombre_de_lecteurs` — "number of readers" — starts with `Nom`. So does
//! `Nombre de livres prétés`, `Nombre abonnés`, and a dozen others on this
//! portal. A prefix match for a name column picks up numeric counts and
//! produces a "name" that is an integer.
//!
//! [`Field::Name`] therefore rejects the `Nombre` family explicitly, and there
//! is a test over every measured header asserting no count is ever resolved as
//! a name. That rule is the whole reason a resolver beats a regex.

use std::collections::BTreeMap;

/// A normalised field a tool can rely on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    /// What the thing is called.
    Name,
    /// A second name column, used when the first is empty for a row.
    ///
    /// Not a nicety. `liste-et-localisation-de-musees-nationaux` populates
    /// `musse_name_f` for 63 of its 302 rows and `musee_name_a` for the rest,
    /// so a single name column loses four fifths of the national museums.
    /// Declared in the map rather than inferred, because *which* column is the
    /// fallback is a judgement about the data, not a rule.
    NameFallback,
    /// Decimal degrees north.
    Latitude,
    /// Decimal degrees east.
    Longitude,
    /// Where it happens — a venue, a space.
    Venue,
    /// What kind of thing it is.
    Category,
    /// The period a row covers.
    ///
    /// Agridata's statistical tables are year-by-place grids, and the year
    /// column is spelled four ways across the 360 resources surveyed:
    /// `Annee` (265), `Date` (27), `Campagne agricole` (16), `Campagne` (6).
    /// Note that `Date` here holds a *year*, unlike the climate corpus where
    /// the same word holds a full timestamp — which is why this resolves a
    /// column name rather than promising a type.
    Year,
    /// The administrative area a row covers.
    ///
    /// Measured across the same 360: `Delegation` (160), `Gouvernorat` (23),
    /// `Nom de la nappe` (4, an aquifer), `zone` (3), `Barrage` (2, a dam),
    /// `region` (1). The last three are places only in the sense that the row
    /// is keyed by them — which is the sense a caller needs.
    Place,
}

impl Field {
    /// Every field, for exhaustive resolution.
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::NameFallback,
        Self::Latitude,
        Self::Longitude,
        Self::Venue,
        Self::Category,
        Self::Year,
        Self::Place,
    ];

    /// The key used in `resources.toml` and in tool output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::NameFallback => "name_fallback",
            Self::Latitude => "latitude",
            Self::Longitude => "longitude",
            Self::Venue => "venue",
            Self::Category => "category",
            Self::Year => "year",
            Self::Place => "place",
        }
    }

    /// Parse a key from `resources.toml`.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.as_str() == key)
    }
}

/// Fold text for comparison: lowercase, Latin accents removed.
///
/// # Lowercase *first*
///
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
/// Arabic is left alone: it has no case, and its column names are matched whole.
pub(crate) fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' | 'á' => 'a',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            // CP850 bytes that leaked in when a spreadsheet was exported
            // without a codepage. `\x82` is `é`, `\x8a` is `è`.
            '\u{82}' | '\u{8a}' => 'e',
            c => c,
        })
        .collect()
}

/// Reduce a column name to something comparable.
///
/// [`fold`], plus the separators and spacing these portals use inconsistently —
/// `Non_ de _ festivals` and `Nom-de-festival` differ only in punctuation.
fn normalise(column: &str) -> String {
    fold(column)
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' ' | '.' | '\'' | '’'))
        .collect()
}

/// Column names that mean "a count of things", not "the name of a thing".
///
/// The single most important list here. Every one of these was measured on the
/// live portal, and every one starts with `nom` after normalisation — so a
/// prefix match would resolve a numeric count as a name.
const COUNT_PREFIXES: &[&str] = &["nombre", "nombres", "nbr", "nb"];

/// Whether a normalised column is a count rather than a name.
fn is_count(normalised: &str) -> bool {
    COUNT_PREFIXES
        .iter()
        .any(|prefix| normalised.starts_with(prefix))
}

/// Resolve one field from a resource's column list.
///
/// Returns the column name as the portal spells it, so a caller can query with
/// it verbatim. `None` when the resource has no such column, which is a normal
/// answer: most of these resources have no coordinates at all.
#[must_use]
pub fn resolve(field: Field, columns: &[String]) -> Option<String> {
    // Exact matches first, in preference order, so a resource carrying both
    // `Latitude` and `Y` resolves to the explicit one.
    let candidates: &[&str] = match field {
        Field::Latitude => &["latitude", "lattitude", "stoplat", "lat", "y"],
        Field::Longitude => &["longitude", "longtitude", "stoplon", "lon", "lng", "x"],
        Field::Venue => &[
            "espace",
            "lieu",
            "الفضاء",
            "المكان/الفضاء",
            "adresse",
            "commune",
        ],
        Field::Category => &[
            "categorie",
            "categories",
            "categoris",
            "type",
            "typedelastation",
            "طبيعةالعرض",
        ],
        // Only ever set explicitly in the map; there is no sensible way to
        // guess which of two name columns should be the fallback.
        Field::NameFallback => &[],
        // Agridata, measured 2026-08-03 over 360 DataStore resources. Listed
        // in descending frequency so the common spelling wins when a table
        // carries two — `annees` appears beside `annee` on two resources.
        Field::Year => &["annee", "date", "campagneagricole", "campagne", "annees"],
        // `delegation` before `gouvernorat`: 39 resources carry both, and the
        // delegation is the finer grain, so resolving to it loses nothing a
        // caller can't aggregate back.
        Field::Place => &[
            "delegation",
            "gouvernorat",
            "nomdelanappe",
            // The portal's own typo, on one resource. Kept verbatim rather
            // than corrected, like `Non de station` on the metro file.
            "nomdelanappa",
            "zone",
            "barrage",
            "region",
        ],
        // Name columns that do not begin with `nom`, every one measured on the
        // live portal. French before Arabic, for the reason given in
        // `a_latin_name_is_preferred_over_an_arabic_one_when_both_exist`.
        //
        // `mussenamef` is not a typo here — it is the portal's typo, on
        // `liste-et-localisation-de-musees-nationaux`.
        // Name columns that do not begin with `nom`, every one measured on the
        // live portal. Several are the *entity* rather than a `name` field —
        // a library table's first column is simply `Bibliothèques`.
        Field::Name => &[
            "toponyme",
            // Transport, measured 2026-08-03: GTFS naming, and the metro
            // resource's `Non de station` is caught by the `non` prefix below.
            "stopname",
            "museesitefr",
            "mussenamef",
            "museenamef",
            "museesitear",
            "museenamea",
            "bibliothequespubliques",
            "bibliotheques",
            "bibliotheque",
            "sitesetmusees",
            "siteetmusee",
            "sitesetmusee",
            "designation",
            "النشاط",
        ],
    };

    for candidate in candidates {
        if let Some(found) = columns.iter().find(|c| normalise(c) == *candidate) {
            return Some(found.clone());
        }
    }

    if field != Field::Name {
        return None;
    }

    // Names are matched by prefix, because the suffix carries the year or the
    // subject — `Non_de_festival_ete_2024`, `Nom_ de_ Site_F`. Counts are
    // excluded first; see `COUNT_PREFIXES`.
    let mut prefixed: Vec<&String> = columns
        .iter()
        .filter(|column| {
            let normalised = normalise(column);
            if is_count(&normalised) {
                return false;
            }
            // `non` covers the portal's recurring typo for `nom`. `none` is a
            // literal column name on one resource and means nothing, so it is
            // excluded rather than accepted as a name.
            (normalised.starts_with("nom") || normalised.starts_with("non"))
                && normalised != "none"
                && normalised != "nonresident"
        })
        .collect();

    // **Chosen, not taken in the order the portal listed them.**
    //
    // 61 of the 807 recorded resources carry more than one column matching
    // this prefix, and taking the first meant the answer depended on the order
    // CKAN happened to return `fields` in. Measured on 2026-08-04: **34
    // resources resolved their name to `nom_ar` and 4 to `nom_fr` — the same
    // pair of columns, opposite answers.** The rule this module documents,
    // that a Latin name is preferred, was being kept only for columns written
    // in Arabic *script*; a Latin-transliterated `_ar` suffix sailed past it.
    //
    // Sorting rather than scanning also makes the answer independent of the
    // input order, which is what
    // `resolution_does_not_depend_on_the_order_the_portal_lists_columns`
    // requires of every resolver.
    prefixed.sort_by(|a, b| {
        language_rank(a)
            .cmp(&language_rank(b))
            // Lexicographic on the normalised form as the last word, so two
            // columns of the same language still resolve the same way every
            // time — `nom_gda` and `nom_puit` are both names and neither is
            // more right, but the answer must not change between calls.
            .then_with(|| normalise(a).cmp(&normalise(b)))
    });

    prefixed
        .first()
        .copied()
        .or_else(|| {
            // Arabic-keyed resources, matched whole.
            columns.iter().find(|c| {
                let t = c.trim();
                t == "المهرجان" || t == "الموقع" || t == "العرض" || t.starts_with("المهرجان")
            })
        })
        .cloned()
}

/// Preference order for a name column, by the language its suffix declares.
///
/// Lower sorts first. French beats unmarked beats Arabic — not a judgement
/// about the languages, but about this corpus: the Latin columns are the ones
/// whose values are consistently populated, and a caller searching in French
/// gets a matchable string. (Where the French column is *empty* per row, the
/// resource map declares an explicit `NameFallback`; that is a per-row
/// decision and this is a per-column one.)
///
/// Only a **trailing token** counts, so `Nom_de_l_agent` is not read as Arabic
/// for ending in a `t`, and `Nom de la nappa` — the portal's own typo — is not
/// read as anything. Every marker below appears in
/// `fixtures/ckan/*_schemas.json`.
fn language_rank(column: &str) -> u8 {
    let folded = fold(column);
    let last = folded
        .rsplit(['_', '-', ' ', '.'])
        .next()
        .unwrap_or("")
        .trim();
    match last {
        "f" | "fr" | "fra" | "francais" | "francaise" => 0,
        "a" | "ar" | "arab" | "arabe" => 2,
        _ => 1,
    }
}

/// Every field this resource can supply.
#[must_use]
pub fn resolve_all(columns: &[String]) -> BTreeMap<Field, String> {
    Field::ALL
        .into_iter()
        .filter_map(|field| resolve(field, columns).map(|column| (field, column)))
        .collect()
}

/// Whether a resource carries usable coordinates.
#[must_use]
pub fn has_coordinates(columns: &[String]) -> bool {
    resolve(Field::Latitude, columns).is_some() && resolve(Field::Longitude, columns).is_some()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// Every DataStore schema the culture portal returned, recorded live.
    ///
    /// The tests below run against all 87 rather than a chosen few: a resolver
    /// tuned on examples somebody picked is a resolver tuned on the easy cases.
    const SURVEY: &str = include_str!("../../../fixtures/ckan/openculture_datastore_schemas.json");

    fn survey() -> Vec<(String, Vec<String>)> {
        let parsed: serde_json::Value = serde_json::from_str(SURVEY).expect("fixture parses");
        parsed
            .get("resources")
            .and_then(|r| r.as_array())
            .expect("resources")
            .iter()
            .map(|r| {
                let id = r
                    .get("resource_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned();
                let fields = r
                    .get("fields")
                    .and_then(|v| v.as_array())
                    .expect("fields")
                    .iter()
                    .map(|f| {
                        f.get("id")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_owned()
                    })
                    .collect();
                (id, fields)
            })
            .collect()
    }

    fn columns(list: &[&str]) -> Vec<String> {
        list.iter().map(|c| (*c).to_owned()).collect()
    }

    #[test]
    fn the_fixture_is_the_survey_it_claims_to_be() {
        let all = survey();
        assert_eq!(all.len(), 87, "the recorded survey lost resources");
        assert!(
            all.iter().all(|(_, f)| !f.is_empty()),
            "a resource with no fields would be a recording bug"
        );
    }

    // -------------------------------------------------------- the count trap

    #[test]
    fn a_count_column_is_never_resolved_as_a_name() {
        // The rule this module exists for. `Nombre_de_lecteurs` starts with
        // `Nom`, and a prefix match would return a number as a name.
        for (id, fields) in survey() {
            if let Some(name) = resolve(Field::Name, &fields) {
                let normalised = normalise(&name);
                assert!(
                    !is_count(&normalised),
                    "{id}: resolved `{name}` as a name, but it is a count"
                );
            }
        }
    }

    #[test]
    fn the_measured_count_columns_are_all_rejected() {
        // Named individually so a future change to `COUNT_PREFIXES` cannot
        // quietly stop excluding one of them.
        for count in [
            "Nombre_de_lecteurs",
            "Nombre_de_Abonnes",
            "Nombre_de _emprunteurs",
            "Nombre_de_livres_lus",
            "Nombre de livres prétés",
            "Nombre abonnés",
            "Nombre de points de lecture",
            "Nombre_BP_IT",
            "Nbr_spectacle_théâtral",
            "Nbre-de-convois",
        ] {
            assert!(
                is_count(&normalise(count)),
                "`{count}` should be treated as a count"
            );
            assert_eq!(
                resolve(Field::Name, &columns(&[count])),
                None,
                "`{count}` was resolved as a name"
            );
        }
    }

    #[test]
    fn a_count_does_not_win_over_a_real_name_in_the_same_resource() {
        let found = resolve(
            Field::Name,
            &columns(&["Nombre_de_lecteurs", "Nom-Bibliotheque", "Nombre_de_livres"]),
        );
        assert_eq!(found.as_deref(), Some("Nom-Bibliotheque"));
    }

    // ------------------------------------------------------------ latitude

    #[test]
    fn every_measured_latitude_spelling_resolves() {
        // Four spellings across 21 resources, all real.
        for spelling in ["Latitude", "Lattitude", "lattitude", "LATITUDE", "Y"] {
            assert_eq!(
                resolve(Field::Latitude, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
        for spelling in ["Longitude", "longitude", "X"] {
            assert_eq!(
                resolve(Field::Longitude, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    #[test]
    fn an_explicit_latitude_wins_over_a_bare_axis_letter() {
        // A resource carrying both should use the one that says what it means;
        // `X`/`Y` are a fallback for the two Tozeur resources that have nothing
        // else.
        let found = resolve(Field::Latitude, &columns(&["Y", "Latitude"]));
        assert_eq!(found.as_deref(), Some("Latitude"));
    }

    #[test]
    fn coordinates_are_detected_only_when_both_halves_are_present() {
        assert!(has_coordinates(&columns(&["Lattitude", "Longitude"])));
        assert!(has_coordinates(&columns(&["X", "Y"])));
        // Half a coordinate is not a location.
        assert!(!has_coordinates(&columns(&["Latitude"])));
        assert!(!has_coordinates(&columns(&["Nom", "Espace"])));
    }

    #[test]
    fn the_survey_agrees_on_how_many_resources_are_mappable() {
        // Pins the measured shape of the portal. A large change here means the
        // portal changed, and the pinned resources need re-checking.
        let all = survey();
        let geolocated = all.iter().filter(|(_, f)| has_coordinates(f)).count();
        let named = all
            .iter()
            .filter(|(_, f)| resolve(Field::Name, f).is_some())
            .count();

        assert_eq!(geolocated, 20, "geolocated resources");
        // Measured, not aspirational. The 16 without a name are aggregate
        // tables — `secteur`/`subvention`, per-governorate counts, annual
        // library statistics — which genuinely name no entity. Several carry
        // `gov_name_f`, but a governorate is the *region* a row is about, not
        // the thing the row names, and resolving it would relabel an aggregate
        // as a named institution.
        assert_eq!(named, 71, "resources yielding a name");
    }

    // ------------------------------------------------------- normalisation

    #[test]
    fn separators_and_spacing_do_not_change_a_match() {
        // `Non_ de _ festivals` and `Nom-de-festival` are the same field.
        for spelling in [
            "Non_ de _ festivals",
            "Nom-de-festival",
            "Non_de_festivals",
            "Nom_Festival",
            "Nom-des-festivales",
            "Non_de_festival_ete_2024",
            "Nom_Site_musée",
            "Nom_ de_ Site_F",
            "Nom_monument",
        ] {
            assert_eq!(
                resolve(Field::Name, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    #[test]
    fn accents_do_not_change_a_match() {
        assert_eq!(normalise("Nom_Bibliothèque"), normalise("Nom-Bibliotheque"));
        assert_eq!(normalise("Catégorie"), "categorie");
    }

    #[test]
    fn the_portals_typo_for_nom_is_accepted_but_none_is_not() {
        // `Non` for `Nom` appears in a dozen column names and is not a mistake
        // we can fix upstream. `None` is a literal column on one resource and
        // means nothing — accepting it would put the string "None" where a name
        // belongs.
        assert!(resolve(Field::Name, &columns(&["Non_de_festivals"])).is_some());
        assert_eq!(resolve(Field::Name, &columns(&["None"])), None);
        assert_eq!(resolve(Field::Name, &columns(&["Non-resident"])), None);
    }

    #[test]
    fn arabic_keyed_resources_resolve_a_name() {
        // Several resources have no Latin column at all.
        for spelling in ["المهرجان", "الموقع", "العرض", "المهرجان أو التظاهرة"]
        {
            assert_eq!(
                resolve(Field::Name, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    #[test]
    fn mojibake_in_a_column_name_does_not_stop_it_resolving() {
        // Real, on `les-a`: a spreadsheet exported without a codepage left
        // CP850 bytes in the header. `\x8a` is `è`, `\x82` is `é`.
        assert_eq!(
            normalise("Biblioth\u{8a}ques publiques"),
            normalise("Bibliothèques publiques")
        );
        assert_eq!(
            resolve(Field::Name, &columns(&["Biblioth\u{8a}ques publiques"])).as_deref(),
            Some("Biblioth\u{8a}ques publiques")
        );
        // And the count exclusion still applies to the mojibake'd count.
        assert!(is_count(&normalise("Nombres d\'activit\u{82}s 2023")));
    }

    #[test]
    fn an_entity_column_counts_as_a_name() {
        // A library table's first column is just `Bibliothèques`; a museum
        // pricing table's is `Sites-et-musees`. Neither says "name", and both
        // are the name.
        for spelling in [
            "Bibliothèques",
            "Bibliothèques publiques",
            "Bibliotheques",
            "Sites-et-musees",
            "Site-et-Musee",
            "Designation",
        ] {
            assert_eq!(
                resolve(Field::Name, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    #[test]
    fn name_columns_that_do_not_start_with_nom_still_resolve() {
        // Four of the twenty geolocated resources name their subject without
        // the word `Nom` anywhere: archaeological sites use `Toponyme`, and two
        // museum listings use `musee_site_fr` and `musse_name_f` — the second
        // being the portal's own misspelling of `musee`. A resolver that only
        // knew the `Nom` family would silently return nameless rows for them.
        for spelling in ["Toponyme", "musee_site_fr", "musse_name_f", "musee_name_a"] {
            assert_eq!(
                resolve(Field::Name, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    #[test]
    fn a_french_name_column_wins_over_its_arabic_sibling() {
        // These resources come in pairs: `musee_site_fr` / `musee_site_ar`.
        let found = resolve(Field::Name, &columns(&["musee_site_ar", "musee_site_fr"]));
        assert_eq!(found.as_deref(), Some("musee_site_fr"));
    }

    #[test]
    fn every_geolocated_resource_yields_a_name() {
        // The property a mapping tool actually needs: a point on a map with no
        // label is not a result. Checked across all twenty rather than the ones
        // that were easy to handle.
        for (id, fields) in survey() {
            if !has_coordinates(&fields) {
                continue;
            }
            assert!(
                resolve(Field::Name, &fields).is_some(),
                "{id} has coordinates but no resolvable name: {fields:?}"
            );
        }
    }

    #[test]
    fn a_latin_name_is_preferred_over_an_arabic_one_when_both_exist() {
        // Not a judgement about the languages: the Latin columns on this portal
        // are the ones whose values are consistently populated, and a caller
        // asking in French gets a matchable string.
        let found = resolve(Field::Name, &columns(&["المهرجان", "Nom_Festival"]));
        assert_eq!(found.as_deref(), Some("Nom_Festival"));
    }

    #[test]
    fn a_french_suffix_beats_an_arabic_one_in_either_order() {
        // The half the test above did not cover, and the gap that let 34
        // resources resolve to the wrong column. Both of these are written in
        // Latin script, so the candidate list never sees them; they reach the
        // prefix match, which used to take whichever the portal listed first.
        //
        // The climate corpus lists `nom_ar` first on 34 of 38 resources, so
        // "whichever came first" meant "Arabic" almost every time — against a
        // documented rule saying the opposite.
        for order in [["nom_ar", "nom_fr"], ["nom_fr", "nom_ar"]] {
            assert_eq!(
                resolve(Field::Name, &columns(&order)).as_deref(),
                Some("nom_fr"),
                "listed as {order:?}"
            );
        }

        // The openculture spelling of the same convention, with the separator
        // in a different place on each column — verbatim from
        // `sites-archeologiques-*`.
        for order in [
            ["Nom_ de_ Site_F", "Nom_ de _Site_A"],
            ["Nom_ de _Site_A", "Nom_ de_ Site_F"],
        ] {
            assert_eq!(
                resolve(Field::Name, &columns(&order)).as_deref(),
                Some("Nom_ de_ Site_F"),
                "listed as {order:?}"
            );
        }

        // And the long forms.
        assert_eq!(
            resolve(Field::Name, &columns(&["Nom_arabe", "Nom_francais"])).as_deref(),
            Some("Nom_francais")
        );
    }

    #[test]
    fn an_unmarked_name_beats_an_arabic_one() {
        // `nom_delegation` and `nom_delegation_arabe` on the same resource:
        // the unmarked column is the French one by convention here, and there
        // is no `_fr` to prefer.
        for order in [
            ["Nom_delegation", "Nom_delegation_arabe"],
            ["Nom_delegation_arabe", "Nom_delegation"],
        ] {
            assert_eq!(
                resolve(Field::Name, &columns(&order)).as_deref(),
                Some("Nom_delegation"),
                "listed as {order:?}"
            );
        }
    }

    #[test]
    fn two_names_of_the_same_language_still_resolve_the_same_way_every_time() {
        // `nom_gda` and `nom_puit` are both names and neither is more right.
        // What matters is that the answer does not change between calls, which
        // is what makes a result cacheable and a bug reproducible.
        for order in [["Nom_puit", "Nom_gda"], ["Nom_gda", "Nom_puit"]] {
            assert_eq!(
                resolve(Field::Name, &columns(&order)).as_deref(),
                Some("Nom_gda"),
                "listed as {order:?}"
            );
        }
    }

    #[test]
    fn only_a_trailing_token_marks_a_language() {
        // `Nom de l'agent` ends in a `t` and must not be read as anything, and
        // `Nom de la nappa` — the portal's own typo for `nappe` — must not be
        // read as Arabic for ending in an `a`. Both are single columns, so the
        // ranking only shows up as "did this still resolve".
        assert_eq!(
            resolve(Field::Name, &columns(&["Nom de l'agent"])).as_deref(),
            Some("Nom de l'agent")
        );
        // Against a French-marked sibling, the typo must still lose — but as an
        // unmarked column, not as an Arabic one. Both give the same answer
        // here; the distinction is checked by the ranks themselves.
        assert_eq!(language_rank("Nom de la nappa"), 1, "not Arabic");
        assert_eq!(language_rank("Nom de l'agent"), 1, "not Arabic");
        assert_eq!(language_rank("nom_ar"), 2);
        assert_eq!(language_rank("Nom_ de _Site_A"), 2);
        assert_eq!(language_rank("nom_fr"), 0);
        assert_eq!(language_rank("Nom_ de_ Site_F"), 0);
    }

    // ------------------------------------------------------- venue, category

    #[test]
    fn venue_and_category_resolve_across_their_measured_spellings() {
        assert_eq!(
            resolve(Field::Venue, &columns(&["Espace"])).as_deref(),
            Some("Espace")
        );
        assert_eq!(
            resolve(Field::Venue, &columns(&["الفضاء"])).as_deref(),
            Some("الفضاء")
        );
        // `Categoris` is a typo that appears on the Nabeul 2019 resource.
        for spelling in ["Categorie", "Categories", "Categoris"] {
            assert_eq!(
                resolve(Field::Category, &columns(&[spelling])).as_deref(),
                Some(spelling),
                "{spelling}"
            );
        }
    }

    // ------------------------------------------------------------- absence

    #[test]
    fn a_governorate_column_is_not_the_name_of_the_row() {
        // `gov_name_f` appears on many aggregate tables — visits per
        // governorate, museums per governorate. It names the region a row is
        // *about*, not the thing the row is. Treating it as the name would
        // turn "24 rows of counts" into "24 named institutions".
        assert_eq!(
            resolve(
                Field::Name,
                &columns(&["gov_name_f", "gov_id", "nb festivals"])
            ),
            None
        );
    }

    #[test]
    fn a_resource_with_nothing_mappable_resolves_nothing() {
        // Most of this portal is subsidy tables with no name and no location.
        // Reporting an empty map is the honest answer; inventing a mapping is
        // how a tool ships and fails on first contact.
        let found = resolve_all(&columns(&["_id", "Sub_Mi_2017", "Sub_2020"]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn resolve_all_returns_every_field_a_resource_has() {
        // The Nabeul 2019 festival geolocation, verbatim from the survey.
        let found = resolve_all(&columns(&[
            "_id",
            "Non_ de _ festivals",
            "Categoris",
            "Espace",
            "Lattitude",
            "Longitude",
        ]));
        assert_eq!(found.len(), 5);
        assert_eq!(
            found.get(&Field::Name).map(String::as_str),
            Some("Non_ de _ festivals")
        );
        assert_eq!(
            found.get(&Field::Latitude).map(String::as_str),
            Some("Lattitude")
        );
        assert_eq!(
            found.get(&Field::Longitude).map(String::as_str),
            Some("Longitude")
        );
        assert_eq!(found.get(&Field::Venue).map(String::as_str), Some("Espace"));
        assert_eq!(
            found.get(&Field::Category).map(String::as_str),
            Some("Categoris")
        );
    }

    #[test]
    fn field_keys_round_trip_through_their_string_form() {
        for field in Field::ALL {
            assert_eq!(Field::parse(field.as_str()), Some(field));
        }
        assert_eq!(Field::parse("nope"), None);
    }
}

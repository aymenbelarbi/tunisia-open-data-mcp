//! `find_administrative_areas`: a governorate, delegation or sector by name or code.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::divisions::{self, Creation, Division, Level};
use tn_mcp_common::{
    FieldClass, ResultEnvelope, ToolErrorKind, ToolFailure, Window, next_offset, slice_page,
};

use crate::next::ReadyCall;
use crate::sources::{RecordedSource, SourceRecord};

/// How many units an answer lists. The governorate with the most delegations has 21.
pub(crate) const AREAS: Window = Window::new(50, 200);

/// A level of the administrative division.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AreaLevel {
    /// `ولاية`: 24 in the 2024 census.
    Governorate,
    /// `معتمدية`: part of a governorate.
    Delegation,
    /// `عمادة`: part of a delegation.
    Sector,
}

impl From<AreaLevel> for Level {
    fn from(level: AreaLevel) -> Self {
        match level {
            AreaLevel::Governorate => Self::Governorate,
            AreaLevel::Delegation => Self::Delegation,
            AreaLevel::Sector => Self::Sector,
        }
    }
}

impl From<Level> for AreaLevel {
    fn from(level: Level) -> Self {
        match level {
            Level::Governorate => Self::Governorate,
            Level::Delegation => Self::Delegation,
            Level::Sector => Self::Sector,
        }
    }
}

/// Arguments of `find_administrative_areas`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct FindAreasArgs {
    /// A name in French or Arabic (`Sousse Jawhara`, `سوسة`; translate an English one), or a
    /// code: two digits for a governorate, four for a delegation, six for a sector, or ISO
    /// 3166-2 such as `TN-51`. Case and accents do not matter. Omit to list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: Option<String>,
    /// Only this level. Without `query`, the default is the level below `within`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<AreaLevel>,
    /// Only inside this governorate or delegation, by name or code. A name that both have means
    /// the governorate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub within: Option<String>,
    /// How many to return, 1–200. Defaults to 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = AREAS.schema())]
    pub limit: Option<u32>,
    /// How many to skip: the `next_offset` an answer gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
}

/// A unit by its code and names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AreaRef {
    /// The statistics institute's code.
    pub code: String,
    /// Its French name.
    pub name_fr: String,
    /// Its Arabic name.
    pub name_ar: String,
}

impl From<&Division> for AreaRef {
    fn from(division: &Division) -> Self {
        Self {
            code: division.code.to_owned(),
            name_fr: division.french_name().to_owned(),
            name_ar: division.arabic_name().to_owned(),
        }
    }
}

/// The decree that created a delegation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CreatedBy {
    /// The decree's number.
    pub decree: String,
    /// The day it was signed.
    pub signed_on: String,
    /// Where the official gazette printed it.
    pub gazette: String,
    /// The delegations its area was taken from. The decree does not say so.
    pub taken_from: Vec<AreaRef>,
    /// What `taken_from` rests on.
    pub taken_from_basis: String,
}

impl From<&Creation> for CreatedBy {
    fn from(creation: &Creation) -> Self {
        Self {
            decree: creation.decree.to_owned(),
            signed_on: creation.date.to_owned(),
            gazette: creation.gazette.to_owned(),
            taken_from: creation
                .taken_from
                .iter()
                .filter_map(|code| divisions::division(code))
                .map(AreaRef::from)
                .collect(),
            taken_from_basis: format!("inferred: {}", creation.link.as_str()),
        }
    }
}

/// A governorate, a delegation or a sector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AdministrativeArea {
    /// The statistics institute's code. It begins with the code of the unit above.
    pub code: String,
    /// Its level.
    pub level: AreaLevel,
    /// Its French name.
    pub name_fr: String,
    /// Its Arabic name.
    pub name_ar: String,
    /// The French name as the census workbook prints it, where the workbook cuts it short.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub census_name_fr: Option<String>,
    /// The ISO 3166-2 code of a governorate. Its digits are not the institute's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso_code: Option<String>,
    /// The number of a governorate's district, 1 to 5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub district: Option<String>,
    /// The governorate of a delegation or a sector.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governorate: Option<AreaRef>,
    /// The delegation of a sector.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delegation: Option<AreaRef>,
    /// How many people the census of November 2024 counted in it. The sum of the workbook's rows
    /// for each age and sex.
    pub population: u64,
    /// For a delegation that is not on the 2012 list: the decree that created it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<CreatedBy>,
    /// The source of this record, in `sources`.
    pub source_id: String,
}

impl From<&Division> for AdministrativeArea {
    fn from(division: &Division) -> Self {
        let above = |digits: usize| {
            division
                .code
                .get(..digits)
                .filter(|code| code.len() < division.code.len())
                .and_then(divisions::division)
                .map(AreaRef::from)
        };
        Self {
            code: division.code.to_owned(),
            level: division.level.into(),
            name_fr: division.french_name().to_owned(),
            name_ar: division.arabic_name().to_owned(),
            census_name_fr: division
                .full_french
                .is_some()
                .then(|| division.french.to_owned()),
            iso_code: division.iso_code().map(str::to_owned),
            district: division.district.map(str::to_owned),
            governorate: above(2),
            delegation: above(4),
            population: division.population,
            created: division.created.as_ref().map(CreatedBy::from),
            source_id: RecordedSource::Census.id().to_owned(),
        }
    }
}

/// The units that carry a name, or the units inside another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AreasFound {
    /// The list of units these are from. Name it with any count.
    pub edition: String,
    /// How `query` matched: `code`, `name`, `alias` (another recorded spelling) or `words`
    /// (every word of it is in the name).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_kind: Option<String>,
    /// Whether more than one unit answers to `query`. Nothing is picked: ask which is meant.
    pub ambiguous: bool,
    /// The governorate or delegation that `within` was read as.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<AreaRef>,
    /// The units, governorates first, then by code.
    pub areas: Vec<AdministrativeArea>,
    /// How many there are before the limit.
    pub matched: usize,
    /// Offset for the next page, absent at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u32>,
    /// A call that goes on from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_call: Option<ReadyCall>,
    /// What to know before this is used.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The sources that `source_id` names.
    pub sources: Vec<SourceRecord>,
}

/// The fields that are not the institute's own values: where a new delegation's area was taken
/// from is inferred, a name cut short in the workbook is completed from another source, and the
/// population is a sum.
pub(crate) const FIELD_CLASSES: &[(&str, FieldClass)] = &[
    ("areas[].name_fr", FieldClass::Merged),
    ("areas[].name_ar", FieldClass::Merged),
    ("areas[].created", FieldClass::Merged),
    ("areas[].population", FieldClass::Calculated),
];

/// The next page. At the end, and for one unit that holds others, those inside it.
fn next_call(
    args: &FindAreasArgs,
    page: &[&Division],
    next_offset: Option<u32>,
) -> Result<Option<ReadyCall>, ToolFailure> {
    let next = match (next_offset, page) {
        (Some(offset), _) => FindAreasArgs {
            offset: Some(offset),
            ..args.clone()
        },
        (None, [one]) if one.level != Level::Sector && args.offset.is_none() => FindAreasArgs {
            within: Some(one.code.to_owned()),
            ..FindAreasArgs::default()
        },
        _ => return Ok(None),
    };
    ReadyCall::of("find_administrative_areas", &next).map(Some)
}

/// The answer of `find_administrative_areas`.
///
/// # Errors
///
/// An `invalid_arguments` failure for a `within` that names no governorate or delegation or more
/// than one, for a level that is not below it, and for an offset past the end.
pub(crate) fn find(args: &FindAreasArgs) -> Result<ResultEnvelope<AreasFound>, ToolFailure> {
    let given = |text: &Option<String>| {
        text.as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    let within = given(&args.within).map(|name| parent(&name)).transpose()?;
    let level = args.level.map(Level::from);
    if let (Some(within), Some(level)) = (within, level)
        && level <= within.level
    {
        return Err(ToolFailure::invalid_arguments(format!(
            "`within` is the {} {} ({}), which holds no {}",
            within.level.as_str(),
            within.french_name(),
            within.code,
            level.as_str()
        ))
        .suggesting("Ask for a lower `level`, or drop `within`."));
    }

    let scope = within.map(|w| w.code);
    let mut notes = Vec::new();
    let (match_kind, found) = match given(&args.query) {
        Some(query) => match divisions::resolve(&query, scope, level) {
            Some(found) => (Some(found.kind), found.divisions),
            None => {
                notes.push(
                    "Nothing in this list has that name or code. Try the French or the Arabic \
                     spelling, fewer words, or list the units of a governorate with `within`."
                        .to_owned(),
                );
                (None, Vec::new())
            }
        },
        None => {
            let level = level.unwrap_or_else(|| match within.map(|w| w.level) {
                None => Level::Governorate,
                Some(Level::Governorate) => Level::Delegation,
                Some(_) => Level::Sector,
            });
            (None, divisions::inside(scope, level).collect())
        }
    };

    let ambiguous = match_kind.is_some() && found.len() > 1;
    if ambiguous {
        notes.push(format!(
            "{} units answer to this name. Say which is meant by `level`, by `within`, or by code.",
            found.len()
        ));
    }
    let offset = args.offset.unwrap_or(0) as usize;
    let page = slice_page(&found, offset, AREAS.resolve_usize(args.limit))?;
    if page.iter().any(|d| d.created.is_some()) {
        notes.push(format!(
            "A delegation with `created` is not in data that follows the {}: there its area is \
             part of the delegations in `taken_from`.",
            divisions::OLDER_EDITION
        ));
    }
    if page.iter().any(|d| d.full_french.is_some()) {
        notes.push(
            "The census workbook cuts some names at 20 characters. `census_name_fr` is the name as \
             it prints it, and `name_fr` the whole one."
                .to_owned(),
        );
    }

    let next_offset = next_offset(offset, page.len(), found.len());
    let next_call = next_call(args, page, next_offset)?;
    let source = RecordedSource::Census;
    let answer = AreasFound {
        edition: divisions::EDITION.to_owned(),
        match_kind: match_kind.map(|kind| kind.as_str().to_owned()),
        ambiguous,
        within: within.map(AreaRef::from),
        areas: page.iter().map(|d| AdministrativeArea::from(*d)).collect(),
        matched: found.len(),
        next_offset,
        next_call,
        notes,
        sources: source.record().into_iter().collect(),
    };
    Ok(
        ResultEnvelope::for_portal(answer, source.id(), source.url(), source.retrieved_unix())
            .with_field_classes(FIELD_CLASSES),
    )
}

/// The governorate or delegation that `within` means. A governorate comes before a delegation of
/// its name: `Tozeur` is both, and the larger one holds the smaller.
pub(crate) fn parent(name: &str) -> Result<&'static Division, ToolFailure> {
    let found = [Level::Governorate, Level::Delegation]
        .into_iter()
        .find_map(|level| divisions::resolve(name, None, Some(level)))
        .ok_or_else(|| {
            ToolFailure::new(
                ToolErrorKind::NotFound,
                format!("`within` names no governorate or delegation: {name}"),
            )
            .suggesting(
                "Give a name or a code from `find_administrative_areas`, such as `Sfax` or `34`. A \
                 sector has no parts.",
            )
        })?;
    match found.divisions.as_slice() {
        [one] => Ok(one),
        many => {
            let named: Vec<String> = many
                .iter()
                .map(|d| format!("{} ({})", d.french_name(), d.code))
                .collect();
            Err(ToolFailure::invalid_arguments(format!(
                "`within` could be any of {}: {}",
                many.len(),
                named.join(", ")
            ))
            .suggesting("Give the code of the one that is meant."))
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing)]

    use super::*;

    fn ask(query: &str) -> AreasFound {
        find(&FindAreasArgs {
            query: Some(query.to_owned()),
            ..FindAreasArgs::default()
        })
        .expect("an answer")
        .data
    }

    fn codes(found: &AreasFound) -> Vec<&str> {
        found.areas.iter().map(|a| a.code.as_str()).collect()
    }

    #[test]
    fn a_code_gives_exactly_its_unit_with_the_units_above_it() {
        let found = ask("315451");
        assert_eq!(codes(&found), ["315451"]);
        assert_eq!(found.match_kind.as_deref(), Some("code"));
        assert!(!found.ambiguous);
        let sector = &found.areas[0];
        assert_eq!(sector.level, AreaLevel::Sector);
        assert_eq!(
            sector.governorate.as_ref().map(|g| g.code.as_str()),
            Some("31")
        );
        assert_eq!(
            sector.delegation.as_ref().map(|d| d.code.as_str()),
            Some("3154")
        );

        let governorate = ask("51");
        assert_eq!(codes(&governorate), ["51"]);
        assert!(governorate.areas[0].governorate.is_none());
        assert!(governorate.areas[0].delegation.is_none());
        assert!(governorate.areas[0].iso_code.is_some());
        assert!(governorate.areas[0].district.is_some());
    }

    #[test]
    fn an_iso_code_finds_its_governorate_and_not_the_one_with_those_digits() {
        // ISO 3166-2 gives Tunis TN-11 and Sfax TN-61; the institute's 61 is Gafsa.
        let sfax = ask("TN-61");
        assert_eq!(sfax.areas[0].name_fr, "Sfax");
        assert_eq!(codes(&ask("tn-61")), codes(&sfax));
        assert_ne!(codes(&ask("61")), codes(&sfax));
    }

    #[test]
    fn a_delegation_is_found_in_both_languages() {
        let french = ask("la marsa");
        let arabic = ask("المرسى");
        assert!(
            french
                .areas
                .iter()
                .any(|a| a.level == AreaLevel::Delegation)
        );
        let delegation = |found: &AreasFound| {
            found
                .areas
                .iter()
                .find(|a| a.level == AreaLevel::Delegation)
                .map(|a| a.code.clone())
        };
        assert_eq!(delegation(&french), delegation(&arabic));
    }

    #[test]
    fn a_name_that_several_sectors_carry_is_said_to_be_ambiguous() {
        let found = find(&FindAreasArgs {
            query: Some("El menzah".to_owned()),
            level: Some(AreaLevel::Sector),
            ..FindAreasArgs::default()
        })
        .expect("an answer")
        .data;
        assert!(found.matched >= 1);
        assert_eq!(found.ambiguous, found.matched > 1);

        // A name shared by sectors of two delegations.
        let shared = divisions::divisions()
            .iter()
            .filter(|d| d.level == Level::Sector)
            .find(|d| {
                divisions::resolve(d.french, None, Some(Level::Sector))
                    .is_some_and(|f| f.divisions.len() > 1)
            })
            .expect("a shared name");
        let found = find(&FindAreasArgs {
            query: Some(shared.french.to_owned()),
            level: Some(AreaLevel::Sector),
            ..FindAreasArgs::default()
        })
        .expect("an answer")
        .data;
        assert!(found.ambiguous);
        assert!(codes(&found).contains(&shared.code));
        assert_eq!(found.areas.len(), found.matched);
        assert!(found.notes.iter().any(|n| n.contains("`within`")));
        // Its delegation settles it.
        let found = find(&FindAreasArgs {
            query: Some(shared.french.to_owned()),
            within: shared.parent().map(str::to_owned),
            ..FindAreasArgs::default()
        })
        .expect("an answer")
        .data;
        assert_eq!(codes(&found), [shared.code]);
    }

    #[test]
    fn a_new_delegation_comes_with_its_decree_and_what_older_data_does() {
        let found = ask("5162");
        let created = found.areas[0].created.as_ref().expect("a decree");
        assert_eq!(created.decree, "2020-367");
        assert_eq!(created.signed_on, "2020-06-16");
        assert_eq!(created.taken_from[0].code, "5155");
        assert!(created.taken_from_basis.starts_with("inferred: "));
        assert!(found.notes.iter().any(|n| n.contains("2012 list")));
        assert!(ask("5155").areas[0].created.is_none());
        assert!(ask("5155").notes.is_empty());
    }

    #[test]
    fn a_cut_name_is_whole_and_the_workbooks_own_stands_beside_it() {
        let area = &ask("3154").areas[0];
        assert_eq!(area.name_fr, "Sousse Sidi Abdelhamid");
        assert!(
            area.census_name_fr
                .as_deref()
                .is_some_and(|cut| cut.len() < area.name_fr.len())
        );
    }

    #[test]
    fn without_a_name_the_units_below_are_listed_in_pages() {
        let all = find(&FindAreasArgs::default()).expect("an answer").data;
        assert_eq!(all.matched, 24);
        assert!(all.match_kind.is_none() && !all.ambiguous);

        let list = |within: &str, offset: u32| {
            find(&FindAreasArgs {
                within: Some(within.to_owned()),
                limit: Some(5),
                offset: Some(offset),
                ..FindAreasArgs::default()
            })
            .expect("an answer")
            .data
        };
        let first = list("صفاقس", 0);
        assert_eq!(
            first.within.as_ref().map(|w| w.name_fr.as_str()),
            Some("Sfax")
        );
        assert!(first.areas.iter().all(|a| a.level == AreaLevel::Delegation));
        assert_eq!(first.next_offset, Some(5));
        assert_eq!(list("صفاقس", 5).matched, first.matched);
        // A delegation lists its sectors.
        assert!(
            list("3154", 0)
                .areas
                .iter()
                .all(|a| a.level == AreaLevel::Sector)
        );
    }

    #[test]
    fn a_within_that_cannot_hold_the_level_or_names_nothing_is_refused() {
        let refused = |within: &str, level: Option<AreaLevel>| {
            find(&FindAreasArgs {
                within: Some(within.to_owned()),
                level,
                ..FindAreasArgs::default()
            })
            .expect_err("a refusal")
        };
        assert!(
            refused("Sfax", Some(AreaLevel::Governorate))
                .message()
                .contains("holds no governorate")
        );
        assert!(
            refused("3154", Some(AreaLevel::Delegation))
                .message()
                .contains("holds no delegation")
        );
        assert!(
            refused("Atlantis", None)
                .message()
                .contains("names no governorate or delegation")
        );
        // `Sousse` is a governorate and a word of four delegations: the governorate is meant.
        // `Nord` is only a word, and of many.
        assert!(refused("Nord", None).message().contains("could be any of"));
        assert!(
            find(&FindAreasArgs {
                offset: Some(5_000),
                ..FindAreasArgs::default()
            })
            .is_err()
        );
    }

    #[test]
    fn a_name_nobody_has_is_an_empty_answer_that_says_what_to_try() {
        let found = ask("Atlantis");
        assert_eq!(found.matched, 0);
        assert!(found.areas.is_empty() && !found.ambiguous);
        assert_eq!(found.notes.len(), 1);
    }

    #[test]
    fn every_answer_names_its_edition_and_its_source() {
        for query in ["Sfax", "315451", "Atlantis"] {
            let found = ask(query);
            assert_eq!(found.edition, "2024 census");
            assert_eq!(found.sources.len(), 1);
            assert!(
                found
                    .areas
                    .iter()
                    .all(|a| a.source_id == found.sources[0].id)
            );
        }
    }
}

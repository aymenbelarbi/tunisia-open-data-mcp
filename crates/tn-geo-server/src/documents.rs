//! `search` and `fetch`: the pair that a client uses when it can call nothing else.
//!
//! A document is one unit of the census list, and its id ends in the unit's code:
//! `ins:area:3154`. The other tools of this program say more and take more; see
//! [`mod@tn_mcp_common::discovery`] for why the pair exists beside them.

use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::Deserialize;
use tn_geo::divisions::{self, Division, Level};
use tn_mcp_common::{
    DocumentId, DocumentKind, DocumentMetadata, FetchedDocument, FetchedParts, SearchCaveat,
    SearchHit, SearchHits, ToolFailure, terms::SourceTerms,
};

use crate::sources::RecordedSource;

/// The most units one `search` returns. A client with two tools cannot ask for the next page.
const MOST_HITS: usize = 50;

/// The one argument `search` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct AreaSearchArgs {
    /// A name in French or Arabic, such as `Sousse Jawhara` or `سوسة` (translate an English one),
    /// or a code such as `TN-51`.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub query: String,
}

/// The one argument `fetch` takes.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct AreaFetchArgs {
    /// An `id` from a `search` result, copied exactly.
    #[schemars(transform = tn_mcp_common::limits::text)]
    pub id: String,
}

/// The units that answer to `query`.
pub(crate) fn search(args: &AreaSearchArgs) -> SearchHits {
    let source = RecordedSource::Census;
    let (portal, retrieved_at) = SearchHit::provenance(source.id(), source.retrieved_unix());
    let found = divisions::resolve(args.query.trim(), None, None)
        .map(|found| found.divisions)
        .unwrap_or_default();
    let results = found
        .iter()
        .take(MOST_HITS)
        .filter_map(|division| {
            Some(SearchHit {
                id: document_id(division)?.to_string(),
                title: title(division),
                text: format!("{} {}", place(division), codes(division)),
                url: Some(source.url().to_owned()),
                terms: SourceTerms::for_portal(source.id()),
                portal: portal.clone(),
                retrieved_at: retrieved_at.clone(),
            })
        })
        .collect();
    let mut hits = SearchHits::of(results).hinting_for(&args.query);
    if found.len() > MOST_HITS {
        hits.caveats.push(SearchCaveat {
            tag: "truncated".to_owned(),
            reason: "too_many_matches".to_owned(),
            detail: format!(
                "{} units match and {MOST_HITS} are shown. Give the whole name or a code.",
                found.len()
            ),
        });
    }
    hits
}

/// One unit, as text.
///
/// # Errors
///
/// An `invalid_arguments` failure for an id that this server's `search` did not hand out.
pub(crate) fn fetch(args: &AreaFetchArgs) -> Result<FetchedDocument, ToolFailure> {
    let source = RecordedSource::Census;
    let id = DocumentId::parse(&args.id)?;
    if id.portal() != source.id() || id.kind() != DocumentKind::Area {
        return Err(ToolFailure::invalid_arguments(format!(
            "`{id}` does not name a document on this server, which serves `{}:area:<code>`. Ids \
             come from this server's own `search` results.",
            source.id()
        )));
    }
    let division = divisions::division(id.key())
        .ok_or_else(|| id.not_issued("no unit of the 2024 census has that code"))?;
    Ok(FetchedDocument::new(FetchedParts {
        id: id.to_string(),
        title: title(division),
        text: text(division),
        url: Some(source.url().to_owned()),
        metadata: Some(DocumentMetadata::new(
            source.id(),
            source.retrieved_unix(),
            &[],
        )),
    }))
}

fn document_id(division: &Division) -> Option<DocumentId> {
    DocumentId::new(
        RecordedSource::Census.id(),
        DocumentKind::Area,
        division.code,
    )
    .ok()
}

/// `Sousse Jawhara (سوسة جوهرة), delegation`.
fn title(division: &Division) -> String {
    format!("{}, {}", names(division), division.level.as_str())
}

fn names(division: &Division) -> String {
    format!("{} ({})", division.french_name(), division.arabic_name())
}

/// The units above it, in a sentence.
fn place(division: &Division) -> String {
    let above = |digits: usize| {
        division
            .code
            .get(..digits)
            .and_then(divisions::division)
            .map_or_else(String::new, |unit| unit.french_name().to_owned())
    };
    match division.level {
        Level::Governorate => "A governorate of Tunisia.".to_owned(),
        Level::Delegation => format!("A delegation of the governorate of {}.", above(2)),
        Level::Sector => format!(
            "A sector of the delegation of {}, in the governorate of {}.",
            above(4),
            above(2)
        ),
    }
}

/// Its codes, in a sentence.
fn codes(division: &Division) -> String {
    match division.iso_code() {
        Some(iso) => format!(
            "Code {} of the statistics institute, {iso} in ISO 3166-2.",
            division.code
        ),
        None => format!("Code {} of the statistics institute.", division.code),
    }
}

fn text(division: &Division) -> String {
    let mut out = format!(
        "{}\n\n{} {}",
        names(division),
        place(division),
        codes(division)
    );
    if let Some(district) = division.district {
        let _ = write!(
            out,
            " It is in district {district} of five (decree 2023-589)."
        );
    }
    if let Some(created) = &division.created {
        let taken: Vec<String> = created
            .taken_from
            .iter()
            .filter_map(|code| divisions::division(code))
            .map(|unit| format!("{} ({})", unit.french_name(), unit.code))
            .collect();
        let _ = write!(
            out,
            " Created by decree {} of {}, so data that follows the {} does not have it. Its area \
             was taken from {}: this is inferred ({}), the decree does not say so.",
            created.decree,
            created.date,
            divisions::OLDER_EDITION,
            taken.join(" and "),
            created.link.as_str()
        );
    }
    let _ = write!(out, "\n\nThe list is that of the {}.", divisions::EDITION);

    let below = match division.level {
        Level::Governorate => Some((Level::Delegation, "delegations")),
        Level::Delegation => Some((Level::Sector, "sectors")),
        Level::Sector => None,
    };
    if let Some((level, plural)) = below {
        let parts: Vec<&Division> = divisions::inside(Some(division.code), level).collect();
        let _ = write!(out, "\n\nIts {} {plural}:\n", parts.len());
        for part in parts {
            let _ = write!(out, "\n- {} {}", part.code, names(part));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing)]

    use super::*;

    fn ask(query: &str) -> SearchHits {
        search(&AreaSearchArgs {
            query: query.to_owned(),
        })
    }

    fn read(id: &str) -> Result<FetchedDocument, ToolFailure> {
        fetch(&AreaFetchArgs { id: id.to_owned() })
    }

    #[test]
    fn every_id_that_search_hands_out_is_one_that_fetch_reads() {
        for query in ["Sousse", "سوسة", "TN-61", "3154", "El menzah", "Tozeur"] {
            let hits = ask(query);
            assert!(!hits.results.is_empty(), "{query}");
            for hit in hits.results {
                let document = read(&hit.id).expect("a document");
                assert_eq!(document.title, hit.title);
                assert_eq!(document.id, hit.id);
            }
        }
    }

    #[test]
    fn every_unit_of_the_list_is_a_document() {
        for division in divisions::divisions() {
            let id = document_id(division).expect("an id").to_string();
            let document = read(&id).expect("a document");
            assert!(document.text.contains(division.code), "{id}");
            assert!(document.text.contains(division.arabic_name()), "{id}");
        }
    }

    #[test]
    fn a_governorate_lists_its_delegations_and_a_sector_its_parents() {
        let sfax = read("ins:area:34").expect("Sfax");
        assert!(sfax.text.contains("TN-61"), "{}", sfax.text);
        assert!(sfax.text.contains("Its 16 delegations") || sfax.text.contains("delegations:"));
        let hit = &ask("315451").results[0];
        assert!(
            hit.text.starts_with("A sector of the delegation of "),
            "{}",
            hit.text
        );
    }

    #[test]
    fn an_id_of_another_server_is_refused_and_so_is_a_code_nobody_has() {
        for id in [
            "ins:cube:C_NSO",
            "interieur:dataset:eau",
            "ins:area:99",
            "Sfax",
        ] {
            let refused = read(id).expect_err("no document");
            assert!(
                refused.message().contains("search"),
                "{}",
                refused.message()
            );
        }
    }

    #[test]
    fn a_name_nobody_has_says_what_to_try_and_a_long_list_says_it_was_cut() {
        let none = ask("Atlantis");
        assert!(none.results.is_empty());
        assert_eq!(none.caveats.len(), 1);
        let many = ask("el");
        if many.results.len() == MOST_HITS {
            assert_eq!(many.caveats[0].tag, "truncated");
        }
    }
}

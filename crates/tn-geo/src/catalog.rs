//! The sources that the geography program knows: who publishes each, what kind of evidence it
//! is, what it was made from, and under what terms (#769).
//!
//! Most are read. Some are only linked: an answer names them, says why the program does not read
//! them and gives the address.
//!
//! The table is `data/sources.toml`, read once. It states what was recorded in
//! `docs/07-reference/GEO-RECON-2027-01.md` and nothing else.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::extent::Region;
use crate::period::{Series, Span};

/// Who answers for the content of a source, wherever it is hosted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    /// A Tunisian public body.
    National,
    /// Anybody else.
    External,
}

/// How what a source states was obtained.
///
/// The order is that of the planner for a physical quantity: what was registered or measured on
/// the spot comes before what was seen from space, and a model comes late.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// A body's own register, list or map.
    AdministrativeRecord,
    /// Measured on the spot by an instrument.
    DirectMeasurement,
    /// Seen from a satellite.
    SatelliteObservation,
    /// Worked out between measurements.
    Interpolated,
    /// Computed by a model.
    Model,
    /// Made from other data.
    DerivedProduct,
}

/// How a source is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadAs {
    /// A table in this repository.
    Recorded,
    /// The publisher's file or service of places and zones, read for the question.
    Features,
    /// The publisher's grid, of which the cell of a point is read for the question.
    Grid,
    /// Not read by this program. An answer names it and gives its address.
    Link,
}

/// Which question a source answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferRow {
    /// An indicator of [`crate::indicator`].
    pub indicator: String,
    /// What the source has for it.
    pub holds: String,
    /// The side of a cell in metres, about.
    pub cell_metres: Option<u32>,
    /// The time it is about.
    pub about: Option<Span>,
    /// For one that grows.
    pub steps: Option<Series>,
    /// The area it covers.
    #[serde(default, rename = "box")]
    pub area: Region,
    /// For a register without outlines: the source whose outlines say which of its units holds a
    /// point.
    pub point_by: Option<String>,
    /// Why it says something of a point and nothing of a unit that is named, as the first half
    /// of a sentence.
    pub only_at_a_point: Option<String>,
}

/// One source.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Its id. A record of an answer names it.
    pub id: String,
    /// The title its publisher gives it.
    pub title: String,
    /// Who publishes it.
    pub publisher: String,
    /// What kind of publisher that is: one of [`tn_mcp_common::terms::PUBLISHER_KINDS`].
    pub publisher_kind: String,
    /// Who answers for its content.
    pub authority: Authority,
    /// How its content was obtained.
    pub evidence: Evidence,
    /// How it is read.
    pub read: ReadAs,
    /// Where a person can see it.
    pub address: String,
    /// Its edition or date.
    pub edition: String,
    /// The line to cite.
    pub cite: String,
    /// What the publisher says of reuse, or `none stated`.
    pub terms: String,
    /// Its entry in the register of terms of reuse. Only a source that is linked can have none.
    pub terms_ref: Option<String>,
    /// Whether the terms let a copy be passed on, as somebody read them. No copy is made
    /// without it.
    #[serde(default)]
    pub may_be_copied: bool,
    /// What it was made from: instruments, surveys, registers. Empty when that is not
    /// established.
    pub lineage: Vec<String>,
    /// The reference system its publisher keeps it in, where the publisher states one.
    pub crs: Option<String>,
    /// The entries of `docs/07-reference/GEO-RECON-2027-01.md` that it covers.
    pub recon: Vec<String>,
    /// The day it was last checked, `YYYY-MM-DD`.
    pub verified: String,
    /// For a source that is linked: why it is not read, and what to know before using it.
    pub not_read: Option<String>,
    /// The questions it answers. For a layer of features and a grid they stand with the layer.
    #[serde(default, rename = "offer")]
    pub offers: Vec<OfferRow>,
}

impl Source {
    /// Whether this source and `other` were made from different things, so that one can check
    /// the other. Not when it is unknown what one of them was made from.
    #[must_use]
    pub fn is_independent_of(&self, other: &Self) -> bool {
        independent(&self.lineage, &other.lineage)
    }

    /// Whether its publisher states any terms.
    #[must_use]
    pub fn states_terms(&self) -> bool {
        !self.terms.starts_with("none stated")
    }
}

/// Whether two lineages share nothing. An empty one is unknown, and unknown is not independent.
#[must_use]
pub fn independent(one: &[String], other: &[String]) -> bool {
    !one.is_empty() && !other.is_empty() && !one.iter().any(|made_from| other.contains(made_from))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    source: Vec<Source>,
}

const TABLE: &str = include_str!("../data/sources.toml");

fn read(text: &str) -> Result<Vec<Source>, toml::de::Error> {
    toml::from_str::<Table>(text).map(|table| table.source)
}

/// Every source, in the order of the table. Empty only in a build whose tests fail.
#[must_use]
pub fn sources() -> &'static [Source] {
    static SOURCES: LazyLock<Vec<Source>> = LazyLock::new(|| read(TABLE).unwrap_or_default());
    &SOURCES
}

/// The source with this id.
#[must_use]
pub fn source(id: &str) -> Option<&'static Source> {
    sources().iter().find(|source| source.id == id)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use std::collections::BTreeSet;

    use tn_mcp_common::terms::{PUBLISHER_KINDS, SourceTerms};

    use super::*;

    #[test]
    fn the_table_reads_and_every_id_is_used_once() {
        let table = read(TABLE).expect("the table of sources");
        let ids: BTreeSet<&str> = table.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), table.len());
        for source in &table {
            for (field, value) in [
                ("title", &source.title),
                ("publisher", &source.publisher),
                ("edition", &source.edition),
                ("cite", &source.cite),
                ("terms", &source.terms),
            ] {
                assert!(!value.trim().is_empty(), "{}: {field}", source.id);
            }
            let id = &source.id;
            assert!(
                PUBLISHER_KINDS.contains(&source.publisher_kind.as_str()),
                "{id}: {}",
                source.publisher_kind
            );
            // The register of terms says the same of the same publisher.
            match &source.terms_ref {
                Some(terms) => {
                    let kind = SourceTerms::for_portal(terms).publisher_kind;
                    assert_eq!(
                        kind.as_deref(),
                        Some(source.publisher_kind.as_str()),
                        "{id}"
                    );
                }
                None => assert_eq!(source.read, ReadAs::Link, "{id} is read without terms"),
            }
            assert!(!source.recon.is_empty(), "{id}: no evidence is named");
            let linked = source.read == ReadAs::Link;
            assert_eq!(linked, source.not_read.is_some(), "{id}");
            let offers_here = linked || source.read == ReadAs::Recorded;
            assert_eq!(offers_here, !source.offers.is_empty(), "{id}: offers");
            assert!(source.address.starts_with("http"), "{}", source.id);
            assert_eq!(source.verified.len(), 10, "{}", source.id);
            for outlines in source.offers.iter().filter_map(|o| o.point_by.as_ref()) {
                assert!(ids.contains(outlines.as_str()), "{id}: no `{outlines}`");
            }
        }
    }

    #[test]
    fn two_sources_are_independent_only_when_both_lineages_are_known_and_differ() {
        let of = |id: &str| source(id).expect(id);
        assert!(of("copernicus-dem").is_independent_of(of("srtm")));
        assert!(!of("nasadem").is_independent_of(of("srtm")));
        assert!(!of("dea-wofs").is_independent_of(of("global-surface-water")));
        // WorldPop does not say which count its model starts from.
        assert!(!of("worldpop").is_independent_of(of("ins")));
        assert!(!of("worldpop").is_independent_of(of("worldpop")));
    }

    #[test]
    fn a_field_that_is_missing_or_unknown_is_refused() {
        let entry = TABLE
            .split("[[source]]")
            .nth(1)
            .map(|entry| format!("[[source]]{entry}"))
            .expect("an entry");
        assert!(read(&entry).is_ok());
        for field in [
            "publisher = ",
            "publisher_kind",
            "authority",
            "evidence",
            "read",
            "address",
            "lineage",
            "recon",
            "verified",
        ] {
            let without: String = entry
                .lines()
                .filter(|line| !line.starts_with(field))
                .map(|line| format!("{line}\n"))
                .collect();
            assert_ne!(without.trim(), entry.trim(), "{field} is not in the entry");
            assert!(read(&without).is_err(), "an entry without {field} is read");
        }
        assert!(read(&format!("{entry}\ncolour = \"blue\"\n")).is_err());
    }
}

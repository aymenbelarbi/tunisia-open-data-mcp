//! The sources that the geography program answers from: who publishes each, what kind of
//! evidence it is, and under what terms (#769).
//!
//! The table is `data/sources.toml`, read once. It states what was recorded in
//! `docs/07-reference/GEO-RECON-2027-01.md` and nothing else.

use std::sync::LazyLock;

use serde::Deserialize;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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
    /// Its entry in the register of terms of reuse.
    pub terms_ref: String,
    /// Whether the terms let a copy be passed on, as somebody read them. No copy is made
    /// without it.
    #[serde(default)]
    pub may_be_copied: bool,
    /// The day it was last checked, `YYYY-MM-DD`.
    pub verified: String,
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
                ("terms_ref", &source.terms_ref),
            ] {
                assert!(!value.trim().is_empty(), "{}: {field}", source.id);
            }
            assert!(source.address.starts_with("http"), "{}", source.id);
            assert_eq!(source.verified.len(), 10, "{}", source.id);
        }
    }

    #[test]
    fn a_field_that_is_missing_or_unknown_is_refused() {
        let entry = TABLE
            .split("[[source]]")
            .nth(1)
            .map(|entry| format!("[[source]]{entry}"))
            .expect("an entry");
        assert!(read(&entry).is_ok());
        let without: String = entry
            .lines()
            .filter(|line| !line.starts_with("publisher"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert!(read(&without).is_err());
        assert!(read(&format!("{entry}\ncolour = \"blue\"\n")).is_err());
    }
}

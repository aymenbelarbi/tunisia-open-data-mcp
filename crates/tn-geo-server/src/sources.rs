//! Where the records of an answer come from.
//!
//! An answer can hold records of several publishers, each with terms of its own. So every record
//! has a `source_id`, and the answer has one list of the sources those ids name (ADR-0035). Who
//! a publisher is comes from [`tn_geo::catalog`]; what was read, and when, from the head of a
//! recorded file or from the read itself.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::catalog::{self, Source};
use tn_geo::recorded::Recorded;

/// Who answers for the content of a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    /// A Tunisian public body, wherever the data is hosted.
    National,
    /// Anybody else: an international body, another state, a university, a company.
    External,
}

impl From<catalog::Authority> for Authority {
    fn from(authority: catalog::Authority) -> Self {
        match authority {
            catalog::Authority::National => Self::National,
            catalog::Authority::External => Self::External,
        }
    }
}

/// How the content of a source was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// A body's own register, list or map.
    AdministrativeRecord,
    /// Measured by an instrument.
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

impl From<catalog::Evidence> for Evidence {
    fn from(evidence: catalog::Evidence) -> Self {
        match evidence {
            catalog::Evidence::AdministrativeRecord => Self::AdministrativeRecord,
            catalog::Evidence::DirectMeasurement => Self::DirectMeasurement,
            catalog::Evidence::SatelliteObservation => Self::SatelliteObservation,
            catalog::Evidence::Interpolated => Self::Interpolated,
            catalog::Evidence::Model => Self::Model,
            catalog::Evidence::DerivedProduct => Self::DerivedProduct,
        }
    }
}

/// One source of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceRecord {
    /// The id that the records of this answer name as `source_id`.
    pub id: String,
    /// The title its publisher gives it.
    pub title: String,
    /// Who publishes it.
    pub publisher: String,
    /// Whether a Tunisian public body answers for it. It says nothing of quality.
    pub authority: Authority,
    /// How its content was obtained.
    pub evidence: Evidence,
    /// The address it was read from.
    pub url: String,
    /// Its edition, or the date of the data.
    pub edition: String,
    /// When it was read: a time for a source asked on the day, a day for a recorded table.
    pub retrieved_at: String,
    /// What the publisher says of reuse, or `none stated`.
    pub terms: String,
    /// The line to cite.
    pub attribution: String,
}

impl SourceRecord {
    /// A source whose publisher answered at `unix`, in seconds since 1970.
    pub(crate) fn read_at(source: &Source, url: &str, unix: u64) -> Self {
        Self {
            id: source.id.clone(),
            title: source.title.clone(),
            publisher: source.publisher.clone(),
            authority: source.authority.into(),
            evidence: source.evidence.into(),
            url: url.to_owned(),
            edition: source.edition.clone(),
            retrieved_at: tn_mcp_common::rfc3339_utc(unix),
            terms: source.terms.clone(),
            attribution: source.cite.clone(),
        }
    }

    /// A source as it was when this program's table of layers was last checked, on `day`.
    pub(crate) fn looked_at(source: &Source, url: &str, day: &str) -> Self {
        Self {
            retrieved_at: day.to_owned(),
            ..Self::read_at(source, url, 0)
        }
    }

    /// A source that this program has a table of.
    pub(crate) fn copied(source: &Source, head: &Recorded) -> Self {
        Self {
            title: head.title.clone().into_owned(),
            publisher: head.publisher.clone().into_owned(),
            url: without_query(&head.address).to_owned(),
            edition: head.edition.clone().into_owned(),
            retrieved_at: head.retrieved.clone().into_owned(),
            terms: head.terms.clone().into_owned(),
            ..Self::read_at(source, "", 0)
        }
    }
}

/// An address without the query of a service.
fn without_query(address: &str) -> &str {
    address.split('?').next().unwrap_or(address)
}

/// The start of a day written `YYYY-MM-DD`, in seconds since 1970.
pub(crate) fn day_unix(day: &str) -> u64 {
    tn_http::iso_date_to_days(day).map_or(0, |days| days * 86_400)
}

/// A table or a file of outlines that this program carries and answers from first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedSource {
    /// The units of the 2024 census, by the statistics institute.
    Census,
    /// The outlines of the delegations, by the World Bank.
    Outlines,
}

impl RecordedSource {
    /// Every recorded source.
    pub const ALL: [Self; 2] = [Self::Census, Self::Outlines];

    /// Its id, which is also its id in the register of terms of reuse.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Census => "ins",
            Self::Outlines => "worldbank-boundaries",
        }
    }

    /// The head of its file. Always there in a build that passed its tests.
    #[must_use]
    pub fn head(self) -> Option<&'static Recorded> {
        match self {
            Self::Census => tn_geo::divisions::source(),
            Self::Outlines => tn_geo::containing::source(),
        }
    }

    /// The source as an answer lists it.
    #[must_use]
    pub fn record(self) -> Option<SourceRecord> {
        Some(SourceRecord::copied(
            catalog::source(self.id())?,
            self.head()?,
        ))
    }

    /// The address the file was read from, without the query of a service.
    #[must_use]
    pub fn url(self) -> &'static str {
        without_query(self.head().map_or("", |head| head.address.as_ref()))
    }

    /// The start of the day the file was read, in seconds since 1970.
    #[must_use]
    pub fn retrieved_unix(self) -> u64 {
        self.head().map_or(0, |head| day_unix(&head.retrieved))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn every_recorded_source_says_who_when_and_under_what_terms() {
        for source in RecordedSource::ALL {
            let record = source.record().expect("the head of a recorded file");
            assert!(source.retrieved_unix() > 1_700_000_000, "{}", record.id);
            assert!(record.url.starts_with("https://"), "{}", record.url);
            assert!(!record.url.contains('?'), "{}", record.url);
            assert!(
                record.attribution.contains(&record.publisher),
                "{}",
                record.attribution
            );
        }
    }

    /// The table of sources and the head of a recorded file describe the same file.
    #[test]
    fn a_recorded_source_is_described_once() {
        for recorded in RecordedSource::ALL {
            let source = catalog::source(recorded.id()).expect("an entry");
            let head = recorded.head().expect("a head");
            assert_eq!(source.title, head.title);
            assert_eq!(source.publisher, head.publisher);
            assert_eq!(source.edition, head.edition);
        }
    }

    /// An answer names the entry as `terms_ref`, and a reader looks it up there. A source that is
    /// only a link gives no answer, so it can be without one.
    #[test]
    fn every_source_has_its_entry_in_the_register_of_terms() {
        for source in catalog::sources() {
            let Some(terms_ref) = &source.terms_ref else {
                assert_eq!(source.read, catalog::ReadAs::Link, "{}", source.id);
                continue;
            };
            assert!(
                tn_mcp_common::terms::register().entry(terms_ref).is_some(),
                "{terms_ref} is not in the register of terms",
            );
        }
    }

    #[test]
    fn the_licence_of_the_outlines_is_in_the_line_to_cite() {
        let record = RecordedSource::Outlines.record().expect("a record");
        assert!(record.terms.contains("Creative Commons Attribution 4.0"));
        assert!(record.attribution.contains("CC BY 4.0"));
        assert_eq!(record.authority, Authority::External);
        assert_eq!(record.evidence, Evidence::DerivedProduct);
    }
}

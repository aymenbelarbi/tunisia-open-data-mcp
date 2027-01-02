//! Where the records of an answer come from.
//!
//! An answer can hold records of several publishers, each with terms of its own. So every record
//! has a `source_id`, and the answer has one list of the sources those ids name (ADR-0035). What
//! is said of a recorded table is read from the head of its file, not written here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_geo::recorded::Recorded;

/// What kind of publisher a source has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    /// A Tunisian public body publishes the record as its own.
    Official,
    /// Anyone can write to the source.
    Community,
    /// Made from other data by an international body, a university or a company.
    Derived,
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
    /// Whether a Tunisian public body publishes it, anyone can edit it, or it is made from
    /// other data. It says nothing of quality.
    pub authority: Authority,
    /// The address it was read from.
    pub url: String,
    /// Its edition, or the date of the data.
    pub edition: String,
    /// When it was read: a time for a source read for this answer, a day for a recorded table.
    pub retrieved_at: String,
    /// What the publisher says of reuse, or `none stated`.
    pub terms: String,
    /// The line to cite.
    pub attribution: String,
}

/// A table or a file of outlines that this program carries.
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

    const fn authority(self) -> Authority {
        match self {
            Self::Census => Authority::Official,
            Self::Outlines => Authority::Derived,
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
        let head = self.head()?;
        let attribution = match self {
            Self::Census => format!("{}, {}", head.publisher, head.edition),
            Self::Outlines => format!("{}, {}, CC BY 4.0, adapted", head.publisher, head.title),
        };
        Some(SourceRecord {
            id: self.id().to_owned(),
            title: head.title.clone().into_owned(),
            publisher: head.publisher.clone().into_owned(),
            authority: self.authority(),
            url: self.url().to_owned(),
            edition: head.edition.clone().into_owned(),
            retrieved_at: head.retrieved.clone().into_owned(),
            terms: head.terms.clone().into_owned(),
            attribution,
        })
    }

    /// The address the file was read from, without the query of a service.
    #[must_use]
    pub fn url(self) -> &'static str {
        let address = self.head().map_or("", |head| head.address.as_ref());
        address.split('?').next().unwrap_or(address)
    }

    /// The start of the day the file was read, in seconds since 1970.
    #[must_use]
    pub fn retrieved_unix(self) -> u64 {
        self.head()
            .and_then(|head| tn_http::iso_date_to_days(&head.retrieved))
            .map_or(0, |days| days * 86_400)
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
            assert!(
                tn_mcp_common::terms::register().entry(&record.id).is_some(),
                "{} is not in the register of terms",
                record.id
            );
        }
    }

    #[test]
    fn the_licence_of_the_outlines_is_in_the_line_to_cite() {
        let record = RecordedSource::Outlines.record().expect("a record");
        assert!(record.terms.contains("Creative Commons Attribution 4.0"));
        assert!(record.attribution.contains("CC BY 4.0"));
        assert_eq!(record.authority, Authority::Derived);
    }
}

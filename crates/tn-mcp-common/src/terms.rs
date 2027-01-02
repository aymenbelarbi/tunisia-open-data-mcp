//! The reuse-conditions register: what each publisher states about reuse of its data.
//!
//! The register is a JSON file (`data/reuse-conditions.json`) compiled into the binary, so
//! a human can review it and code can read it from one place. An entry holds the terms
//! text **as the publisher states it**, where and when it was read, and a review status.
//! Nothing here decides what is permitted: no function in this module answers "may this be
//! reused", and every entry is `unreviewed` until a qualified legal reviewer says otherwise
//! (ADR-0004, issue #168).
//!
//! Entries are of three kinds: a `source` (one per served portal), a `resource_host` (a host
//! contacted only to download a resource) and an `other_allowlisted_host`. Ids of sources are
//! the portal ids the servers already use (`data-gov-tn`, `agridata`, `transport`,
//! `openculture`, `ins`, `interieur`, `environnement`).

use std::sync::OnceLock;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The kinds of publisher, as point 2 of ADR-0024 explains them.
pub const PUBLISHER_KINDS: [&str; 6] = [
    "public_body",
    "international_body",
    "research",
    "company",
    "civil_society",
    "citizen_reports",
];

/// The register as committed. Parsed once, on first use.
const REGISTER_JSON: &str = include_str!("../data/reuse-conditions.json");

/// Where a reviewer of the register stands on an entry.
///
/// Only [`Self::Unreviewed`] is used today. `Cleared` and `Blocked` exist so the file format
/// does not change when a review concludes; an entry may carry them only with a reviewer
/// role and a date, which the conformance test checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    /// Recorded as stated; nobody qualified has reviewed it.
    Unreviewed,
    /// A qualified reviewer cleared it. Not used yet.
    Cleared,
    /// A qualified reviewer blocked it. Not used yet.
    Blocked,
}

impl ReviewStatus {
    /// The status as written in the register and in results.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unreviewed => "unreviewed",
            Self::Cleared => "cleared",
            Self::Blocked => "blocked",
        }
    }
}

/// What the register holds for one source or host.
#[derive(Debug, Clone, Deserialize)]
pub struct TermsEntry {
    /// Stable id. Source ids are portal ids; host entries are `host:<name>`.
    pub id: String,
    /// `source`, `resource_host` or `other_allowlisted_host`.
    pub kind: String,
    /// Human name.
    pub name: String,
    /// The publisher as the source names it, or `None` where not established.
    pub publisher: Option<String>,
    /// What kind of publisher a source has (ADR-0024), one of [`PUBLISHER_KINDS`]. A host entry
    /// has none.
    #[serde(default)]
    pub publisher_kind: Option<String>,
    /// Hosts this entry covers.
    pub hosts: Vec<String>,
    /// For a host entry, the source whose data it carries.
    pub source: Option<String>,
    /// Licence id exactly as the source publishes it.
    pub licence_id: Option<String>,
    /// Licence title exactly as the source publishes it.
    pub licence_title: Option<String>,
    /// Licence URL exactly as the source publishes it.
    pub licence_url: Option<String>,
    /// Whether the licence fields describe the whole source (`source`), one sampled record
    /// among records that each state their own (`per_record`), or nothing (`none`).
    pub licence_scope: String,
    /// Where the publisher's terms are published.
    pub terms_page_url: Option<String>,
    /// The terms as stated, verbatim where short, or `not established`.
    pub stated_terms: String,
    /// Restrictions the publisher states, verbatim.
    pub stated_restrictions: Option<String>,
    /// Where the statement was read.
    pub observed_in: String,
    /// Date it was read, where known.
    pub observed_on: Option<String>,
    /// Free text; never a legal conclusion.
    pub notes: Option<String>,
    /// Review status.
    pub review_status: ReviewStatus,
    /// Role of the reviewer, required for `cleared` and `blocked`.
    pub reviewer_role: Option<String>,
    /// Date of the review.
    pub reviewed_on: Option<String>,
    /// Date this entry was last written.
    pub updated_on: String,
}

/// The whole register.
#[derive(Debug, Clone, Deserialize)]
pub struct TermsRegister {
    /// Version of the file format.
    pub register_version: u32,
    /// What the register is and is not.
    pub description: String,
    /// Every entry.
    pub entries: Vec<TermsEntry>,
}

impl TermsRegister {
    /// The entry with this id.
    #[must_use]
    pub fn entry(&self, id: &str) -> Option<&TermsEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// The entry whose `hosts` contain this host.
    #[must_use]
    pub fn entry_for_host(&self, host: &str) -> Option<&TermsEntry> {
        self.entries
            .iter()
            .find(|e| e.hosts.iter().any(|h| h == host))
    }
}

/// Parse a register document. Public so a test can feed it a damaged file.
///
/// # Errors
///
/// The `serde_json` error when the text is not a valid register.
pub fn parse_register(text: &str) -> Result<TermsRegister, serde_json::Error> {
    serde_json::from_str(text)
}

/// The compiled-in register.
///
/// If the committed file did not parse this would be empty, and every lookup would answer
/// "no entry"; `tests::the_committed_register_parses` is what keeps that from shipping.
#[must_use]
pub fn register() -> &'static TermsRegister {
    static REGISTER: OnceLock<TermsRegister> = OnceLock::new();
    REGISTER.get_or_init(|| {
        parse_register(REGISTER_JSON).unwrap_or_else(|_| TermsRegister {
            register_version: 0,
            description: String::new(),
            entries: Vec::new(),
        })
    })
}

/// A licence exactly as a source publishes it.
///
/// The three strings are never merged or normalised; a placeholder such as `other-open` is
/// carried as written. With no licence published, all three are `null` and `stated` is
/// `false`: the explicit no-licence-stated marker. Nothing here says what a licence permits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Licence {
    /// Whether the source published a licence. `false` means none.
    pub stated: bool,
    /// Licence id as published.
    pub id: Option<String>,
    /// Licence title as published.
    pub title: Option<String>,
    /// Licence URL as published.
    pub url: Option<String>,
}

impl Licence {
    /// The marker for a source or record that publishes no licence.
    #[must_use]
    pub fn not_stated() -> Self {
        Self::default()
    }

    /// A licence from what the source sent. Empty and whitespace-only strings count as not
    /// sent; if all three are, this is [`not_stated`](Self::not_stated).
    #[must_use]
    pub fn published(id: Option<&str>, title: Option<&str>, url: Option<&str>) -> Self {
        let keep = |v: Option<&str>| {
            v.map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        let (id, title, url) = (keep(id), keep(title), keep(url));
        Self {
            stated: id.is_some() || title.is_some() || url.is_some(),
            id,
            title,
            url,
        }
    }
}

/// The producer, licence, register reference and source-update date that travel with a
/// result (issues #178 and #179).
///
/// It states what the source says and where the register records it, not what may be done
/// with the data; `unreviewed` is not permission.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SourceTerms {
    /// Producer as the source names it; `null` when not stated.
    #[serde(default)]
    pub producer: Option<String>,
    /// Who runs the source, one of [`PUBLISHER_KINDS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher_kind: Option<String>,
    /// Licence as published; `null` when each record states its own (read the record).
    #[serde(default)]
    pub licence: Option<Licence>,
    /// Register entry id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms_ref: Option<String>,
    /// That entry's review status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms_review_status: Option<String>,
    /// When the source says the data was last updated, verbatim; `null` when not stated. A
    /// metadata edit date is not this.
    #[serde(default)]
    pub source_updated_at: Option<String>,
    /// Start of the period covered, as the source states it; `null` if not stated (#165).
    #[serde(default)]
    pub period_start: Option<String>,
    /// End of the period covered, as stated; `null` if not stated.
    #[serde(default)]
    pub period_end: Option<String>,
    /// Declared update frequency, free text as stated; `null` if not stated.
    #[serde(default)]
    pub update_frequency: Option<String>,
    /// Register ids of every source that contributed to this result, deduplicated and
    /// sorted. One id for a result from one source; more when the product joined sources.
    /// References only: no combination rule is applied (#179).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms_refs: Vec<String>,
    /// Whether the product itself joined, reshaped or calculated this result (ADR-0001: a
    /// merge, a calculation or a change of form). `false` means source values as the
    /// source gave them, apart from documented sanitisation.
    #[serde(default)]
    pub derived: bool,
    /// Reserved for conditions text approved by counsel. Always absent until a legal review
    /// provides one; nothing fills it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditions_text: Option<String>,
}

impl SourceTerms {
    /// What the register holds for `portal` (a source id). A source whose licence is the same
    /// for everything it serves (`source`) carries it here; one whose records state their own
    /// (`per_record`) leaves `producer` and `licence` for the tool to fill from the record; one
    /// whose terms were not established (`none`) carries the producer and a `null` licence.
    #[must_use]
    pub fn for_portal(portal: &str) -> Self {
        let Some(entry) = register().entry(portal) else {
            return Self::default();
        };
        let mut terms = Self {
            terms_refs: vec![entry.id.clone()],
            terms_ref: Some(entry.id.clone()),
            terms_review_status: Some(entry.review_status.as_str().to_owned()),
            publisher_kind: entry.publisher_kind.clone(),
            ..Self::default()
        };
        if entry.licence_scope != "per_record" {
            terms.producer = entry.publisher.clone();
        }
        // Only a source whose terms were read carries the licence block. A source whose terms
        // were not established (`none`, as INS) leaves it `null`: `stated: false` would say
        // the source publishes no licence, which is not known.
        if entry.licence_scope == "source" {
            terms.licence = Some(Licence::published(
                entry.licence_id.as_deref(),
                entry.licence_title.as_deref(),
                entry.licence_url.as_deref(),
            ));
        }
        terms
    }

    /// Add the register ids of other contributing sources, keeping the list deduplicated and
    /// sorted. Ids the register does not hold are kept as given: a reference to nothing is
    /// visible in the output, and dropping it would hide the contribution.
    #[must_use]
    pub fn with_contributing<'a>(mut self, refs: impl IntoIterator<Item = &'a str>) -> Self {
        self.terms_refs.extend(refs.into_iter().map(str::to_owned));
        self.terms_refs.sort();
        self.terms_refs.dedup();
        self
    }

    /// Mark the result as joined, reshaped or calculated by this product.
    #[must_use]
    pub fn derived(mut self) -> Self {
        self.derived = true;
        self
    }

    /// Set the covered period and the declared update frequency from a record, verbatim.
    /// Blank values are `null`: nothing is inferred and no cadence string is interpreted.
    #[must_use]
    pub fn with_period(
        mut self,
        start: Option<&str>,
        end: Option<&str>,
        frequency: Option<&str>,
    ) -> Self {
        let keep = |v: Option<&str>| {
            v.map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        self.period_start = keep(start);
        self.period_end = keep(end);
        self.update_frequency = keep(frequency);
        self
    }

    /// Set the producer, licence and update date from a record the source described.
    #[must_use]
    pub fn from_record(
        mut self,
        producer: Option<&str>,
        licence: Licence,
        source_updated_at: Option<&str>,
    ) -> Self {
        self.producer = producer
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        self.licence = Some(licence);
        self.source_updated_at = source_updated_at
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_owned);
        self
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{ReviewStatus, parse_register, register};

    #[test]
    fn the_committed_register_parses() {
        assert!(super::parse_register(super::REGISTER_JSON).is_ok());
        assert!(!register().entries.is_empty());
    }

    #[test]
    fn lookups_find_an_entry_by_id_and_by_host() {
        let r = register();
        assert_eq!(
            r.entry("interieur").map(|e| e.review_status),
            Some(ReviewStatus::Unreviewed)
        );
        assert_eq!(
            r.entry_for_host("www.openculture.gov.tn")
                .map(|e| e.id.as_str()),
            Some("openculture")
        );
        assert!(r.entry("nowhere").is_none());
    }

    /// #178: the three servers that are not CKAN get their producer, licence and register
    /// reference from the register for every result, because the source states one set of
    /// terms for everything it serves.
    #[test]
    fn a_non_ckan_source_carries_what_the_register_records() {
        use super::SourceTerms;

        let env = SourceTerms::for_portal("environnement");
        assert_eq!(
            env.producer.as_deref(),
            Some("Ministère de l'Environnement")
        );
        // "Tous droits réservés" states no licence, so the marker is set rather than the
        // licence left empty, and the entry's review status travels with it.
        assert_eq!(env.licence, Some(super::Licence::not_stated()));
        assert_eq!(env.terms_ref.as_deref(), Some("environnement"));
        assert_eq!(env.terms_review_status.as_deref(), Some("unreviewed"));

        let interior = SourceTerms::for_portal("interieur");
        let licence = interior.licence.expect("a licence block");
        assert!(licence.stated);
        assert_eq!(
            licence.url.as_deref(),
            Some("http://creativecommons.org/licenses/by/3.0/deed.fr")
        );
        assert_eq!(
            licence.id, None,
            "the footer gives a title and a URL, no id"
        );

        // INS's terms page names no licence. Its words are in the register, and no reading of them
        // is made here, so the licence stays `null` (not established) and the producer is given.
        let ins = SourceTerms::for_portal("ins");
        assert_eq!(ins.licence, None);
        assert_eq!(
            ins.producer.as_deref(),
            Some("Institut National de la Statistique")
        );
        assert_eq!(ins.terms_ref.as_deref(), Some("ins"));
    }

    /// A CKAN portal's records state their own licences, so the portal-level block leaves
    /// producer and licence `null` for the tool to fill from the record.
    #[test]
    fn a_ckan_portal_leaves_the_licence_to_the_record() {
        let terms = super::SourceTerms::for_portal("transport");
        assert_eq!(terms.licence, None);
        assert_eq!(terms.producer, None);
        assert_eq!(terms.terms_ref.as_deref(), Some("transport"));
    }

    /// #179: contributing ids are deduplicated and sorted, a plain result is not derived, and
    /// the reserved conditions text is absent from the output.
    #[test]
    fn contributing_ids_are_deduplicated_and_derived_is_explicit() {
        use super::SourceTerms;

        let plain = SourceTerms::for_portal("agridata");
        assert_eq!(plain.terms_refs, ["agridata"]);
        assert!(!plain.derived);

        let joined = SourceTerms::for_portal("transport")
            .with_contributing(["agridata", "transport", "agridata"])
            .derived();
        assert_eq!(joined.terms_refs, ["agridata", "transport"]);
        assert!(joined.derived);

        let json = serde_json::to_value(&joined).expect("serialises");
        assert_eq!(json.get("derived"), Some(&serde_json::json!(true)));
        assert!(
            json.get("conditions_text").is_none(),
            "nothing fills it: {json}"
        );
        assert_eq!(joined.conditions_text, None);
    }

    #[test]
    fn published_licence_ignores_blank_strings() {
        let l = super::Licence::published(Some(" "), Some(""), None);
        assert!(!l.stated);
        assert_eq!(l, super::Licence::not_stated());
    }

    #[test]
    fn a_damaged_register_is_an_error_not_an_empty_one() {
        assert!(parse_register("{\"register_version\": 1}").is_err());
    }
}

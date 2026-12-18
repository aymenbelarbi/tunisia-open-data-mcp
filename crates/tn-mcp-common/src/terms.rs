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

use serde::Deserialize;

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

#[cfg(test)]
mod tests {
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

    #[test]
    fn a_damaged_register_is_an_error_not_an_empty_one() {
        assert!(parse_register("{\"register_version\": 1}").is_err());
    }
}

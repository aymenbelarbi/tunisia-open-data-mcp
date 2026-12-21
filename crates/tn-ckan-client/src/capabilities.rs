//! Runtime capability detection.
//!
//! # Why not version detection
//!
//! The family spans CKAN 2.9.7, 2.10.4 and 2.11.7 (openculture ran 2.5.3 until 2026; the
//! client must still read both), and **two of the four portals omit
//! `ckan_version` from `status_show` entirely** — measured, not assumed:
//!
//! | Portal | `ckan_version` |
//! |---|---|
//! | catalog.data.gov.tn | `2.9.7` |
//! | www.openculture.gov.tn | `2.5.3` when measured; `2.11.7` on 2026-12-11 |
//! | catalog.agridata.tn | **absent** |
//! | catalogue-data.transport.tn | **absent** |
//!
//! So a version number is not available to branch on even if branching on it were a good
//! idea. What *is* always present is the `extensions` list, which states what the portal
//! can actually do. Behaviour keys off that.
//!
//! The extension sets differ in ways that matter. `dcat_json_interface` — which serves
//! standards-compliant DCAT metadata — is present on three portals and **missing on
//! transport**, so it must be gated rather than assumed.

use serde::{Deserialize, Serialize};

/// The `result` of a CKAN `status_show` call.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StatusShow {
    /// CKAN software version. **Absent on two of the four portals.**
    #[serde(default)]
    pub ckan_version: Option<String>,
    /// Installed extension names.
    #[serde(default)]
    pub extensions: Vec<String>,
    /// The portal's own name for itself. Read for diagnostics, never for routing — a
    /// portal that has been repurposed keeps its old title, which is how a WordPress
    /// affiliate blog still answers to `open baladiati`.
    #[serde(default)]
    pub site_title: Option<String>,
    /// The portal's self-description, where it sets one.
    #[serde(default)]
    pub site_description: Option<String>,
    /// The base URL CKAN believes it is served from. **Not** used to build requests:
    /// this family's hosts come from the allowlist, because a portal-supplied URL is
    /// portal-controlled input and one of these is plain `http` while its catalogue
    /// entries claim otherwise.
    #[serde(default)]
    pub site_url: Option<String>,
    /// The portal's default locale. French on all four here, with Arabic carried in
    /// flat sibling fields rather than by locale negotiation.
    #[serde(default)]
    pub locale_default: Option<String>,
    /// The operators' error mailbox, when CKAN exposes it. Read but never surfaced to a
    /// model: it is a third party's address, and a tool result is not the place for it.
    #[serde(default)]
    pub error_emails_to: Option<String>,
}

/// What a portal can actually do, detected from `status_show` when a client connects.
///
/// A server connects at startup, and again whenever a portal that did not answer is
/// checked again, so these can be detected well after startup. A connected client also
/// probes again by [`crate::CapabilityRefresh`] and replaces the list when it differs,
/// so the list a call decides by is the one the portal gave at the last probe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// Reported CKAN version, when the portal bothers to report one.
    pub ckan_version: Option<String>,
    /// DataStore is installed. Says nothing about how many resources are *in* it.
    pub datastore: bool,
    /// Rows are loaded by `datapusher` (older) or `xloader` (newer).
    pub datapusher: bool,
    /// See [`Self::datapusher`].
    pub xloader: bool,
    /// Bulk catalog export via `/dcat.json` and friends is available.
    pub dcat_bulk: bool,
    /// `ckanext-scheming` is active, so packages carry non-vanilla fields.
    pub scheming: bool,
    /// Spatial search extensions are present.
    pub spatial: bool,
    /// `ckanext-fluent` is installed.
    ///
    /// Note this does **not** imply multilingual dict fields: on data.gov.tn `fluent` is
    /// installed yet `title`/`notes` are plain strings and `*_translated` are null
    /// throughout. Arabic lives in flat siblings instead.
    pub fluent: bool,
    /// The portal harvests from other portals, so resource URLs may be off-host.
    pub harvest: bool,
    /// The raw list, kept so drift is visible and diagnosable.
    pub extensions: Vec<String>,
}

impl Capabilities {
    /// Derive capabilities from a `status_show` result.
    #[must_use]
    pub fn from_status(status: &StatusShow) -> Self {
        let has = |name: &str| status.extensions.iter().any(|e| e == name);
        Self {
            ckan_version: status.ckan_version.clone(),
            datastore: has("datastore"),
            datapusher: has("datapusher"),
            xloader: has("xloader"),
            dcat_bulk: has("dcat_json_interface"),
            scheming: has("scheming_datasets"),
            spatial: has("spatial_query") || has("spatial_metadata"),
            fluent: has("fluent"),
            harvest: has("harvest"),
            extensions: status.extensions.clone(),
        }
    }

    /// Whether row-level queries are possible at all on this portal.
    ///
    /// Even when true, coverage is a **per-resource** question: 215 of 5,241
    /// resources on data.gov.tn were `datastore_active` on 2026-12-21, against 284 of 455 on
    /// agridata. Always check the resource, never just the portal.
    #[must_use]
    pub fn supports_row_queries(&self) -> bool {
        self.datastore
    }

    /// Whether the DCAT JSON interface is available.
    ///
    /// Note this buys a standards-compliant *representation*, not fewer requests:
    /// `/dcat.json` is paginated at 100 datasets per page like everything else.
    #[must_use]
    pub fn supports_bulk_export(&self) -> bool {
        self.dcat_bulk
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn caps_from(fixture: &str) -> Capabilities {
        let raw: serde_json::Value =
            serde_json::from_str(fixture).expect("fixture should be valid JSON");
        let result = raw
            .get("result")
            .cloned()
            .expect("fixture should have a result field");
        let status: StatusShow =
            serde_json::from_value(result).expect("status_show result should deserialise");
        Capabilities::from_status(&status)
    }

    #[test]
    fn data_gov_tn_reports_2_9_7_with_bulk_export() {
        let c = caps_from(include_str!(
            "../../../fixtures/ckan/data-gov-tn/status_show.json"
        ));
        assert_eq!(c.ckan_version.as_deref(), Some("2.9.7"));
        assert!(c.datastore && c.datapusher);
        assert!(c.dcat_bulk, "data.gov.tn has dcat_json_interface");
        assert!(c.scheming && c.fluent && c.harvest);
    }

    #[test]
    fn openculture_is_the_2016_release() {
        let c = caps_from(include_str!(
            "../../../fixtures/ckan/openculture/status_show.json"
        ));
        assert_eq!(c.ckan_version.as_deref(), Some("2.5.3"));
        assert!(c.datastore);
        assert!(c.spatial);
        assert!(!c.scheming, "openculture has no scheming_datasets");
    }

    /// The current release, beside the 2016 one above. Hand-built (not recorded): see
    /// `fixtures/offline/README.md`, which says how a maintainer replaces it.
    #[test]
    fn openculture_is_now_the_2_11_7_release() {
        let c = caps_from(include_str!(
            "../../../fixtures/ckan/openculture/status_show_2_11_7_handbuilt.json"
        ));
        assert_eq!(c.ckan_version.as_deref(), Some("2.11.7"));
        assert!(c.datastore && c.xloader && !c.datapusher);
        assert!(c.dcat_bulk && c.spatial);
        assert!(!c.scheming, "the stand-in extension list has no scheming");
    }

    #[test]
    fn agridata_reports_no_version_yet_is_fully_capable() {
        let c = caps_from(include_str!(
            "../../../fixtures/ckan/agridata/status_show.json"
        ));
        // The whole reason capability detection exists.
        assert_eq!(c.ckan_version, None, "agridata omits ckan_version");
        assert!(c.datastore && c.xloader);
        assert!(c.dcat_bulk && c.scheming && c.spatial);
    }

    #[test]
    fn transport_reports_no_version_and_has_no_bulk_export() {
        let c = caps_from(include_str!(
            "../../../fixtures/ckan/transport/status_show.json"
        ));
        assert_eq!(c.ckan_version, None, "transport omits ckan_version");
        assert!(c.datastore && c.xloader);
        // The reason bulk export must be gated rather than assumed.
        assert!(
            !c.dcat_bulk,
            "transport lacks dcat_json_interface; bulk sync must fall back to pagination"
        );
    }

    #[test]
    fn row_queries_are_available_everywhere_but_coverage_is_per_resource() {
        for fixture in [
            include_str!("../../../fixtures/ckan/data-gov-tn/status_show.json"),
            include_str!("../../../fixtures/ckan/agridata/status_show.json"),
            include_str!("../../../fixtures/ckan/transport/status_show.json"),
            include_str!("../../../fixtures/ckan/openculture/status_show.json"),
        ] {
            assert!(caps_from(fixture).supports_row_queries());
        }
    }
}

//! Which portals exist, and what is peculiar about each.
//!
//! Five CKAN servers running the same code with different configuration. Making
//! that a value rather than five copied crates is the whole point: a fix to
//! search behaviour lands once.

use std::fmt;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Clock as _, SystemClock};
use tn_ckan_client::{CatalogueScope, CkanClientConfig, Reading, RecordedCatalogue};
use tn_http::TlsProfile;
use tn_mcp_common::{ResultEnvelope, ToolErrorKind, ToolFailure};

/// A portal in the CKAN family.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum PortalId {
    /// The national catalog. Largest, and the one that harvests the others.
    DataGovTn,
    /// Agriculture. Small catalog, but by far the best DataStore coverage.
    Agridata,
    /// Transport.
    Transport,
    /// Culture. **Plaintext HTTP only** — it serves no HTTPS at all.
    Openculture,
    /// The Humanitarian Data Exchange: international contributors' datasets on Tunisia, in English.
    Hdx,
}

impl PortalId {
    /// Every portal, in a fixed order.
    ///
    /// Fixed rather than incidental: this order reaches the model through
    /// `list_portals`, and a listing that reshuffles between calls invalidates
    /// client and prompt caches for no reason.
    pub const ALL: [Self; 5] = [
        Self::DataGovTn,
        Self::Agridata,
        Self::Transport,
        Self::Openculture,
        Self::Hdx,
    ];

    /// The stable identifier used in tool arguments.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DataGovTn => "data-gov-tn",
            Self::Agridata => "agridata",
            Self::Transport => "transport",
            Self::Openculture => "openculture",
            Self::Hdx => "hdx",
        }
    }

    /// Resolve a caller-supplied portal identifier.
    ///
    /// # Errors
    ///
    /// [`ToolFailure`] with [`ToolErrorKind::InvalidArguments`], listing the
    /// valid values — a model that mistyped one can fix it from the message.
    pub fn parse(value: &str) -> Result<Self, ToolFailure> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == value)
            .ok_or_else(|| {
                ToolFailure::new(
                    ToolErrorKind::InvalidArguments,
                    format!(
                        "unknown portal `{value}`; expected one of: {}",
                        Self::ALL
                            .iter()
                            .map(|p| p.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                )
            })
    }

    /// An envelope citing this portal, its base URL and the moment of reading.
    ///
    /// Three modules had a private `fn envelope<T>` that was this, and two of
    /// them — `climate.rs` and `agri.rs` — were byte-identical; `taxi.rs`
    /// differed only in which portal it named. They were what a caller reaches
    /// for when `ResultEnvelope::for_portal`'s four arguments are the same four
    /// every time, so the shape belongs here, where the portal is.
    ///
    /// This is deliberately *not* a way around `for_portal`'s required URL. It
    /// supplies the one URL that is always right for a whole-portal answer —
    /// the base URL — and a tool that read a specific resource must still cite
    /// that resource, which `rows::finish` and `places.rs` do.
    #[must_use]
    pub fn envelope<T>(self, data: T) -> ResultEnvelope<T> {
        self.envelope_aged(data, tn_mcp_common::CacheAge::NOW)
    }

    /// As [`envelope`](Self::envelope), for an answer made of cached reads: dated from the
    /// oldest of them (#160).
    #[must_use]
    pub fn envelope_aged<T>(self, data: T, age: tn_mcp_common::CacheAge) -> ResultEnvelope<T> {
        ResultEnvelope::from_cache(
            data,
            self.as_str(),
            PortalProfile::of(self).base_url,
            SystemClock.now_unix(),
            age,
        )
    }
}

impl fmt::Display for PortalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How much of a portal's catalog is queryable row-by-row.
///
/// Reported as a **measurement with its sample size**, not as a live figure.
/// Computing it live would mean walking every resource in the catalog on every
/// call; quoting it without the sample size would imply a precision the probe
/// does not have.
// Serialize but not Deserialize: these values are compiled in and only ever
// travel outwards, so the `&'static str` fields cost nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DatastoreCoverage {
    /// Sampled during reconnaissance.
    Measured {
        /// Resources found `datastore_active`.
        active: u32,
        /// Resources examined.
        sampled: u32,
        /// When, as `YYYY-MM` or `YYYY-MM-DD`.
        measured: &'static str,
    },
    /// Never sampled. Say so rather than guessing.
    Unsampled,
    /// The portal answers row queries to account holders only, so none is made.
    AccountNeeded,
}

impl DatastoreCoverage {
    /// Share of sampled resources that were queryable, as a percentage.
    #[must_use]
    pub fn share_percent(self) -> Option<f64> {
        match self {
            Self::Measured {
                active, sampled, ..
            } if sampled > 0 => Some(f64::from(active) * 100.0 / f64::from(sampled)),
            _ => None,
        }
    }

    /// The share as the texts quote it, to one decimal place: `4.1%`.
    ///
    /// One rendering for every sentence and document that quotes a share, so two places
    /// cannot round the same ratio two ways.
    #[must_use]
    pub fn share_label(self) -> Option<String> {
        self.share_percent().map(|share| format!("{share:.1}%"))
    }

    /// The count and its denominator as the texts quote them, with thousands separators:
    /// `215 of 5,241`.
    #[must_use]
    pub fn ratio_label(self) -> Option<String> {
        match self {
            Self::Measured {
                active, sampled, ..
            } => Some(format!(
                "{} of {}",
                grouped_thousands(active),
                grouped_thousands(sampled)
            )),
            Self::Unsampled | Self::AccountNeeded => None,
        }
    }

    /// A sentence for the model, since a bare ratio invites over-reading.
    #[must_use]
    pub fn describe(self) -> String {
        match self {
            Self::Measured {
                active,
                sampled,
                measured,
            } => format!(
                "{active} of {sampled} resources measured in {measured} were DataStore-queryable \
                 ({:.1}%). Coverage is per-resource: always check `datastore_active` on the \
                 resource itself rather than assuming from this figure.",
                self.share_percent().unwrap_or(0.0)
            ),
            Self::Unsampled => "DataStore coverage has not been measured for this portal. \
                 Check `datastore_active` per resource."
                .to_owned(),
            Self::AccountNeeded => "This portal answers row queries to account holders only, and \
                 this server has no account. Read its files instead."
                .to_owned(),
        }
    }
}

/// `5241` as `5,241`.
fn grouped_thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The national catalogue's DataStore coverage: every resource enumerated, not a sample.
///
/// The one place this measurement is held. `PortalProfile::of(PortalId::DataGovTn)` reads
/// it, the CKAN servers' instructions and the description of `query_tabular_dataset` are
/// built from it, and `quoted_figures.rs` in the conformance suite holds every living
/// document that quotes the share to it. To refresh it, run the live suite `decisions_live`,
/// record the count in a re-verification document under `docs/07-reference/`, change the
/// three fields here, accept the new text in `tests/conformance/golden/instructions/` and
/// `tests/conformance/golden/tool-schemas/` (the `protocol` test names the `cp` commands),
/// and bring the documents `quoted_figures.rs` names to the same figures.
///
/// History: a 971-resource sample read 7.5% and over-stated the share about twofold
/// (issue #62). The enumeration of 2026-08-17 read 3.7% and the one of 2026-12-21 read
/// 4.1%; both are recorded in the re-verification documents under `docs/07-reference/`.
pub const NATIONAL_DATASTORE_COVERAGE: DatastoreCoverage = DatastoreCoverage::Measured {
    active: 215,
    sampled: 5_241,
    measured: "2026-12-21",
};

/// How many of a sample of PDF resources had a real text layer, as the `read_pdf_resource`
/// description quotes it. Held here so the quoted figure has one source, which
/// `quoted_figures.rs` in the conformance suite compares with the description (#264).
#[derive(Debug, Clone, Copy)]
pub struct PdfTextSample {
    /// Sampled PDFs with a text layer.
    pub with_text: u32,
    /// PDFs sampled.
    pub sampled: u32,
    /// When, as `YYYY-MM-DD`.
    pub measured: &'static str,
}

/// The sample behind "23 of 35 sampled on 2026-12-07".
pub const PDF_TEXT_LAYER_SAMPLE: PdfTextSample = PdfTextSample {
    with_text: 23,
    sampled: 35,
    measured: "2026-12-07",
};

/// Static configuration for one portal.
///
/// Everything here is a measured fact about the portal rather than a
/// preference, which is why it is code and not a config file: a deployment that
/// could set `openculture` to HTTPS would be a deployment that could not reach
/// openculture.
#[derive(Debug, Clone, Copy)]
pub struct PortalProfile {
    /// Which portal.
    pub id: PortalId,
    /// Human-facing name.
    pub title: &'static str,
    /// Base URL, including scheme.
    pub base_url: &'static str,
    /// Datasets counted during reconnaissance, for rough scale.
    ///
    /// Paired with [`Self::dataset_count_measured`], and the pairing is the point: this
    /// figure carried no date for a month, which is exactly how a superseded catalogue size
    /// went on reading as current. `DatastoreCoverage::Measured` on the next line had a
    /// `measured` field the whole time — one figure on a row was dated and the other was
    /// not, and the undated one is the one that drifted.
    pub dataset_count: u32,
    /// When [`Self::dataset_count`] was counted, as `YYYY-MM-DD` or `YYYY-MM`.
    ///
    /// Same shape as `DatastoreCoverage::Measured::measured`, deliberately: two dates on one
    /// row that a reader compares should not be written two ways.
    pub dataset_count_measured: &'static str,
    /// Measured row-query coverage.
    pub datastore_coverage: DatastoreCoverage,
    /// What the model should know before choosing this portal.
    pub notes: &'static str,
}

impl PortalProfile {
    /// The profile for a portal.
    #[must_use]
    pub const fn of(id: PortalId) -> Self {
        match id {
            PortalId::DataGovTn => Self {
                id,
                title: "Tunisian national open data catalog",
                base_url: "https://catalog.data.gov.tn",
                // 2,897 on 2026-08-17 and 2,946 on 2026-12-11; re-counted for
                // REVERIFY-2026-12-21.
                dataset_count: 2_953,
                dataset_count_measured: "2026-12-21",
                // **Not a sample.** Every resource on the portal was enumerated: see
                // [`NATIONAL_DATASTORE_COVERAGE`], which also records why the 971-resource
                // sample that came before it was refuted.
                datastore_coverage: NATIONAL_DATASTORE_COVERAGE,
                notes: "The largest catalog, and it harvests the sector portals — so it \
                        usually holds a copy of what the others publish. Most resources are \
                        files (XLSX 1212, CSV 1203, XLS 492, PDF 419 on 2026-08-01) rather than queryable \
                        tables.",
            },
            PortalId::Agridata => Self {
                id,
                title: "Agriculture, water resources and fisheries",
                base_url: "https://catalog.agridata.tn",
                // 1,132 on 2026-08-01 and 1,164 on 2026-12-11; re-counted for
                // REVERIFY-2026-12-21.
                dataset_count: 1_167,
                dataset_count_measured: "2026-12-21",
                datastore_coverage: DatastoreCoverage::Measured {
                    active: 284,
                    sampled: 455,
                    measured: "2026-08",
                },
                notes: "By far the best row-query coverage in the family. Climate station \
                        readings update hourly, and every value is typed as text upstream — \
                        including the numbers.",
            },
            PortalId::Transport => Self {
                id,
                title: "Transport",
                base_url: "https://catalogue-data.transport.tn",
                dataset_count: 136,
                dataset_count_measured: "2026-08-01",
                datastore_coverage: DatastoreCoverage::Unsampled,
                notes: "Small catalog with better-typed DataStore columns than agridata. \
                        Reports no CKAN version and has no DCAT bulk export, so capability \
                        detection matters here.",
            },
            PortalId::Openculture => Self {
                id,
                title: "Culture",
                base_url: "http://www.openculture.gov.tn",
                // 328 from 2026-08-01 to 2026-12-21; counted again when its list was
                // recorded (ADR-0040).
                dataset_count: 330,
                dataset_count_measured: "2027-01-02",
                // Every file was asked for one row while the list was recorded.
                datastore_coverage: DatastoreCoverage::Measured {
                    active: 422,
                    sampled: 785,
                    measured: "2027-01-02",
                },
                notes: "Serves no HTTPS at all — port 443 resets — so every request and \
                        response crosses the network unauthenticated. Results carry a \
                        plaintext-transport caveat. Searched in a list that is checked \
                        every hour, so a search also answers while the portal is down.",
            },
            PortalId::Hdx => Self {
                id,
                title: "Humanitarian Data Exchange (United Nations): datasets on Tunisia",
                base_url: "https://data.humdata.org",
                dataset_count: 161,
                dataset_count_measured: "2027-01-01",
                datastore_coverage: DatastoreCoverage::AccountNeeded,
                notes: "International contributors, not the Tunisian state: health, population, \
                        rainfall by area, ports, roads, boundaries. Texts are in English, so \
                        search in English. Only its datasets tagged Tunisia are read; some also \
                        cover other countries.",
            },
        }
    }

    /// The host, for TLS and allowlist decisions.
    #[must_use]
    pub fn host(&self) -> &'static str {
        // Deliberately not parsed: these are literals in this file, and a
        // parse here would introduce a failure mode for a value that cannot
        // vary at runtime.
        match self.id {
            PortalId::DataGovTn => "catalog.data.gov.tn",
            PortalId::Agridata => "catalog.agridata.tn",
            PortalId::Transport => "catalogue-data.transport.tn",
            PortalId::Openculture => "www.openculture.gov.tn",
            PortalId::Hdx => "data.humdata.org",
        }
    }

    /// Whether the portal's texts are English, where the others' are French and Arabic.
    #[must_use]
    pub fn is_in_english(&self) -> bool {
        matches!(self.id, PortalId::Hdx)
    }

    /// The transport security profile this portal requires.
    ///
    /// Derived from [`tn_http::TlsProfile::for_host`] rather than stored, so
    /// there is one source of truth for which hosts need the pinned Sectigo
    /// intermediate and which serve no TLS. `profile_tls_matches_reality` pins
    /// the answers so the quirk stays visible in review.
    #[must_use]
    pub fn tls(&self) -> TlsProfile {
        TlsProfile::for_host(self.host())
    }

    /// Whether this portal is reached over plain HTTP.
    ///
    /// Surfaced to the model as a caveat rather than hidden: the content was
    /// not authenticated in transit, and that is a property of the answer.
    #[must_use]
    pub fn is_plaintext(&self) -> bool {
        matches!(self.tls(), TlsProfile::PlaintextHttp)
    }

    /// Whether this portal closes its Action API to programs and is read by its open pages
    /// (ADR-0040). Agriculture closes it too; its list cannot be read until its certificate
    /// is renewed.
    #[must_use]
    pub const fn reads_open_routes(&self) -> bool {
        matches!(self.id, PortalId::Openculture)
    }

    /// Build the CKAN client configuration for this portal.
    ///
    /// # Errors
    ///
    /// [`ToolFailure`] with [`ToolErrorKind::Internal`] if the base URL in this
    /// file does not parse — a bug here, not a condition.
    pub fn client_config(&self) -> Result<CkanClientConfig, ToolFailure> {
        let unusable = |e| {
            ToolFailure::new(
                ToolErrorKind::Internal,
                format!("portal {} has an unusable configuration: {e}", self.id),
            )
        };
        let mut config = CkanClientConfig::new(self.base_url).map_err(unusable)?;
        if self.id == PortalId::Hdx {
            // Its groups are countries, and it holds every country's data.
            config.scope = Some(CatalogueScope::group("tun").map_err(unusable)?);
            config.rows_need_account = true;
        }
        if self.reads_open_routes() {
            let recorded = RecordedCatalogue::openculture().map_err(unusable)?;
            config.reading = Reading::OpenRoutes(Arc::new(recorded));
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The figures a caller is given for the culture catalogue are those of the list that
    /// answers its searches, so recording the list again without them fails here.
    #[test]
    fn the_culture_figures_are_those_of_the_recorded_list() {
        let (datasets, files, tables) = RecordedCatalogue::openculture().unwrap().size();
        let profile = PortalProfile::of(PortalId::Openculture);
        assert_eq!(profile.dataset_count as usize, datasets);
        let DatastoreCoverage::Measured {
            active, sampled, ..
        } = profile.datastore_coverage
        else {
            panic!("every file was asked")
        };
        assert_eq!((active as usize, sampled as usize), (tables, files));
    }

    #[test]
    fn profile_tls_matches_reality() {
        // The quirk this abstraction exists to keep visible. Each of these was
        // measured, and two of them are surprising.
        assert_eq!(
            PortalProfile::of(PortalId::DataGovTn).tls(),
            TlsProfile::Pinned,
            "data.gov.tn sends the wrong intermediate; the chain needs the pin"
        );
        // Both chain through TunTrust Services CA, whose critical name
        // constraints carry a `directoryName` subtree rustls-webpki refuses to
        // evaluate. Not a broken chain like data.gov.tn's — a complete and
        // correct one this verifier will not build. Until 2026-08-15 that was
        // recorded as the portals being unreachable.
        assert_eq!(
            PortalProfile::of(PortalId::Agridata).tls(),
            TlsProfile::TunTrust
        );
        assert_eq!(
            PortalProfile::of(PortalId::Transport).tls(),
            TlsProfile::TunTrust
        );
        assert_eq!(
            PortalProfile::of(PortalId::Openculture).tls(),
            TlsProfile::PlaintextHttp,
            "openculture serves no HTTPS; port 443 resets"
        );
    }

    #[test]
    fn exactly_one_portal_is_plaintext() {
        let plaintext: Vec<_> = PortalId::ALL
            .iter()
            .filter(|id| PortalProfile::of(**id).is_plaintext())
            .collect();
        assert_eq!(plaintext, [&PortalId::Openculture]);
    }

    #[test]
    fn base_urls_match_their_hosts_and_schemes() {
        for id in PortalId::ALL {
            let profile = PortalProfile::of(id);
            assert!(
                profile.base_url.contains(profile.host()),
                "{id}: base URL {} does not contain host {}",
                profile.base_url,
                profile.host()
            );
            let expects_https = !profile.is_plaintext();
            assert_eq!(
                profile.base_url.starts_with("https://"),
                expects_https,
                "{id}: scheme disagrees with the TLS profile"
            );
        }
    }

    #[test]
    fn every_profile_builds_a_client_config() {
        for id in PortalId::ALL {
            PortalProfile::of(id)
                .client_config()
                .unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }

    #[test]
    fn portal_ids_round_trip_and_reject_junk() {
        for id in PortalId::ALL {
            assert_eq!(PortalId::parse(id.as_str()).unwrap(), id);
        }
        let err = PortalId::parse("data.gov.tn").unwrap_err();
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
        // The message has to name the alternatives, or a mistyped argument is
        // a dead end.
        assert!(err.message().contains("data-gov-tn"), "{}", err.message());
    }

    #[test]
    fn the_portal_order_is_fixed() {
        // `list_portals` output ordering is a client-cache contract.
        assert_eq!(
            PortalId::ALL.map(PortalId::as_str),
            ["data-gov-tn", "agridata", "transport", "openculture", "hdx"]
        );
    }

    #[test]
    fn coverage_reports_its_sample_size_or_admits_it_has_none() {
        let national = PortalProfile::of(PortalId::DataGovTn).datastore_coverage;
        let share = national.share_percent().expect("measured");
        assert!((share - 4.10).abs() < 0.05, "expected ~4.10%, got {share}");
        assert!(
            national.describe().contains("5241") || national.describe().contains("5,241"),
            "the denominator must be stated, and it is the whole catalogue rather than a \
             sample: {}",
            national.describe()
        );

        let transport = PortalProfile::of(PortalId::Transport).datastore_coverage;
        assert_eq!(transport.share_percent(), None);
        assert!(
            transport.describe().contains("not been measured"),
            "an unsampled portal must say so rather than imply zero"
        );
    }

    #[test]
    fn agridata_has_the_best_coverage_and_the_national_catalog_the_worst() {
        // The finding that justified `tn-tabular`, kept as an assertion so a
        // future edit to these figures is deliberate.
        let share = |id| PortalProfile::of(id).datastore_coverage.share_percent();
        assert!(share(PortalId::Agridata) > share(PortalId::DataGovTn));
        assert!(share(PortalId::DataGovTn).unwrap_or(100.0) < 10.0);
    }
}

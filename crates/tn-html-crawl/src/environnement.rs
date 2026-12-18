//! The environment ministry's workbooks.
//!
//! A TYPO3 site with no API. It publishes exactly **seven** `.xlsx` inventories,
//! one per agency, linked from a single page — and the whole server is that
//! page plus `tn-tabular`.
//!
//! The spec proposed an ETL framework for this. Seven files that change a few
//! times a year do not need one; what they need is discovery that notices when
//! the page stops listing them.
//!
//! The spec's path `/fileadmin/Contenu/Open-Data/` **403s and is used by zero
//! links**. The real one is `/fileadmin/Contenu/inventaire_donnees/`.

use serde::{Deserialize, Serialize};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use crate::error::CrawlError;
use crate::harvest::{Expectation, Link, harvest_files};

/// The page listing the workbooks.
pub const OPEN_DATA_PAGE: &str = "https://www.environnement.gov.tn/open-data";

/// The host, for the allowlist.
pub const HOST: &str = "www.environnement.gov.tn";

/// How many workbooks a healthy page lists.
///
/// Measured, and stable across probes. Fewer means the page changed, not that
/// an agency withdrew its inventory — and the difference matters enough to be
/// an error rather than a shorter list.
pub const EXPECTED_WORKBOOKS: usize = 7;

/// One published inventory.
///
/// Serializable because the discovery result is cached: re-scraping the page
/// for every read would be both slow and rude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workbook {
    /// Filename, e.g. `inventaire_ANGED.xlsx`.
    pub file_name: String,
    /// The agency the inventory belongs to, derived from the filename.
    pub agency: String,
    /// Where to download it.
    pub url: Url,
    /// The link text on the page, when there is any.
    pub label: Option<String>,
}

impl Workbook {
    fn from_link(link: Link) -> Option<Self> {
        let file_name = link.file_name()?.to_owned();
        // `inventaire_ANGED.xlsx` → `ANGED`. The prefix is uniform across all
        // seven; anything else keeps the stem so a new naming style degrades to
        // something readable rather than to an empty string.
        let stem = file_name
            .rsplit_once('.')
            .map_or(file_name.as_str(), |(s, _)| s);
        let agency = stem.strip_prefix("inventaire_").unwrap_or(stem).to_owned();
        Some(Self {
            file_name,
            agency,
            url: link.url,
            label: link.text,
        })
    }
}

/// Client for the environment ministry site.
#[derive(Debug, Clone)]
pub struct EnvironnementClient {
    http: PortalClient,
    /// The open-data page: [`OPEN_DATA_PAGE`], or a test's local copy of it.
    page: Url,
}

impl EnvironnementClient {
    /// The HTTP client underneath, for tests that check what it reports to.
    #[cfg(test)]
    pub(crate) fn portal_client(&self) -> &PortalClient {
        &self.http
    }

    /// Whether a download of `url` would pass this client's host allowlist.
    #[must_use]
    pub fn permits(&self, url: &Url) -> bool {
        self.http.permits(url)
    }

    /// Build a client.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`] if the client cannot be built.
    pub fn new() -> Result<Self, CrawlError> {
        Self::with_config(PortalClientConfig::default())
    }

    /// Build a client with explicit transport settings — in practice, the default
    /// ones with the server's observer attached, so its retries are counted.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_config(config: PortalClientConfig) -> Result<Self, CrawlError> {
        Ok(Self {
            http: PortalClient::for_host(HOST, HostAllowlist::portal_family(), config)?,
            page: Url::parse(OPEN_DATA_PAGE)?,
        })
    }

    /// Build a client over an HTTP client and open-data page the caller chose.
    ///
    /// For a test that serves the ministry's page from a local socket in plain HTTP, as
    /// `CkanClient::over` is for the CKAN servers. Workbook links on the page resolve
    /// against `page`, so a page with path-absolute links keeps every download on that
    /// socket.
    #[must_use]
    pub fn over(http: PortalClient, page: Url) -> Self {
        Self { http, page }
    }

    /// Discover the published workbooks.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the page lists fewer than
    /// [`EXPECTED_WORKBOOKS`]. **This is deliberate**: `cache-refresh.md`
    /// requires that a discovery returning zero links aborts the refresh and
    /// keeps the existing cache, because zero links means the page shape
    /// changed rather than that the ministry deleted its data.
    pub async fn discover(&self) -> Result<Vec<Workbook>, CrawlError> {
        let page_url = self.page.clone();
        let bytes = self.http.get_bytes(&page_url).await?;
        let html = String::from_utf8(bytes).map_err(|_| CrawlError::NotText {
            host: HOST.to_owned(),
        })?;

        let base = page_url.clone();
        let links =
            tn_mcp_common::off_the_workers_keeping("parsing the open-data page", move || {
                harvest_files(
                    &html,
                    &base,
                    &["xlsx", "xls"],
                    &Expectation::at_least(EXPECTED_WORKBOOKS, "environment ministry workbooks"),
                )
            })
            .await
            .map_err(CrawlError::NotParsed)??;

        Ok(links.into_iter().filter_map(Workbook::from_link).collect())
    }

    /// Download one workbook's bytes.
    ///
    /// The URL must have come from [`discover`](Self::discover); it still goes
    /// through the allowlist, so a URL from anywhere else is refused.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`].
    pub async fn download(&self, url: &Url) -> Result<Vec<u8>, CrawlError> {
        Ok(self.http.get_bytes(url).await?)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    const ENV_PAGE: &str = include_str!("../../../fixtures/html/environnement_open_data.html");

    fn workbooks() -> Vec<Workbook> {
        let base = Url::parse(OPEN_DATA_PAGE).unwrap();
        harvest_files(
            ENV_PAGE,
            &base,
            &["xlsx", "xls"],
            &Expectation::at_least(EXPECTED_WORKBOOKS, "workbooks"),
        )
        .unwrap()
        .into_iter()
        .filter_map(Workbook::from_link)
        .collect()
    }

    #[test]
    fn the_seven_agencies_are_named_from_their_filenames() {
        let found = workbooks();
        let agencies: Vec<&str> = found.iter().map(|w| w.agency.as_str()).collect();
        assert_eq!(
            agencies,
            ["ANGED", "ANPE", "APAL", "BNG", "CITET", "ME", "ONAS"]
        );
    }

    #[test]
    fn a_differently_named_file_degrades_to_something_readable() {
        // If the ministry changes its naming, the agency should not become an
        // empty string.
        let link = Link {
            url: Url::parse("https://www.environnement.gov.tn/f/donnees_2027.xlsx").unwrap(),
            href: "/f/donnees_2027.xlsx".to_owned(),
            text: None,
        };
        let workbook = Workbook::from_link(link).unwrap();
        assert_eq!(workbook.agency, "donnees_2027");
    }

    #[test]
    fn the_client_builds_for_the_allowlisted_host() {
        let client = EnvironnementClient::new().expect("host must be allowlisted");
        assert!(
            !client.http.tls_profile().is_plaintext(),
            "this site has valid TLS"
        );
    }

    #[test]
    fn every_workbook_url_is_downloadable_in_principle() {
        for workbook in workbooks() {
            assert_eq!(workbook.url.host_str(), Some(HOST));
            assert!(workbook.file_name.ends_with(".xlsx"));
        }
    }
}

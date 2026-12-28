//! The publishers: whose site it is, where it stands, and the client that reads it.

use serde::{Deserialize, Serialize};
use tn_html_crawl::{CrawlError, Expectation, harvest_files};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use super::energy;
use super::issues::{ListPage, read_list};
use super::onagri;

/// A public body that puts files on its own site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Publisher {
    /// The Ministry of Finance.
    Finances,
    /// The ministry responsible for energy and mines.
    Energy,
    /// The national agriculture observatory.
    Agriculture,
}

impl Publisher {
    /// Every one of them.
    pub const ALL: [Self; 3] = [Self::Finances, Self::Energy, Self::Agriculture];

    /// The host, for the allowlist and the terms register.
    #[must_use]
    pub const fn host(self) -> &'static str {
        match self {
            Self::Finances => "www.finances.gov.tn",
            Self::Energy => "www.energiemines.gov.tn",
            Self::Agriculture => "www.onagri.nat.tn",
        }
    }

    /// The site every page of its publications is a path of.
    #[must_use]
    pub const fn site(self) -> &'static str {
        match self {
            Self::Finances => "https://www.finances.gov.tn/",
            Self::Energy => "https://www.energiemines.gov.tn/",
            Self::Agriculture => "https://www.onagri.nat.tn/",
        }
    }

    /// Its token in a document id and in the answers' provenance, and the first part of its
    /// publications' names.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::Finances => "finances",
            Self::Energy => "energiemines",
            Self::Agriculture => "onagri",
        }
    }

    /// Its page, in an error.
    pub(crate) const fn page(self) -> &'static str {
        match self {
            Self::Finances => "the finance ministry's page",
            Self::Energy => "the energy ministry's page",
            Self::Agriculture => "the agriculture observatory's page",
        }
    }
}

impl std::fmt::Display for Publisher {
    /// Its own name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Finances => "Ministère des Finances",
            Self::Energy => "Ministère de l'Industrie, des Mines et de l'Energie",
            Self::Agriculture => "Observatoire National de l'Agriculture",
        })
    }
}

/// A file as its page links it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedFile {
    /// Its name, decoded: `indicateurs des fin pub LF2026.xls`.
    pub name: String,
    /// Where it is.
    pub url: Url,
}

impl PublishedFile {
    /// The file at an address, named as the address names it.
    pub(crate) fn at(url: Url) -> Self {
        let name = url.path_segments().and_then(Iterator::last).map(decoded);
        Self {
            name: name.unwrap_or_default(),
            url,
        }
    }
}

/// Client for one publisher's site.
#[derive(Debug, Clone)]
pub struct PublisherClient {
    publisher: Publisher,
    http: PortalClient,
    /// [`Publisher::site`], or a test's local copy of it.
    site: Url,
}

impl PublisherClient {
    /// Build a client.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`] if the client cannot be built.
    pub fn with_config(
        publisher: Publisher,
        config: PortalClientConfig,
    ) -> Result<Self, CrawlError> {
        Ok(Self {
            publisher,
            http: PortalClient::for_host(publisher.host(), HostAllowlist::publishers(), config)?,
            site: Url::parse(publisher.site())?,
        })
    }

    /// Build a client over an HTTP client and a site the caller chose, for a test that serves
    /// a copy of the pages from a local socket.
    #[must_use]
    pub fn over(publisher: Publisher, http: PortalClient, site: Url) -> Self {
        Self {
            publisher,
            http,
            site,
        }
    }

    /// Whose site it reads.
    #[must_use]
    pub const fn publisher(&self) -> Publisher {
        self.publisher
    }

    /// The address of one of the publisher's pages.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Url`] when the path does not make one.
    pub fn page(&self, path: &str) -> Result<Url, CrawlError> {
        Ok(self.site.join(path)?)
    }

    /// Find the workbook whose name holds `word` on a page.
    ///
    /// A file is found by its page each time, because it is named after a budget law and will
    /// be renamed with the next one.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the page links no such file, and
    /// [`CrawlError::Ambiguous`] when it links more than one: which of the two is right is not
    /// guessed.
    pub async fn find(&self, page: &Url, word: &'static str) -> Result<PublishedFile, CrawlError> {
        let html = self.html(page).await?;
        let base = page.clone();
        let links =
            tn_mcp_common::off_the_workers_keeping("parsing the publisher's page", move || {
                let any = Expectation::at_least(0, "workbooks");
                harvest_files(&html, &base, &["xls", "xlsx"], &any)
            })
            .await
            .map_err(CrawlError::NotParsed)??;

        let mut fits: Vec<PublishedFile> = links
            .into_iter()
            // A file elsewhere is not the publisher's.
            .filter(|link| self.http.permits(&link.url))
            .filter_map(|link| {
                let name = decoded(link.file_name()?);
                tn_mcp_common::fold(&name)
                    .contains(word)
                    .then_some(PublishedFile {
                        name,
                        url: link.url,
                    })
            })
            .collect();
        match (fits.pop(), fits.is_empty()) {
            (Some(file), true) => Ok(file),
            (Some(file), false) => Err(CrawlError::Ambiguous {
                describing: self.publisher.page(),
                names: fits
                    .into_iter()
                    .chain(std::iter::once(file))
                    .map(|file| file.name)
                    .collect(),
            }),
            (None, _) => Err(CrawlError::ShapeChanged {
                describing: self.publisher.page(),
                selector: format!("a workbook whose name holds {word}"),
                found: 0,
                expected: 1,
            }),
        }
    }

    /// Read one page of the publisher's list of documents, counted from 0. The energy ministry's
    /// list is a single page.
    ///
    /// # Errors
    ///
    /// As [`read_list`]: a page that holds fewer documents than it must has changed.
    pub async fn list(&self, first: &Url, number: usize) -> Result<ListPage, CrawlError> {
        let mut page = first.clone();
        // The observatory counts its pages from 1.
        let shown = match self.publisher {
            Publisher::Agriculture => Some(number + 1),
            _ => Some(number).filter(|number| *number > 0),
        };
        if let Some(shown) = shown {
            page.query_pairs_mut()
                .append_pair("page", &shown.to_string());
        }
        let html = self.html(&page).await?;
        let publisher = self.publisher;
        let mut read =
            tn_mcp_common::off_the_workers_keeping("parsing the publisher's list", move || {
                match publisher {
                    Publisher::Finances => read_list(&html, &page, number),
                    Publisher::Energy => energy::read_page(&html, &page),
                    Publisher::Agriculture => onagri::read_list(&html, &page, number),
                }
            })
            .await
            .map_err(CrawlError::NotParsed)??;
        // A file elsewhere is not the publisher's.
        read.entries.retain(|entry| self.http.permits(&entry.url));
        Ok(read)
    }

    /// The first page of the observatory's search for the reports whose title has these words. No
    /// other publisher has one.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Url`] when the words do not make an address.
    pub(crate) fn search(&self, words: &str) -> Result<Url, CrawlError> {
        onagri::search_of(&self.site, words)
    }

    /// The file that the page of an entry links, when the entry is a page; `None` when it links none
    /// on the publisher's site.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Ambiguous`] when it links two.
    pub(crate) async fn linked(&self, page: &Url) -> Result<Option<PublishedFile>, CrawlError> {
        let html = self.html(page).await?;
        let at = page.clone();
        let file =
            tn_mcp_common::off_the_workers_keeping("parsing the publisher's page", move || {
                onagri::linked_file(&html, &at)
            })
            .await
            .map_err(CrawlError::NotParsed)??;
        Ok(file
            .filter(|url| self.http.permits(url))
            .map(PublishedFile::at))
    }

    async fn html(&self, page: &Url) -> Result<String, CrawlError> {
        let bytes = self.http.get_bytes(page).await?;
        String::from_utf8(bytes).map_err(|_| CrawlError::NotText {
            host: self.publisher.host().to_owned(),
        })
    }

    /// Download a file.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`].
    pub async fn download(&self, url: &Url) -> Result<Vec<u8>, CrawlError> {
        Ok(self.http.get_bytes(url).await?)
    }
}

/// A file name without its percent escapes. `form_urlencoded` also reads `+`, `&` and `=`,
/// which are plain letters in a path.
fn decoded(name: &str) -> String {
    let plain = name
        .replace('+', "%2B")
        .replace('&', "%26")
        .replace('=', "%3D");
    url::form_urlencoded::parse(plain.as_bytes())
        .map(|(name, _)| name.into_owned())
        .collect()
}

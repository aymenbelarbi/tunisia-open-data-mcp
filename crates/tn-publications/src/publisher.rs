//! The publishers: whose site it is, where it stands, and the client that reads it.

use serde::{Deserialize, Serialize};
use tn_html_crawl::{CrawlError, Expectation, harvest_files};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use super::bank::{BankTable, Day};
use super::countries::Country;
use super::energy;
use super::issues::{ListPage, read_list};
use super::onagri;
use super::procurement::{self, Award, Lines, List};
use super::table::Series;
use super::trade::{self, PartnerAsked, PartnerLines, Records, TradeNames, TradeYear};
use super::{water, workbook};

/// A public body that puts files on its own site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Publisher {
    /// The Ministry of Finance.
    Finances,
    /// The ministry responsible for energy and mines.
    Energy,
    /// The national agriculture observatory.
    Agriculture,
    /// The Central Bank.
    CentralBank,
    /// The public procurement authority.
    Procurement,
    /// The National Institute of Statistics.
    Statistics,
    /// The statistical office of the European Union, for what its members recorded of their trade with
    /// Tunisia (ADR-0027).
    Eurostat,
    /// The United Nations' trade database, for the same of other countries.
    Comtrade,
    /// The water observatory of the association Nomad 08, which collects citizens' reports (ADR-0024).
    WaterObservatory,
}

impl Publisher {
    /// Every one of them.
    pub const ALL: [Self; 9] = [
        Self::Finances,
        Self::Energy,
        Self::Agriculture,
        Self::CentralBank,
        Self::Procurement,
        Self::Statistics,
        Self::Eurostat,
        Self::Comtrade,
        Self::WaterObservatory,
    ];

    /// The host, for the allowlist and the terms register.
    #[must_use]
    pub const fn host(self) -> &'static str {
        match self {
            Self::Finances => "www.finances.gov.tn",
            Self::Energy => "www.energiemines.gov.tn",
            Self::Agriculture => "www.onagri.nat.tn",
            Self::CentralBank => "www.bct.gov.tn",
            Self::Procurement => "www.marchespublics.gov.tn",
            Self::Statistics => "www.ins.tn",
            Self::Eurostat => "ec.europa.eu",
            Self::Comtrade => "comtradeapi.un.org",
            Self::WaterObservatory => "www.watchwater.tn",
        }
    }

    /// The site every page of its publications is a path of.
    #[must_use]
    pub const fn site(self) -> &'static str {
        match self {
            Self::Finances => "https://www.finances.gov.tn/",
            Self::Energy => "https://www.energiemines.gov.tn/",
            Self::Agriculture => "https://www.onagri.nat.tn/",
            Self::CentralBank => "https://www.bct.gov.tn/",
            Self::Procurement => "https://www.marchespublics.gov.tn/",
            Self::Statistics => "https://www.ins.tn/",
            Self::Eurostat => "https://ec.europa.eu/",
            Self::Comtrade => "https://comtradeapi.un.org/",
            Self::WaterObservatory => "https://www.watchwater.tn/",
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
            Self::CentralBank => "bct",
            Self::Procurement => "marchespublics",
            Self::Statistics => "ins",
            Self::Eurostat => "eurostat",
            Self::Comtrade => "comtrade",
            Self::WaterObservatory => "watchwater",
        }
    }

    /// Its page, in an error.
    pub(crate) const fn page(self) -> &'static str {
        match self {
            Self::Finances => "the finance ministry's page",
            Self::Energy => "the energy ministry's page",
            Self::Agriculture => "the agriculture observatory's page",
            Self::CentralBank => "the central bank's page",
            Self::Procurement => "the procurement site's page",
            Self::Statistics => "the statistics institute's page",
            Self::Eurostat => "Eurostat's answer",
            Self::Comtrade => "UN Comtrade's answer",
            Self::WaterObservatory => "the water observatory's page",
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
            Self::CentralBank => "Banque Centrale de Tunisie",
            Self::Procurement => "Haute Instance de la Commande Publique",
            Self::Statistics => "Institut National de la Statistique",
            Self::Eurostat => "Eurostat",
            Self::Comtrade => "UN Comtrade",
            Self::WaterObservatory => "Observatoire Tunisien de l'Eau",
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

/// What a list of the procurement site is asked for.
#[derive(Debug, Clone)]
pub(crate) struct NoticesAsked {
    pub list: List,
    pub words: Option<String>,
    /// The first and the last day of publication.
    pub days: (Option<String>, Option<String>),
    /// How many lines are passed over, and how many are given.
    pub window: (usize, usize),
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
        // Both observatories count their pages from 1.
        let shown = match self.publisher {
            Publisher::Agriculture | Publisher::WaterObservatory => Some(number + 1),
            _ => Some(number).filter(|number| *number > 0),
        };
        if let Some(shown) = shown {
            page.query_pairs_mut()
                .append_pair("page", &shown.to_string());
        }
        let html = match self.html(&page).await {
            // Its list does not say where it ends: the page after a full last one is not there.
            Err(CrawlError::Http(tn_http::HttpError::UpstreamClientError {
                status: 404, ..
            })) if self.publisher == Publisher::WaterObservatory && number > 0 => {
                return Ok(water::past_the_end(number));
            }
            html => html?,
        };
        let publisher = self.publisher;
        let mut read =
            tn_mcp_common::off_the_workers_keeping("parsing the publisher's list", move || {
                match publisher {
                    Publisher::Finances => read_list(&html, &page, number),
                    Publisher::Energy => energy::read_page(&html, &page),
                    Publisher::Agriculture => onagri::read_list(&html, &page, number),
                    Publisher::Statistics => workbook::read_page(&html, &page),
                    Publisher::WaterObservatory => water::read_list(&html, &page, number),
                    _ => Err(CrawlError::InvalidArgument {
                        what: "this publisher has no list of documents".to_owned(),
                    }),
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

    /// Read a table of the bank's site for the lines between two days.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the answer is not that table.
    pub(crate) async fn bank_table(
        &self,
        table: &'static BankTable,
        from: Day,
        to: Day,
    ) -> Result<Series, CrawlError> {
        let bytes = self
            .http
            .get_bytes(&table.export(&self.site, from, to)?)
            .await?;
        tn_mcp_common::off_the_workers_keeping("parsing the bank's table", move || {
            // The site writes some pages in UTF-8 and others in Latin-1, and says neither.
            let html = String::from_utf8(bytes)
                .unwrap_or_else(|error| error.into_bytes().into_iter().map(char::from).collect());
            table.read(&html)
        })
        .await
        .map_err(CrawlError::NotParsed)?
    }

    /// Read the lines of a list of the procurement site.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the answer is not its lines.
    pub(crate) async fn notices(&self, asked: NoticesAsked) -> Result<Lines, CrawlError> {
        let NoticesAsked {
            list,
            words,
            days,
            window,
        } = asked;
        let url = procurement::lines_at(&self.site, list, words.as_deref(), days, window)?;
        procurement::read_lines(list, &self.http.get_feed(&url).await?)
    }

    /// Read the page of an award.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when it is not one.
    pub(crate) async fn award(&self, page: &Url) -> Result<Award, CrawlError> {
        let html = self.html(page).await?;
        tn_mcp_common::off_the_workers_keeping("parsing the award's page", move || {
            procurement::read_award(&html)
        })
        .await
        .map_err(CrawlError::NotParsed)?
    }

    /// Read a year of the institute's trade file.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when it is not the file it was.
    pub(crate) async fn trade_year(&self, year: u16) -> Result<TradeYear, CrawlError> {
        let bytes = self
            .http
            .get_bytes(&trade::year_at(&self.site, year)?)
            .await?;
        tn_mcp_common::off_the_workers_keeping("reading the trade file", move || {
            TradeYear::read(&bytes)
        })
        .await
        .map_err(CrawlError::NotParsed)?
    }

    /// Read its names of products and countries.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when one is not the list it was.
    pub(crate) async fn trade_names(&self) -> Result<TradeNames, CrawlError> {
        let (products, countries) = trade::names_at(&self.site)?;
        let products = self.http.get_bytes(&products).await?;
        let countries = self.http.get_bytes(&countries).await?;
        tn_mcp_common::off_the_workers_keeping("reading the lists of names", move || {
            TradeNames::read(&products, &countries)
        })
        .await
        .map_err(CrawlError::NotParsed)?
    }

    /// Read what the other country recorded.
    ///
    /// # Errors
    ///
    /// [`CrawlError::ShapeChanged`] when the answer is not its lines.
    pub(crate) async fn partner_lines(
        &self,
        question: &Url,
        records: Records,
        partner: Option<Country>,
    ) -> Result<PartnerLines, CrawlError> {
        let bytes = self.http.get_bytes(question).await?;
        match records {
            Records::Eurostat => trade::read_eurostat(&bytes, partner),
            _ => trade::read_comtrade(&bytes),
        }
    }

    /// The address of a question on a partner's trade.
    pub(crate) fn question(
        &self,
        asked: &PartnerAsked,
        records: Records,
    ) -> Result<Url, CrawlError> {
        match records {
            Records::Eurostat => asked.at_eurostat(&self.site),
            _ => asked.at_comtrade(&self.site),
        }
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

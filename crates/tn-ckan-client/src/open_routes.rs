//! Reading a CKAN catalogue without its Action API.
//!
//! The robots file of the Ministry of Culture's catalogue closes `/api/` to every program and
//! leaves other pages of the same software open (ADR-0040). Three of them are enough for every
//! question this crate asks:
//!
//! | Asked | Read from |
//! |---|---|
//! | Searches, themes, publishers, formats | `/catalog.jsonld?page=N`, held as one list |
//! | One dataset, one file | `/dataset/<id>.jsonld` |
//! | Rows of a table | `/datastore/dump/<id>?format=json` |
//!
//! [`crate::CkanClient`] keeps its methods and their types; it asks here instead of calling an
//! action when its configuration says so. What the open pages leave out is in the recorded list
//! published with the program: a dataset's slug, its themes, and which files are loaded as
//! tables. Columns lose the publisher's own label and notes, which only the closed route has.

mod list;
mod query;
mod record;
mod table;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tn_http::{HttpError, PortalClient};
use url::Url;

pub use list::{ListState, RecordedCatalogue, THEMES_NOT_STATED};

use crate::capabilities::StatusShow;
use crate::client::{DatastoreQuery, SearchQuery};
use crate::error::CkanError;
use crate::models::{
    DatastoreSearchResult, Group, Organization, Package, PackageSearchResult, Resource,
};
use list::Held;
use query::Query;
use table::{Dump, MOST_ROWS};

/// Which way a client reads its portal.
#[derive(Debug, Clone, Default)]
pub enum Reading {
    /// The Action API: one request for one question.
    #[default]
    Interface,
    /// The pages the portal's robots file leaves open, and this recorded list.
    OpenRoutes(Arc<RecordedCatalogue>),
}

/// Files of a dataset published since the list was recorded, asked whether they are tables in
/// one answer. Datasets of the one catalogue read this way have two or three files.
const ASKED_AT_ONCE: usize = 4;

/// The longest a question waits for a page of the list. A search over several portals gives
/// each of them twenty seconds, and an answer from a list that is an hour old is better than
/// none.
const WAIT_FOR_A_PAGE: Duration = Duration::from_secs(8);

/// The open routes of one portal. Clones share the list.
#[derive(Debug, Clone)]
pub(crate) struct OpenRoutes {
    base: Url,
    portal: String,
    held: Arc<Mutex<Held>>,
    /// Whether the portal is asked for its list again when that is due.
    asks: bool,
}

impl OpenRoutes {
    pub(crate) fn new(base: &Url, portal: &str, recorded: &RecordedCatalogue) -> Self {
        Self {
            base: base.clone(),
            portal: portal.to_owned(),
            held: Arc::new(Mutex::new(Held::from_recorded(recorded))),
            asks: true,
        }
    }

    /// The same list, answered from as it is while the portal is silent.
    pub(crate) fn without_asking(&self) -> Self {
        Self {
            asks: false,
            ..self.clone()
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn state(&self) -> ListState {
        let state = self.held().state();
        ListState {
            stale: state.stale || !self.asks,
            ..state
        }
    }

    /// Ask the portal whether it is there, by reading the first page of its list.
    pub(crate) async fn status(&self, http: &PortalClient) -> Result<StatusShow, CkanError> {
        let now = now();
        let page = {
            let mut held = self.held();
            let page = held.due(now).unwrap_or(1);
            held.asking(now);
            page
        };
        self.read_page(http, page).await?;
        Ok(self.held().status())
    }

    /// Bring the list up to date when it is time to. A portal that does not answer leaves the
    /// list as it was, and every answer taken from it then says how old it is.
    async fn current(&self, http: &PortalClient) {
        if !self.asks {
            return;
        }
        let now = now();
        let due = {
            let mut held = self.held();
            let due = held.due(now);
            if due.is_some() {
                held.asking(now);
            }
            due
        };
        let Some(page) = due else { return };
        let why = match tokio::time::timeout(WAIT_FOR_A_PAGE, self.read_page(http, page)).await {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(_) => {
                self.held().failed();
                format!("no answer within {} s", WAIT_FOR_A_PAGE.as_secs())
            }
        };
        tracing::warn!(
            portal = %self.portal,
            page,
            why,
            "the list of datasets could not be read again; answering from the one held"
        );
    }

    async fn read_page(&self, http: &PortalClient, number: u32) -> Result<(), CkanError> {
        let mut url = self.address("catalog.jsonld")?;
        url.query_pairs_mut()
            .append_pair("page", &number.to_string());
        let read = async {
            let document: Value = http.get_json(&url).await?;
            record::read(&document).ok_or_else(|| self.not_a_record("catalog.jsonld"))
        };
        match read.await {
            Ok(page) => {
                self.held().take(number, page, now());
                Ok(())
            }
            Err(error) => {
                self.held().failed();
                Err(error)
            }
        }
    }

    pub(crate) async fn search(
        &self,
        http: &PortalClient,
        query: &SearchQuery,
        (most_rows, furthest): (u32, u32),
    ) -> Result<PackageSearchResult, CkanError> {
        let read = |text: &str| {
            Query::parse(text).map_err(|why| CkanError::InvalidArgument {
                what: format!("the search `{text}` is refused: {why}"),
            })
        };
        let queries: Vec<Query> = query
            .q
            .as_deref()
            .into_iter()
            .chain(
                query
                    .filters
                    .iter()
                    .map(crate::client::FilterClause::as_str),
            )
            .map(read)
            .collect::<Result<_, _>>()?;
        self.current(http).await;
        let (facets, most) = &query.facets;
        Ok(self.held().search(
            &queries,
            (query.rows.min(most_rows), query.start.min(furthest)),
            (facets, (*most).min(most_rows)),
        ))
    }

    /// One dataset, as the portal gives it now.
    pub(crate) async fn dataset(
        &self,
        http: &PortalClient,
        id: &str,
    ) -> Result<Package, CkanError> {
        let number = self.held().number_of(id).map(str::to_owned);
        let path = format!("dataset/{}.jsonld", number.as_deref().unwrap_or(id));
        let document: Value = http
            .get_json(&self.address(&path)?)
            .await
            .map_err(|error| self.missing(error, "package_show", &format!("dataset `{id}`")))?;
        let dataset = record::read(&document)
            .and_then(|page| page.datasets.into_iter().next())
            .ok_or_else(|| self.not_a_record(&path))?;
        let unknown: Vec<String> = {
            let held = self.held();
            dataset
                .resources
                .iter()
                .filter(|file| held.is_table(&file.id).is_none())
                .map(|file| file.id.clone())
                .take(ASKED_AT_ONCE)
                .collect()
        };
        for file in unknown {
            self.learn(http, &file).await;
        }
        Ok(self.held().filed(dataset))
    }

    /// One file, as the record of its dataset gives it now.
    pub(crate) async fn file(&self, http: &PortalClient, id: &str) -> Result<Resource, CkanError> {
        let dataset_of = || {
            self.held()
                .file(id)
                .and_then(|file| file.package_id.clone())
        };
        let mut dataset = dataset_of();
        if dataset.is_none() {
            // Published since the list was last read, or not at all.
            self.current(http).await;
            dataset = dataset_of();
        }
        let found = match dataset {
            Some(dataset) => self.dataset(http, &dataset).await?.resources,
            None => Vec::new(),
        };
        found
            .into_iter()
            .find(|file| file.id == id)
            .ok_or_else(|| self.no_such("resource_show", &format!("file `{id}`")))
    }

    pub(crate) async fn themes(&self, http: &PortalClient) -> Vec<Group> {
        self.current(http).await;
        self.held().themes().to_vec()
    }

    pub(crate) async fn publishers(&self, http: &PortalClient) -> Vec<Organization> {
        self.current(http).await;
        self.held().publishers().to_vec()
    }

    /// Some rows of a table, in the table's own order.
    pub(crate) async fn rows(
        &self,
        http: &PortalClient,
        table: &str,
        limit: u32,
        offset: u32,
    ) -> Result<DatastoreSearchResult, CkanError> {
        let dump = self.dump(http, table, limit.min(MOST_ROWS), offset).await?;
        // The open route states no count. A page that was not filled is the last one.
        let got = u32::try_from(dump.rows()).unwrap_or(u32::MAX);
        let total =
            (got < limit && (got > 0 || offset == 0)).then(|| u64::from(offset) + u64::from(got));
        Ok(dump.into_page(table, total))
    }

    /// The rows that answer a question, with an exact count.
    pub(crate) async fn query(
        &self,
        http: &PortalClient,
        table: &str,
        query: &DatastoreQuery,
    ) -> Result<DatastoreSearchResult, CkanError> {
        let dump = self.dump(http, table, MOST_ROWS, 0).await?;
        if dump.rows() >= MOST_ROWS as usize {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "a question over a table longer than 32,000 rows",
            });
        }
        table::answer(dump.into_page(table, None), query).map_err(|message| CkanError::Api {
            portal: self.portal.clone(),
            action: "datastore_search".to_owned(),
            message,
            error_type: Some("Validation Error".to_owned()),
        })
    }

    async fn dump(
        &self,
        http: &PortalClient,
        table: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Dump, CkanError> {
        let mut url = self.address(&format!("datastore/dump/{table}"))?;
        url.query_pairs_mut()
            .append_pair("format", "json")
            .append_pair("limit", &limit.to_string())
            .append_pair("offset", &offset.to_string());
        http.get_json(&url)
            .await
            .map_err(|error| self.missing(error, "datastore_search", &format!("table `{table}`")))
    }

    /// Ask whether a file is loaded as a table. Kept only when the portal says yes or no.
    async fn learn(&self, http: &PortalClient, file: &str) {
        match self.dump(http, file, 1, 0).await {
            Ok(_) => self.held().learn_table(file, true),
            Err(CkanError::Api { .. }) => self.held().learn_table(file, false),
            Err(error) => {
                tracing::debug!(portal = %self.portal, file, %error, "whether a file is a table stays unknown");
            }
        }
    }

    fn address(&self, path: &str) -> Result<Url, CkanError> {
        self.base.join(path).map_err(|source| CkanError::UrlBuild {
            action: path.to_owned(),
            source,
        })
    }

    /// A page that is not there, in the words the Action API has for it.
    fn missing(&self, error: HttpError, action: &str, what: &str) -> CkanError {
        match error {
            HttpError::UpstreamClientError { status: 404, .. } => self.no_such(action, what),
            other => other.into(),
        }
    }

    fn no_such(&self, action: &str, what: &str) -> CkanError {
        CkanError::Api {
            portal: self.portal.clone(),
            action: action.to_owned(),
            message: format!("there is no {what}"),
            error_type: Some("Not Found Error".to_owned()),
        }
    }

    fn not_a_record(&self, path: &str) -> CkanError {
        CkanError::MissingResult {
            portal: self.portal.clone(),
            action: path.to_owned(),
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

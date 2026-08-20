//! The CKAN Action API client.

use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use crate::capabilities::{Capabilities, StatusShow};
use crate::error::CkanError;
use crate::models::{
    CkanEnvelope, DatastoreSearchResult, Group, Organization, Package, PackageSearchResult,
};

/// How to reach one CKAN portal.
///
/// The action path prefix is configurable because the family is not uniform — though the
/// original specs were wrong about *how*: every live portal in fact uses `/api/3/action/`,
/// and the documented `/apiaction/` prefix simply does not exist. Locale-prefixed variants
/// like `/fr/api/3/action/` do work, so configurability is still earned.
#[derive(Debug, Clone)]
pub struct CkanClientConfig {
    /// Scheme and host, e.g. `https://catalog.data.gov.tn`.
    pub base_url: Url,
    /// Action path prefix, e.g. `/api/3/action/`.
    pub action_path_prefix: String,
    /// Transport settings, including rate limit and timeouts.
    pub http: PortalClientConfig,
    /// Hosts this client may contact.
    pub allowlist: HostAllowlist,
}

impl CkanClientConfig {
    /// Build a config for a portal, using the standard action prefix.
    ///
    /// # Errors
    ///
    /// If `base_url` is not a valid URL.
    pub fn new(base_url: &str) -> Result<Self, CkanError> {
        let base_url = Url::parse(base_url).map_err(|source| CkanError::UrlBuild {
            action: "<base url>".to_owned(),
            source,
        })?;
        Ok(Self {
            base_url,
            action_path_prefix: "/api/3/action/".to_owned(),
            http: PortalClientConfig::default(),
            allowlist: HostAllowlist::portal_family(),
        })
    }

    /// `catalog.data.gov.tn` — CKAN 2.9.7, ~2,897 datasets. Needs the pinned intermediate.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn data_gov_tn() -> Result<Self, CkanError> {
        Self::new("https://catalog.data.gov.tn")
    }

    /// `catalog.agridata.tn` — CKAN 2.10.4, ~1,132 datasets, 62% DataStore-active.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn agridata() -> Result<Self, CkanError> {
        Self::new("https://catalog.agridata.tn")
    }

    /// `catalogue-data.transport.tn` — ~136 datasets. Note this is **not**
    /// `data.transport.tn`, which is a front-end that 404s every API path.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn transport() -> Result<Self, CkanError> {
        Self::new("https://catalogue-data.transport.tn")
    }

    /// `www.openculture.gov.tn` — CKAN 2.5.3, ~328 datasets.
    ///
    /// **Plain HTTP**: this portal resets connections on port 443, so there is no TLS to
    /// negotiate. Traffic is in the clear.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn openculture() -> Result<Self, CkanError> {
        Self::new("http://www.openculture.gov.tn")
    }
}

/// A CKAN client bound to one portal, with its capabilities detected.
#[derive(Debug, Clone)]
pub struct CkanClient {
    http: PortalClient,
    config: CkanClientConfig,
    capabilities: Capabilities,
    portal: String,
}

impl CkanClient {
    /// Connect and detect capabilities by calling `status_show`.
    ///
    /// Capability detection happens here rather than lazily so a misconfigured portal
    /// fails at startup with a clear message instead of at first tool call.
    ///
    /// # Errors
    ///
    /// If the client cannot be built or `status_show` fails.
    pub async fn connect(config: CkanClientConfig) -> Result<Self, CkanError> {
        let portal = config
            .base_url
            .host_str()
            .unwrap_or("<unknown host>")
            .to_owned();

        let http = PortalClient::for_host(&portal, config.allowlist.clone(), config.http.clone())?;

        let mut client = Self {
            http,
            config,
            capabilities: Capabilities::default(),
            portal,
        };
        let status = client.status_show().await?;
        client.capabilities = Capabilities::from_status(&status);
        Ok(client)
    }

    /// Detected capabilities. Prefer these over any version comparison.
    #[must_use]
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// The portal's host.
    #[must_use]
    pub fn portal(&self) -> &str {
        &self.portal
    }

    fn action_url(&self, action: &str, query: &[(&str, &str)]) -> Result<Url, CkanError> {
        let path = format!("{}{action}", self.config.action_path_prefix);
        let mut url = self
            .config
            .base_url
            .join(&path)
            .map_err(|source| CkanError::UrlBuild {
                action: action.to_owned(),
                source,
            })?;
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }
        Ok(url)
    }

    /// Call an Action API method and unwrap the CKAN envelope.
    async fn call<T: DeserializeOwned>(
        &self,
        action: &'static str,
        query: &[(&str, &str)],
    ) -> Result<T, CkanError> {
        let url = self.action_url(action, query)?;
        let envelope: CkanEnvelope<T> = self.http.get_json(&url).await?;

        if !envelope.success {
            let (message, error_type) = envelope.error.map_or_else(
                || ("no error detail supplied".to_owned(), None),
                |e| {
                    (
                        e.message.unwrap_or_else(|| "no message".to_owned()),
                        e.error_type,
                    )
                },
            );
            return Err(CkanError::Api {
                portal: self.portal.clone(),
                action: action.to_owned(),
                message,
                error_type,
            });
        }

        envelope.result.ok_or_else(|| CkanError::MissingResult {
            portal: self.portal.clone(),
            action: action.to_owned(),
        })
    }

    /// `status_show` — version, extensions and site metadata.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn status_show(&self) -> Result<StatusShow, CkanError> {
        self.call("status_show", &[]).await
    }

    /// `package_search` — one page of datasets.
    ///
    /// An empty result set is **not** an error, per the per-MCP specs.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn package_search(
        &self,
        query: &SearchQuery,
    ) -> Result<PackageSearchResult, CkanError> {
        let rows = query.rows.to_string();
        let start = query.start.to_string();
        let mut params: Vec<(&str, &str)> = vec![("rows", &rows), ("start", &start)];
        if let Some(q) = &query.q {
            params.push(("q", q));
        }
        for fq in &query.filters {
            params.push(("fq", fq));
        }
        if let Some(sort) = &query.sort {
            params.push(("sort", sort));
        }
        self.call("package_search", &params).await
    }

    /// `package_show` — full metadata for one dataset.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn package_show(&self, id: &str) -> Result<Package, CkanError> {
        self.call("package_show", &[("id", id)]).await
    }

    /// `resource_show` — metadata for one resource, including `datastore_active`.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn resource_show(&self, id: &str) -> Result<crate::models::Resource, CkanError> {
        self.call("resource_show", &[("id", id)]).await
    }

    /// `group_list` — theme slugs.
    ///
    /// Use this for theme navigation rather than the `national_theme` field, which is
    /// polluted with raw UUIDs and literal test data.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn group_list(&self) -> Result<Vec<String>, CkanError> {
        self.call("group_list", &[]).await
    }

    /// `group_show` — detail for one theme.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn group_show(&self, id: &str) -> Result<Group, CkanError> {
        self.call("group_show", &[("id", id)]).await
    }

    /// `organization_list` — publishing body slugs.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn organization_list(&self) -> Result<Vec<String>, CkanError> {
        self.call("organization_list", &[]).await
    }

    /// `organization_show` — detail for one publishing body.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn organization_show(&self, id: &str) -> Result<Organization, CkanError> {
        self.call("organization_show", &[("id", id)]).await
    }

    /// `datastore_search` — rows from a DataStore-backed resource.
    ///
    /// Callers should check [`crate::models::Resource::datastore_active`] first: most
    /// resources on the national catalog are files, not tables, and this call will fail
    /// for them. There is deliberately **no** `datastore_search_sql` method: arbitrary
    /// SQL from a model is an injection surface. See this crate's module documentation
    /// for why that is the reason rather than the endpoint being broken.
    ///
    /// # Errors
    ///
    /// [`CkanError::Unsupported`] if the portal has no DataStore at all, otherwise see
    /// [`CkanError`].
    pub async fn datastore_search(
        &self,
        resource_id: &str,
        limit: u32,
        offset: u32,
    ) -> Result<DatastoreSearchResult, CkanError> {
        if !self.capabilities.supports_row_queries() {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "datastore_search",
            });
        }
        let limit = limit.to_string();
        let offset = offset.to_string();
        self.call(
            "datastore_search",
            &[
                ("resource_id", resource_id),
                ("limit", &limit),
                ("offset", &offset),
            ],
        )
        .await
    }

    /// Query a DataStore resource with filters, projection and paging.
    ///
    /// The richer counterpart to [`Self::datastore_search`]. Everything CKAN's
    /// filter API can express is here; everything it cannot — comparisons,
    /// joins, aggregation — would have needed `datastore_search_sql`, which is
    /// deliberately absent from this crate. Not because it is broken: it works,
    /// as of 2026-08-17. Because arbitrary SQL from a model is an injection
    /// surface, and this crate declines to open one.
    ///
    /// # Errors
    ///
    /// [`CkanError::Unsupported`] when the portal has no DataStore at all, or
    /// [`CkanError::Api`] when it rejects the query — an unknown column name is
    /// the usual cause.
    pub async fn datastore_query(
        &self,
        resource_id: &str,
        query: &DatastoreQuery,
    ) -> Result<DatastoreSearchResult, CkanError> {
        if !self.capabilities.supports_row_queries() {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "datastore_search",
            });
        }

        let owned = query.params(resource_id);
        let params: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();

        self.call("datastore_search", &params).await
    }

    /// Fetch one page of the catalog as DCAT JSON.
    ///
    /// # This is paginated, not a bulk dump
    ///
    /// An earlier draft of this crate — and of the reconnaissance notes — claimed
    /// `/dcat.json` returned the whole catalog in a single request. **It does not.** It
    /// serves [`Self::DCAT_PAGE_SIZE`] datasets per page, so the national catalog's 2,897
    /// datasets take ~29 requests, exactly as `package_search` does. Measured: `?page=1`
    /// and `?page=2` each return 100 distinct datasets and `?page=30` returns an empty
    /// array.
    ///
    /// Its value is therefore the *representation* — standards-compliant DCAT metadata
    /// suitable for federation — not a reduction in request count. Choose it for
    /// interoperability, not for speed.
    ///
    /// Gated on the detected capability: `dcat_json_interface` is **absent on transport**.
    ///
    /// `page` is 1-based; an empty vector means you have run past the end.
    ///
    /// # Errors
    ///
    /// [`CkanError::Unsupported`] when the portal lacks the extension.
    pub async fn dcat_page(&self, page: u32) -> Result<Vec<serde_json::Value>, CkanError> {
        if !self.capabilities.supports_bulk_export() {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "dcat json interface",
            });
        }
        // `/dcat.json` rather than `/catalog.json`: the latter returns HTTP 500.
        let mut url =
            self.config
                .base_url
                .join("/dcat.json")
                .map_err(|source| CkanError::UrlBuild {
                    action: "dcat.json".to_owned(),
                    source,
                })?;
        url.query_pairs_mut()
            .append_pair("page", &page.max(1).to_string());
        Ok(self.http.get_json(&url).await?)
    }

    /// Datasets returned per page by [`Self::dcat_page`].
    pub const DCAT_PAGE_SIZE: usize = 100;
}

/// Parameters for [`CkanClient::datastore_query`].
///
/// `datastore_search` takes exact-match `filters` as a JSON object, a full-text
/// `q`, and a `fields` projection. Notably it does **not** take comparisons —
/// there is no "greater than" — and the SQL endpoint that would provide them
/// returns HTTP 500 on data.gov.tn, so exact match and full text are the whole
/// query surface. That is also the safer design: a filter API cannot be
/// injected into the way a SQL string can.
#[derive(Debug, Clone, Default)]
pub struct DatastoreQuery {
    /// Exact-match column filters.
    pub filters: BTreeMap<String, String>,
    /// Full-text search across the resource.
    pub q: Option<String>,
    /// Columns to return. Empty means all.
    pub fields: Vec<String>,
    /// Sort expression, e.g. `year desc`.
    pub sort: Option<String>,
    /// Return only distinct combinations of [`Self::fields`].
    ///
    /// Turns "what values does this column hold" from a full scan into one
    /// small request: on a 30,768-row agridata station,
    /// `fields=nom_fr,unite&distinct=true` returns 12 rows and reports `total`
    /// as 12 rather than 30,768. Meaningless without `fields`, since distinct
    /// whole rows are just the rows.
    pub distinct: bool,
    /// Page size.
    pub limit: u32,
    /// Offset.
    pub offset: u32,
}

impl DatastoreQuery {
    /// A query returning `limit` rows from the start.
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// Require a column to equal a value.
    #[must_use]
    pub fn filter(mut self, column: impl Into<String>, value: impl Into<String>) -> Self {
        self.filters.insert(column.into(), value.into());
        self
    }

    /// Restrict the columns returned.
    #[must_use]
    pub fn fields(mut self, fields: impl IntoIterator<Item = String>) -> Self {
        self.fields = fields.into_iter().collect();
        self
    }

    /// Return only distinct combinations of the projected columns.
    ///
    /// Pair it with [`Self::fields`]; on its own it does nothing useful.
    #[must_use]
    pub fn distinct(mut self) -> Self {
        self.distinct = true;
        self
    }

    /// Full-text search within the resource.
    #[must_use]
    pub fn text(mut self, q: impl Into<String>) -> Self {
        self.q = Some(q.into());
        self
    }

    /// Skip rows.
    #[must_use]
    pub fn offset(mut self, offset: u32) -> Self {
        self.offset = offset;
        self
    }

    /// Sort expression.
    #[must_use]
    pub fn sort(mut self, sort: impl Into<String>) -> Self {
        self.sort = Some(sort.into());
        self
    }

    /// The `filters` parameter as CKAN wants it: a JSON object.
    ///
    /// Serialised rather than hand-built, so a column name or value containing
    /// a quote produces valid JSON instead of a broken query.
    fn filters_json(&self) -> Option<String> {
        if self.filters.is_empty() {
            return None;
        }
        serde_json::to_string(&self.filters).ok()
    }

    /// The whole query as `datastore_search` request parameters.
    ///
    /// Separated from [`CkanClient::datastore_query`] so the assembly can be
    /// asserted without a portal. What goes on the wire is the part that is
    /// easy to get quietly wrong — a dropped `distinct` costs a 30,000-row
    /// scan and still returns a plausible answer.
    fn params(&self, resource_id: &str) -> Vec<(&'static str, String)> {
        let mut params = vec![
            ("resource_id", resource_id.to_owned()),
            ("limit", self.limit.to_string()),
            ("offset", self.offset.to_string()),
        ];
        if let Some(filters) = self.filters_json() {
            params.push(("filters", filters));
        }
        let projected = !self.fields.is_empty();
        if projected {
            params.push(("fields", self.fields.join(",")));
        }
        // Only alongside a projection: `distinct` over every column is a
        // whole-table scan wearing a cheap-sounding name.
        if self.distinct && projected {
            params.push(("distinct", "true".to_owned()));
        }
        if let Some(q) = &self.q {
            params.push(("q", q.clone()));
        }
        if let Some(sort) = &self.sort {
            params.push(("sort", sort.clone()));
        }
        params
    }
}

#[cfg(test)]
mod query_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::DatastoreQuery;

    fn find<'a>(params: &'a [(&str, String)], key: &str) -> Option<&'a str> {
        params
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_bare_query_asks_for_nothing_it_does_not_need() {
        let params = DatastoreQuery::new(10).params("r1");
        assert_eq!(find(&params, "resource_id"), Some("r1"));
        assert_eq!(find(&params, "limit"), Some("10"));
        for absent in ["filters", "fields", "distinct", "q", "sort"] {
            assert_eq!(find(&params, absent), None, "`{absent}` was sent unasked");
        }
    }

    #[test]
    fn distinct_rides_along_with_a_projection() {
        let params = DatastoreQuery::new(200)
            .fields(["nom_fr".to_owned(), "unite".to_owned()])
            .distinct()
            .params("r1");
        assert_eq!(find(&params, "fields"), Some("nom_fr,unite"));
        assert_eq!(find(&params, "distinct"), Some("true"));
    }

    #[test]
    fn distinct_without_a_projection_is_dropped_rather_than_sent() {
        // `distinct` over every column returns the rows themselves, so the
        // parameter promises a cheap query and delivers a full scan. Refusing
        // to send it is the difference between a caller's mistake costing
        // nothing and costing 30,000 rows.
        let params = DatastoreQuery::new(200).distinct().params("r1");
        assert_eq!(find(&params, "distinct"), None);
    }

    #[test]
    fn a_filter_value_containing_a_quote_stays_valid_json() {
        // Measurement names are portal-supplied: `L'humidité du sol` is real.
        let params = DatastoreQuery::new(10)
            .filter("nom_fr", "L'humidité du sol")
            .params("r1");
        let filters = find(&params, "filters").expect("filters sent");
        let parsed: serde_json::Value = serde_json::from_str(filters).expect("valid JSON");
        assert_eq!(
            parsed.get("nom_fr").and_then(serde_json::Value::as_str),
            Some("L'humidité du sol")
        );
    }
}

/// Parameters for [`CkanClient::package_search`].
#[derive(Debug, Clone)]
pub struct SearchQuery {
    /// Free-text query. Matches Arabic as well as French, since both are indexed.
    pub q: Option<String>,
    /// Solr filter queries, e.g. `organization:ministere-x` or `res_format:CSV`.
    pub filters: Vec<String>,
    /// Page size.
    pub rows: u32,
    /// Offset.
    pub start: u32,
    /// Sort expression.
    pub sort: Option<String>,
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            q: None,
            filters: Vec::new(),
            rows: 20,
            start: 0,
            sort: None,
        }
    }
}

impl SearchQuery {
    /// A free-text search.
    #[must_use]
    pub fn text(q: impl Into<String>) -> Self {
        Self {
            q: Some(q.into()),
            ..Self::default()
        }
    }

    /// Add a Solr filter query.
    #[must_use]
    pub fn filter(mut self, fq: impl Into<String>) -> Self {
        self.filters.push(fq.into());
        self
    }

    /// Set the page size.
    #[must_use]
    pub fn rows(mut self, rows: u32) -> Self {
        self.rows = rows;
        self
    }

    /// Set the offset.
    #[must_use]
    pub fn start(mut self, start: u32) -> Self {
        self.start = start;
        self
    }
}

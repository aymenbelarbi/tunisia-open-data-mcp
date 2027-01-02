//! The CKAN Action API client.

use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use crate::capabilities::{Capabilities, StatusShow};
use crate::error::CkanError;
use crate::models::{
    CkanEnvelope, DatastoreSearchResult, Group, Organization, Package, PackageSearchResult,
};
use crate::open_routes::{ListState, OpenRoutes, Reading, RecordedCatalogue};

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
    /// The one group of the catalogue this client reads, or `None` for all of it.
    pub scope: Option<CatalogueScope>,
    /// The portal answers row queries to account holders only, so this client offers none.
    ///
    /// Such a portal still lists the DataStore among its extensions and still marks files as
    /// loaded into it. Both are taken back here, so no answer sends a caller to a query that
    /// would be refused.
    pub rows_need_account: bool,
    /// Whether the portal is read by its Action API or by the pages its robots file leaves open.
    pub reading: Reading,
}

/// The one CKAN group a client reads on a portal that holds more than it may show.
///
/// The limit is in the client and not in a tool: every search carries the group, and a
/// dataset or a file outside it is refused, whatever the caller asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueScope {
    group: String,
}

impl CatalogueScope {
    /// Limit a client to the datasets of one group.
    ///
    /// # Errors
    ///
    /// [`CkanError::InvalidArgument`] when `slug` is not a CKAN name.
    pub fn group(slug: &str) -> Result<Self, CkanError> {
        checked_id(tn_mcp_security::validate::ckan_name(slug))?;
        Ok(Self {
            group: slug.to_owned(),
        })
    }

    /// The group's slug.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.group
    }

    fn holds(&self, package: &Package) -> bool {
        package.groups.iter().any(|g| g.name == self.group)
    }
}

/// How many datasets a client limited to a group remembers as checked.
const CHECKED_DATASETS: usize = 1_000;

/// The capability named when `distinct` is asked over a column whose name holds a comma.
/// One line: it once carried a run of about thirty literal spaces (#255).
pub(crate) const DISTINCT_OVER_COMMA_COLUMN: &str = "`distinct` over a column whose name contains a comma: CKAN cannot be asked to project it, and doing it here would be distinct over one page rather than the table";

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
            scope: None,
            rows_need_account: false,
            reading: Reading::Interface,
        })
    }

    /// `catalog.data.gov.tn` — CKAN 2.9.7, 2,953 datasets on 2026-12-21. Needs the pinned
    /// intermediate.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn data_gov_tn() -> Result<Self, CkanError> {
        Self::new("https://catalog.data.gov.tn")
    }

    /// `catalog.agridata.tn` — CKAN 2.10.4, 1,167 datasets on 2026-12-21, 62%
    /// DataStore-active in 2026-08.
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

    /// `www.openculture.gov.tn` — CKAN 2.11.7 (2.5.3 until it was upgraded, between 2026-08
    /// and 2026-12-11), 328 datasets.
    ///
    /// **Plain HTTP**: this portal resets connections on port 443, so there is no TLS to
    /// negotiate. Traffic is in the clear.
    ///
    /// Its robots file closes `/api/`, so it is read by its open pages ([`Reading`]).
    ///
    /// # Errors
    /// As [`Self::new`], and [`CkanError::Recorded`] when the recorded list is damaged.
    pub fn openculture() -> Result<Self, CkanError> {
        let mut config = Self::new("http://www.openculture.gov.tn")?;
        config.reading = Reading::OpenRoutes(Arc::new(RecordedCatalogue::openculture()?));
        Ok(config)
    }
}

/// When a client probes its portal again to learn whether its capabilities changed.
///
/// A client that stays up through a portal upgrade would otherwise keep the list it
/// detected at connect: refusing row queries after DataStore is enabled, or attempting
/// them after it is removed (#281). Both rules cost one `status_show` request, which the
/// client's own rate limit paces like any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityRefresh {
    /// A call that depends on a capability probes first when the last probe is at least
    /// this old.
    pub max_age: Duration,
    /// A call refused for lack of a capability, or rejected by the portal's DataStore,
    /// probes when the last probe is at least this old: a portal that changed is learned
    /// from the first refusal, and a portal that did not change is asked at most this
    /// often however many calls are refused.
    pub min_gap: Duration,
}

impl Default for CapabilityRefresh {
    /// One hour and five minutes. The five minutes is the portal registry's own re-check
    /// interval for a portal that did not answer; the hour keeps a busy server to one
    /// extra request an hour per portal.
    fn default() -> Self {
        Self {
            max_age: Duration::from_secs(60 * 60),
            min_gap: Duration::from_secs(5 * 60),
        }
    }
}

/// Told when a refresh found a different capability list: the list before, then after.
pub type CapabilityObserver = Arc<dyn Fn(&Capabilities, &Capabilities) + Send + Sync>;

/// The capabilities a client acts on, replaceable as a whole.
///
/// A reader takes the current `Arc` and uses it for the whole decision, so a call sees the
/// old list or the new one and never a mix. A probe runs without holding the lock, and only
/// one runs at a time: a call that finds one running goes on with the current list.
struct CapabilityCell {
    current: RwLock<Arc<Capabilities>>,
    probed_at: Mutex<Instant>,
    probing: AtomicBool,
    last_failure: Mutex<Option<String>>,
    policy: CapabilityRefresh,
    observer: Option<CapabilityObserver>,
}

impl CapabilityCell {
    fn new(
        capabilities: Capabilities,
        policy: CapabilityRefresh,
        observer: Option<CapabilityObserver>,
    ) -> Arc<Self> {
        Arc::new(Self {
            current: RwLock::new(Arc::new(capabilities)),
            probed_at: Mutex::new(Instant::now()),
            probing: AtomicBool::new(false),
            last_failure: Mutex::new(None),
            policy,
            observer,
        })
    }

    fn get(&self) -> Arc<Capabilities> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn age(&self) -> Duration {
        self.probed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .elapsed()
    }
}

/// Holds the single probe slot of a [`CapabilityCell`] and frees it when dropped.
struct ProbeSlot<'a>(&'a AtomicBool);

impl Drop for ProbeSlot<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl std::fmt::Debug for CapabilityCell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CapabilityCell")
            .field("current", &self.get())
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

/// A CKAN client bound to one portal, with its capabilities detected.
///
/// Clones share one capability list, so a refresh through any of them is seen by all.
#[derive(Debug, Clone)]
pub struct CkanClient {
    http: PortalClient,
    config: CkanClientConfig,
    capabilities: Arc<CapabilityCell>,
    portal: String,
    /// Datasets already seen inside the scope, so a file's dataset is asked once.
    checked: Arc<Mutex<BTreeSet<String>>>,
    /// The portal's open pages, on a client that reads those instead of the Action API.
    open: Option<OpenRoutes>,
}

impl CkanClient {
    /// Connect and detect capabilities by calling `status_show`.
    ///
    /// Capability detection happens here rather than lazily so a misconfigured portal
    /// fails here, with a clear message, rather than at a tool call. A server does this
    /// in the background — `tn-ckan-server`'s portal registry — so a failure is
    /// reported by `list_portals` and the portal is checked again later; it does not
    /// stop the server starting.
    ///
    /// # Errors
    ///
    /// If the client cannot be built or `status_show` fails.
    pub async fn connect(config: CkanClientConfig) -> Result<Self, CkanError> {
        let mut client = Self::with_known_capabilities(config, Capabilities::default())?;
        let status = client.status_show().await?;
        client.capabilities = CapabilityCell::new(
            offered(&client.config, Capabilities::from_status(&status)),
            CapabilityRefresh::default(),
            None,
        );
        Ok(client)
    }

    /// Build a client for a portal whose capabilities are already known, without
    /// calling it.
    ///
    /// [`Self::connect`] is what a server wants: it asks the portal. This is for a
    /// caller that has the answer already, and for tests, which need a client to
    /// hand around and no network to build it from. Nothing is sent until a method
    /// is called.
    ///
    /// # Errors
    ///
    /// If the underlying HTTP client cannot be built.
    pub fn with_known_capabilities(
        config: CkanClientConfig,
        capabilities: Capabilities,
    ) -> Result<Self, CkanError> {
        let portal = config
            .base_url
            .host_str()
            .unwrap_or("<unknown host>")
            .to_owned();

        let http = PortalClient::for_host(&portal, config.allowlist.clone(), config.http.clone())?;

        Ok(Self::over(http, config, capabilities))
    }

    /// Build a client over an HTTP client the caller configured itself.
    ///
    /// [`Self::with_known_capabilities`] derives the transport from the portal's host,
    /// which is what every server wants. This is for the callers that must not have
    /// that: tests that serve a portal from a local socket in plain HTTP, and a
    /// measurement harness whose rate is deliberately not the host's.
    #[must_use]
    pub fn over(http: PortalClient, config: CkanClientConfig, capabilities: Capabilities) -> Self {
        let portal = config
            .base_url
            .host_str()
            .unwrap_or("<unknown host>")
            .to_owned();
        let capabilities = offered(&config, capabilities);
        let open = match &config.reading {
            Reading::Interface => None,
            Reading::OpenRoutes(recorded) => {
                Some(OpenRoutes::new(&config.base_url, &portal, recorded))
            }
        };
        Self {
            http,
            config,
            capabilities: CapabilityCell::new(capabilities, CapabilityRefresh::default(), None),
            portal,
            checked: Arc::default(),
            open,
        }
    }

    /// This client as it answers while its portal is silent: a search, the themes and the
    /// publishers from the list it holds, asking the portal for nothing, and every one of them
    /// said to be stale. `None` for a client that holds no list.
    #[must_use]
    pub fn without_asking(&self) -> Option<Self> {
        let open = Some(self.open.as_ref()?.without_asking());
        Some(Self {
            open,
            ..self.clone()
        })
    }

    /// How old the list of datasets is that searches, themes and publishers are answered from,
    /// on a client that holds one. `None` when each of those asks the portal.
    #[must_use]
    pub fn list_state(&self) -> Option<ListState> {
        self.open.as_ref().map(OpenRoutes::state)
    }

    /// Detected capabilities, as of the last probe. Prefer these over any version
    /// comparison.
    ///
    /// The list is replaced as a whole when a refresh finds a change, so keep the value
    /// returned for one decision rather than asking again halfway through it.
    #[must_use]
    pub fn capabilities(&self) -> Arc<Capabilities> {
        self.capabilities.get()
    }

    /// Replace the refresh rule. Call before the client is cloned: clones made earlier keep
    /// the list and the rule they had.
    #[must_use]
    pub fn with_capability_refresh(mut self, policy: CapabilityRefresh) -> Self {
        self.capabilities = CapabilityCell::new(
            (*self.capabilities.get()).clone(),
            policy,
            self.capabilities.observer.clone(),
        );
        self
    }

    /// Have `observer` told whenever a refresh finds a different list (the lists before and
    /// after). Call before the client is cloned.
    #[must_use]
    pub fn with_capability_observer(mut self, observer: CapabilityObserver) -> Self {
        self.capabilities = CapabilityCell::new(
            (*self.capabilities.get()).clone(),
            self.capabilities.policy,
            Some(observer),
        );
        self
    }

    /// Ask the portal for `status_show` again and replace the capability list when it
    /// differs. Returns whether the list changed.
    ///
    /// A failed probe keeps the list in place and records why ([`Self::refresh_failure`]),
    /// so a portal that is briefly down does not erase what the client knows. Calls go on
    /// meanwhile: only the list is swapped, and it is swapped at once.
    ///
    /// # Errors
    ///
    /// See [`CkanError`]; the previous list stays in place.
    pub async fn refresh_capabilities(&self) -> Result<bool, CkanError> {
        let probed = self.status_show().await;
        let cell = &self.capabilities;
        // Whether it answered or not, it was asked: a portal that is down is not asked again
        // by the next refused call.
        *cell
            .probed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Instant::now();
        let status = match probed {
            Ok(status) => status,
            Err(e) => {
                tracing::warn!(
                    portal = %self.portal,
                    error = %e,
                    "capability refresh failed; keeping the previous capabilities"
                );
                *cell
                    .last_failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some(e.to_string());
                return Err(e);
            }
        };
        *cell
            .last_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        let fresh = offered(&self.config, Capabilities::from_status(&status));
        let previous = cell.get();
        if *previous == fresh {
            return Ok(false);
        }
        tracing::warn!(
            portal = %self.portal,
            datastore_before = previous.datastore,
            datastore_after = fresh.datastore,
            bulk_export_before = previous.supports_bulk_export(),
            bulk_export_after = fresh.supports_bulk_export(),
            "portal capabilities changed while the server was running"
        );
        let fresh = Arc::new(fresh);
        *cell.current.write().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&fresh);
        if let Some(observer) = &cell.observer {
            observer(&previous, &fresh);
        }
        Ok(true)
    }

    /// Why the last capability refresh failed, if it did and none has succeeded since.
    #[must_use]
    pub fn refresh_failure(&self) -> Option<String> {
        self.capabilities
            .last_failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Whether `supported` holds for the portal's capabilities, probing first when the
    /// refresh rule says the list may be out of date: it is older than `max_age`, or it
    /// says no and is older than `min_gap`.
    async fn capable(&self, supported: impl Fn(&Capabilities) -> bool) -> bool {
        let cell = &self.capabilities;
        let ok = supported(&cell.get());
        let age = cell.age();
        if age >= cell.policy.max_age || (!ok && age >= cell.policy.min_gap) {
            self.probe_if_idle().await;
            return supported(&cell.get());
        }
        ok
    }

    /// Probe unless another call is already probing. The failure is recorded by the probe.
    async fn probe_if_idle(&self) {
        if self.capabilities.probing.swap(true, Ordering::AcqRel) {
            return;
        }
        // Cleared on drop, so a caller that gives up mid-probe (a timeout, a cancelled
        // request) does not leave every later call believing a probe is running.
        let _idle = ProbeSlot(&self.capabilities.probing);
        let _ = self.refresh_capabilities().await;
    }

    /// A DataStore call the portal rejected may be the sign of a removed DataStore: look
    /// again, at most once per `min_gap`.
    async fn probe_after_rejection<T>(&self, outcome: &Result<T, CkanError>) {
        if matches!(outcome, Err(CkanError::Api { .. }))
            && self.capabilities.age() >= self.capabilities.policy.min_gap
        {
            self.probe_if_idle().await;
        }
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
        // The last gate before the network: a portal that closes its Action API to programs
        // gets no such request, whatever is written above this line later.
        if self.open.is_some() {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "its Action API, which its robots file closes to programs",
            });
        }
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
        if let Some(open) = &self.open {
            return open.status(&self.http).await;
        }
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
        query.check()?;
        let mut limited = query.clone();
        if let Some(scope) = &self.config.scope {
            // First, so that it stands whatever the caller's own clauses say: clauses are
            // joined with AND, each in its own parentheses.
            let clause = FilterClause::new(format!("groups:\"{}\"", scope.group))?;
            limited.filters.insert(0, clause);
        }
        let mut page: PackageSearchResult = if let Some(open) = &self.open {
            open.search(&self.http, &limited, (MAX_PAGE_ROWS, MAX_OFFSET))
                .await?
        } else {
            let owned = limited.params();
            let params: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.call("package_search", &params).await?
        };
        for package in &mut page.results {
            self.close_rows(&mut package.resources);
        }
        Ok(page)
    }

    /// The distinct values of an indexed `field` among the datasets this client reads, sorted.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn distinct_values(&self, field: &str) -> Result<Vec<String>, CkanError> {
        let query = SearchQuery::default().rows(0).faceting(field, 1_000);
        let mut values = self.package_search(&query).await?.facet_values(field);
        values.sort_unstable();
        Ok(values)
    }

    /// Take back the mark that a file can be queried, on a portal that answers such queries
    /// to account holders only.
    fn close_rows(&self, resources: &mut [crate::models::Resource]) {
        if self.config.rows_need_account {
            for resource in resources {
                resource.datastore_active = false;
            }
        }
    }

    /// The refusal for something the portal holds outside the group this client reads.
    fn out_of_scope(&self, what: &str, scope: &CatalogueScope) -> CkanError {
        CkanError::OutOfScope {
            portal: self.portal.clone(),
            what: what.to_owned(),
            group: scope.group.clone(),
        }
    }

    /// `package_show` — full metadata for one dataset, by name or UUID.
    ///
    /// The id is checked before any request, so it cannot reshape the path or the query.
    ///
    /// # Errors
    /// [`CkanError::InvalidArgument`] for an id that is neither a CKAN name nor a UUID,
    /// [`CkanError::OutOfScope`] for a dataset outside the group this client is limited to;
    /// otherwise see [`CkanError`].
    pub async fn package_show(&self, id: &str) -> Result<Package, CkanError> {
        checked_id(tn_mcp_security::validate::ckan_name_or_uuid(id))?;
        let mut package: Package = match &self.open {
            Some(open) => open.dataset(&self.http, id).await?,
            None => self.call("package_show", &[("id", id)]).await?,
        };
        if let Some(scope) = &self.config.scope {
            if !scope.holds(&package) {
                return Err(self.out_of_scope(id, scope));
            }
            let mut checked = self.checked.lock().unwrap_or_else(PoisonError::into_inner);
            if checked.len() >= CHECKED_DATASETS {
                checked.clear();
            }
            checked.insert(package.id.clone());
        }
        self.close_rows(&mut package.resources);
        Ok(package)
    }

    /// `resource_show` — metadata for one resource, including `datastore_active`.
    ///
    /// The id must be a resource UUID and is checked before any request.
    ///
    /// # Errors
    /// [`CkanError::InvalidArgument`] for an id that is not a UUID,
    /// [`CkanError::OutOfScope`] for a file of a dataset outside the group this client is
    /// limited to; otherwise see [`CkanError`].
    pub async fn resource_show(&self, id: &str) -> Result<crate::models::Resource, CkanError> {
        checked_id(tn_mcp_security::validate::ckan_uuid(id))?;
        let mut resource: crate::models::Resource = match &self.open {
            Some(open) => open.file(&self.http, id).await?,
            None => self.call("resource_show", &[("id", id)]).await?,
        };
        if let Some(scope) = &self.config.scope {
            // A file's record names its dataset and not its groups.
            let Some(dataset) = resource.package_id.as_deref() else {
                return Err(self.out_of_scope(id, scope));
            };
            let known = self
                .checked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains(dataset);
            if !known {
                self.package_show(dataset).await?;
            }
        }
        self.close_rows(std::slice::from_mut(&mut resource));
        Ok(resource)
    }

    /// `group_list` — theme slugs.
    ///
    /// Use this for theme navigation rather than the `national_theme` field, which is
    /// polluted with raw UUIDs and literal test data.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn group_list(&self) -> Result<Vec<String>, CkanError> {
        if let Some(scope) = &self.config.scope {
            return Ok(vec![scope.group.clone()]);
        }
        if let Some(open) = &self.open {
            let themes = open.themes(&self.http).await;
            return Ok(themes.into_iter().map(|theme| theme.name).collect());
        }
        self.call("group_list", &[]).await
    }

    /// `group_show` — detail for one theme.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn group_show(&self, id: &str) -> Result<Group, CkanError> {
        self.call("group_show", &[("id", id)]).await
    }

    /// `organization_list` — publishing body slugs; on a client limited to a group, those
    /// with a dataset in it.
    ///
    /// # Errors
    /// See [`CkanError`].
    pub async fn organization_list(&self) -> Result<Vec<String>, CkanError> {
        if self.config.scope.is_some() {
            return self.distinct_values("organization").await;
        }
        if let Some(open) = &self.open {
            let publishers = open.publishers(&self.http).await;
            return Ok(publishers.into_iter().map(|body| body.name).collect());
        }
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
        if !self.capable(Capabilities::supports_row_queries).await {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "datastore_search",
            });
        }
        let limit = limit.min(MAX_PAGE_ROWS);
        let offset = offset.min(MAX_OFFSET);
        if let Some(open) = &self.open {
            return open.rows(&self.http, resource_id, limit, offset).await;
        }
        let (limit, offset) = (limit.to_string(), offset.to_string());
        let outcome = self
            .call(
                "datastore_search",
                &[
                    ("resource_id", resource_id),
                    ("limit", &limit),
                    ("offset", &offset),
                ],
            )
            .await;
        self.probe_after_rejection(&outcome).await;
        outcome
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
        if !self.capable(Capabilities::supports_row_queries).await {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: "datastore_search",
            });
        }

        if let Some(open) = &self.open {
            let mut bounded = query.clone();
            bounded.limit = bounded.limit.min(MAX_PAGE_ROWS);
            bounded.offset = bounded.offset.min(MAX_OFFSET);
            return open.query(&self.http, resource_id, &bounded).await;
        }

        // # A column name containing a comma cannot go in `fields`
        //
        // CKAN's `fields` is a comma-delimited string with **no escape**, so it re-splits
        // whatever it is given. Measured live 2026-08-20 on openculture resource
        // `815055b3-d334-467e-b51d-c08f0d4a905c`, whose columns really are
        // `["_id", "gov_name_f", "gov_id", "musees,sites et monuments", "Visites"]`:
        //
        // ```text
        // fields=gov_name_f,musees,sites et monuments
        //   -> HTTP 409  {"fields": ["invalid value \"sites et monuments\""]}
        // ```
        //
        // The whole query fails, and the model is told a column it never named is
        // invalid — advice it cannot act on, about a name it did not write. Three of the
        // 6,529 column ids recorded in `fixtures/ckan/*_schemas.json` contain a comma,
        // across two portals; `models.rs` already says of these ids *"Do not reconstruct
        // or normalise these"*, and `filters_json` protects the **filter** path by
        // serialising to JSON. The projection path was left on a delimiter join.
        //
        // So the projection is done here instead: the portal is asked for whole rows and
        // the columns are selected locally. The caller gets exactly the columns it named,
        // which is what it asked for; the only thing that changed is where the selecting
        // happened, and that is not a property of the answer.
        if query.fields.iter().any(|f| f.contains(',')) {
            return self.locally_projected(resource_id, query).await;
        }

        let owned = query.params(resource_id);
        let params: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();

        let outcome = self.call("datastore_search", &params).await;
        self.probe_after_rejection(&outcome).await;
        outcome
    }

    /// `datastore_search` for a projection CKAN's `fields` parameter cannot express.
    ///
    /// See [`Self::datastore_query`]. `distinct` is refused rather than emulated: CKAN
    /// applies it across the whole table and this sees one page, so a local version would
    /// answer a narrower question under the same name — and `distinct`'s own
    /// documentation is about the count it makes `total` report.
    async fn locally_projected(
        &self,
        resource_id: &str,
        query: &DatastoreQuery,
    ) -> Result<DatastoreSearchResult, CkanError> {
        let offending: Vec<&str> = query
            .fields
            .iter()
            .filter(|f| f.contains(','))
            .map(String::as_str)
            .collect();

        if query.distinct {
            return Err(CkanError::Unsupported {
                portal: self.portal.clone(),
                capability: DISTINCT_OVER_COMMA_COLUMN,
            });
        }

        let mut whole_rows = query.clone();
        whole_rows.fields.clear();
        let owned = whole_rows.params(resource_id);
        let params: Vec<(&str, &str)> = owned.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let mut page: DatastoreSearchResult = self.call("datastore_search", &params).await?;

        // A name the resource does not have is the caller's error, and saying so here is
        // the same answer CKAN would have given for a name it could express.
        let held: std::collections::BTreeSet<&str> =
            page.fields.iter().map(|f| f.id.as_str()).collect();
        if let Some(missing) = query.fields.iter().find(|f| !held.contains(f.as_str())) {
            // Reported as CKAN reports it, down to the `error_type`, so a caller cannot
            // tell a locally-projected refusal from a portal-side one. That is the whole
            // requirement here: this path exists because CKAN *cannot be asked*, not
            // because it is being bypassed.
            return Err(CkanError::Api {
                portal: self.portal.clone(),
                action: "datastore_search".to_owned(),
                message: format!(
                    "invalid value \"{missing}\"; this resource has: {}",
                    page.fields
                        .iter()
                        .map(|f| f.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                error_type: Some("Validation Error".to_owned()),
            });
        }

        let wanted: std::collections::BTreeSet<&str> =
            query.fields.iter().map(String::as_str).collect();
        page.fields.retain(|f| wanted.contains(f.id.as_str()));
        for record in &mut page.records {
            record.retain(|key, _| wanted.contains(key.as_str()));
        }

        tracing::debug!(
            resource = %resource_id,
            columns = ?offending,
            "projected locally: CKAN's `fields` cannot express these column names"
        );
        Ok(page)
    }

    /// Fetch one page of the catalog as DCAT JSON.
    ///
    /// # This is paginated, not a bulk dump
    ///
    /// An earlier draft of this crate — and of the reconnaissance notes — claimed
    /// `/dcat.json` returned the whole catalog in a single request. **It does not.** It
    /// serves [`Self::DCAT_PAGE_SIZE`] datasets per page, so the national catalog's 2,897
    /// datasets took ~29 requests, exactly as `package_search` does. Measured on
    /// 2026-08-17: `?page=1` and `?page=2` each returned 100 distinct datasets and
    /// `?page=30` an empty array. At 2,953 (2026-12-21) that is 30 pages.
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
        if !self.capable(Capabilities::supports_bulk_export).await {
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
/// there is no "greater than". The SQL endpoint would provide them, and this
/// crate refuses to call it: a SQL string composed by a model is an injection
/// surface, and a filter API cannot be injected into the way a SQL string can.
/// Exact match and full text are therefore the whole query surface. The crate
/// documentation (`datastore_search_sql` is deliberately absent) records why
/// the refusal does not depend on what the portal answers.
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
            ("limit", self.limit.min(MAX_PAGE_ROWS).to_string()),
            ("offset", self.offset.min(MAX_OFFSET).to_string()),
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

/// The capabilities a client with this configuration offers, from those the portal has.
///
/// An export is of the whole catalogue, so a client limited to a group has none.
fn offered(config: &CkanClientConfig, mut capabilities: Capabilities) -> Capabilities {
    capabilities.datastore &= !config.rows_need_account;
    capabilities.dcat_bulk &= config.scope.is_none();
    capabilities
}

/// Turn a validator's refusal into the client's own error.
fn checked_id(checked: Result<&str, tn_mcp_security::SecurityError>) -> Result<(), CkanError> {
    checked.map(|_| ()).map_err(|e| CkanError::InvalidArgument {
        what: e.to_string(),
    })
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
    fn paging_values_are_clamped_to_the_documented_maxima() {
        let params = DatastoreQuery::new(u32::MAX).offset(u32::MAX).params("r1");
        assert_eq!(find(&params, "limit"), Some("5000"));
        assert_eq!(find(&params, "offset"), Some("1000000"));
        // Values inside the maxima pass through untouched.
        let params = DatastoreQuery::new(500).offset(31_000).params("r1");
        assert_eq!(find(&params, "limit"), Some("500"));
        assert_eq!(find(&params, "offset"), Some("31000"));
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

/// The most rows one request asks a portal for, whatever the caller passed (#213).
///
/// Applied to `rows`, `limit` and `facet.limit` where the request is built, so a new caller
/// of this client cannot ask a portal for an unbounded page. The largest page any tool in
/// this repository asks for is 2,000 rows (a climate station); a CKAN portal's own ceiling
/// is 1,000 for `package_search` and 32,000 for `datastore_search`, so a request above the
/// first is the portal's to trim.
pub const MAX_PAGE_ROWS: u32 = 5_000;

/// The furthest `start` or `offset` one request asks for, whatever the caller passed.
///
/// The largest resource seen on these portals has about 31,000 rows; the cap is thirty
/// times that, so it never refuses a real page and still bounds a request.
pub const MAX_OFFSET: u32 = 1_000_000;

/// One Solr filter clause for [`SearchQuery::filter`]: `groups:"agriculture"`,
/// `spatial_geoName:[* TO *]`.
///
/// The only way a filter reaches `fq`. The constructor refuses a clause whose quotes,
/// parentheses, brackets or braces do not balance, because clauses are joined as
/// `(a) AND (b)` and one that closes a parenthesis it never opened — `x:y) OR (z:w` —
/// would widen or break the whole query (#214). A backslash escapes the next character, and
/// what is inside a quoted phrase is not counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterClause(String);

impl FilterClause {
    /// Validate and wrap a clause.
    ///
    /// # Errors
    ///
    /// [`CkanError::InvalidArgument`] for an empty clause, a control character, an unclosed
    /// or stray quote, or a bracket without its partner.
    pub fn new(clause: impl Into<String>) -> Result<Self, CkanError> {
        let clause = clause.into();
        let refuse = |why: &str| {
            Err(CkanError::InvalidArgument {
                what: format!("the search filter {clause:?} is refused: {why}"),
            })
        };
        if clause.trim().is_empty() {
            return refuse("it is empty");
        }
        if clause.chars().any(char::is_control) {
            return refuse("it holds a control character");
        }
        let mut open: Vec<char> = Vec::new();
        let mut quoted = false;
        let mut chars = clause.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => quoted = !quoted,
                _ if quoted => {}
                '(' | '[' | '{' => open.push(c),
                ')' | ']' | '}' => {
                    let want = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    if open.pop() != Some(want) {
                        return refuse(&format!("`{c}` closes something that was not opened"));
                    }
                }
                _ => {}
            }
        }
        if quoted {
            return refuse("a quotation mark is never closed");
        }
        if !open.is_empty() {
            return refuse("a parenthesis or bracket is never closed");
        }
        Ok(Self(clause))
    }

    /// The clause as validated.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Parameters for [`CkanClient::package_search`].
#[derive(Debug, Clone)]
pub struct SearchQuery {
    /// Free-text query. Matches Arabic as well as French, since both are indexed.
    ///
    /// Sent as given, so it is **Solr query syntax**: `AND`, `OR`, `-term`, `field:value`
    /// and quotation marks mean what they mean to Solr (#214: whether a plain-text mode
    /// should escape them is not decided; the named constructor is [`SearchQuery::solr_text`]).
    pub q: Option<String>,
    /// Solr filter queries, e.g. `organization:ministere-x` or `res_format:CSV`, each
    /// validated by [`FilterClause::new`].
    pub filters: Vec<FilterClause>,
    /// The first filter [`FilterClause::new`] refused, held until [`CkanClient::package_search`]
    /// is called, which then fails without making a request.
    #[doc(hidden)]
    pub rejected: Option<String>,
    /// Page size.
    pub rows: u32,
    /// Offset.
    pub start: u32,
    /// Sort expression.
    pub sort: Option<String>,
    /// Facet fields to count, with the cap on how many values of each to return.
    ///
    /// Empty by default: facets cost the portal work and most searches do not read them.
    pub facets: (Vec<String>, u32),
}

impl Default for SearchQuery {
    fn default() -> Self {
        Self {
            q: None,
            filters: Vec::new(),
            rejected: None,
            rows: 20,
            start: 0,
            facets: (Vec::new(), 0),
            sort: None,
        }
    }
}

impl SearchQuery {
    /// A free-text search whose text is passed to Solr as query syntax (see [`Self::q`]).
    #[must_use]
    pub fn solr_text(q: impl Into<String>) -> Self {
        Self {
            q: Some(q.into()),
            ..Self::default()
        }
    }

    /// A free-text search; the same as [`Self::solr_text`], kept for existing callers.
    #[must_use]
    pub fn text(q: impl Into<String>) -> Self {
        Self::solr_text(q)
    }

    /// Add a Solr filter query, validated by [`FilterClause::new`].
    ///
    /// A clause that fails validation is not added; [`CkanClient::package_search`] then
    /// returns the error without making a request, so the builder stays chainable.
    #[must_use]
    pub fn filter(mut self, fq: impl Into<String>) -> Self {
        match FilterClause::new(fq) {
            Ok(clause) => self.filters.push(clause),
            Err(error) => {
                if self.rejected.is_none() {
                    self.rejected = Some(error.to_string());
                }
            }
        }
        self
    }

    /// The reason this query cannot be sent, if a filter was refused.
    ///
    /// # Errors
    ///
    /// The [`CkanError::InvalidArgument`] of the first refused filter.
    pub fn check(&self) -> Result<(), CkanError> {
        match &self.rejected {
            Some(what) => Err(CkanError::InvalidArgument { what: what.clone() }),
            None => Ok(()),
        }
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

    /// Ask the portal to count the distinct values of a field.
    ///
    /// The point is not statistics. It is that several CKAN fields are **case-sensitive
    /// string fields whose contents are chosen by whoever uploaded the resource**, so the
    /// only way to filter on one correctly is to ask the portal how it spells them. See
    /// `res_format` in `tn-ckan-server`'s `catalog.rs`.
    #[must_use]
    pub fn faceting(mut self, field: impl Into<String>, limit: u32) -> Self {
        self.facets.0.push(field.into());
        self.facets.1 = self.facets.1.max(limit);
        self
    }

    /// The query as CKAN wants it on the wire.
    ///
    /// # `fq` is **one** parameter, whatever the filter count
    ///
    /// Sending `fq` twice looks like the obvious way to express two filters, and Solr
    /// itself would accept it — but CKAN's action API is in between, and it does not
    /// forward the parameters, it interpolates them. Two `fq` values arrive as a Python
    /// list and go into the Solr query as a list *literal*:
    ///
    /// ```text
    /// +capacity:public ["organization:\"sonede\"", "res_format:\"PDF\""] -dataset_type:harvest
    /// ```
    ///
    /// Solr reads `[… ]` as a range query, fails to parse it, and answers `400`. CKAN
    /// turns that into `HTTP 409` with `"__type": "Search Error"`. **Measured against
    /// `catalog.agridata.tn` and `catalogue-data.transport.tn` on 2026-08-20** — both
    /// refuse, so every `search_datasets` call carrying two or more filters was failing
    /// outright, not returning a wider result set.
    ///
    /// Joined with an explicit ` AND ` and each clause parenthesised, rather than the
    /// bare space CKAN's own web UI emits. A space means AND only while Solr's `q.op` is
    /// `AND`; on a portal configured the other way the same string becomes an OR and the
    /// answer is silently too wide, which is worse than the error this replaces. Verified
    /// on both portals: `(res_format:"CSV") AND (res_format:"JSON")` returns 0 where
    /// either alone returns 116 and 20.
    #[must_use]
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut params: Vec<(&'static str, String)> = vec![
            ("rows", self.rows.min(MAX_PAGE_ROWS).to_string()),
            ("start", self.start.min(MAX_OFFSET).to_string()),
        ];
        if let Some(q) = &self.q {
            params.push(("q", q.clone()));
        }
        if let Some(fq) = self.fq() {
            params.push(("fq", fq));
        }
        if let Some(sort) = &self.sort {
            params.push(("sort", sort.clone()));
        }
        if !self.facets.0.is_empty() {
            // A JSON array, which is how CKAN's action API takes a repeated field —
            // and the reason `fq` cannot be sent the same way is that `fq` is not
            // declared as a list, so CKAN interpolates it. See `fq` above.
            // Serialised, not formatted: a field name holding a quotation mark is still one
            // JSON string (#214).
            let fields = serde_json::to_string(&self.facets.0).unwrap_or_else(|_| "[]".to_owned());
            params.push(("facet", "true".to_owned()));
            params.push(("facet.field", fields));
            params.push(("facet.limit", self.facets.1.min(MAX_PAGE_ROWS).to_string()));
        }
        params
    }

    /// The `filters` list as the single `fq` string CKAN can actually pass to Solr.
    fn fq(&self) -> Option<String> {
        match self.filters.len() {
            0 => None,
            // One filter needs no parentheses and no operator, and leaving it verbatim
            // keeps the common case identical to what every recorded fixture was captured
            // against.
            1 => self.filters.first().map(|f| f.as_str().to_owned()),
            _ => Some(
                self.filters
                    .iter()
                    .map(|f| format!("({})", f.as_str()))
                    .collect::<Vec<_>>()
                    .join(" AND "),
            ),
        }
    }
}

#[cfg(test)]
mod search_query_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{FilterClause, SearchQuery};

    fn fq_of(query: &SearchQuery) -> Option<String> {
        query
            .params()
            .into_iter()
            .find(|(k, _)| *k == "fq")
            .map(|(_, v)| v)
    }

    #[test]
    fn two_filters_go_out_as_one_fq_parameter() {
        // Two `fq` parameters are not a wider query, they are a `409` — CKAN
        // interpolates the list into Solr, Solr reads `[…]` as a range and refuses.
        // Measured on agridata and transport, 2026-08-20.
        let query = SearchQuery::default()
            .filter("groups:\"agriculture\"")
            .filter("res_format:\"CSV\"");

        let sent: Vec<&str> = query
            .params()
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| *k == "fq")
            .collect();
        assert_eq!(sent.len(), 1, "`fq` must be sent once, not once per filter");
        assert_eq!(
            fq_of(&query).as_deref(),
            Some("(groups:\"agriculture\") AND (res_format:\"CSV\")")
        );
    }

    #[test]
    fn one_filter_is_sent_exactly_as_given() {
        // Unparenthesised, so the overwhelmingly common single-filter call produces
        // byte-for-byte what every recorded fixture was captured against.
        let query = SearchQuery::default().filter("organization:\"sonede\"");
        assert_eq!(fq_of(&query).as_deref(), Some("organization:\"sonede\""));
    }

    #[test]
    fn search_paging_values_are_clamped_to_the_documented_maxima() {
        let params = SearchQuery::default()
            .rows(u32::MAX)
            .start(u32::MAX)
            .faceting("res_format", u32::MAX)
            .params();
        let find = |key: &str| {
            params
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(find("rows"), Some("5000"));
        assert_eq!(find("start"), Some("1000000"));
        assert_eq!(find("facet.limit"), Some("5000"));
    }

    #[test]
    fn an_unbalanced_filter_clause_is_refused_by_its_constructor() {
        for hostile in [
            "organization:x) OR (organization:y",
            "tags:\"never closed",
            "a:(b",
            "a:b]",
            "a:[b)",
            "",
            "   ",
            "a:b\nc:d",
        ] {
            assert!(
                FilterClause::new(hostile).is_err(),
                "{hostile:?} was accepted"
            );
        }
    }

    #[test]
    fn balanced_clauses_are_accepted_as_written() {
        for good in [
            "groups:\"agriculture\"",
            "spatial_geoName:[* TO *]",
            "text:(eau OR \"مياه\")",
            // A bracket inside a quoted phrase is text, and so is an escaped quote.
            "tags:\"a (b\"",
            "tags:\"say \\\"hi\\\" )\"",
        ] {
            assert_eq!(FilterClause::new(good).expect(good).as_str(), good);
        }
    }

    #[test]
    fn a_refused_filter_marks_the_query_unsendable() {
        let query = SearchQuery::default().filter("a:b) OR (c:d");
        assert!(query.check().is_err());
        // And it is not in the parameters: nothing the validator refused reaches `fq`.
        assert!(query.params().iter().all(|(k, _)| *k != "fq"));
        assert!(SearchQuery::default().filter("a:b").check().is_ok());
    }

    #[test]
    fn a_facet_field_with_a_quote_is_valid_json() {
        let params = SearchQuery::default()
            .faceting("res\"format", 5)
            .faceting("tags", 5)
            .params();
        let (_, fields) = params
            .iter()
            .find(|(k, _)| *k == "facet.field")
            .expect("facet.field");
        let parsed: Vec<String> = serde_json::from_str(fields).expect("valid JSON");
        assert_eq!(parsed, ["res\"format", "tags"]);
    }

    #[test]
    fn free_text_is_sent_as_solr_syntax_unchanged() {
        // The behaviour kept while the plain-text question is open (#214): operators in
        // `q` mean what they mean to Solr, and nothing is escaped on the way.
        let query = SearchQuery::solr_text("eau AND -sonede \"nappe phréatique\"");
        let q = query
            .params()
            .into_iter()
            .find(|(k, _)| *k == "q")
            .map(|(_, v)| v);
        assert_eq!(q.as_deref(), Some("eau AND -sonede \"nappe phréatique\""));
    }

    #[test]
    fn no_filters_sends_no_fq() {
        assert_eq!(fq_of(&SearchQuery::default()), None);
        // And the parameters a bare search does send are only the ones it needs.
        let keys: Vec<&str> = SearchQuery::default()
            .params()
            .iter()
            .map(|(k, _)| *k)
            .collect();
        assert_eq!(keys, ["rows", "start"]);
    }

    #[test]
    fn six_filters_are_all_present_and_all_joined() {
        // `catalog.rs::build_filters` can emit six: groups, res_format and four sparse
        // scheming fields. That call has been returning a `Search Error` since the
        // sparse filters were added.
        let query = (1..=6).fold(SearchQuery::default(), |q, i| q.filter(format!("f{i}:v")));
        let fq = fq_of(&query).expect("six filters produce an fq");
        for i in 1..=6 {
            assert!(
                fq.contains(&format!("(f{i}:v)")),
                "filter {i} missing: {fq}"
            );
        }
        assert_eq!(fq.matches(" AND ").count(), 5);
    }
}

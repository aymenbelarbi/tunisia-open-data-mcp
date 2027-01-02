//! Where a layer comes from on the day: its publisher, this program's memory, or a dated copy.
//!
//! The whole layer is read and kept, and the question is answered from it. So a publisher never
//! learns which place was asked about (ADR-0030), and ten questions about ten places cost one
//! request.
//!
//! Some Tunisian portals answer inside the country and hardly ever outside it (ADR-0037). Where
//! their terms allow a copy to be passed on, one is in `recorded/`. It is used when the portal
//! does not answer, and the answer says so and gives its date.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use tn_cache::policy::presets;
use tn_cache::{ByteBudget, Cache, Clock};
use tn_geo::recorded::Recorded;
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig, TlsProfile};
use tn_mcp_common::{CacheAge, ToolErrorKind, ToolFailure};
use tn_tabular::{IngestLimits, isolation};
use url::Url;

use super::read::{LayerData, ReadError, from_copy, from_geojson, from_table};
use super::table::{File, Layer, Refresh, Service};

/// How long a portal is waited for when a dated copy stands by. Long enough for the largest of
/// these files, 1.9 MB, over a slow line; short enough that a portal that never answers costs a
/// caller little, and only once in ten minutes ([`presets::map_layers`]).
const WAIT_BESIDE_A_COPY: Duration = Duration::from_secs(15);

/// The most one service can be asked in pages, whatever the table says.
const MAX_PAGES: u32 = 5;

/// The dated copies, by the name that the table of layers gives.
const COPIES: &[(&str, &str)] = &[
    ("schools.tsv", include_str!("../../recorded/schools.tsv")),
    (
        "hill-lakes.tsv",
        include_str!("../../recorded/hill-lakes.tsv"),
    ),
    (
        "rainfall-stations.tsv",
        include_str!("../../recorded/rainfall-stations.tsv"),
    ),
    (
        "cultural-centres.tsv",
        include_str!("../../recorded/cultural-centres.tsv"),
    ),
    (
        "libraries.tsv",
        include_str!("../../recorded/libraries.tsv"),
    ),
];

/// A dated copy, read.
#[derive(Debug)]
pub(crate) struct DatedCopy {
    pub head: Recorded,
    pub data: Arc<LayerData>,
}

/// The dated copy of `layer`, read on first use.
pub(crate) fn copy_of(layer: &'static Layer) -> Option<Arc<DatedCopy>> {
    static READ: LazyLock<Mutex<HashMap<&'static str, Arc<DatedCopy>>>> =
        LazyLock::new(Mutex::default);
    let name = layer.copy.as_deref()?;
    let (name, text) = COPIES.iter().find(|(known, _)| *known == name)?;
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(copy) = read.get(name) {
        return Some(Arc::clone(copy));
    }
    let (head, data) = from_copy(layer, text).ok()?;
    let copy = Arc::new(DatedCopy {
        head,
        data: Arc::new(data),
    });
    read.insert(name, Arc::clone(&copy));
    Some(copy)
}

/// Where the records of a layer came from for one answer.
#[derive(Debug, Clone)]
pub(crate) enum Origin {
    /// Its publisher, this long ago.
    Publisher(CacheAge),
    /// The dated copy, because of this.
    Copy(Arc<DatedCopy>, String),
}

/// A layer as it was read for one answer.
#[derive(Debug, Clone)]
pub(crate) struct LayerRead {
    pub layer: &'static Layer,
    pub data: Arc<LayerData>,
    pub origin: Origin,
    /// The host, when the connection to it is not encrypted.
    pub plaintext: Option<String>,
}

/// The publishers' services and files, with what was read of them lately.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    clients: Arc<Mutex<HashMap<String, PortalClient>>>,
    /// In a test, the server that stands for every publisher.
    stand_in: Option<Url>,
    metrics: Arc<tn_observability::Metrics>,
    layers: Arc<Cache<LayerData>>,
    events: Arc<Cache<LayerData>>,
    clock: Arc<dyn Clock>,
}

impl Store {
    /// A store that asks the publishers, or `stand_in` in their place.
    pub(crate) fn new(
        metrics: Arc<tn_observability::Metrics>,
        clock: Arc<dyn Clock>,
        stand_in: Option<Url>,
    ) -> Self {
        let cache = |policy| {
            Arc::new(
                Cache::in_memory_within_with_clock(
                    policy,
                    ByteBudget::new(presets::PARSED_FILES_BYTES, LayerData::approximate_bytes),
                    Arc::clone(&clock),
                )
                .counted_in(Arc::clone(&metrics)),
            )
        };
        Self {
            clients: Arc::default(),
            stand_in,
            layers: cache(presets::map_layers()),
            events: cache(presets::map_events()),
            metrics,
            clock,
        }
    }

    /// The time of an answer, in seconds since 1970.
    pub(crate) fn now(&self) -> u64 {
        self.clock.now_unix()
    }

    /// `layer`, from its publisher, from memory, or from its dated copy.
    ///
    /// # Errors
    ///
    /// Why the publisher could not be read, when there is no copy.
    pub(crate) async fn read(&self, layer: &'static Layer) -> Result<LayerRead, ToolFailure> {
        let client = self.client(layer.address())?;
        let plaintext = layer
            .address()
            .starts_with("http://")
            .then(|| host_of(layer.address()))
            .flatten();
        let cache = match layer.refresh {
            Refresh::Daily => &self.layers,
            Refresh::Hourly => &self.events,
        };
        let key = tn_mcp_common::cache_key(&format!("geo-{}", layer.id))?;
        let store = self.clone();
        let live = cache
            .get_or_refresh_remembering(
                &key,
                || async move { store.ask(client, layer).await },
                if layer.copy.is_some() {
                    // Any failure: the next question is not made to wait for the same silence.
                    |_: &ToolFailure| true
                } else {
                    will_repeat
                },
            )
            .await;
        match live {
            Ok(held) => Ok(LayerRead {
                layer,
                data: held.value,
                origin: Origin::Publisher(CacheAge::new(
                    held.freshness.age(),
                    held.freshness.is_stale(),
                )),
                plaintext,
            }),
            Err(failure) => match copy_of(layer) {
                Some(copy) => Ok(LayerRead {
                    layer,
                    data: Arc::clone(&copy.data),
                    origin: Origin::Copy(copy, failure.message().to_owned()),
                    plaintext: None,
                }),
                None => Err(failure),
            },
        }
    }

    /// Ask the publisher, for a limited time where a copy stands by.
    async fn ask(
        self,
        client: PortalClient,
        layer: &'static Layer,
    ) -> Result<LayerData, ToolFailure> {
        let asked = async {
            match (&layer.file, &layer.service) {
                (Some(file), _) => self.file(&client, layer, file).await,
                (None, Some(service)) => self.service(&client, layer, service).await,
                (None, None) => Err(ToolFailure::new(
                    ToolErrorKind::Internal,
                    format!("the layer {} has no address", layer.id),
                )),
            }
        };
        if layer.copy.is_none() {
            return asked.await;
        }
        tokio::time::timeout(WAIT_BESIDE_A_COPY, asked)
            .await
            .unwrap_or_else(|_| {
                Err(ToolFailure::new(
                    ToolErrorKind::PortalUnavailable,
                    format!(
                        "{} did not answer within {} s",
                        host_of(layer.address()).unwrap_or_default(),
                        WAIT_BESIDE_A_COPY.as_secs()
                    ),
                ))
            })
    }

    async fn file(
        &self,
        client: &PortalClient,
        layer: &'static Layer,
        file: &File,
    ) -> Result<LayerData, ToolFailure> {
        let url = self.aim(&file.url)?;
        let Some(format) = file.format() else {
            return Err(ToolFailure::new(
                ToolErrorKind::Internal,
                format!("the format of {} is not one this program reads", layer.id),
            ));
        };
        let mut held = tn_mcp_common::admission::process().hold_file().await?;
        let bytes = client.get_bytes(&url).await?;
        held.holding(bytes.len());
        tn_mcp_common::off_the_workers("reading the file of the layer", move || {
            let _held = held;
            let table =
                isolation::parse_sheet_isolated(&bytes, format, &IngestLimits::default(), None)?;
            from_table(layer, &table).map_err(|wrong| unreadable(layer, &wrong))
        })
        .await
    }

    async fn service(
        &self,
        client: &PortalClient,
        layer: &'static Layer,
        service: &Service,
    ) -> Result<LayerData, ToolFailure> {
        let parts = service
            .urls
            .iter()
            .map(|url| self.part(client, layer, url, service.pages.clamp(1, MAX_PAGES)));
        let parts = futures::future::try_join_all(parts).await?;
        Ok(parts
            .into_iter()
            .fold(LayerData::default(), LayerData::join))
    }

    /// One address of a service, page after page while it says that there is more.
    async fn part(
        &self,
        client: &PortalClient,
        layer: &'static Layer,
        address: &str,
        pages: u32,
    ) -> Result<LayerData, ToolFailure> {
        let mut read = LayerData::default();
        for _ in 0..pages {
            let mut url = self.aim(address)?;
            let so_far = read.features.len() + read.without();
            if so_far > 0 {
                url.query_pairs_mut()
                    .append_pair("resultOffset", &so_far.to_string());
            }
            let mut held = tn_mcp_common::admission::process().hold_file().await?;
            let bytes = client.get_bytes(&url).await?;
            held.holding(bytes.len());
            let page = tn_mcp_common::off_the_workers("reading the layer", move || {
                let _held = held;
                from_geojson(layer, &bytes).map_err(|wrong| unreadable(layer, &wrong))
            })
            .await?;
            let (more, came) = (page.cut, page.features.len() + page.without());
            read.cut = false;
            read = read.join(page);
            if !more || came == 0 {
                break;
            }
        }
        Ok(read)
    }

    /// The address to ask: the one of the table, or the same path on the stand-in.
    fn aim(&self, address: &str) -> Result<Url, ToolFailure> {
        let wrong = |_| {
            ToolFailure::new(
                ToolErrorKind::Internal,
                format!("the table of layers has an address that is not one: {address}"),
            )
        };
        let url = Url::parse(address).map_err(wrong)?;
        let Some(stand_in) = &self.stand_in else {
            return Ok(url);
        };
        let mut aimed = stand_in.clone();
        aimed.set_path(url.path());
        aimed.set_query(url.query());
        Ok(aimed)
    }

    /// The client of the host of `address`, built on first use: most questions need one host of
    /// the nine.
    fn client(&self, address: &str) -> Result<PortalClient, ToolFailure> {
        let host = host_of(address).unwrap_or_default();
        let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(client) = clients.get(&host) {
            return Ok(client.clone());
        }
        let observer: Arc<dyn tn_http::TransportObserver> = Arc::clone(&self.metrics) as _;
        let config = PortalClientConfig {
            observer: Some(observer),
            ..PortalClientConfig::default()
        };
        let client = match &self.stand_in {
            None => PortalClient::for_host(&host, HostAllowlist::geographic(), config)?,
            Some(stand_in) => PortalClient::with_profile(
                TlsProfile::PlaintextHttp,
                HostAllowlist::from_hosts([stand_in.authority()]),
                PortalClientConfig {
                    requests_per_second: 1_000,
                    burst: 1_000,
                    retry: tn_http::RetryPolicy::none(),
                    refuse_plaintext: false,
                    ..config
                },
            )?,
        };
        clients.insert(host, client.clone());
        Ok(client)
    }
}

/// Whether a failure is about what the publisher sent and not about the moment.
fn will_repeat(failure: &ToolFailure) -> bool {
    matches!(
        failure.kind(),
        ToolErrorKind::UnsupportedResource | ToolErrorKind::UpstreamRejected
    )
}

/// The host of an address of the table.
pub(crate) fn host_of(address: &str) -> Option<String> {
    Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
}

fn unreadable(layer: &Layer, wrong: &ReadError) -> ToolFailure {
    let kind = match wrong {
        ReadError::Refused(_) => ToolErrorKind::UpstreamRejected,
        ReadError::Column(_) | ReadError::NotGeoJson(_) | ReadError::Copy(_) => {
            ToolErrorKind::UnsupportedResource
        }
    };
    ToolFailure::new(kind, format!("the layer {}: {wrong}", layer.id))
}

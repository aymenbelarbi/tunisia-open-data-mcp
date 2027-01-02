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
use tn_http::PortalClient;
use tn_mcp_common::{CacheAge, ToolErrorKind, ToolFailure};
use tn_observability::{Route, route};
use tn_tabular::{IngestLimits, isolation};

use super::read::{LayerData, ReadError, from_copy, from_geojson, from_table};
use super::table::{File, Layer, Refresh, Service};
use crate::publishers::{Publishers, host_of, will_repeat};

/// How long a portal is waited for when a dated copy stands by. Long enough for the largest of
/// these files, 1.9 MB, over a slow line; short enough that a portal that never answers costs a
/// caller little, and only once in ten minutes ([`presets::map_layers`]).
const WAIT_BESIDE_A_COPY: Duration = Duration::from_secs(15);

/// How a GeoPackage begins, which is an SQLite database.
const GEOPACKAGE: &[u8] = b"SQLite format 3\0";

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
    (
        "shoreline-change.tsv",
        include_str!("../../recorded/shoreline-change.tsv"),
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
    publishers: Publishers,
    layers: Arc<Cache<LayerData>>,
    events: Arc<Cache<LayerData>>,
    clock: Arc<dyn Clock>,
}

impl Store {
    /// A store that asks `publishers`.
    pub(crate) fn new(
        publishers: Publishers,
        metrics: &Arc<tn_observability::Metrics>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let cache = |policy| {
            Arc::new(
                Cache::in_memory_within_with_clock(
                    policy,
                    ByteBudget::new(presets::PARSED_FILES_BYTES, LayerData::approximate_bytes),
                    Arc::clone(&clock),
                )
                .counted_in(Arc::clone(metrics)),
            )
        };
        Self {
            publishers,
            layers: cache(presets::map_layers()),
            events: cache(presets::map_events()),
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
        if let (Some(summary), Some(copy)) = (&layer.summary, copy_of(layer)) {
            return Ok(from_the_copy(layer, copy, summary.because.clone()));
        }
        let client = self.publishers.client(layer.address())?;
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
                Some(copy) => Ok(from_the_copy(layer, copy, failure.message().to_owned())),
                None => Err(failure),
            },
        }
    }

    /// How many records the publisher of `layer` has, asked of it now: no cache and no copy.
    /// A file that is too large to read is recognised by its first bytes and its length.
    ///
    /// # Errors
    ///
    /// Why the publisher could not be read.
    pub(crate) async fn count(&self, layer: &'static Layer) -> Result<usize, ToolFailure> {
        let client = self.publishers.client(layer.address())?;
        let Some(summary) = &layer.summary else {
            let read = self.clone().ask(client, layer).await?;
            return Ok(read.features.len() + read.without());
        };
        let url = self.publishers.aim(&summary.address)?;
        let head = client.get_part(&url, 0, GEOPACKAGE.len() as u64).await?;
        if head.bytes != GEOPACKAGE || head.file_bytes != Some(summary.file_bytes) {
            return Err(ToolFailure::new(
                ToolErrorKind::UnsupportedResource,
                format!(
                    "the file of {} is not the one that was summarised: it has {} bytes, and that \
                     one had {}",
                    layer.id,
                    head.file_bytes
                        .map_or_else(|| "?".to_owned(), |n| n.to_string()),
                    summary.file_bytes
                ),
            ));
        }
        Ok(layer.records as usize)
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
        let url = self.publishers.aim(&file.url)?;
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
            let mut url = self.publishers.aim(address)?;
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
}

fn from_the_copy(layer: &'static Layer, copy: Arc<DatedCopy>, because: String) -> LayerRead {
    route::note(Route::Copy);
    LayerRead {
        layer,
        data: Arc::clone(&copy.data),
        origin: Origin::Copy(copy, because),
        plaintext: None,
    }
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

//! One value of a grid, from its publisher, from this program's memory or from a recorded file.
//!
//! [`tn_geo_grid`] says which bytes of a file it needs; this module gets them, one span at a
//! time, and keeps them for a day. The publisher sees which block of cells was asked for. Only a
//! service that answers for a point is told the point, rounded.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tn_cache::policy::presets;
use tn_cache::{ByteBudget, Cache, Clock};
use tn_geo::Coordinate;
use tn_geo::projection::{Metres, equal_area, utm_north, web_mercator};
use tn_geo_grid::{Grid, GridError, Parts, Reading, Reference, Span, Step};
use tn_http::PortalClient;
use tn_mcp_common::{CacheAge, ToolErrorKind, ToolFailure};
use tn_mcp_security::SafeKey;
use url::Url;

use super::table::{Layer, Measure, ReadBy};
use crate::publishers::{Publishers, will_repeat};

/// The files in `recorded/`, by the last part of their address.
const RECORDED: &[(&str, &[u8])] = &[
    (
        "pente.tif",
        include_bytes!("../../recorded/ras-jebel/pente.tif"),
    ),
    (
        "prof_eau.tif",
        include_bytes!("../../recorded/ras-jebel/prof_eau.tif"),
    ),
    (
        "recharge_eff.tif",
        include_bytes!("../../recorded/ras-jebel/recharge_eff.tif"),
    ),
    (
        "vulnerabilite_globale.tif",
        include_bytes!("../../recorded/ras-jebel/vulnerabilite_globale.tif"),
    ),
    (
        "vulnerabilite_horizontale.tif",
        include_bytes!("../../recorded/ras-jebel/vulnerabilite_horizontale.tif"),
    ),
    (
        "vulnerabilite_verticale.tif",
        include_bytes!("../../recorded/ras-jebel/vulnerabilite_verticale.tif"),
    ),
];

/// The most spans one value can take: the header, the lists behind it, the index of the offsets,
/// that of the lengths, and the block. Twice that is a file built to keep this program asking.
const MAX_SPANS: usize = 10;

/// More bytes than any file has: what comes back for it is the file.
const WHOLE: Span = Span {
    first: 0,
    length: u64::MAX,
};

/// Some bytes of a file, as they came.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FilePart {
    bytes: Vec<u8>,
    edition: Option<String>,
    last_modified: Option<u64>,
}

/// Bytes in memory, recorded or fetched.
#[derive(Debug, Clone)]
enum Held {
    Recorded(&'static [u8]),
    Fetched(Arc<FilePart>),
}

impl AsRef<[u8]> for Held {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Recorded(bytes) => bytes,
            Self::Fetched(part) => &part.bytes,
        }
    }
}

/// What a cell holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    /// The publisher has a cell there and no value in it.
    NoData,
    /// The point is outside the file.
    Outside,
    /// The publisher has no file for that place or that time.
    NoFile,
}

/// One value, and where it is from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    pub value: Value,
    pub address: String,
    /// When the publisher's site says the file last changed, in seconds since 1970.
    pub file_date: Option<u64>,
    pub age: CacheAge,
}

/// The publishers' files and services, with what was read of them lately.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    publishers: Publishers,
    parts: Arc<Cache<FilePart>>,
    clock: Arc<dyn Clock>,
}

impl Store {
    /// A store that asks `publishers`.
    pub(crate) fn new(
        publishers: Publishers,
        metrics: &Arc<tn_observability::Metrics>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let parts = Cache::in_memory_within_with_clock(
            presets::map_layers(),
            ByteBudget::new(presets::PARSED_FILES_BYTES, |part: &FilePart| {
                part.bytes.len() + 256
            }),
            Arc::clone(&clock),
        )
        .counted_in(Arc::clone(metrics));
        Self {
            publishers,
            parts: Arc::new(parts),
            clock,
        }
    }

    /// The time of an answer, in seconds since 1970.
    pub(crate) fn now(&self) -> u64 {
        self.clock.now_unix()
    }

    /// The value of one measure of `layer` at `place`, from the file at `address`.
    ///
    /// # Errors
    ///
    /// Why the publisher's file could not be read. A file that is not there is no failure: it is
    /// [`Value::NoFile`].
    pub(crate) async fn cell(
        &self,
        layer: &'static Layer,
        measure: &'static Measure,
        address: String,
        place: Coordinate,
    ) -> Result<Found, ToolFailure> {
        let mut again = true;
        loop {
            match self.try_cell(layer, measure, &address, place).await {
                Err(Trouble::AnotherEdition) if again => again = false,
                Err(Trouble::AnotherEdition) => {
                    return Err(ToolFailure::new(
                        ToolErrorKind::PortalUnavailable,
                        format!("{address} was replaced while it was read"),
                    )
                    .retryable());
                }
                Err(Trouble::Failed(failure)) if failure.kind() == ToolErrorKind::NotFound => {
                    return Ok(Found {
                        value: Value::NoFile,
                        address,
                        file_date: None,
                        age: CacheAge::NOW,
                    });
                }
                Err(Trouble::Failed(failure)) => return Err(failure),
                Ok(mut found) => {
                    found.address = address;
                    return Ok(found);
                }
            }
        }
    }

    async fn try_cell(
        &self,
        layer: &'static Layer,
        measure: &'static Measure,
        address: &str,
        place: Coordinate,
    ) -> Result<Found, Trouble> {
        let mut parts: Parts<Held> = Parts::default();
        let mut age = CacheAge::NOW;
        let mut file_date = None;
        let mut keys: Vec<SafeKey> = Vec::new();
        let mut edition: Option<Option<String>> = None;
        for _ in 0..MAX_SPANS {
            let looked = parts.clone();
            let step = tn_mcp_common::off_the_workers("reading the grid", move || {
                look(&looked, measure, place).map_err(|wrong| unreadable(layer, &wrong))
            })
            .await?;
            let span = match step {
                Step::Ready(value) => {
                    return Ok(Found {
                        value,
                        address: String::new(),
                        file_date,
                        age,
                    });
                }
                Step::Needs(span) => span,
            };
            if layer.read == ReadBy::Recorded {
                let bytes = recorded(address).ok_or_else(|| {
                    ToolFailure::new(
                        ToolErrorKind::Internal,
                        format!("no file is recorded for {address}"),
                    )
                })?;
                parts.add(WHOLE, Held::Recorded(bytes));
                continue;
            }
            // A site that sends no part of a file is asked for all of it once.
            let span = match layer.read {
                ReadBy::Whole => WHOLE,
                _ => span,
            };
            let key = key(layer, address, span)?;
            let (part, read) = self.part(layer, address, span, &key).await?;
            keys.push(key);
            age = age.older(read);
            if *edition.get_or_insert_with(|| part.edition.clone()) != part.edition {
                for key in &keys {
                    // Only the disk can fail here, and this cache has none.
                    let _ = self.parts.invalidate(key).await;
                }
                return Err(Trouble::AnotherEdition);
            }
            file_date = part.last_modified;
            parts.add(span, Held::Fetched(part));
        }
        Err(Trouble::Failed(unreadable(
            layer,
            &GridError::Damaged("its index leads from one place to another without an end"),
        )))
    }

    /// Some bytes of a file, from memory or from its publisher.
    async fn part(
        &self,
        layer: &'static Layer,
        address: &str,
        span: Span,
        key: &SafeKey,
    ) -> Result<(Arc<FilePart>, CacheAge), ToolFailure> {
        let client = self.publishers.client(address)?;
        let url = self.publishers.aim(address)?;
        let held = self
            .parts
            .get_or_refresh_remembering(
                key,
                || async move { fetch(&client, layer, &url, span).await },
                |failure| will_repeat(failure) || failure.kind() == ToolErrorKind::NotFound,
            )
            .await?;
        let age = CacheAge::new(held.freshness.age(), held.freshness.is_stale());
        Ok((held.value, age))
    }

    /// What a service for one point answers. It is not kept: its address holds the point, and a
    /// point is written into no key (ADR-0030).
    ///
    /// # Errors
    ///
    /// Why the service did not answer.
    pub(crate) async fn point(&self, address: &str) -> Result<serde_json::Value, ToolFailure> {
        let client = self.publishers.client(address)?;
        let url = self.publishers.aim(address)?;
        Ok(client.get_json(&url).await?)
    }
}

/// Why a value was not read.
enum Trouble {
    /// Two parts of the file are of two editions.
    AnotherEdition,
    Failed(ToolFailure),
}

impl From<ToolFailure> for Trouble {
    fn from(failure: ToolFailure) -> Self {
        Self::Failed(failure)
    }
}

async fn fetch(
    client: &PortalClient,
    layer: &Layer,
    url: &Url,
    span: Span,
) -> Result<FilePart, ToolFailure> {
    if layer.read == ReadBy::Whole {
        let mut held = tn_mcp_common::admission::process().hold_file().await?;
        let bytes = client.get_bytes(url).await?;
        held.holding(bytes.len());
        return Ok(FilePart {
            bytes,
            edition: None,
            last_modified: None,
        });
    }
    let part = client.get_part(url, span.first, span.length).await?;
    Ok(FilePart {
        bytes: part.bytes,
        edition: part.edition,
        last_modified: part.last_modified,
    })
}

/// The name of some bytes in memory: the layer, the file and where they are in it. The file says
/// in which square of the publisher the point is, and nothing finer is added.
fn key(layer: &Layer, address: &str, span: Span) -> Result<SafeKey, ToolFailure> {
    let mut path = address.rsplit('/');
    let (file, folder) = (
        path.next().unwrap_or_default(),
        path.next().unwrap_or_default(),
    );
    tn_mcp_common::cache_key(&format!(
        "geo-grid-{}-{folder}-{file}-{}",
        layer.id, span.first
    ))
}

/// The recorded file with the name at the end of `address`.
fn recorded(address: &str) -> Option<&'static [u8]> {
    let name = address.rsplit('/').next()?;
    RECORDED
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, bytes)| *bytes)
}

/// The value at `place`, or the bytes that are needed first.
fn look(
    parts: &Parts<Held>,
    measure: &Measure,
    place: Coordinate,
) -> Result<Step<Value>, GridError> {
    let grid = match Grid::read(parts)? {
        Step::Ready(grid) => grid,
        Step::Needs(span) => return Ok(Step::Needs(span)),
    };
    let at = match grid.reference() {
        Reference::Degrees => Metres {
            east: place.longitude(),
            north: place.latitude(),
        },
        Reference::WebMercator => web_mercator(place),
        Reference::EqualArea => equal_area(place),
        Reference::UtmNorth { zone } => utm_north(place, zone),
    };
    let Some(cell) = grid.cell(at.east, at.north) else {
        return Ok(Step::Ready(Value::Outside));
    };
    Ok(match grid.look_up(parts, cell, measure.value - 1)? {
        Step::Needs(span) => Step::Needs(span),
        Step::Ready(Reading::NoData) => Step::Ready(Value::NoData),
        Step::Ready(Reading::Number(number)) => Step::Ready(valued(number, measure)),
    })
}

/// A number of a file or a service as the table says to read it.
#[allow(clippy::float_cmp)]
pub(crate) fn valued(number: f64, measure: &Measure) -> Value {
    if !number.is_finite() || measure.no_data == Some(number) {
        return Value::NoData;
    }
    Value::Number(published(number * measure.scale.unwrap_or(1.0)))
}

/// A number with the seven digits that the four bytes of a file can hold. A whole number stays as
/// it is.
fn published(number: f64) -> f64 {
    if number.fract() == 0.0 {
        return number;
    }
    format!("{number:.6e}").parse().unwrap_or(number)
}

fn unreadable(layer: &Layer, wrong: &GridError) -> ToolFailure {
    ToolFailure::new(
        ToolErrorKind::UnsupportedResource,
        format!("the layer {}: {wrong}", layer.id),
    )
}

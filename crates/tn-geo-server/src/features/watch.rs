//! The weekly look at the publishers of places and zones (#761): does each layer still have the
//! records that the table of layers states?
//!
//! `tests/geo_live.rs` takes the look at the publishers themselves. It reads a layer with the
//! reader the tool uses, past the caches and past the dated copies, so a column that was renamed
//! is seen and is not covered up by a copy.

use tn_mcp_common::ToolFailure;

use super::table::{Layer, layers};
use crate::GeoMcpServer;
use crate::sources::day_unix;

/// A layer, and what the look at it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watched {
    /// Its id.
    pub layer: &'static str,
    /// How many records it had when it was last examined, those that are left out included.
    pub records: usize,
    /// Whether it lists events, and so grows.
    pub grows: bool,
    /// When the file behind the dated copy in this program was read, in seconds since 1970.
    pub copied_at: Option<u64>,
}

/// Every layer of places and zones. None can be left out: the list is the table.
#[must_use]
pub fn watched() -> Vec<Watched> {
    layers()
        .iter()
        .map(|layer| Watched {
            layer: &layer.id,
            records: layer.records as usize,
            grows: layer.since.is_some(),
            copied_at: super::store::copy_of(layer).map(|copy| day_unix(&copy.head.retrieved)),
        })
        .collect()
}

/// How many records the publisher of `layer` has now. For a layer whose file is too large to
/// read, the file is asked for its first bytes, and the recorded number stands while the file is
/// the one that was summarised.
///
/// # Errors
///
/// `PortalUnavailable` when the publisher does not answer. Any other kind says that what it
/// answers is no longer what this program reads.
pub async fn count(server: &GeoMcpServer, layer: &str) -> Result<usize, ToolFailure> {
    let known: Option<&'static Layer> = layers().iter().find(|known| known.id == layer);
    let layer = known.ok_or_else(|| {
        ToolFailure::invalid_arguments(format!("`{layer}` is not a layer of the table"))
    })?;
    server.feature_store().count(layer).await
}

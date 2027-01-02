//! What the examples and tests of this crate do with a publisher's answer on disk: make the dated
//! copy of a file, count what is wrong with the positions of a layer (#741, #749), and say which
//! address an answer belongs to.
//!
//! Both read a file with the very reader the tool uses, so a copy gives the same answers as its
//! file and a count in a document is a count of what the tool leaves out.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use tn_geo::area::Corner;
use tn_geo::catalog::{self, Source};
use tn_tabular::{IngestLimits, TabularTable};

use super::read::{LayerData, LeftOut, ReadError, from_copy, from_geojson, from_table};
use super::table::{Layer, layers};

/// Why a file could not be worked on.
#[derive(Debug, thiserror::Error)]
pub enum OfflineError {
    /// No layer of the table has this id, or not one of the asked kind.
    #[error("`{0}` is not a layer that is read from a file")]
    Layer(String),
    /// The file could not be read.
    #[error("{0}")]
    File(String),
    /// The copy does not give the records that the file gives.
    #[error("the copy does not read as the file does: {0}")]
    Differs(String),
}

impl From<ReadError> for OfflineError {
    fn from(error: ReadError) -> Self {
        Self::File(error.to_string())
    }
}

fn layer(id: &str) -> Result<(&'static Layer, &'static Source), OfflineError> {
    layers()
        .iter()
        .find(|layer| layer.id == id)
        .and_then(|layer| Some((layer, catalog::source(&layer.source)?)))
        .ok_or_else(|| OfflineError::Layer(id.to_owned()))
}

fn table_of(layer: &Layer, file: &[u8]) -> Result<TabularTable, OfflineError> {
    let format = layer
        .file
        .as_ref()
        .and_then(super::table::File::format)
        .ok_or_else(|| OfflineError::Layer(layer.id.clone()))?;
    tn_tabular::parse(file, format, &IngestLimits::default())
        .map_err(|error| OfflineError::File(error.to_string()))
}

/// The dated copy of a layer: the columns the table of layers names, every row, as text. What it
/// reads as is compared with what the file reads as before it is returned.
///
/// `retrieved` is the day the file was fetched and `sha256` its checksum.
///
/// # Errors
///
/// [`OfflineError`].
pub fn dated_copy(
    id: &str,
    file: &[u8],
    retrieved: &str,
    sha256: &str,
) -> Result<String, OfflineError> {
    let (layer, source) = layer(id)?;
    let table = table_of(layer, file)?;
    let mut columns: Vec<(usize, &str)> = Vec::new();
    for (column, _) in layer.columns() {
        let at = table
            .column_index(column)
            .ok_or_else(|| ReadError::Column(column.to_owned()))?;
        if !columns.iter().any(|(known, _)| *known == at) {
            columns.push((at, column));
        }
    }
    let mut text = format!(
        "# A dated copy of the layer `{}`: every row, and the columns that the tool\n\
         # `find_geographic_features` passes on. Used when the publisher does not answer.\n\
         # Made by `cargo run -p tn-geo-server --example record_layers`, not by hand.\n#\n\
         # title        {}\n# publisher    {}\n# address      {}\n# edition      {}\n\
         # retrieved    {retrieved}\n# terms        {}\n# sha256       {sha256}\n#\n",
        layer.id,
        source.title,
        source.publisher,
        layer.address(),
        source.edition,
        source.terms,
    );
    let names: Vec<&str> = columns.iter().map(|(_, name)| *name).collect();
    let _ = writeln!(text, "{}", names.join("\t"));
    for row in &table.rows {
        let cells: Vec<String> = columns
            .iter()
            .map(|(at, _)| {
                row.get(*at)
                    .map(tn_tabular::Cell::as_display)
                    .unwrap_or_default()
                    .replace(['\t', '\n', '\r'], " ")
                    .trim()
                    .to_owned()
            })
            .collect();
        let _ = writeln!(text, "{}", cells.join("\t"));
    }
    // The program reads a copy that lives as long as it does; so does this one, once per run.
    let (_, copied) = from_copy(layer, Box::leak(text.clone().into_boxed_str()))?;
    let direct = from_table(layer, &table)?;
    if copied != direct {
        let first = direct.features.iter().zip(&copied.features);
        return Err(OfflineError::Differs(
            first
                .filter(|(a, b)| a != b)
                .map(|(a, b)| format!("{a:?} became {b:?}"))
                .next()
                .unwrap_or_else(|| {
                    format!(
                        "{} records and {:?} became {} and {:?}",
                        direct.features.len(),
                        direct.left_out,
                        copied.features.len(),
                        copied.left_out
                    )
                }),
        ));
    }
    Ok(text)
}

/// What a layer is asked from: its id, which address of it counted from 1, and that address. A
/// test puts a recorded answer there; the recordings in `fixtures/geo` are named after the first
/// two.
#[must_use]
pub fn requests() -> Vec<(&'static str, usize, &'static str)> {
    layers()
        .iter()
        .flat_map(|layer| {
            let file = layer.file.iter().map(|file| file.url.as_str());
            let service = layer.service.iter().flat_map(|s| &s.urls);
            file.chain(service.map(String::as_str))
                .enumerate()
                .map(|(n, url)| (layer.id.as_str(), n + 1, url))
        })
        .collect()
}

/// What the positions of a layer are like.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quality {
    /// The layer.
    pub layer: String,
    /// Records the tool can place.
    pub usable: usize,
    /// Records left out, by reason.
    pub left_out: BTreeMap<LeftOut, usize>,
    /// Records whose position three records or more share.
    pub shared: usize,
    /// Records far from the governorate that the file names for them.
    pub astray: usize,
    /// The most records at one position.
    pub most_at_one: usize,
    /// Records without a name.
    pub unnamed: usize,
}

/// Count what is wrong with the positions of a layer. `answers` are the bytes of its file, or of
/// each answer of its service.
///
/// # Errors
///
/// [`OfflineError`].
pub fn quality(id: &str, answers: &[Vec<u8>]) -> Result<Quality, OfflineError> {
    let (layer, _) = layer(id)?;
    let mut data = LayerData::default();
    for answer in answers {
        data = data.join(if layer.file.is_some() {
            from_table(layer, &table_of(layer, answer)?)?
        } else {
            from_geojson(layer, answer)?
        });
    }
    let mut at: HashMap<Corner, usize> = HashMap::new();
    for feature in &data.features {
        *at.entry(Corner::nearest(feature.place)).or_default() += 1;
    }
    Ok(Quality {
        layer: layer.id.clone(),
        usable: data.features.len(),
        shared: data.features.iter().filter(|f| f.shared).count(),
        astray: data.features.iter().filter(|f| f.astray.is_some()).count(),
        most_at_one: at.values().copied().max().unwrap_or(0),
        unnamed: data
            .features
            .iter()
            .filter(|f| f.name.is_none() && f.name_ar.is_none())
            .count(),
        left_out: data.left_out,
    })
}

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
    /// Nobody has recorded that the terms let a copy be passed on.
    #[error(
        "the source `{0}` has no `may_be_copied` in crates/tn-geo/data/sources.toml: read its \
         terms first"
    )]
    Terms(String),
    /// The file has far more or far fewer rows than the last copy.
    #[error(
        "the file has {found} rows and the copy of {retrieved} has {last}. Read the file. If it \
         is whole, say how many rows it has: {layer}=FILE={found}"
    )]
    Rows {
        /// The layer.
        layer: String,
        /// Rows of the file.
        found: usize,
        /// Rows of the copy in the program.
        last: usize,
        /// The day that copy was made.
        retrieved: String,
    },
}

/// How far the number of rows may move from one copy to the next, in percent, before somebody
/// has to read the file. A file cut short by a broken download moves it further.
pub const MOST_CHANGE_PERCENT: usize = 10;

/// How old a dated copy may be, in days, before the live check reports it (ADR-0039). It is
/// served all the same, with its date.
pub const OLDEST_COPY_DAYS: u64 = 366;

/// The dated copies in this program: the layer, and the day its file was read.
#[must_use]
pub fn copies() -> Vec<(&'static str, String)> {
    layers()
        .iter()
        .filter_map(|layer| {
            let copy = super::store::copy_of(layer)?;
            Some((layer.id.as_str(), copy.head.retrieved.to_string()))
        })
        .collect()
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
/// `retrieved` is the day the file was fetched and `sha256` its checksum. `rows` is the number
/// of rows somebody counted in the file, for a new edition that differs much from the last.
///
/// # Errors
///
/// [`OfflineError`]. In particular, a source whose terms nobody has read for this is not
/// copied, and neither is a file whose rows are not about as many as last time.
pub fn dated_copy(
    id: &str,
    file: &[u8],
    retrieved: &str,
    sha256: &str,
    rows: Option<usize>,
) -> Result<String, OfflineError> {
    let (layer, source) = layer(id)?;
    if !source.may_be_copied {
        return Err(OfflineError::Terms(source.id.clone()));
    }
    let table = table_of(layer, file)?;
    let found = table.rows.len();
    if let Some(copy) = super::store::copy_of(layer) {
        let last = copy.data.features.len() + copy.data.without();
        let moved = found.abs_diff(last) * 100 > last * MOST_CHANGE_PERCENT;
        if rows.map_or(moved, |counted| counted != found) {
            return Err(OfflineError::Rows {
                layer: id.to_owned(),
                found,
                last,
                retrieved: copy.head.retrieved.to_string(),
            });
        }
    }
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

/// The address of the file a layer is read from.
#[must_use]
pub fn address_of(id: &str) -> Option<&'static str> {
    let (layer, _) = layer(id).ok()?;
    layer.file.as_ref().map(|file| file.url.as_str())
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    const SUM: &str = "0000000000000000000000000000000000000000000000000000000000000000";

    /// The publisher's file of libraries as far as the copy in the program knows it, with the
    /// first `share` percent of its rows.
    fn libraries(share: usize) -> (Vec<u8>, usize) {
        let copy = include_str!("../../recorded/libraries.tsv");
        let mut lines = copy.lines().filter(|line| !line.starts_with('#'));
        let quoted = |line: &str| {
            line.split('\t')
                .map(|cell| format!("\"{}\"", cell.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(",")
        };
        let head = quoted(lines.next().unwrap());
        let rows: Vec<String> = lines.map(quoted).collect();
        let kept = rows.len() * share / 100;
        let text = std::iter::once(head)
            .chain(rows.into_iter().take(kept))
            .collect::<Vec<_>>()
            .join("\n");
        (text.into_bytes(), kept)
    }

    /// A file cut short by a broken download does not replace a good copy (#701). One that is
    /// short because the publisher took rows out is accepted once somebody has counted them.
    #[test]
    fn a_file_with_half_its_rows_is_not_recorded_unless_they_were_counted() {
        let (whole, rows) = libraries(100);
        let copy = dated_copy("libraries", &whole, "2027-01-02", SUM, None).unwrap();
        assert!(copy.contains("# retrieved    2027-01-02\n"));
        assert!(copy.contains(&format!("# sha256       {SUM}\n")));
        assert!(copy.contains("# address      http") && copy.contains("# terms        "));

        let (half, kept) = libraries(50);
        let refused = dated_copy("libraries", &half, "2027-01-02", SUM, None).unwrap_err();
        assert!(
            matches!(&refused, OfflineError::Rows { found, last, .. }
                if *found == kept && *last == rows),
            "{refused}"
        );
        let text = refused.to_string();
        assert!(text.contains(&format!("libraries=FILE={kept}")), "{text}");
        assert!(dated_copy("libraries", &half, "2027-01-02", SUM, Some(kept)).is_ok());
        // A count that is not the file's is a mistake about the file.
        assert!(dated_copy("libraries", &whole, "2027-01-02", SUM, Some(kept)).is_err());
    }

    /// A copy is passed on with the program, so somebody must have read that this is allowed.
    #[test]
    fn a_source_whose_terms_nobody_read_is_not_copied() {
        let refused = dated_copy("hydrocarbon-permits", b"", "2027-01-02", SUM, None).unwrap_err();
        assert!(matches!(refused, OfflineError::Terms(_)), "{refused}");
        for (id, retrieved) in copies() {
            let (_, source) = layer(id).unwrap();
            assert!(
                source.may_be_copied && source.terms != "none stated",
                "{id}"
            );
            assert!(retrieved.as_str() > "2026-", "{id}: {retrieved}");
        }
        assert_eq!(copies().len(), 6);
    }
}

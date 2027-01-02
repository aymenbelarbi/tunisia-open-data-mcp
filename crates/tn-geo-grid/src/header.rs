//! What a grid file says about itself, and which of its blocks holds a cell.
//!
//! The layout is that of TIFF 6.0 and of its 64-bit form, BigTIFF, with the keys of GeoTIFF 1.1
//! and the two tags that GDAL adds. Only the first image of the file is read: the ones after it
//! are smaller copies for drawing.

use crate::block;
use crate::parts::{Lookup, Parts, Span, Step};
use crate::{FIRST_READ, GridError, MAX_BLOCK_BYTES, MAX_DECODED_BYTES};

/// The most entries a header may have. The grids of the layer table have at most 21.
const MAX_ENTRIES: u64 = 256;
/// The longest list or text of one entry that is read whole.
const MAX_ENTRY_BYTES: u64 = 64 * 1024;
/// The most columns or rows. The largest grid of the layer table has 368,640 columns.
const MAX_SIDE: u64 = 4_000_000;
/// The most values one cell may have: the African soil grids have four.
const MAX_SAMPLES: u64 = 16;
/// What is read around a short list or one number of a long one, so that what lies next to it
/// needs no request of its own. A large file keeps its lists after the header, far into it.
const PAGE: u64 = 4096;

/// The pages that hold `wanted`, two at the least: a number may lie across the border of two.
fn pages_around(wanted: Span) -> Span {
    let first = wanted.first / PAGE * PAGE;
    let length = (wanted.first - first)
        .saturating_add(wanted.length)
        .div_ceil(PAGE)
        .max(2)
        .saturating_mul(PAGE);
    Span { first, length }
}

/// What the coordinate of a cell marks.
///
/// Elevation models are often given at points, and maps of land cover by area. Reading one as
/// the other moves the answer by half a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Its upper left corner: the value stands for the area of the cell.
    Corner,
    /// Its centre: the value was taken or computed at that point.
    Centre,
}

/// The reference system in which a grid is laid out. All are on WGS 84.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    /// Latitude and longitude in degrees, EPSG:4326. `x` is the longitude.
    Degrees,
    /// Web Mercator in metres, EPSG:3857.
    WebMercator,
    /// The equal-area grid of EASE-Grid 2.0 in metres, EPSG:6933.
    EqualArea,
    /// Universal Transverse Mercator, northern half, in metres, EPSG:32601 to EPSG:32660.
    UtmNorth {
        /// The zone, from 1 to 60.
        zone: u8,
    },
}

/// A cell, by its column and its row, both counted from 0 at the upper left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cell {
    /// To the right.
    pub column: u32,
    /// Downwards.
    pub row: u32,
}

/// What a cell holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// A value, with the scale and the offset of the file applied.
    Number(f64),
    /// The publisher states that there is none.
    NoData,
}

/// How the numbers are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stored {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
    F64,
}

impl Stored {
    pub(crate) const fn bytes(self) -> u32 {
        match self {
            Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

/// How a block is compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Compression {
    None,
    Deflate,
    Lzw,
}

/// What was done to the numbers of a row before they were compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Predictor {
    None,
    /// Each number is stored as the difference from the one before it.
    Difference,
    /// The same, byte by byte, with the bytes of equal weight next to each other.
    FloatingPoint,
}

/// A list of numbers somewhere in the file: where it starts, how wide a number is, how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct List {
    at: u64,
    wide: u64,
    count: u64,
}

/// What the header of a grid says.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub(crate) little_endian: bool,
    pub(crate) columns: u32,
    pub(crate) rows: u32,
    /// The size of a block in cells. A strip is a block as wide as the grid.
    pub(crate) block_columns: u32,
    pub(crate) block_rows: u32,
    pub(crate) samples: u32,
    /// Whether the values of one cell are stored next to each other, or each in blocks of its own.
    pub(crate) together: bool,
    pub(crate) stored: Stored,
    pub(crate) compression: Compression,
    pub(crate) predictor: Predictor,
    pub(crate) no_data: Option<f64>,
    scale: f64,
    offset: f64,
    anchor: Anchor,
    reference: Reference,
    /// The coordinate that the file ties to a cell, and that cell.
    tie: (f64, f64),
    tied_cell: (f64, f64),
    cell_size: (f64, f64),
    block_offsets: List,
    block_lengths: List,
}

/// Why a reading of the header stops.
enum Halt {
    Needs(Span),
    Refused(GridError),
}

impl From<GridError> for Halt {
    fn from(error: GridError) -> Self {
        Self::Refused(error)
    }
}

fn step<T>(result: Result<T, Halt>) -> Result<Step<T>, GridError> {
    match result {
        Ok(ready) => Ok(Step::Ready(ready)),
        Err(Halt::Needs(span)) => Ok(Step::Needs(span)),
        Err(Halt::Refused(error)) => Err(error),
    }
}

/// Bytes of the file at a place, or the request for them.
///
/// `ask` is what to fetch when they are missing, which may be more than is looked at now.
fn bytes_at<'a, B: AsRef<[u8]>>(
    parts: &'a Parts<B>,
    wanted: Span,
    ask: Span,
    what: &'static str,
) -> Result<&'a [u8], Halt> {
    match parts.look_up(wanted) {
        Lookup::Held(bytes) => Ok(bytes),
        Lookup::Missing => Err(Halt::Needs(ask)),
        Lookup::PastTheEnd => Err(GridError::Truncated(what).into()),
    }
}

/// One entry of the header: its tag, the type of its numbers, how many, and where they are.
#[derive(Debug, Clone, Copy)]
struct Entry {
    tag: u16,
    kind: u16,
    count: u64,
    at: u64,
}

impl Entry {
    /// How many bytes one number of this type takes; `None` for a type that is not one.
    const fn wide(self) -> Option<u64> {
        match self.kind {
            1 | 2 | 6 | 7 => Some(1),
            3 | 8 => Some(2),
            4 | 9 | 11 | 13 => Some(4),
            5 | 10 | 12 | 16 | 17 | 18 => Some(8),
            _ => None,
        }
    }
}

pub(crate) fn unsigned(bytes: &[u8], little_endian: bool) -> u64 {
    let join = |sum: u64, byte: &u8| (sum << 8) | u64::from(*byte);
    if little_endian {
        bytes.iter().rev().fold(0, join)
    } else {
        bytes.iter().fold(0, join)
    }
}

/// The header while it is read.
struct Header<'a, B> {
    parts: &'a Parts<B>,
    little_endian: bool,
    entries: Vec<Entry>,
}

impl<'a, B: AsRef<[u8]>> Header<'a, B> {
    /// Find the entries of the first image.
    fn open(parts: &'a Parts<B>) -> Result<Self, Halt> {
        let start = Span {
            first: 0,
            length: 16,
        };
        let ask = Span {
            first: 0,
            length: FIRST_READ,
        };
        let head = match parts.look_up(start) {
            Lookup::Held(bytes) => bytes,
            Lookup::Missing => return Err(Halt::Needs(ask)),
            Lookup::PastTheEnd => return Err(GridError::NotAGrid.into()),
        };
        let little_endian = match head.get(..2) {
            Some(b"II") => true,
            Some(b"MM") => false,
            _ => return Err(GridError::NotAGrid.into()),
        };
        let number = |from: usize, length: usize| {
            head.get(from..from + length)
                .map_or(0, |bytes| unsigned(bytes, little_endian))
        };
        let wide = match number(2, 2) {
            42 => false,
            43 if number(4, 2) == 8 => true,
            _ => return Err(GridError::NotAGrid.into()),
        };
        let (at, counted, each, inline) = if wide {
            (number(8, 8), 8, 20, 8)
        } else {
            (number(4, 4), 2, 12, 4)
        };
        let count = bytes_at(
            parts,
            Span {
                first: at,
                length: counted,
            },
            // A file whose header is at its end has its lists there too.
            Span {
                first: at,
                length: FIRST_READ,
            },
            "its header",
        )?;
        let count = unsigned(count, little_endian);
        if count > MAX_ENTRIES {
            return Err(GridError::TooLarge {
                property: "the number of entries in the header",
                found: count,
                limit: MAX_ENTRIES,
            }
            .into());
        }
        let first = at.saturating_add(counted);
        let table = Span {
            first,
            length: count * each,
        };
        let table = bytes_at(parts, table, table, "the end of its header")?;
        let entries = table
            .chunks_exact(usize::try_from(each).unwrap_or(20))
            .zip(0_u64..)
            .map(|(entry, index)| {
                let number = |from: usize, length: usize| {
                    entry
                        .get(from..from + length)
                        .map_or(0, |bytes| unsigned(bytes, little_endian))
                };
                let (count, value) = if wide {
                    (number(4, 8), number(12, 8))
                } else {
                    (number(4, 4), number(8, 4))
                };
                let mut entry = Entry {
                    tag: u16::try_from(number(0, 2)).unwrap_or(0),
                    kind: u16::try_from(number(2, 2)).unwrap_or(0),
                    count,
                    at: value,
                };
                // Numbers that fit are in the entry itself, where the address would be.
                let fits = entry
                    .wide()
                    .and_then(|width| width.checked_mul(count))
                    .is_some_and(|bytes| bytes <= inline);
                if fits {
                    entry.at = first + index * each + (each - inline);
                }
                entry
            })
            .collect();
        Ok(Self {
            parts,
            little_endian,
            entries,
        })
    }

    fn entry(&self, tag: u16) -> Option<Entry> {
        self.entries.iter().find(|entry| entry.tag == tag).copied()
    }

    /// The bytes of an entry, all of them.
    fn raw(&self, entry: Entry) -> Result<&'a [u8], Halt> {
        let wide = entry.wide().ok_or(GridError::Damaged(
            "an entry of its header has no known type",
        ))?;
        let length = entry.count.saturating_mul(wide);
        if length > MAX_ENTRY_BYTES {
            return Err(GridError::TooLarge {
                property: "an entry of the header",
                found: length,
                limit: MAX_ENTRY_BYTES,
            }
            .into());
        }
        let span = Span {
            first: entry.at,
            length,
        };
        bytes_at(
            self.parts,
            span,
            pages_around(span),
            "an entry of its header",
        )
    }

    /// The whole numbers of an entry, or none when it is absent.
    fn whole(&self, tag: u16) -> Result<Vec<u64>, Halt> {
        let Some(entry) = self.entry(tag) else {
            return Ok(Vec::new());
        };
        if !matches!(entry.kind, 1 | 3 | 4 | 13 | 16 | 18) {
            return Err(
                GridError::Damaged("an entry that is counted is not a whole number").into(),
            );
        }
        let wide = usize::try_from(entry.wide().unwrap_or(1)).unwrap_or(1);
        Ok(self
            .raw(entry)?
            .chunks_exact(wide)
            .map(|bytes| unsigned(bytes, self.little_endian))
            .collect())
    }

    /// One whole number, or `missing` when the entry is absent.
    fn one(&self, tag: u16, missing: u64) -> Result<u64, Halt> {
        Ok(self.whole(tag)?.first().copied().unwrap_or(missing))
    }

    /// The numbers of an entry of eight-byte fractions.
    fn fractions(&self, tag: u16) -> Result<Vec<f64>, Halt> {
        let Some(entry) = self.entry(tag) else {
            return Ok(Vec::new());
        };
        if entry.kind != 12 {
            return Err(GridError::Damaged("an entry of coordinates is not of fractions").into());
        }
        Ok(self
            .raw(entry)?
            .chunks_exact(8)
            .map(|bytes| f64::from_bits(unsigned(bytes, self.little_endian)))
            .collect())
    }

    fn text(&self, tag: u16) -> Result<Option<String>, Halt> {
        let Some(entry) = self.entry(tag) else {
            return Ok(None);
        };
        let bytes = self.raw(entry)?;
        let text = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
        Ok(Some(String::from_utf8_lossy(text).into_owned()))
    }

    /// Where the offsets or the lengths of the blocks are listed.
    fn list(&self, tags: [u16; 2]) -> Result<List, Halt> {
        let entry = tags
            .into_iter()
            .find_map(|tag| self.entry(tag))
            .ok_or(GridError::Damaged("it has no index of its blocks"))?;
        let wide = match entry.kind {
            3 => 2,
            4 => 4,
            16 => 8,
            _ => {
                return Err(
                    GridError::Damaged("the index of its blocks is not of whole numbers").into(),
                );
            }
        };
        Ok(List {
            at: entry.at,
            wide,
            count: entry.count,
        })
    }
}

fn unsupported(property: &'static str, found: impl ToString) -> GridError {
    GridError::Unsupported {
        property,
        found: found.to_string(),
    }
}

/// A side of the grid or of a block, within the limit and not nothing.
fn side(found: u64, property: &'static str) -> Result<u32, GridError> {
    if found == 0 {
        return Err(GridError::Damaged("it has no columns or no rows"));
    }
    match u32::try_from(found) {
        Ok(side) if found <= MAX_SIDE => Ok(side),
        _ => Err(GridError::TooLarge {
            property,
            found,
            limit: MAX_SIDE,
        }),
    }
}

/// How the numbers are stored, from their width, their kind and how many a cell has.
fn stored(bits: &[u64], kinds: &[u64], samples: u32) -> Result<Stored, GridError> {
    let same = |list: &[u64], missing: u64| {
        let first = list.first().copied().unwrap_or(missing);
        let all = list.iter().all(|one| *one == first);
        (all && (list.len() <= 1 || list.len() == samples as usize)).then_some(first)
    };
    let (Some(bits), Some(kind)) = (same(bits, 1), same(kinds, 1)) else {
        return Err(unsupported(
            "the storage of the values",
            "different for each value of a cell",
        ));
    };
    match (kind, bits) {
        (1, 8) => Ok(Stored::U8),
        (1, 16) => Ok(Stored::U16),
        (1, 32) => Ok(Stored::U32),
        (2, 8) => Ok(Stored::I8),
        (2, 16) => Ok(Stored::I16),
        (2, 32) => Ok(Stored::I32),
        (3, 32) => Ok(Stored::F32),
        (3, 64) => Ok(Stored::F64),
        _ => Err(unsupported(
            "the storage of the values",
            format!("{bits} bits of kind {kind}"),
        )),
    }
}

/// The reference system and the anchor, from the keys of GeoTIFF.
fn georeference(keys: &[u64]) -> Result<(Reference, Anchor), GridError> {
    let key = |wanted: u64| {
        keys.chunks_exact(4).skip(1).find_map(|entry| match entry {
            // A key whose value is in the entry itself, as every code is.
            [id, 0, 1, value] if *id == wanted => Some(*value),
            _ => None,
        })
    };
    let anchor = match key(1025) {
        None | Some(1) => Anchor::Corner,
        Some(2) => Anchor::Centre,
        Some(other) => {
            return Err(unsupported(
                "what a cell stands for",
                format!("code {other}"),
            ));
        }
    };
    let reference = match (key(1024), key(2048), key(3072)) {
        (Some(2), Some(4326), _) => Reference::Degrees,
        (Some(1), _, Some(3857)) => Reference::WebMercator,
        (Some(1), _, Some(6933)) => Reference::EqualArea,
        (Some(1), _, Some(code @ 32_601..=32_660)) => Reference::UtmNorth {
            zone: u8::try_from(code - 32_600).unwrap_or(0),
        },
        (_, geographic, projected) => {
            return Err(match projected.or(geographic) {
                Some(code) => unsupported("the reference system", format!("EPSG:{code}")),
                None => unsupported("the reference system", "not stated"),
            });
        }
    };
    Ok((reference, anchor))
}

/// The scale and the offset that GDAL writes for the value `sample` of a cell, where it does.
///
/// The entry is a short XML text with items such as
/// `<Item name="SCALE" sample="0" role="scale">0.1</Item>`.
fn scale_and_offset(text: &str) -> Result<(f64, f64), GridError> {
    let item = |role: &str, missing: f64| {
        let wanted = format!("role=\"{role}\"");
        for item in text.split("<Item ").skip(1) {
            let Some((attributes, rest)) = item.split_once('>') else {
                continue;
            };
            if !attributes.contains(&wanted) || !attributes.contains("sample=\"0\"") {
                continue;
            }
            let number = rest.split('<').next().unwrap_or_default().trim();
            return match number.parse::<f64>() {
                Ok(number) if number.is_finite() => Ok(number),
                _ => Err(GridError::Damaged(
                    "its scale or its offset is not a number",
                )),
            };
        }
        Ok(missing)
    };
    Ok((item("scale", 1.0)?, item("offset", 0.0)?))
}

impl Grid {
    /// Read the header of a grid from the parts held, or say which bytes it is missing.
    ///
    /// # Errors
    ///
    /// [`GridError`] when the file is not a grid of a kind this crate reads.
    pub fn read<B: AsRef<[u8]>>(parts: &Parts<B>) -> Result<Step<Self>, GridError> {
        step(Self::from_header(parts))
    }

    fn from_header<B: AsRef<[u8]>>(parts: &Parts<B>) -> Result<Self, Halt> {
        let header = Header::open(parts)?;
        let columns = side(header.one(256, 0)?, "the number of columns")?;
        let rows = side(header.one(257, 0)?, "the number of rows")?;
        let samples = header.one(277, 1)?;
        if samples == 0 || samples > MAX_SAMPLES {
            return Err(GridError::TooLarge {
                property: "the number of values in a cell",
                found: samples,
                limit: MAX_SAMPLES,
            }
            .into());
        }
        let samples = u32::try_from(samples).unwrap_or(1);
        let stored = stored(&header.whole(258)?, &header.whole(339)?, samples)?;
        let compression = match header.one(259, 1)? {
            1 => Compression::None,
            5 => Compression::Lzw,
            8 | 32_946 => Compression::Deflate,
            other => {
                return Err(unsupported("the compression", format!("code {other}")).into());
            }
        };
        let predictor = match (header.one(317, 1)?, stored) {
            (1, _) => Predictor::None,
            (2, _) => Predictor::Difference,
            (3, Stored::F32 | Stored::F64) => Predictor::FloatingPoint,
            (other, _) => {
                return Err(
                    unsupported("the preparation of the values", format!("code {other}")).into(),
                );
            }
        };
        let together = match header.one(284, 1)? {
            1 => true,
            2 => false,
            other => {
                return Err(unsupported("the order of the values", format!("code {other}")).into());
            }
        };
        for (tag, property) in [
            (266, "the order of the bits"),
            (274, "the direction of the rows"),
        ] {
            let found = header.one(tag, 1)?;
            if found != 1 {
                return Err(unsupported(property, format!("code {found}")).into());
            }
        }
        let tiled = header.entry(322).is_some();
        let (block_columns, block_rows) = if tiled {
            (
                side(header.one(322, 0)?, "the width of a block")?,
                side(header.one(323, 0)?, "the height of a block")?,
            )
        } else {
            let height = header.one(278, u64::from(rows))?.min(u64::from(rows));
            (columns, side(height, "the height of a block")?)
        };
        let in_block = if together { samples } else { 1 };
        let decoded = u64::from(block_columns)
            .saturating_mul(u64::from(block_rows))
            .saturating_mul(u64::from(in_block) * u64::from(stored.bytes()));
        if decoded > MAX_DECODED_BYTES {
            return Err(GridError::TooLarge {
                property: "a block",
                found: decoded,
                limit: MAX_DECODED_BYTES,
            }
            .into());
        }
        if header.entry(34_264).is_some() {
            return Err(unsupported("the placement of the cells", "a rotation").into());
        }
        let size = header.fractions(33_550)?;
        let tie = header.fractions(33_922)?;
        let (Some([east, south]), Some([column, row, _, x, y])) =
            (size.first_chunk::<2>(), tie.first_chunk::<5>())
        else {
            return Err(unsupported("the placement of the cells", "not stated").into());
        };
        let placed = [east, south, column, row, x, y];
        if placed.iter().any(|number| !number.is_finite()) || *east <= 0.0 || *south <= 0.0 {
            return Err(
                GridError::Damaged("the size or the place of its cells is not a number").into(),
            );
        }
        let (reference, anchor) = georeference(&header.whole(34_735)?)?;
        let (scale, offset) = match header.text(42_112)? {
            Some(text) => scale_and_offset(&text)?,
            None => (1.0, 0.0),
        };
        let no_data = match header.text(42_113)? {
            Some(text) => Some(
                text.trim()
                    .parse()
                    .map_err(|_| GridError::Damaged("its mark for no value is not a number"))?,
            ),
            None => None,
        };
        let grid = Self {
            little_endian: header.little_endian,
            columns,
            rows,
            block_columns,
            block_rows,
            samples,
            together,
            stored,
            compression,
            predictor,
            no_data,
            scale,
            offset,
            anchor,
            reference,
            tie: (*x, *y),
            tied_cell: (*column, *row),
            cell_size: (*east, *south),
            block_offsets: header.list([324, 273])?,
            block_lengths: header.list([325, 279])?,
        };
        let blocks = grid.blocks();
        if grid.block_offsets.count < blocks || grid.block_lengths.count < blocks {
            return Err(GridError::Damaged("its index has fewer blocks than the grid").into());
        }
        Ok(grid)
    }

    /// How many blocks the file has.
    fn blocks(&self) -> u64 {
        let plane = u64::from(self.columns.div_ceil(self.block_columns))
            * u64::from(self.rows.div_ceil(self.block_rows));
        if self.together {
            plane
        } else {
            plane * u64::from(self.samples)
        }
    }

    /// The reference system in which [`Self::cell`] takes its coordinates.
    #[must_use]
    pub const fn reference(&self) -> Reference {
        self.reference
    }

    /// What the coordinate of a cell marks.
    #[must_use]
    pub const fn anchor(&self) -> Anchor {
        self.anchor
    }

    /// The width and the height of a cell, in the units of [`Self::reference`].
    #[must_use]
    pub const fn cell_size(&self) -> (f64, f64) {
        self.cell_size
    }

    /// Columns and rows.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.columns, self.rows)
    }

    /// How many values each cell has.
    #[must_use]
    pub const fn samples(&self) -> u32 {
        self.samples
    }

    /// The cell that the place `x`, `y` is in, or the nearest one where cells are points.
    /// `None` when the place is outside the grid.
    #[must_use]
    pub fn cell(&self, x: f64, y: f64) -> Option<Cell> {
        let half = match self.anchor {
            Anchor::Corner => 0.0,
            Anchor::Centre => 0.5,
        };
        let along = |distance: f64, size: f64, tied: f64, cells: u32| {
            let index = (distance / size + tied + half).floor();
            // False for a value that is not a number.
            let inside = index >= 0.0 && index < f64::from(cells);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            inside.then_some(index as u32)
        };
        Some(Cell {
            column: along(
                x - self.tie.0,
                self.cell_size.0,
                self.tied_cell.0,
                self.columns,
            )?,
            row: along(
                self.tie.1 - y,
                self.cell_size.1,
                self.tied_cell.1,
                self.rows,
            )?,
        })
    }

    /// What a cell holds: the value numbered `sample`, counted from 0, or the bytes needed to
    /// know.
    ///
    /// # Errors
    ///
    /// [`GridError`] when the cell or the sample is not one of the grid, or its block cannot be
    /// read.
    pub fn look_up<B: AsRef<[u8]>>(
        &self,
        parts: &Parts<B>,
        cell: Cell,
        sample: u32,
    ) -> Result<Step<Reading>, GridError> {
        step(self.find(parts, cell, sample))
    }

    fn find<B: AsRef<[u8]>>(
        &self,
        parts: &Parts<B>,
        cell: Cell,
        sample: u32,
    ) -> Result<Reading, Halt> {
        if cell.column >= self.columns || cell.row >= self.rows || sample >= self.samples {
            return Err(GridError::Damaged("the cell asked for is not one of it").into());
        }
        let across = u64::from(self.columns.div_ceil(self.block_columns));
        let down = u64::from(self.rows.div_ceil(self.block_rows));
        let plane = if self.together {
            0
        } else {
            u64::from(sample) * across * down
        };
        let index = plane
            + u64::from(cell.row / self.block_rows) * across
            + u64::from(cell.column / self.block_columns);
        let first = self.indexed(parts, self.block_offsets, index)?;
        let length = self.indexed(parts, self.block_lengths, index)?;
        // A block that was never written: every cell of it is without a value.
        if first == 0 || length == 0 {
            return Ok(Reading::NoData);
        }
        if length > MAX_BLOCK_BYTES {
            return Err(GridError::TooLarge {
                property: "a block",
                found: length,
                limit: MAX_BLOCK_BYTES,
            }
            .into());
        }
        let span = Span { first, length };
        let bytes = bytes_at(parts, span, span, "the block of the cell")?;
        let inside = Cell {
            column: cell.column % self.block_columns,
            row: cell.row % self.block_rows,
        };
        let sample = if self.together { sample } else { 0 };
        let raw = block::value(self, bytes, inside, sample)?;
        Ok(match raw {
            Some(raw) => Reading::Number(raw.mul_add(self.scale, self.offset)),
            None => Reading::NoData,
        })
    }

    /// One number of the index of blocks.
    fn indexed<B: AsRef<[u8]>>(
        &self,
        parts: &Parts<B>,
        list: List,
        index: u64,
    ) -> Result<u64, Halt> {
        let wanted = index
            .checked_mul(list.wide)
            .and_then(|from| list.at.checked_add(from))
            .map(|first| Span {
                first,
                length: list.wide,
            })
            .ok_or(GridError::Damaged("its index lies outside the file"))?;
        let page = pages_around(wanted);
        let bytes = bytes_at(parts, wanted, page, "the index of its blocks")?;
        Ok(unsigned(bytes, self.little_endian))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn the_scale_is_read_from_the_text_that_gdal_writes() {
        // The text in the monthly evapotranspiration grids of FAO, read on 2027-01-01.
        let text = "<GDALMetadata>\n  <Item name=\"OFFSET\" sample=\"0\" role=\"offset\">0</Item>\n  \
                    <Item name=\"SCALE\" sample=\"0\" role=\"scale\">0.100000000000000006</Item>\n\
                    </GDALMetadata>\n";
        assert_eq!(scale_and_offset(text), Ok((0.1, 0.0)));
        assert_eq!(scale_and_offset("<GDALMetadata/>"), Ok((1.0, 0.0)));
        let of_the_second = text.replace("sample=\"0\"", "sample=\"1\"");
        assert_eq!(scale_and_offset(&of_the_second), Ok((1.0, 0.0)));
        let wrong = text.replace("0.100000000000000006", "a tenth");
        assert!(matches!(
            scale_and_offset(&wrong),
            Err(GridError::Damaged(_))
        ));
    }

    #[test]
    fn a_reference_system_that_is_not_admitted_is_named() {
        let keys = |model, geographic, projected| {
            [
                [1, 1, 0, 3],
                [1024, 0, 1, model],
                [2048, 0, 1, geographic],
                [3072, 0, 1, projected],
            ]
            .concat()
        };
        assert_eq!(
            georeference(&keys(2, 4326, 0)),
            Ok((Reference::Degrees, Anchor::Corner))
        );
        assert_eq!(
            georeference(&keys(1, 0, 32_632)),
            Ok((Reference::UtmNorth { zone: 32 }, Anchor::Corner))
        );
        // Carthage / UTM zone 32N, the system of older Tunisian maps.
        let refused = georeference(&keys(1, 4223, 22_332)).expect_err("another datum");
        assert_eq!(
            refused.to_string(),
            "the reference system of the grid is EPSG:22332, which this program does not read"
        );
        assert!(georeference(&[]).is_err());
    }
}

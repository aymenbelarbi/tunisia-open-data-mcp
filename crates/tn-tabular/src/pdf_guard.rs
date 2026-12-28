//! What a PDF would cost the parser, checked before the parser runs.
//!
//! lopdf and pdf-extract can take the whole process down on a file a portal serves, in ways
//! no error handling catches once they start: an allocation the system refuses, a heap
//! that grows until the process is killed, a stack that overflows. This module models what
//! each library would do with the file, and refuses or skips what would cost too much,
//! before either library sees it. It is a model of two libraries, written against lopdf
//! 0.42 and pdf-extract 0.12.1; [What this does not bound](#what-this-does-not-bound)
//! lists where the model stops.
//!
//! # Decompression without a limit (SEC-02, CODE-02)
//!
//! lopdf inflates streams with `read_to_end` and no limit, and it does so before pdf-extract
//! reads a single page: the cross-reference stream while it parses the xref, and every
//! object stream while it loads. A 1,044,286-byte PDF asked for 1 GiB in one allocation and
//! aborted the process; a 1,566,097-byte one reached 3.2 GB of resident memory. No cap
//! applied afterwards can help, because the allocation is the failure.
//!
//! So [`scan_raw`] spends the budget first, on the raw bytes, decoding exactly what lopdf
//! would decode (Flate with lopdf's raw-deflate fallback, LZW, ASCII85, chains of them, and
//! the PNG predictor, whose output is what the next filter in a chain reads) into a sink
//! that stops at the budget.
//!
//! A hook on lopdf's loader would see parsed dictionaries, but only after it has inflated
//! the cross-reference stream. So the scan reads each `N G obj << … >> stream` itself, with
//! a tokenizer that follows lopdf's rules where they decide where a dictionary ends
//! (strings, comments, `#`-escaped names, `N G R` references) and is more permissive than
//! lopdf everywhere else: a dictionary lopdf accepts gives the same `/Filter` here. Every
//! `obj` keyword is parsed forward on its own, because a sequential scan could be thrown
//! out of step by a decoy and lopdf does not read sequentially: it jumps to wherever the
//! xref points. The total work of the scan is capped, the bytes each decoder consumes
//! included, so a file built to make the scan itself expensive is refused.
//!
//! Pictures hold no text, and a report can hold a thousand of them. [`blank_pictures`] overwrites
//! their data first, so that neither the scan nor lopdf ever sees any to inflate. The scan
//! still charges every stream of what is left, so nothing rests on what a stream calls
//! itself.
//!
//! # Parsing without a limit
//!
//! A parsed value costs lopdf far more than its bytes: measured in a release build on
//! 2026-12-07, a number costs 120 bytes, a dictionary entry 210, and an empty array or a
//! one-entry dictionary over 600, because each reserves room for four items. Four megabytes
//! of `[]` became 1.2 GB. lopdf also collects every object it loads into one vector before
//! it removes duplicates, so a cross-reference table that lists one object a thousand
//! times holds it a thousand times.
//!
//! So the scan reads the cross-reference sections the way lopdf does (classic tables, and
//! cross-reference streams with their `/W` widths and `/Index` counts), charges each entry
//! lopdf would store, and charges every object an entry points to at those measured costs,
//! against a budget of its own (`IngestLimits::max_parsed_bytes`). Object streams are
//! charged per index entry, duplicates included, since lopdf parses one object per entry
//! and keeps every copy. A chain of streams whose `/Length` names another object is walked
//! as lopdf would walk it: through an object stream, lopdf forgets which objects it is
//! already reading, so a cycle there never ends.
//!
//! # What the raw bytes cannot show
//!
//! - **Encrypted documents.** lopdf 0.42 decrypts with the empty password while it loads,
//!   and in the same step inflates every object stream a cross-reference stream points
//!   into, with no hook in between. Ciphertext cannot be measured beforehand, so an
//!   encrypted file in which any stream could be read as a cross-reference stream or an
//!   object stream is refused unread (the raw scan reports both facts in [`Structure`],
//!   without relying on offsets a file can disguise). An encrypted file with only classic
//!   `xref` tables loads without inflating anything, and [`check_loaded_streams`] then
//!   measures every stream from lopdf's decrypted objects.
//! - **What a page costs to read.** lopdf joins a page's content streams into one buffer,
//!   and pdf-extract turns it into operations that cost about fifty times its bytes (861 MB
//!   for a 16 MiB page of text operators, release build), parsing until the first byte
//!   that is not an operation. It then draws each XObject the page names, decoding and
//!   parsing it the same way, and loads the fonts the page selects, parsing their
//!   character maps and Type 1 programs. [`check_pages`] reads each content stream as
//!   lopdf would, without building it, and charges a page for what all of that holds; a
//!   page that would hold more than the budget is skipped, and reported, rather than read.
//!   A picture costs its size in the file: its data was overwritten, and lopdf stops at its
//!   first byte.
//!
//! # Recursion without a bottom
//!
//! A stack overflow aborts the process: it is not a panic. pdf-extract follows `/Parent` to
//! inherit page attributes and draws forms by recursing into them, and guards neither; a
//! form that draws itself overflowed the stack on 2026-12-07. Its font parsers recurse once
//! per nested bracket. [`check_pages`] walks the page tree and the forms, and reads every
//! character map and Type 1 program a page uses, refusing nesting deeper than any real
//! document's and character ranges wider than any real font's.
//!
//! # What this does not bound
//!
//! - **CPU time.** pdf-extract decodes a form again every time it is drawn, and lopdf
//!   re-parses an object stream for each compressed object it resolves while loading.
//!   Memory stays within the budget for each of those; the number of repetitions does not.
//!   The guard's own passes are linear in the file: each `/Length` target is resolved once,
//!   and every candidate looked at is charged to the work allowance.
//!   Time is the caller's concern: `tn_mcp_common::off_the_workers` runs this on the
//!   blocking pool and abandons it after its deadline.
//! - **Compact Font Format programs.** pdf-extract parses a `/FontFile3` of subtype
//!   `Type1C` with `cff-parser`, which is not modelled here.
//! - **Exactness.** The costs are measured constants for lopdf 0.42 on a 64-bit target.
//!   They over-count rather than under-count, and the guard was checked against 38
//!   real documents, but a model of another library is only as good as its last
//!   measurement. Running the parser in a child process under an address-space limit is
//!   the complete answer, and an owner decision (#68).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;

use lopdf::{Dictionary, Document, Object, ObjectId};

/// Why a document was refused before it was parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Decoding the streams would produce more than the budget.
    OverBudget {
        /// The budget, in bytes.
        budget: u64,
    },
    /// The objects lopdf would load would take more than the budget once parsed.
    ObjectsTooLarge {
        /// The budget, in bytes.
        budget: u64,
    },
    /// A PNG predictor would allocate rows larger than the budget allows.
    PredictorRow {
        /// Bytes per row the predictor would allocate.
        row_bytes: u128,
    },
    /// No page could be read: each would take more to parse than a page may.
    PageTooLarge {
        /// What reading one page may hold, in bytes.
        page_budget: u64,
    },
    /// The file's structure costs more to check than any real document does.
    StructureTooCostly,
    /// Reading the document would recurse without end, or deeper than any real one.
    Recursion {
        /// What recurses: the page tree, forms drawing forms, a font program.
        what: &'static str,
    },
    /// A font's character map spans more codes than any real font, and the parser writes
    /// each one out.
    FontMap {
        /// Codes the map's ranges span.
        codes: u64,
    },
    /// A font gives glyph widths to more codes than any font has, and the ranges are written
    /// out one by one.
    FontWidths {
        /// Codes the ranges span.
        codes: u64,
    },
    /// A font's character map writes a string for each code that is longer than any real
    /// one, and the parser writes it out again for every glyph a page draws with it.
    FontDestination {
        /// Bytes the destination holds.
        bytes: u64,
    },
}

impl Refusal {
    /// A sentence for the error the caller reads.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::OverBudget { budget } => format!(
                "its compressed streams expand past {budget} bytes; refused before the parser \
                 inflated them"
            ),
            Self::ObjectsTooLarge { budget } => format!(
                "its objects would take more than {budget} bytes once parsed, at the hundreds \
                 of bytes the parser spends on each value; refused before the parser built them"
            ),
            Self::PredictorRow { row_bytes } => format!(
                "a stream asks for a predictor row of {row_bytes} bytes; refused before the \
                 parser allocated it"
            ),
            Self::Recursion { what } => format!(
                "its {what} refers back to itself, or nests deeper than any real document; the \
                 parser would recurse until the stack overflowed, which no error handling can \
                 catch"
            ),
            Self::PageTooLarge { page_budget } => format!(
                "every page that could hold text would take more than {page_budget} bytes to \
                 parse, counting the forms it draws and the fonts it uses; refused before \
                 parsing"
            ),
            Self::StructureTooCostly => {
                "its object syntax costs more to check than any real document's; refused \
                 unparsed"
                    .to_owned()
            }
            Self::FontWidths { codes } => format!(
                "a font's width ranges span {codes} codes, more than any font has; refused \
                 before they were written out"
            ),
            Self::FontDestination { bytes } => format!(
                "a font's character map has a destination of {bytes} bytes for one code, and the \
                 parser writes it out again for every glyph drawn; refused before the font \
                 was read"
            ),
            Self::FontMap { codes } => format!(
                "a font's character map spans {codes} codes, which the parser would write out \
                 one at a time; refused before the font was read"
            ),
        }
    }
}

// --- budgets ------------------------------------------------------------------------------

/// What a meter's budget is spent on, which decides how running out is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spent {
    Decoding,
    Parsing,
}

/// A budget, spent as streams are decoded or objects parsed.
#[derive(Debug)]
pub(crate) struct Meter {
    budget: u64,
    remaining: u64,
    spent: Spent,
}

impl Meter {
    /// A meter for decoded bytes.
    pub(crate) fn new(budget: u64) -> Self {
        Self {
            budget,
            remaining: budget,
            spent: Spent::Decoding,
        }
    }

    /// A meter for what parsed objects hold.
    fn for_parsing(budget: u64) -> Self {
        Self {
            budget,
            remaining: budget,
            spent: Spent::Parsing,
        }
    }

    /// The most a decoder may produce before it is known to be over: one byte past what is
    /// left, so reaching it is proof rather than a coincidence of sizes.
    fn cap(&self) -> usize {
        usize::try_from(self.remaining.saturating_add(1)).unwrap_or(usize::MAX)
    }

    fn refusal(&self) -> Refusal {
        match self.spent {
            Spent::Decoding => Refusal::OverBudget {
                budget: self.budget,
            },
            Spent::Parsing => Refusal::ObjectsTooLarge {
                budget: self.budget,
            },
        }
    }

    pub(crate) fn charge(&mut self, bytes: usize) -> Result<(), Refusal> {
        self.charge_u64(u64::try_from(bytes).unwrap_or(u64::MAX))
    }

    fn charge_u64(&mut self, bytes: u64) -> Result<(), Refusal> {
        if bytes > self.remaining {
            self.remaining = 0;
            return Err(self.refusal());
        }
        self.remaining -= bytes;
        Ok(())
    }

    /// What has been spent so far.
    fn used(&self) -> u64 {
        self.budget - self.remaining
    }

    fn check_row(&self, row_bytes: u128) -> Result<(), Refusal> {
        if row_bytes.saturating_mul(2) > u128::from(self.remaining) {
            return Err(Refusal::PredictorRow { row_bytes });
        }
        Ok(())
    }
}

/// What looking at one candidate entry of an object costs the scan's work allowance.
const CANDIDATE_COST: usize = 8;

/// Spend `bytes` of the scan's work allowance, or refuse once it is gone.
fn spend(work: &mut u64, bytes: usize) -> Result<(), Refusal> {
    let cost = u64::try_from(bytes).unwrap_or(u64::MAX);
    if cost > *work {
        *work = 0;
        return Err(Refusal::StructureTooCostly);
    }
    *work -= cost;
    Ok(())
}

// --- decoding -----------------------------------------------------------------------------

/// The decoders lopdf applies, matched by the exact names it matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    Flate,
    Lzw,
    Ascii85,
    /// Any other name. lopdf fails the whole decode on it and keeps the raw bytes.
    Unsupported,
}

impl Filter {
    fn from_name(name: &[u8]) -> Self {
        match name {
            b"FlateDecode" => Self::Flate,
            b"LZWDecode" => Self::Lzw,
            b"ASCII85Decode" => Self::Ascii85,
            _ => Self::Unsupported,
        }
    }
}

/// The `/DecodeParms` entries lopdf reads, from a direct dictionary only, as lopdf does.
///
/// lopdf applies the one dictionary to every Flate and LZW stage of a chain.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Params {
    predictor: Option<i64>,
    columns: Option<i64>,
    colors: Option<i64>,
    bits_per_component: Option<i64>,
    early_change: Option<i64>,
}

impl Params {
    /// Whether lopdf runs the PNG predictor: predictors 10 to 15 only.
    fn predicts(&self) -> bool {
        (10..=15).contains(&self.predictor.unwrap_or(1))
    }

    /// Colors, bits per component and columns, each clamped as lopdf clamps it.
    fn factors(&self) -> (u128, u128, u128) {
        let factor = |value: Option<i64>, floor: i64, default: i64| {
            u128::from(value.unwrap_or(default).max(floor).unsigned_abs())
        };
        (
            factor(self.colors, 1, 1),
            factor(self.bits_per_component, 8, 8),
            factor(self.columns, 1, 1),
        )
    }

    /// Bytes per row the PNG predictor allocates (twice: this row and the previous one),
    /// or `None` when lopdf would not run it.
    ///
    /// Mirrors `lopdf::Stream::decompress_predictor`. Saturating, so a product too large
    /// for any integer is refused as too large rather than wrapped into a small one.
    fn predictor_row(&self) -> Option<u128> {
        if !self.predicts() {
            return None;
        }
        let (colors, bits, columns) = self.factors();
        Some((colors.saturating_mul(bits) / 8).saturating_mul(columns))
    }

    /// Bytes per pixel and pixels per row, as `decode_frame` takes them.
    fn geometry(&self) -> Option<(usize, usize)> {
        let (colors, bits, columns) = self.factors();
        let bytes_per_pixel = usize::try_from(colors.saturating_mul(bits) / 8).ok()?;
        Some((bytes_per_pixel, usize::try_from(columns).ok()?))
    }
}

/// A writer that counts, keeps only if asked, and fails once the cap is reached.
struct Sink {
    kept: Option<Vec<u8>>,
    len: usize,
    cap: usize,
}

impl Sink {
    fn new(cap: usize, keep: bool) -> Self {
        Self {
            kept: keep.then(Vec::new),
            len: 0,
            cap,
        }
    }
}

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let room = self.cap.saturating_sub(self.len);
        if room == 0 {
            return Err(std::io::Error::other("decode budget reached"));
        }
        let n = buf.len().min(room);
        if let (Some(kept), Some(taken)) = (self.kept.as_mut(), buf.get(..n)) {
            kept.extend_from_slice(taken);
        }
        self.len += n;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What one decoding stage did.
struct Stage {
    /// Input bytes the decoder read.
    consumed: usize,
    /// lopdf's decoder would return an error, failing the whole chain.
    failed: bool,
}

/// Decode `input` the way lopdf would, into a sink that stops at its cap.
///
/// Errors from Flate and LZW are not failures: lopdf keeps whatever was produced before
/// one. The cap reached is likewise a normal return; the caller's charge is what refuses.
fn decode(filter: Filter, input: &[u8], params: &Params, sink: &mut Sink) -> Stage {
    match filter {
        Filter::Flate => {
            let mut rest = input;
            let zlib = std::io::copy(&mut flate2::bufread::ZlibDecoder::new(&mut rest), sink);
            let mut consumed = input.len() - rest.len();
            // lopdf retries as raw deflate, skipping the zlib header, when zlib produced
            // nothing at all; a stream crafted for that path must be measured on it.
            if zlib.is_err() && sink.len == 0 && input.len() > 2 {
                let raw = input.get(2..).unwrap_or_default();
                let mut rest = raw;
                let _ = std::io::copy(&mut flate2::bufread::DeflateDecoder::new(&mut rest), sink);
                consumed = consumed.max(2 + raw.len() - rest.len());
            }
            Stage {
                consumed,
                failed: false,
            }
        }
        Filter::Lzw => {
            let early_change = params.early_change.is_none_or(|v| v != 0);
            let mut decoder = if early_change {
                weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            } else {
                weezl::decode::Decoder::new(weezl::BitOrder::Msb, 8)
            };
            let result = decoder.into_stream(&mut *sink).decode_all(input);
            Stage {
                consumed: result.bytes_read,
                failed: false,
            }
        }
        Filter::Ascii85 => ascii85(input, sink),
        Filter::Unsupported => Stage {
            consumed: 0,
            failed: true,
        },
    }
}

/// lopdf's ASCII85 decoder as a release build runs it, writing into the sink.
///
/// lopdf checks the multiplication and fails on overflow, but adds without a check, and a
/// release build (the workspace does not enable `overflow-checks`) wraps the sum and
/// decodes on. So must this: stopping where lopdf continues would let the rest of the
/// stream through unmeasured.
fn ascii85(input: &[u8], sink: &mut Sink) -> Stage {
    let mut buffer: u32 = 0;
    let mut count = 0_usize;
    let mut consumed = 0;
    let failed = |consumed| Stage {
        consumed,
        failed: true,
    };
    let done = |consumed| Stage {
        consumed,
        failed: false,
    };
    for &ch in input {
        consumed += 1;
        if ch == b'z' {
            if count != 0 {
                return failed(consumed);
            }
            if sink.write_all(&[0, 0, 0, 0]).is_err() {
                return done(consumed);
            }
            continue;
        }
        if ch.is_ascii_whitespace() {
            continue;
        }
        // lopdf strips a final `~>` first; any `~` ends the loop here all the same.
        if !(b'!'..=b'u').contains(&ch) {
            break;
        }
        let Some(next) = buffer.checked_mul(85) else {
            return failed(consumed);
        };
        buffer = next.wrapping_add(u32::from(ch - b'!'));
        count += 1;
        if count == 5 {
            if sink.write_all(&buffer.to_be_bytes()).is_err() {
                return done(consumed);
            }
            buffer = 0;
            count = 0;
        }
    }
    if count > 0 {
        for _ in count..5 {
            let Some(next) = buffer.checked_mul(85) else {
                return failed(consumed);
            };
            buffer = next.wrapping_add(84);
        }
        let bytes = buffer.to_be_bytes();
        let _ = sink.write_all(bytes.get(..count - 1).unwrap_or_default());
    }
    done(consumed)
}

/// Undo the PNG predictor on `data` as lopdf's `decode_frame` does, over the whole rows
/// it would accept. Returns the rows and whether every byte belonged to one; lopdf fails
/// the chain when one does not.
fn unpredict(data: &[u8], bytes_per_pixel: usize, columns: usize) -> (Vec<u8>, bool) {
    let stride = bytes_per_pixel.saturating_mul(columns).saturating_add(1);
    let mut end = 0;
    while let Some(&tag) = data.get(end) {
        if tag > 4 || data.len() - end < stride {
            break;
        }
        end += stride;
    }
    let rows = lopdf::filters::png::decode_frame(
        data.get(..end).unwrap_or_default(),
        bytes_per_pixel,
        columns,
    )
    .unwrap_or_default();
    (rows, end == data.len())
}

/// What decoding one stream came to.
struct Decoded {
    /// The bytes lopdf ends with, when asked to keep them: the last stage's output, or the
    /// raw input when lopdf's decoding fails, since every caller then falls back to it.
    bytes: Option<Vec<u8>>,
    /// lopdf's `decompressed_content` would return an error.
    failed: bool,
}

/// Charge everything decoding `input` per `spec` produces, stage by stage, to `meter`, and
/// the input each decoder reads to `work`.
///
/// Every stage's output is charged, intermediate ones included, because lopdf holds each
/// in memory while it produces the next. A predicted stage is charged twice, for lopdf's
/// two buffers, and its rows, not the raw decoder output, go to the next stage. A stage
/// lopdf cannot decode ends the chain, as it ends lopdf's. A stage that would fail in lopdf
/// is noted but does not end the measurement: the input here may run past the real end of
/// the stream, and measuring on can only count more.
fn expand(
    input: &[u8],
    spec: &StreamSpec,
    meter: &mut Meter,
    work: &mut u64,
    keep: bool,
) -> Result<Decoded, Refusal> {
    let mut current: Option<Vec<u8>> = None;
    let mut failed = false;
    for (index, filter) in spec.filters.iter().enumerate() {
        if *filter == Filter::Unsupported {
            failed = true;
            break;
        }
        let data = current.as_deref().unwrap_or(input);
        let predicted = matches!(filter, Filter::Flate | Filter::Lzw) && spec.params.predicts();
        let last = index + 1 == spec.filters.len();
        let mut sink = Sink::new(meter.cap(), keep || !last || predicted);
        let stage = decode(*filter, data, &spec.params, &mut sink);
        spend(work, stage.consumed)?;
        meter.charge(sink.len)?;
        failed |= stage.failed;
        let mut output = sink.kept;
        if predicted {
            meter.check_row(spec.params.predictor_row().unwrap_or(u128::MAX))?;
            // The predictor writes a second buffer the size of the first.
            meter.charge(sink.len)?;
            if let Some((bytes_per_pixel, columns)) = spec.params.geometry() {
                let (rows, whole) = unpredict(
                    output.as_deref().unwrap_or_default(),
                    bytes_per_pixel,
                    columns,
                );
                failed |= !whole;
                output = Some(rows);
            }
        }
        current = output;
    }
    let bytes = keep.then(|| match current {
        Some(decoded) if !failed => decoded,
        _ => input.to_vec(),
    });
    Ok(Decoded { bytes, failed })
}

// --- the tokenizer ------------------------------------------------------------------------

/// What one stream dictionary says about decoding, as far as lopdf reads it.
#[derive(Debug, Default, PartialEq, Eq)]
struct StreamSpec {
    filters: Vec<Filter>,
    params: Params,
}

/// A parsed value, kept only as far as the checks need.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    Name(Vec<u8>),
    Integer(i64),
    /// `N G R`: the number of the object it refers to.
    Reference(u32),
    Array(Vec<Value>),
    /// An array of more than [`KEPT_ITEMS`] items, measured but not kept.
    LongArray,
    Dictionary(Entries),
    Other,
}

/// A dictionary's entries for the keys [`is_kept`] names. lopdf keeps the last value of a
/// repeated key, and so does this: a repeat replaces the entry.
type Entries = Vec<(Vec<u8>, Value)>;

/// The value of `key`, if kept.
fn get<'e>(entries: &'e [(Vec<u8>, Value)], key: &[u8]) -> Option<&'e Value> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// The dictionary keys any check reads. Values under other keys are measured and dropped,
/// so a hostile dictionary costs the scan nothing to hold.
fn is_kept(key: &[u8]) -> bool {
    matches!(
        key,
        b"Filter"
            | b"DecodeParms"
            | b"Subtype"
            | b"Length"
            | b"W"
            | b"Index"
            | b"Size"
            | b"Type"
            | b"Encrypt"
            | b"First"
            | b"N"
            | b"XRefStm"
            | b"Predictor"
            | b"Columns"
            | b"Colors"
            | b"BitsPerComponent"
            | b"EarlyChange"
    )
}

/// lopdf's whitespace: `b" \t\n\r\0\x0C"`.
fn is_whitespace(c: u8) -> bool {
    b" \t\n\r\0\x0C".contains(&c)
}

fn is_delimiter(c: u8) -> bool {
    b"()<>[]{}/%".contains(&c)
}

fn is_regular(c: u8) -> bool {
    !is_whitespace(c) && !is_delimiter(c)
}

/// Deeper than lopdf's own nesting limit (100), so anything lopdf parses parses here.
const MAX_DEPTH: usize = 128;

/// More items than any array a check reads: a filter chain, `/W`, `/Index`.
const KEPT_ITEMS: usize = 4096;

/// The `lopdf` version the cost constants below were measured against.
#[cfg(test)]
const MEASURED_LOPDF_VERSION: &str = "0.42.0";
/// The `pdf-extract` version the page and font checks were written against.
#[cfg(test)]
const MEASURED_PDF_EXTRACT_VERSION: &str = "0.12.1";
/// The date of the measurement. The procedure for repeating it is in
/// `docs/01-program/SECURITY-MODEL.md`, under "Re-measuring the PDF guard".
#[cfg(test)]
const MEASURED_ON: &str = "2026-12-07";

/// What lopdf 0.42 holds for one parsed value, in bytes, rounded up from measurements of a
/// release build on 2026-12-07: a number 120 bytes, a one-byte name 146, a dictionary entry
/// 210 with its value, an empty array 612 and a one-entry dictionary 664 (nom reserves room
/// for four items in every array, and an index map allocates on its first entry).
const SCALAR_COST: u64 = 128;
/// A name or string: the value and its own allocation, plus one byte per byte.
const BYTES_COST: u64 = 160;
/// An array, before its items.
const ARRAY_COST: u64 = 640;
/// A dictionary, before its entries.
const DICTIONARY_COST: u64 = 512;
/// One dictionary entry beside its value: the map's slot and the key's allocation.
const ENTRY_COST: u64 = 96;
/// A stream object beside its dictionary and content.
const STREAM_COST: u64 = 64;
/// One object lopdf loads, beside its value: the vector lopdf collects objects into before
/// building its map, and the map's slot.
const OBJECT_SLOT_COST: u64 = 320;
/// One object parsed out of an object stream, beside its value: the stream's own map, the
/// vector it is moved into, and the document's map.
const PACKED_SLOT_COST: u64 = 512;
/// One number of an object stream's index, which lopdf collects into a vector first.
const INDEX_NUMBER_COST: u64 = 16;
/// One cross-reference entry in lopdf's map, nodes included.
const XREF_ENTRY_COST: u64 = 64;

/// A cursor over raw bytes that charges every byte it moves past to the scan's work, and
/// every value it parses at what lopdf would hold for it.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Bytes of parsing left for the whole document.
    work: &'a mut u64,
    /// What lopdf would hold for the values parsed so far.
    cost: u64,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], at: usize, work: &'a mut u64) -> Self {
        Self {
            bytes,
            at,
            work,
            cost: 0,
        }
    }

    fn add(&mut self, cost: u64) {
        self.cost = self.cost.saturating_add(cost);
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    fn starts_with(&self, prefix: &[u8]) -> bool {
        self.rest().starts_with(prefix)
    }

    fn advance(&mut self, n: usize) -> Result<(), Refusal> {
        spend(self.work, n)?;
        self.at = self.at.saturating_add(n);
        Ok(())
    }

    /// lopdf's `space`: whitespace and `%` comments that end in an end-of-line.
    fn space(&mut self) -> Result<(), Refusal> {
        loop {
            match self.peek() {
                Some(c) if is_whitespace(c) => self.advance(1)?,
                Some(b'%') => {
                    let Some(eol) = self.rest().iter().position(|&c| c == b'\r' || c == b'\n')
                    else {
                        // A comment with no end-of-line is not a comment to lopdf.
                        return Ok(());
                    };
                    self.advance(eol)?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// A run of ASCII digits, as lopdf's `unsigned_int` reads it.
    fn digits<T: std::str::FromStr>(&mut self) -> Result<Option<T>, Refusal> {
        let rest = self.rest();
        let len = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        if len == 0 {
            return Ok(None);
        }
        let parsed = std::str::from_utf8(rest.get(..len).unwrap_or_default())
            .ok()
            .and_then(|d| d.parse().ok());
        self.advance(len)?;
        Ok(parsed)
    }

    /// A name after its `/`, with `#xx` escapes decoded as lopdf decodes them.
    fn name(&mut self) -> Result<Vec<u8>, Refusal> {
        self.advance(1)?;
        let mut name = Vec::new();
        loop {
            match self.peek() {
                Some(b'#') => {
                    let hex = self
                        .bytes
                        .get(self.at + 1..self.at + 3)
                        .and_then(|h| std::str::from_utf8(h).ok())
                        .and_then(|h| u8::from_str_radix(h, 16).ok());
                    let Some(byte) = hex else { return Ok(name) };
                    name.push(byte);
                    self.advance(3)?;
                }
                Some(c) if is_regular(c) => {
                    name.push(c);
                    self.advance(1)?;
                }
                _ => return Ok(name),
            }
        }
    }

    /// Skip a literal string, nesting and backslash escapes included.
    fn literal_string(&mut self) -> Result<(), Refusal> {
        self.advance(1)?;
        let mut depth = 1_usize;
        while let Some(c) = self.peek() {
            match c {
                b'\\' => self.advance(2)?,
                b'(' => {
                    depth += 1;
                    self.advance(1)?;
                }
                b')' => {
                    self.advance(1)?;
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => self.advance(1)?,
            }
        }
        Ok(())
    }

    /// A regular token: a number, a reference, a keyword.
    fn token(&mut self) -> Result<Value, Refusal> {
        let rest = self.rest();
        let len = rest
            .iter()
            .position(|&c| !is_regular(c))
            .unwrap_or(rest.len());
        let token = rest.get(..len).unwrap_or_default();
        self.advance(len)?;
        self.add(SCALAR_COST);
        let Some(number) = std::str::from_utf8(token)
            .ok()
            .and_then(|t| t.parse::<i64>().ok())
        else {
            return Ok(Value::Other);
        };
        // lopdf tries `N G R` before a number, so `/Length 12 0 R` is a reference, not 12.
        if token.iter().all(u8::is_ascii_digit)
            && let Ok(object) = u32::try_from(number)
        {
            let mark = self.at;
            if self.reference_tail()? {
                return Ok(Value::Reference(object));
            }
            self.at = mark;
        }
        Ok(Value::Integer(number))
    }

    /// The ` G R` after a reference's object number.
    fn reference_tail(&mut self) -> Result<bool, Refusal> {
        self.space()?;
        if self.digits::<u16>()?.is_none() {
            return Ok(false);
        }
        self.space()?;
        if self.peek() == Some(b'R') {
            self.advance(1)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// One value. Arrays and dictionaries are kept only when `keep` is set, and then only
    /// as far as a check reads them.
    fn value(&mut self, depth: usize, keep: bool) -> Result<Option<Value>, Refusal> {
        if depth == 0 {
            return Ok(None);
        }
        let value = match self.peek() {
            None => return Ok(None),
            Some(b'/') => {
                let name = self.name()?;
                self.add(BYTES_COST.saturating_add(name.len() as u64));
                Value::Name(name)
            }
            Some(b'(') => {
                let start = self.at;
                self.literal_string()?;
                self.add(BYTES_COST.saturating_add((self.at - start) as u64));
                Value::Other
            }
            Some(b'<') if self.starts_with(b"<<") => match self.dictionary(depth - 1, keep)? {
                Some(entries) if keep => Value::Dictionary(entries),
                Some(_) => Value::Other,
                None => return Ok(None),
            },
            Some(b'<') => {
                let rest = self.rest();
                let end = rest
                    .iter()
                    .position(|&c| c == b'>')
                    .map_or(rest.len(), |p| p + 1);
                self.advance(end)?;
                self.add(BYTES_COST.saturating_add(end as u64 / 2));
                Value::Other
            }
            Some(b'[') => {
                self.advance(1)?;
                self.add(ARRAY_COST);
                let mut items = Vec::new();
                let mut long = false;
                loop {
                    self.space()?;
                    match self.peek() {
                        Some(b']') => {
                            self.advance(1)?;
                            break;
                        }
                        None => return Ok(None),
                        Some(_) => match self.value(depth - 1, keep)? {
                            Some(item) if keep && items.len() < KEPT_ITEMS => items.push(item),
                            Some(_) => long = keep,
                            None => return Ok(None),
                        },
                    }
                }
                match (keep, long) {
                    (false, _) => Value::Other,
                    (true, true) => Value::LongArray,
                    (true, false) => Value::Array(items),
                }
            }
            Some(c) if is_regular(c) => self.token()?,
            // A stray delimiter (`)`, `>`, `{`, `}`): skip it rather than fail, which is
            // more permissive than lopdf and so can only ever see more streams.
            Some(_) => {
                self.advance(1)?;
                Value::Other
            }
        };
        Ok(Some(value))
    }

    /// A dictionary from its `<<`. Keys that are not names are skipped, so a stray token
    /// does not derail the keys after it.
    fn dictionary(&mut self, depth: usize, keep: bool) -> Result<Option<Entries>, Refusal> {
        self.advance(2)?;
        self.add(DICTIONARY_COST);
        let mut entries = Entries::new();
        loop {
            self.space()?;
            if self.starts_with(b">>") {
                self.advance(2)?;
                return Ok(Some(entries));
            }
            let before = self.cost;
            let Some(key) = self.value(depth, false)? else {
                return Ok(None);
            };
            let Value::Name(key) = key else { continue };
            // A key is not a value of its own: its slot and allocation, not an object.
            self.cost = before.saturating_add(ENTRY_COST + key.len() as u64);
            self.space()?;
            if self.starts_with(b">>") {
                self.advance(2)?;
                return Ok(Some(entries));
            }
            let kept = keep && is_kept(&key);
            let Some(value) = self.value(depth, kept)? else {
                return Ok(None);
            };
            if kept {
                if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
                    slot.1 = value;
                } else {
                    entries.push((key, value));
                }
            }
        }
    }
}

/// Read a stream dictionary's decoding entries the way lopdf's `Stream` reads them.
fn spec_of(entries: &[(Vec<u8>, Value)]) -> Result<StreamSpec, Refusal> {
    let filters = match get(entries, b"Filter") {
        Some(Value::Name(name)) => vec![Filter::from_name(name)],
        Some(Value::Array(items)) => {
            if items.iter().all(|i| matches!(i, Value::Name(_))) {
                items
                    .iter()
                    .filter_map(|i| match i {
                        Value::Name(n) => Some(Filter::from_name(n)),
                        _ => None,
                    })
                    .collect()
            } else {
                // lopdf's `filters()` fails on an array holding a non-name, and the stream
                // is then used undecoded.
                Vec::new()
            }
        }
        // No real chain is thousands of filters long; one that is cannot be followed here.
        Some(Value::LongArray) => return Err(Refusal::StructureTooCostly),
        _ => Vec::new(),
    };
    let mut params = Params::default();
    if let Some(Value::Dictionary(decode)) = get(entries, b"DecodeParms") {
        let int = |key: &[u8]| match get(decode, key) {
            Some(Value::Integer(i)) => Some(*i),
            _ => None,
        };
        params = Params {
            predictor: int(b"Predictor"),
            columns: int(b"Columns"),
            colors: int(b"Colors"),
            bits_per_component: int(b"BitsPerComponent"),
            early_change: int(b"EarlyChange"),
        };
    }
    Ok(StreamSpec { filters, params })
}

/// From just past a dictionary's `>>`: where the stream data starts, if the dictionary is
/// followed by `stream` as lopdf's grammar has it.
fn stream_data_start(cursor: &mut Cursor<'_>) -> Result<Option<usize>, Refusal> {
    cursor.space()?;
    if !cursor.starts_with(b"stream") {
        return Ok(None);
    }
    cursor.advance(6)?;
    // `space0` then one end-of-line, exactly as lopdf requires.
    while matches!(cursor.peek(), Some(b' ' | b'\t')) {
        cursor.advance(1)?;
    }
    if cursor.starts_with(b"\r\n") {
        cursor.advance(2)?;
    } else if matches!(cursor.peek(), Some(b'\n' | b'\r')) {
        cursor.advance(1)?;
    } else {
        return Ok(None);
    }
    Ok(Some(cursor.at))
}

/// The dictionary at the cursor, if one opens there after whitespace.
fn dictionary_after(cursor: &mut Cursor<'_>) -> Result<Option<Entries>, Refusal> {
    cursor.space()?;
    if !cursor.starts_with(b"<<") {
        return Ok(None);
    }
    cursor.dictionary(MAX_DEPTH, true)
}

/// A stream's data as lopdf reads it: `/Length` bytes when the length is direct. When it is
/// not, to the end of the file: each decoder stops at the end of its own encoding, and
/// reading further can only count more, never less.
fn stream_data<'b>(bytes: &'b [u8], data_start: usize, entries: &[(Vec<u8>, Value)]) -> &'b [u8] {
    let rest = bytes.get(data_start..).unwrap_or_default();
    match get(entries, b"Length") {
        Some(Value::Integer(n)) if *n >= 0 => {
            let n = usize::try_from(*n).unwrap_or(usize::MAX).min(rest.len());
            rest.get(..n).unwrap_or(rest)
        }
        _ => rest,
    }
}

// --- the raw scan -------------------------------------------------------------------------

/// What the raw scan learned about the file's structure, beyond the budget it charged.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Structure {
    /// Some trailer or cross-reference dictionary has an `/Encrypt` entry.
    pub(crate) encrypted: bool,
    /// Some stream could be read as a cross-reference stream (it has `/W`) or is typed as
    /// one or as an object stream, or some trailer names a cross-reference stream. Only a
    /// cross-reference stream can point into object streams, which is what an encrypted
    /// load inflates unmeasured. Decided from the dictionaries alone, because offsets can
    /// be disguised: a signed `startxref`, or bytes before `%PDF-`, which lopdf skips.
    pub(crate) xref_stream: bool,
}

/// Widest cross-reference field any real file needs: an eight-byte offset. lopdf allocates
/// a buffer of each width before it reads a single entry.
const MAX_FIELD_WIDTH: i64 = 8;

/// How many streams deep lopdf may be sent resolving `/Length` references.
///
/// Reading a stream whose `/Length` is `12 0 R` reads object 12 first, inside the same
/// parse; if object 12 sits in an object stream, that stream is read first, and so on.
/// Real files go one or two deep. Through an object stream lopdf forgets which objects it
/// is already reading, so a cycle there recursed until the stack overflowed.
const MAX_LENGTH_CHAIN: usize = 16;

/// What the scan collects for the checks that follow it.
#[derive(Debug, Default)]
struct Found {
    encrypted: bool,
    xref_stream: bool,
    /// Every in-use entry of every cross-reference section: object number and offset.
    normal: Vec<(u32, u32)>,
    /// Every compressed entry: object number and the object stream holding it.
    compressed: Vec<(u32, u32)>,
    /// Integer objects inside object streams, by number: the largest, when repeated.
    packed_integers: HashMap<u32, i64>,
}

impl Found {
    fn note(&mut self, entries: &[(Vec<u8>, Value)], stream: bool) {
        self.encrypted |= get(entries, b"Encrypt").is_some();
        self.xref_stream |= get(entries, b"XRefStm").is_some();
        if stream {
            let typed =
                |name: &[u8]| matches!(get(entries, b"Type"), Some(Value::Name(n)) if n == name);
            self.xref_stream |= get(entries, b"W").is_some() || typed(b"XRef") || typed(b"ObjStm");
        }
    }
}

/// A cross-reference stream's layout, as lopdf's `decode_xref_stream` reads it.
struct XrefStream {
    widths: [usize; 3],
    /// `/Index` pairs: first object number and count.
    sections: Vec<(i64, i64)>,
}

impl XrefStream {
    /// The layout, if lopdf would decode this dictionary's stream as cross-references.
    fn of(entries: &[(Vec<u8>, Value)]) -> Result<Option<Self>, Refusal> {
        let integers = |items: &[Value]| {
            items
                .iter()
                .map(|i| match i {
                    Value::Integer(n) => Some(*n),
                    _ => None,
                })
                .collect::<Option<Vec<i64>>>()
        };
        let widths = match get(entries, b"W") {
            Some(Value::Array(items)) => integers(items),
            Some(Value::LongArray) => return Err(Refusal::StructureTooCostly),
            _ => None,
        };
        let Some(widths) = widths else {
            return Ok(None);
        };
        let ([w0, w1, w2, ..], Some(Value::Integer(size))) =
            (widths.as_slice(), get(entries, b"Size"))
        else {
            return Ok(None);
        };
        if [w0, w1, w2].iter().any(|w| w.is_negative()) {
            return Ok(None);
        }
        if [w0, w1, w2].iter().any(|w| **w > MAX_FIELD_WIDTH) {
            return Err(Refusal::StructureTooCostly);
        }
        let index = match get(entries, b"Index") {
            Some(Value::Array(items)) => integers(items).unwrap_or_else(|| vec![0, *size]),
            Some(Value::LongArray) => return Err(Refusal::StructureTooCostly),
            _ => vec![0, *size],
        };
        let width = |w: &i64| usize::try_from(*w).unwrap_or(usize::MAX);
        Ok(Some(Self {
            widths: [width(w0), width(w1), width(w2)],
            sections: index
                .chunks_exact(2)
                .filter_map(|pair| match pair {
                    [start, count] => Some((*start, *count)),
                    _ => None,
                })
                .collect(),
        }))
    }

    /// Read the entries lopdf would insert, charging each one.
    ///
    /// Each iteration is charged whether or not it inserts, so `/W [0 0 0]`, which reads no
    /// bytes per entry, is refused at the budget instead of counting to `/Size`.
    fn read(&self, decoded: &Decoded, meter: &mut Meter, found: &mut Found) -> Result<(), Refusal> {
        // lopdf decompresses with `?`: a stream it cannot decode is no cross-reference.
        if decoded.failed {
            return Ok(());
        }
        let content = decoded.bytes.as_deref().unwrap_or_default();
        let mut at = 0_usize;
        let [w0, w1, w2] = self.widths;
        for &(start, count) in &self.sections {
            let mut j: i64 = 0;
            while j < count {
                meter.charge_u64(XREF_ENTRY_COST)?;
                let number = start.wrapping_add(j) as u32;
                let kind = if w0 > 0 {
                    match read_big_endian(content, &mut at, w0) {
                        Some(kind) => kind,
                        None => return Ok(()),
                    }
                } else {
                    1
                };
                if matches!(kind, 0..=2) {
                    let (Some(field), Some(_)) = (
                        read_big_endian(content, &mut at, w1),
                        read_big_endian(content, &mut at, w2),
                    ) else {
                        return Ok(());
                    };
                    match kind {
                        1 => found.normal.push((number, field)),
                        2 => found.compressed.push((number, field)),
                        _ => {}
                    }
                }
                j += 1;
            }
        }
        Ok(())
    }
}

/// lopdf's `read_big_endian_integer`: `width` bytes into a `u32`, high bytes shifted out.
fn read_big_endian(content: &[u8], at: &mut usize, width: usize) -> Option<u32> {
    let field = content.get(*at..at.checked_add(width)?)?;
    *at += width;
    Some(
        field
            .iter()
            .fold(0_u32, |value, &byte| (value << 8) | u32::from(byte)),
    )
}

/// Read a classic `xref` table from just past its keyword, as lopdf's `xref` parser does,
/// charging each entry.
fn read_xref_table(
    bytes: &[u8],
    from: usize,
    meter: &mut Meter,
    work: &mut u64,
    found: &mut Found,
) -> Result<(), Refusal> {
    let mut cursor = Cursor::new(bytes, from, work);
    // `xref`, an optional space, an end-of-line.
    if cursor.starts_with(b" ") {
        cursor.advance(1)?;
    }
    if !eol(&mut cursor)? {
        return Ok(());
    }
    loop {
        // A section: `start count`, an optional space, an end-of-line.
        let Some(start) = cursor.digits::<usize>()? else {
            return Ok(());
        };
        if !cursor.starts_with(b" ") {
            return Ok(());
        }
        cursor.advance(1)?;
        if cursor.digits::<u32>()?.is_none() {
            return Ok(());
        }
        if cursor.starts_with(b" ") {
            cursor.advance(1)?;
        }
        if !eol(&mut cursor)? {
            return Ok(());
        }
        // Entries, as many as parse: lopdf ignores the count.
        let mut index = 0_usize;
        loop {
            let mark = cursor.at;
            let Some(entry) = xref_entry(&mut cursor)? else {
                cursor.at = mark;
                break;
            };
            meter.charge_u64(XREF_ENTRY_COST)?;
            if entry.in_use && u16::try_from(entry.generation).is_ok() {
                found
                    .normal
                    .push((start.wrapping_add(index) as u32, entry.offset));
            }
            index += 1;
        }
    }
}

/// One classic cross-reference entry.
struct XrefEntry {
    offset: u32,
    generation: u32,
    in_use: bool,
}

/// `offset generation n|f` and lopdf's two-byte end of entry.
fn xref_entry(cursor: &mut Cursor<'_>) -> Result<Option<XrefEntry>, Refusal> {
    let Some(offset) = cursor.digits::<u32>()? else {
        return Ok(None);
    };
    if !cursor.starts_with(b" ") {
        return Ok(None);
    }
    cursor.advance(1)?;
    let Some(generation) = cursor.digits::<u32>()? else {
        return Ok(None);
    };
    if !cursor.starts_with(b" ") {
        return Ok(None);
    }
    cursor.advance(1)?;
    let in_use = match cursor.peek() {
        Some(b'n') => true,
        Some(b'f') => false,
        _ => return Ok(None),
    };
    cursor.advance(1)?;
    if cursor.starts_with(b" \r") || cursor.starts_with(b" \n") || cursor.starts_with(b"\r\n") {
        cursor.advance(2)?;
        return Ok(Some(XrefEntry {
            offset,
            generation,
            in_use,
        }));
    }
    Ok(None)
}

/// lopdf's `eol`: `\r\n`, `\n` or `\r`.
fn eol(cursor: &mut Cursor<'_>) -> Result<bool, Refusal> {
    if cursor.starts_with(b"\r\n") {
        cursor.advance(2)?;
    } else if matches!(cursor.peek(), Some(b'\n' | b'\r')) {
        cursor.advance(1)?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// Parse an object stream's objects as lopdf's `ObjectStream::new` does, one per index
/// entry, and charge each to `parsed`.
///
/// lopdf keeps every one, so an index that names one offset a thousand times costs a
/// thousand copies, and is charged as such. lopdf parses with the content still compressed
/// when it cannot decode it, and so does this.
fn read_object_stream(
    decoded: &Decoded,
    first: usize,
    parsed: &mut Meter,
    work: &mut u64,
    found: &mut Found,
) -> Result<(), Refusal> {
    let content = decoded.bytes.as_deref().unwrap_or_default();
    if content.is_empty() {
        return Ok(());
    }
    // Reading the stream once costs about its size; a duplicated index costs more.
    *work = work.saturating_add((content.len() as u64).saturating_mul(2));
    let Some(Ok(index)) = content.get(..first).map(std::str::from_utf8) else {
        return Ok(());
    };
    let mut numbers = index.split_whitespace();
    while let Some(number) = numbers.next() {
        let Some(offset) = numbers.next() else {
            parsed.charge_u64(INDEX_NUMBER_COST)?;
            break;
        };
        parsed.charge_u64(2 * INDEX_NUMBER_COST)?;
        let (Ok(number), Ok(offset)) = (number.parse::<u32>(), offset.parse::<u32>()) else {
            continue;
        };
        let Some(start) = first.checked_add(offset as usize) else {
            continue;
        };
        let Some(tail) = content.get(start..) else {
            continue;
        };
        let blank = tail.iter().take_while(|c| c.is_ascii_whitespace()).count();
        spend(work, blank)?;
        let mut cursor = Cursor::new(content, start + blank, work);
        let Some(value) = cursor.value(MAX_DEPTH, false)? else {
            continue;
        };
        parsed.charge_u64(cursor.cost.saturating_add(PACKED_SLOT_COST))?;
        if let Value::Integer(n) = value {
            let slot = found.packed_integers.entry(number).or_insert(n);
            *slot = (*slot).max(n);
        }
    }
    Ok(())
}

/// How a stream object gives its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LengthRule {
    Direct(i64),
    Reference(u32),
    Missing,
}

/// One object as lopdf would load it from an offset.
#[derive(Debug, Clone, Copy)]
struct Loaded {
    /// What its value holds once parsed, stream content aside.
    cost: u64,
    /// Its value, when that is an integer: a `/Length` elsewhere may name it.
    integer: Option<i64>,
    /// Where its stream data starts, and how its length is given.
    stream: Option<(usize, LengthRule)>,
}

/// Parse the object at `position` as lopdf's `_indirect_object` would.
fn object_at(bytes: &[u8], position: usize, work: &mut u64) -> Result<Option<Loaded>, Refusal> {
    let mut cursor = Cursor::new(bytes, position, work);
    cursor.space()?;
    if cursor.digits::<u32>()?.is_none() {
        return Ok(None);
    }
    cursor.space()?;
    if cursor.digits::<u16>()?.is_none() {
        return Ok(None);
    }
    cursor.space()?;
    if !cursor.starts_with(b"obj") {
        return Ok(None);
    }
    cursor.advance(3)?;
    cursor.space()?;
    let Some(value) = cursor.value(MAX_DEPTH, true)? else {
        return Ok(None);
    };
    let mut loaded = Loaded {
        cost: cursor.cost,
        integer: None,
        stream: None,
    };
    match value {
        Value::Integer(n) => loaded.integer = Some(n),
        Value::Dictionary(entries) => {
            if let Some(data_start) = stream_data_start(&mut cursor)? {
                let rule = match get(&entries, b"Length") {
                    Some(Value::Integer(n)) => LengthRule::Direct(*n),
                    Some(Value::Reference(target)) => LengthRule::Reference(*target),
                    _ => LengthRule::Missing,
                };
                loaded.cost = loaded.cost.saturating_add(STREAM_COST);
                loaded.stream = Some((data_start, rule));
            }
        }
        _ => {}
    }
    Ok(Some(loaded))
}

/// What a picture's data is overwritten with.
///
/// No decoder accepts it as a first byte: not zlib, and not the raw deflate lopdf falls back
/// to, whose block type 3 does not exist; not LZW, whose first code would be 511; not
/// ASCII85. Read as page operations, where data that fails to decode ends up, it stops the
/// parser at once.
const BLANK: u8 = 0xFF;

/// The file with the data of its pictures overwritten, at the same length, so that every
/// offset in it still holds.
///
/// No text comes from a picture, and a report can hold a thousand of them: 14 of 29 monthly
/// energy reports were refused for what theirs expand to (#558).
///
/// Leaving pictures out of the count would not do. lopdf inflates whatever `startxref` or a
/// compressed entry points at, before it looks at what the stream calls itself, so a bomb
/// that calls itself a picture took 1 GiB in a test. Here both this guard and lopdf are given
/// the overwritten file, and [`scan_raw`] charges every stream of it, pictures included. A
/// stream that is not a picture but says it is loses its data, whatever it is used for.
///
/// # Errors
///
/// [`Refusal`] when looking for the pictures costs more than eight times the file plus a
/// mebibyte.
pub(crate) fn blank_pictures(bytes: &[u8]) -> Result<Cow<'_, [u8]>, Refusal> {
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let mut work = len.saturating_mul(8).saturating_add(1 << 20);
    let mut pictures: Vec<std::ops::Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(at) = find(bytes, from, b"obj") {
        from = at + 3;
        if at >= 3 && bytes.get(at - 3..at) == Some(b"end") {
            continue;
        }
        let mut cursor = Cursor::new(bytes, at + 3, &mut work);
        let Some(entries) = dictionary_after(&mut cursor)? else {
            continue;
        };
        if !matches!(get(&entries, b"Subtype"), Some(Value::Name(name)) if name == b"Image") {
            continue;
        }
        let Some(start) = stream_data_start(&mut cursor)? else {
            continue;
        };
        // To the length the dictionary gives when `endstream` follows it, and otherwise to the
        // first `endstream`: a wrong length must not blank the objects after the picture.
        let given = start + stream_data(bytes, start, &entries).len();
        let end = if ends_a_stream(bytes, given) {
            given
        } else {
            let end = find(bytes, start, b"endstream").unwrap_or(bytes.len());
            spend(&mut work, end - start)?;
            end
        };
        pictures.push(start..end);
        from = end;
    }
    if pictures.is_empty() {
        return Ok(Cow::Borrowed(bytes));
    }
    let mut blanked = bytes.to_vec();
    for picture in pictures {
        if let Some(data) = blanked.get_mut(picture) {
            data.fill(BLANK);
        }
    }
    Ok(Cow::Owned(blanked))
}

/// Whether `endstream` stands at `at`, after the end of line a writer puts before it.
fn ends_a_stream(bytes: &[u8], at: usize) -> bool {
    let rest = bytes.get(at..).unwrap_or_default();
    let blank = rest
        .iter()
        .take(4)
        .take_while(|c| is_whitespace(**c))
        .count();
    rest.get(blank..)
        .is_some_and(|rest| rest.starts_with(b"endstream"))
}

/// Charge every stream in the raw file to `meter`, as lopdf would decode it, and every
/// object lopdf would load to `parse_budget`, and report what the file's structure says
/// about encryption and cross-reference streams.
///
/// # Errors
///
/// [`Refusal`] as soon as either budget is spent, a predictor row would not fit in what is
/// left, a cross-reference stream asks for absurd field widths, a chain of `/Length`
/// references would recurse too deep, or the scan has cost more than eight times the
/// file plus a mebibyte.
pub(crate) fn scan_raw(
    bytes: &[u8],
    meter: &mut Meter,
    parse_budget: u64,
) -> Result<Structure, Refusal> {
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let mut work = len.saturating_mul(8).saturating_add(1 << 20);
    let mut parsed = Meter::for_parsing(parse_budget);
    let mut found = Found::default();

    // Every `obj`: decode its stream, if any, and read it if lopdf would read it as
    // cross-references or as an object stream.
    let mut from = 0;
    while let Some(at) = find(bytes, from, b"obj") {
        from = at + 3;
        if at >= 3 && bytes.get(at - 3..at) == Some(b"end") {
            continue;
        }
        let mut cursor = Cursor::new(bytes, at + 3, &mut work);
        let Some(entries) = dictionary_after(&mut cursor)? else {
            continue;
        };
        let data_start = stream_data_start(&mut cursor)?;
        found.note(&entries, data_start.is_some());
        let Some(data_start) = data_start else {
            continue;
        };
        let data = stream_data(bytes, data_start, &entries);
        let spec = spec_of(&entries)?;
        let xref = XrefStream::of(&entries)?;
        // `ObjectStream::new` needs a direct `/First` and `/N`, and nothing else.
        let packed = match (get(&entries, b"First"), get(&entries, b"N")) {
            (Some(Value::Integer(first)), Some(Value::Integer(_))) => usize::try_from(*first).ok(),
            _ => None,
        };
        let keep = xref.is_some() || packed.is_some();
        if spec.filters.is_empty() && !keep {
            continue;
        }
        let decoded = expand(data, &spec, meter, &mut work, keep)?;
        if let Some(xref) = xref {
            xref.read(&decoded, meter, &mut found)?;
        }
        if let Some(first) = packed {
            read_object_stream(&decoded, first, &mut parsed, &mut work, &mut found)?;
        }
    }

    // Classic trailers are not objects, so they are found by their own keyword.
    let mut from = 0;
    while let Some(at) = find(bytes, from, b"trailer") {
        from = at + 7;
        let mut cursor = Cursor::new(bytes, at + 7, &mut work);
        if let Some(entries) = dictionary_after(&mut cursor)? {
            found.note(&entries, false);
        }
    }

    // Classic cross-reference tables, wherever they are.
    let mut from = 0;
    while let Some(at) = find(bytes, from, b"xref") {
        from = at + 4;
        if at >= 5 && bytes.get(at - 5..at) == Some(b"start") {
            continue;
        }
        read_xref_table(bytes, at + 4, meter, &mut work, &mut found)?;
    }

    charge_loaded_objects(bytes, &mut found, &mut parsed, &mut work)?;

    Ok(Structure {
        encrypted: found.encrypted,
        xref_stream: found.xref_stream,
    })
}

/// Charge each object lopdf would load, and check the `/Length` chains it would follow.
///
/// Entries come from every cross-reference section in the file, current or not, and for
/// each object number the costliest of its candidates is charged: lopdf keeps one entry
/// per number, and which one depends on offsets a file can disguise.
fn charge_loaded_objects(
    bytes: &[u8],
    found: &mut Found,
    parsed: &mut Meter,
    work: &mut u64,
) -> Result<(), Refusal> {
    // lopdf's offsets count from the first `%PDF-`.
    let base = find(bytes, 0, b"%PDF-").unwrap_or(0);
    found.normal.sort_unstable();
    found.normal.dedup();

    let mut at_offset: HashMap<u32, Option<Loaded>> = HashMap::new();
    for &(_, offset) in &found.normal {
        if let std::collections::hash_map::Entry::Vacant(slot) = at_offset.entry(offset) {
            let loaded = match base.checked_add(offset as usize) {
                Some(position) if position < bytes.len() => object_at(bytes, position, work)?,
                _ => None,
            };
            slot.insert(loaded);
        }
    }
    let normal = &found.normal;
    let packed_integers = &found.packed_integers;
    let loaded_at = |offset: u32| at_offset.get(&offset).copied().flatten();
    let candidates = |number: u32| {
        let start = normal.partition_point(|&(n, _)| n < number);
        normal
            .get(start..)
            .unwrap_or_default()
            .iter()
            .take_while(move |&&(n, _)| n == number)
            .map(|&(_, offset)| offset)
    };
    // What a `/Length` reference resolves to: the largest integer any candidate holds.
    //
    // Each target is resolved once and remembered, and every candidate looked at is charged
    // to the work allowance. Resolved per stream, a table that lists one object n times and
    // n streams that name it was n squared: 20,000 of each took 85 s in a debug build (#208).
    let mut resolved: HashMap<u32, Option<i64>> = HashMap::new();
    let mut resolve = |target: u32, work: &mut u64| -> Result<Option<i64>, Refusal> {
        if let Some(&known) = resolved.get(&target) {
            return Ok(known);
        }
        let mut largest = packed_integers.get(&target).copied();
        for offset in candidates(target) {
            spend(work, CANDIDATE_COST)?;
            largest = largest.max(loaded_at(offset).and_then(|l| l.integer));
        }
        resolved.insert(target, largest);
        Ok(largest)
    };
    let mut content = |(data_start, rule): (usize, LengthRule), work: &mut u64| {
        let length = match rule {
            LengthRule::Direct(n) => Some(n),
            LengthRule::Reference(target) => resolve(target, work)?,
            LengthRule::Missing => None,
        };
        // lopdf copies exactly the length, and fails the object when the file is shorter.
        Ok::<u64, Refusal>(
            length
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| {
                    data_start
                        .checked_add(*n)
                        .is_some_and(|end| end <= bytes.len())
                })
                .map_or(0, |n| n as u64),
        )
    };

    let mut edges: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut index = 0;
    while let Some(&(number, _)) = normal.get(index) {
        let mut costliest = None::<u64>;
        for offset in candidates(number) {
            index += 1;
            let Some(loaded) = loaded_at(offset) else {
                continue;
            };
            let mut cost = loaded.cost.saturating_add(OBJECT_SLOT_COST);
            if let Some(stream) = loaded.stream {
                cost = cost.saturating_add(content(stream, work)?);
                if let LengthRule::Reference(target) = stream.1 {
                    edges.entry(number).or_default().push(target);
                }
            }
            costliest = Some(costliest.unwrap_or(0).max(cost));
        }
        if let Some(cost) = costliest {
            parsed.charge_u64(cost)?;
        }
    }
    for &(number, container) in &found.compressed {
        edges.entry(number).or_default().push(container);
    }
    check_length_chains(&edges)
}

/// Refuse a cycle, or a chain longer than [`MAX_LENGTH_CHAIN`], in the objects lopdf reads
/// to read another: a stream's `/Length` target, and a compressed object's container.
fn check_length_chains(edges: &HashMap<u32, Vec<u32>>) -> Result<(), Refusal> {
    let refused = Refusal::Recursion {
        what: "chain of stream lengths",
    };
    let mut depth: HashMap<u32, usize> = HashMap::new();
    let mut on_path: HashSet<u32> = HashSet::new();
    for &start in edges.keys() {
        if depth.contains_key(&start) {
            continue;
        }
        let mut stack: Vec<(u32, usize)> = vec![(start, 0)];
        on_path.insert(start);
        while let Some((node, next)) = stack.last_mut() {
            let node = *node;
            let children = edges.get(&node).map(Vec::as_slice).unwrap_or_default();
            if let Some(&child) = children.get(*next) {
                *next += 1;
                if on_path.contains(&child) {
                    return Err(refused);
                }
                if !depth.contains_key(&child) {
                    on_path.insert(child);
                    stack.push((child, 0));
                }
                continue;
            }
            let longest = children
                .iter()
                .map(|c| depth.get(c).copied().unwrap_or(0) + 1)
                .max()
                .unwrap_or(0);
            if longest > MAX_LENGTH_CHAIN {
                return Err(refused);
            }
            depth.insert(node, longest);
            on_path.remove(&node);
            stack.pop();
        }
    }
    Ok(())
}

/// The first occurrence of `needle` at or after `from`.
fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

// --- checks on the loaded document --------------------------------------------------------

/// One loaded stream's decoding entries, read from lopdf's own dictionary.
fn spec_of_stream(stream: &lopdf::Stream) -> StreamSpec {
    let filters = stream
        .filters()
        .map(|names| names.into_iter().map(Filter::from_name).collect())
        .unwrap_or_default();
    let params = stream
        .dict
        .get(b"DecodeParms")
        .and_then(Object::as_dict)
        .map(|d| {
            let int = |key: &[u8]| d.get(key).and_then(Object::as_i64).ok();
            Params {
                predictor: int(b"Predictor"),
                columns: int(b"Columns"),
                colors: int(b"Colors"),
                bits_per_component: int(b"BitsPerComponent"),
                early_change: int(b"EarlyChange"),
            }
        })
        .unwrap_or_default();
    StreamSpec { filters, params }
}

/// Charge every stream lopdf holds, from its own parsed dictionaries.
///
/// Used where the raw bytes were ciphertext: an encrypted file with a classic `xref` table,
/// which lopdf has decrypted while loading it without inflating anything.
pub(crate) fn check_loaded_streams(doc: &Document, meter: &mut Meter) -> Result<(), Refusal> {
    let mut work = u64::MAX;
    for object in doc.objects.values() {
        if let Object::Stream(stream) = object {
            expand(
                &stream.content,
                &spec_of_stream(stream),
                meter,
                &mut work,
                false,
            )?;
        }
    }
    Ok(())
}

/// What reading one stream costs, in bytes, under `cap`: every stage's output, and the raw
/// content when decoding fails, since pdf-extract then reads that instead.
fn decoded_len(stream: &lopdf::Stream, cap: u64) -> Result<u64, Refusal> {
    let raw = stream.content.len() as u64;
    let spec = spec_of_stream(stream);
    if spec.filters.is_empty() {
        return if raw > cap {
            Err(Refusal::OverBudget { budget: cap })
        } else {
            Ok(raw)
        };
    }
    let mut meter = Meter::new(cap);
    let mut work = u64::MAX;
    let decoded = expand(&stream.content, &spec, &mut meter, &mut work, false)?;
    let cost = meter
        .used()
        .saturating_add(if decoded.failed { raw } else { 0 });
    if cost > cap {
        return Err(Refusal::OverBudget { budget: cap });
    }
    Ok(cost)
}

/// A stream's content as pdf-extract's `get_contents` reads it.
fn contents_of(stream: &lopdf::Stream) -> Vec<u8> {
    if stream.filters().is_ok() {
        stream
            .decompressed_content()
            .unwrap_or_else(|_| stream.content.clone())
    } else {
        stream.content.clone()
    }
}

/// Which pages are too large to parse, and how large a page may be.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PagePlan {
    /// Page numbers, from 1, that would take more than [`Self::page_budget`] to read.
    pub(crate) too_large: BTreeSet<u32>,
    /// What reading one page may hold, in bytes.
    pub(crate) page_budget: u64,
}

/// How many forms deep pdf-extract may be sent: forms drawing forms drawing forms.
///
/// Real documents nest a form or two. Each level is a `process_stream` frame, and a cycle
/// is unbounded: a form that draws itself overflowed the stack and aborted the process in
/// a probe on 2026-12-07, and a stack overflow is not a panic, so nothing catches it.
const MAX_FORM_DEPTH: usize = 32;

/// How far up `/Parent` the page attributes may be inherited from.
const MAX_PARENT_DEPTH: usize = 256;

/// More font programs than one page of any real document uses.
const MAX_PROGRAMS: usize = 256;

/// Deeper than any real character map or Type 1 program nests. The parsers pdf-extract
/// uses recurse once per bracket, string parenthesis or brace, with no limit of their own.
const MAX_FONT_NESTING: usize = 64;

/// More codes than any real character map's ranges span: four full two-byte ranges.
/// `adobe-cmap-parser` writes out every code of a `bfrange` one at a time.
const MAX_FONT_CODES: u64 = 1 << 18;

/// More bytes than any real character map writes for one code: 512, which is 256 UTF-16
/// units where real maps write one to four (a ligature, a letter with its accent). A
/// destination is written out once for each glyph a page draws, so a long one is the
/// multiplier of a page's output: 20,000 letters over 100,000 glyphs took 1.96 GB (#208).
const MAX_FONT_DESTINATION: u64 = 512;

/// What lopdf's `Content::decode` holds for one operation beside its operands: its slot in
/// the content's vector, its operator's allocation, and its operand vector, which nom
/// allocates with room for four objects even when there are none. Measured with the
/// other costs above: 4 MiB of text operators parsed to about 215 MB.
const OPERATION_COST: u64 = 640;

/// What a font parser holds for one token: `pom` builds a value of about 56 bytes for each,
/// with its own allocation and the intermediate vectors its combinators collect.
const PROGRAM_TOKEN_COST: u64 = 256;

/// What a character map holds for one code a `bfrange` writes out: the parser's map
/// entry, and pdf-extract's copy of it as a string.
const PROGRAM_CODE_COST: u64 = 160;

/// Whose resources a content stream is drawn with, as pdf-extract chooses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Resources {
    /// The page's, inherited up its `/Parent` chain.
    Page(ObjectId),
    /// A form's own `/Resources`.
    Form(ObjectId),
}

/// A font stream pdf-extract parses, by the parser it goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Program {
    /// A `/ToUnicode` map, read by `adobe_cmap_parser::get_unicode_map`.
    CharacterMap,
    /// A Type 0 font's `/Encoding` map, read by `adobe_cmap_parser::get_byte_mapping`.
    CodeMap,
    /// A Type 1 font's `/FontFile`, read by `type1_encoding_parser`.
    Type1,
}

/// The XObject and font names a content stream uses.
#[derive(Debug, Default)]
struct Uses {
    /// Names drawn with `Do`.
    xobjects: Vec<Vec<u8>>,
    /// Names selected with `Tf`.
    fonts: Vec<Vec<u8>>,
}

/// What one content stream costs lopdf to parse, and what it draws and selects.
#[derive(Debug, Default)]
struct Scan {
    /// What `Content::decode` holds for it.
    cost: u64,
    uses: Uses,
}

/// lopdf's `content_space`, which unlike `space` has no NUL, form feed or comment.
fn is_content_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

/// A character of a content-stream operator, as lopdf's `operator` takes them.
fn is_operator(c: u8) -> bool {
    c.is_ascii_alphabetic() || b"*'\"".contains(&c)
}

fn skip_content_space(cursor: &mut Cursor<'_>) {
    let n = cursor
        .rest()
        .iter()
        .take_while(|&&c| is_content_space(c))
        .count();
    cursor.at += n;
}

/// Read a content stream as lopdf's `Content::decode` does, without building it: what the
/// operations would hold, and the names `Do` and `Tf` use.
///
/// lopdf parses operations until one fails and keeps those before it, which is why an
/// image drawn with `Do` costs pdf-extract nothing to parse: its first bytes are not an
/// operation. This stops where lopdf stops, and is more permissive wherever following
/// lopdf exactly would be fragile (comments followed by blank space, numbers too long for
/// an `i64`), so it never stops sooner and never misses a name lopdf would see.
fn scan_content(content: &[u8]) -> Scan {
    let mut work = u64::MAX;
    let mut cursor = Cursor::new(content, 0, &mut work);
    let mut scan = Scan::default();
    skip_content_space(&mut cursor);
    loop {
        // Comments between operations, each ending in an end-of-line.
        while cursor.peek() == Some(b'%') {
            let rest = cursor.rest();
            let Some(eol) = rest.iter().position(|&c| c == b'\r' || c == b'\n') else {
                break;
            };
            cursor.at += eol;
            skip_content_space(&mut cursor);
        }
        if cursor.peek().is_none() {
            break;
        }
        if cursor.starts_with(b"BI") {
            match inline_image(&mut cursor) {
                Some(data) => {
                    scan.cost = scan
                        .cost
                        .saturating_add(OPERATION_COST + STREAM_COST)
                        .saturating_add(data);
                    continue;
                }
                None => break,
            }
        }
        let before = cursor.cost;
        let mut first: Option<Vec<u8>> = None;
        let mut count = 0_usize;
        while let Some(operand) = content_operand(&mut cursor) {
            if count == 0
                && let Value::Name(name) = operand
            {
                first = Some(name);
            }
            count += 1;
            skip_content_space(&mut cursor);
        }
        let rest = cursor.rest();
        let len = rest.iter().take_while(|&&c| is_operator(c)).count();
        if len == 0 {
            // The operation fails, and lopdf's parse ends here with its operands dropped.
            break;
        }
        match (rest.get(..len).unwrap_or_default(), first) {
            (b"Do", Some(name)) => scan.uses.xobjects.push(name),
            (b"Tf", Some(name)) => scan.uses.fonts.push(name),
            _ => {}
        }
        cursor.at += len;
        scan.cost = scan
            .cost
            .saturating_add(OPERATION_COST)
            .saturating_add(cursor.cost - before);
        skip_content_space(&mut cursor);
    }
    for names in [&mut scan.uses.xobjects, &mut scan.uses.fonts] {
        names.sort_unstable();
        names.dedup();
    }
    scan
}

/// One operand, in the order lopdf's `operand` tries them: `null`, booleans, numbers, a
/// name, a string, a hexadecimal string, an array, a dictionary. `None` where none parses.
fn content_operand(cursor: &mut Cursor<'_>) -> Option<Value> {
    let rest = cursor.rest();
    for keyword in [&b"null"[..], b"true", b"false"] {
        if rest.starts_with(keyword) {
            cursor.at += keyword.len();
            cursor.add(SCALAR_COST);
            return Some(Value::Other);
        }
    }
    match rest.first()? {
        b'+' | b'-' | b'.' | b'0'..=b'9' => {
            // A sign, then digits with or without a point, or a point and digits.
            let digits = |from: usize| {
                rest.get(from..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count()
            };
            let sign = usize::from(matches!(rest.first(), Some(b'+' | b'-')));
            let whole = digits(sign);
            let mut len = sign + whole;
            if rest.get(len) == Some(&b'.') {
                let fraction = digits(len + 1);
                if whole == 0 && fraction == 0 {
                    return None;
                }
                len += 1 + fraction;
            } else if whole == 0 {
                return None;
            }
            cursor.at += len;
            cursor.add(SCALAR_COST);
            Some(Value::Other)
        }
        b'/' => {
            let name = cursor.name().ok()?;
            cursor.add(BYTES_COST.saturating_add(name.len() as u64));
            Some(Value::Name(name))
        }
        b'<' if !rest.starts_with(b"<<") => {
            // `<`, hexadecimal digits with whitespace between, `>`; anything else fails.
            let mut end = 1;
            loop {
                match rest.get(end) {
                    Some(&c) if c.is_ascii_hexdigit() || is_whitespace(c) => end += 1,
                    Some(b'>') => break,
                    _ => return None,
                }
            }
            cursor.at += end + 1;
            cursor.add(BYTES_COST.saturating_add(end as u64 / 2));
            Some(Value::Other)
        }
        b'(' | b'<' | b'[' => cursor.value(MAX_DEPTH, false).ok().flatten(),
        _ => None,
    }
}

/// An inline image from its `BI`, as lopdf's `inline_image` reads it: the dictionary, `ID`,
/// then the data, whose length lopdf computes from the dictionary; when it cannot, it
/// skips to the first `EI` between whitespace. Returns the data bytes kept, or `None`
/// where lopdf fails the whole content stream.
fn inline_image(cursor: &mut Cursor<'_>) -> Option<u64> {
    cursor.at += 2;
    skip_content_space(cursor);
    let mut fields: HashMap<Vec<u8>, Value> = HashMap::new();
    let mut mask = false;
    while cursor.peek() == Some(b'/') {
        let key = cursor.name().ok()?;
        cursor.space().ok()?;
        if matches!(key.as_slice(), b"IM" | b"ImageMask") && cursor.starts_with(b"true") {
            mask = true;
        }
        let value = cursor.value(MAX_DEPTH, false).ok()??;
        cursor.space().ok()?;
        fields.insert(key, value);
    }
    if !cursor.starts_with(b"ID") {
        return None;
    }
    cursor.at += 2;
    skip_content_space(cursor);
    let field = |short: &[u8], long: &[u8]| fields.get(short).or_else(|| fields.get(long));
    let number = |short: &[u8], long: &[u8]| match field(short, long) {
        // lopdf casts with `as usize`, so a negative size wraps, as it does here.
        Some(Value::Integer(n)) => Some(*n as usize),
        _ => None,
    };
    let length = (|| {
        let width = number(b"W", b"Width")?;
        let height = number(b"H", b"Height")?;
        let bits = number(b"BPC", b"BitsPerComponent")?;
        let colors: usize = if mask {
            1
        } else {
            match field(b"CS", b"ColorSpace")? {
                Value::Name(name) => match name.as_slice() {
                    b"DeviceGray" | b"Gray" => 1,
                    b"DeviceRGB" | b"RGB" => 3,
                    b"DeviceRGBA" | b"RGBA" | b"DeviceCMYK" | b"CMYK" => 4,
                    _ => return None,
                },
                _ => return None,
            }
        };
        if field(b"F", b"Filter").is_some() {
            return None;
        }
        let stride = width.wrapping_mul(colors.wrapping_mul(bits)).div_ceil(8);
        Some(height.wrapping_mul(stride))
    })();
    let rest = cursor.rest();
    if let Some(length) = length.filter(|n| *n <= rest.len()) {
        cursor.at += length;
        skip_content_space(cursor);
        if !cursor.starts_with(b"EI") {
            return None;
        }
        cursor.at += 2;
        skip_content_space(cursor);
        return Some(length as u64);
    }
    let end = rest
        .windows(4)
        .position(|w| matches!(w, [b' ' | b'\n' | b'\r', b'E', b'I', b' ' | b'\n' | b'\r']))?;
    cursor.at += end + 3;
    skip_content_space(cursor);
    Some(0)
}

/// One reference followed, as pdf-extract's `maybe_deref` follows it.
fn deref<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    match object {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(object),
        other => other,
    }
}

/// What reading something costs: the bytes decoded for it, and the memory parsing it
/// holds, those bytes included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Cost {
    bytes: u64,
    memory: u64,
}

impl Cost {
    fn add(self, other: Self) -> Self {
        Self {
            bytes: self.bytes.saturating_add(other.bytes),
            memory: self.memory.saturating_add(other.memory),
        }
    }
}

/// What a form and everything it draws cost a page.
#[derive(Debug, Clone)]
struct Subtree {
    /// Content of the form and the forms it draws.
    cost: Cost,
    /// Font programs they use.
    programs: BTreeSet<ObjectId>,
}

/// Charge each page for what reading it costs, refuse a document that would recurse
/// without end, and name the pages too large to parse.
///
/// A page is charged for the content lopdf joins for it (a stream listed a thousand times
/// is joined a thousand times) and what parsing it holds, for every form it draws,
/// directly or through other forms, and for every character map and Type 1 program
/// pdf-extract would parse for the fonts it selects. A page that would hold more than the
/// budget is not refused but left out, so one map does not cost the whole report. The
/// pages that will be read must together decode no more than four budgets, since each
/// is decoded afresh; past that the document is refused.
///
/// # Errors
///
/// [`Refusal::Recursion`] for a loop in the page tree, forms that draw themselves, or font
/// programs nested deeper than [`MAX_FONT_NESTING`]; [`Refusal::FontMap`] for a character
/// map whose ranges span more than [`MAX_FONT_CODES`]; [`Refusal::OverBudget`] past the
/// four budgets.
pub(crate) fn check_pages(doc: &Document, budget: u64) -> Result<PagePlan, Refusal> {
    let pages = doc.get_pages();
    check_page_tree(doc, &pages)?;
    let mut walk = Walk {
        doc,
        page_budget: budget,
        streams: HashMap::new(),
        scans: HashMap::new(),
        subtrees: HashMap::new(),
        programs: HashMap::new(),
        kinds: HashMap::new(),
        path: Vec::new(),
    };
    let mut total = Meter::new(budget.saturating_mul(4));
    let mut plan = PagePlan {
        too_large: BTreeSet::new(),
        page_budget: budget,
    };
    for (number, page) in &pages {
        match walk.page(*page)? {
            Some(cost) => total
                .charge_u64(cost.bytes)
                .map_err(|_| Refusal::OverBudget { budget })?,
            None => {
                plan.too_large.insert(*number);
            }
        }
    }
    Ok(plan)
}

/// pdf-extract's `get_inherited` follows `/Parent` until it finds what it wants, so a loop
/// in the page tree with the key missing never ends.
fn check_page_tree(doc: &Document, pages: &BTreeMap<u32, ObjectId>) -> Result<(), Refusal> {
    for page in pages.values() {
        let mut seen = BTreeSet::new();
        let mut current = *page;
        loop {
            if !seen.insert(current) || seen.len() > MAX_PARENT_DEPTH {
                return Err(Refusal::Recursion { what: "page tree" });
            }
            let Some(parent) = doc
                .get_dictionary(current)
                .ok()
                .and_then(|d| d.get(b"Parent").ok())
                .and_then(|p| p.as_reference().ok())
            else {
                break;
            };
            current = parent;
        }
    }
    Ok(())
}

/// The walk over pages, forms and fonts, with what it has already measured.
struct Walk<'a> {
    doc: &'a Document,
    page_budget: u64,
    /// What decoding each stream costs, or `None` past the page budget.
    streams: HashMap<ObjectId, Option<u64>>,
    /// Each form's content, scanned once: `None` past the page budget.
    scans: HashMap<ObjectId, Option<Rc<Scan>>>,
    /// Each form, as drawn with given resources, measured once: `None` past the budget.
    subtrees: HashMap<(ObjectId, Resources), Option<Subtree>>,
    /// Each font program, checked once: what reading it costs, or `None` past the budget.
    programs: HashMap<ObjectId, Option<Cost>>,
    /// Which parser each font program goes to.
    kinds: HashMap<ObjectId, Program>,
    /// Forms on the current path, to see a cycle as it closes.
    path: Vec<(ObjectId, Resources)>,
}

impl<'a> Walk<'a> {
    /// What reading `page` costs, or `None` if it would hold more than the page budget.
    fn page(&mut self, page: ObjectId) -> Result<Option<Cost>, Refusal> {
        let mut bytes: u64 = 0;
        for id in self.doc.get_page_contents(page) {
            let Some(size) = self.stream_cost(id) else {
                return Ok(None);
            };
            bytes = bytes.saturating_add(size);
            if bytes > self.page_budget {
                return Ok(None);
            }
        }
        let joined = self.doc.get_page_content(page).unwrap_or_default();
        let scan = scan_content(&joined);
        let mut cost = Cost {
            bytes,
            memory: bytes
                .saturating_add(joined.len() as u64)
                .saturating_add(scan.cost),
        };
        drop(joined);
        if cost.memory > self.page_budget {
            return Ok(None);
        }
        let mut programs = BTreeSet::new();
        let Some(drawn) = self.draw(&scan.uses, Resources::Page(page), 0, &mut programs)? else {
            return Ok(None);
        };
        cost = cost.add(drawn);
        for program in programs {
            let Some(read) = self.program_cost(program)? else {
                return Ok(None);
            };
            cost = cost.add(read);
        }
        Ok((cost.memory <= self.page_budget).then_some(cost))
    }

    /// What decoding one stream costs, or `None` past the page budget. Not a stream: free,
    /// since lopdf skips it.
    fn stream_cost(&mut self, id: ObjectId) -> Option<u64> {
        if let Some(known) = self.streams.get(&id) {
            return *known;
        }
        let cost = match self.doc.get_object(id).and_then(Object::as_stream) {
            Ok(stream) => decoded_len(stream, self.page_budget).ok(),
            Err(_) => Some(0),
        };
        self.streams.insert(id, cost);
        cost
    }

    /// Charge what one content stream uses: its fonts' programs into `programs`, and the
    /// forms it draws into the returned cost. `None` past the page budget.
    fn draw(
        &mut self,
        uses: &Uses,
        resources: Resources,
        depth: usize,
        programs: &mut BTreeSet<ObjectId>,
    ) -> Result<Option<Cost>, Refusal> {
        for name in &uses.fonts {
            if let Some(font) = self.font(resources, name) {
                for (id, kind) in self.programs_of(font) {
                    self.kinds.insert(id, kind);
                    programs.insert(id);
                }
            }
        }
        let mut cost = Cost::default();
        for name in &uses.xobjects {
            let Some(form) = self.xobject(resources, name) else {
                continue;
            };
            let Some(subtree) = self.visit(form, resources, depth + 1)? else {
                return Ok(None);
            };
            cost = cost.add(subtree.cost);
            programs.extend(subtree.programs);
            if cost.memory > self.page_budget {
                return Ok(None);
            }
        }
        Ok((programs.len() <= MAX_PROGRAMS).then_some(cost))
    }

    /// What drawing `form` costs, from a content stream drawn with `caller`'s resources.
    fn visit(
        &mut self,
        form: ObjectId,
        caller: Resources,
        depth: usize,
    ) -> Result<Option<Subtree>, Refusal> {
        let resources = if self.has_own_resources(form) {
            Resources::Form(form)
        } else {
            caller
        };
        let state = (form, resources);
        if self.path.contains(&state) || depth > MAX_FORM_DEPTH {
            return Err(Refusal::Recursion {
                what: "forms drawing forms",
            });
        }
        if let Some(known) = self.subtrees.get(&state) {
            return Ok(known.clone());
        }
        let (Some(bytes), Some(scan)) = (self.stream_cost(form), self.form_scan(form)) else {
            self.subtrees.insert(state, None);
            return Ok(None);
        };
        let own = Cost {
            bytes,
            memory: bytes.saturating_add(scan.cost),
        };
        let mut programs = BTreeSet::new();
        self.path.push(state);
        let drawn = self.draw(&scan.uses, resources, depth, &mut programs);
        self.path.pop();
        let subtree = drawn?
            .map(|cost| Subtree {
                cost: own.add(cost),
                programs,
            })
            .filter(|s| s.cost.memory <= self.page_budget);
        self.subtrees.insert(state, subtree.clone());
        Ok(subtree)
    }

    /// A form's content, scanned once, if decoding it fits the page budget.
    fn form_scan(&mut self, form: ObjectId) -> Option<Rc<Scan>> {
        if let Some(known) = self.scans.get(&form) {
            return known.clone();
        }
        let scan = self.stream_cost(form).and_then(|_| {
            let stream = self.doc.get_object(form).and_then(Object::as_stream).ok()?;
            Some(Rc::new(scan_content(&contents_of(stream))))
        });
        self.scans.insert(form, scan.clone());
        scan
    }

    /// A font program's cost, checked once: `None` past the page budget.
    fn program_cost(&mut self, id: ObjectId) -> Result<Option<Cost>, Refusal> {
        if let Some(known) = self.programs.get(&id) {
            return Ok(*known);
        }
        let mut cost = None;
        if let Some(bytes) = self.stream_cost(id) {
            let parsed = match (
                self.doc.get_object(id).and_then(Object::as_stream),
                self.kinds.get(&id),
            ) {
                (Ok(stream), Some(kind)) => check_program(*kind, &contents_of(stream))?,
                _ => 0,
            };
            cost = Some(Cost {
                bytes,
                memory: bytes.saturating_add(parsed),
            });
        }
        self.programs.insert(id, cost);
        Ok(cost)
    }

    /// Whether a form has `/Resources` of its own, as pdf-extract decides it.
    fn has_own_resources(&self, form: ObjectId) -> bool {
        self.doc
            .get_object(form)
            .ok()
            .and_then(|o| o.as_stream().ok())
            .is_some_and(|s| {
                s.dict
                    .get(b"Resources")
                    .ok()
                    .is_some_and(|r| deref(self.doc, r).as_dict().is_ok())
            })
    }

    /// The resource dictionary a content stream is drawn with.
    fn dictionary(&self, resources: Resources) -> Option<&'a Dictionary> {
        match resources {
            Resources::Page(page) => {
                // `get_inherited`, iteratively: the page, then up `/Parent`, bounded by the
                // page-tree check. Like pdf-extract, a `/Resources` that is not a
                // dictionary is passed over, and the climb goes on.
                let mut current = self.doc.get_dictionary(page).ok()?;
                for _ in 0..MAX_PARENT_DEPTH {
                    if let Some(found) = current
                        .get(b"Resources")
                        .ok()
                        .and_then(|value| deref(self.doc, value).as_dict().ok())
                    {
                        return Some(found);
                    }
                    let parent = current.get(b"Parent").ok()?.as_reference().ok()?;
                    current = self.doc.get_dictionary(parent).ok()?;
                }
                None
            }
            Resources::Form(form) => self
                .doc
                .get_object(form)
                .ok()?
                .as_stream()
                .ok()?
                .dict
                .get(b"Resources")
                .ok()
                .map(|r| deref(self.doc, r))?
                .as_dict()
                .ok(),
        }
    }

    /// The XObject `name` resolves to in `resources`, if it is a stream object.
    fn xobject(&self, resources: Resources, name: &[u8]) -> Option<ObjectId> {
        let dictionary = self.dictionary(resources)?;
        let xobjects = deref(self.doc, dictionary.get(b"XObject").ok()?)
            .as_dict()
            .ok()?;
        let id = xobjects.get(name).ok()?.as_reference().ok()?;
        self.doc.get_object(id).ok()?.as_stream().ok()?;
        Some(id)
    }

    /// The font dictionary `name` resolves to in `resources`, as `Tf` finds it.
    fn font(&self, resources: Resources, name: &[u8]) -> Option<&'a Dictionary> {
        let dictionary = self.dictionary(resources)?;
        let fonts = deref(self.doc, dictionary.get(b"Font").ok()?)
            .as_dict()
            .ok()?;
        deref(self.doc, fonts.get(name).ok()?).as_dict().ok()
    }

    /// The streams pdf-extract's `make_font` parses for `font`.
    fn programs_of(&self, font: &Dictionary) -> Vec<(ObjectId, Program)> {
        let stream = |dictionary: &Dictionary, key: &[u8]| {
            let id = dictionary.get(key).ok()?.as_reference().ok()?;
            self.doc.get_object(id).ok()?.as_stream().ok()?;
            Some(id)
        };
        let subtype = font
            .get(b"Subtype")
            .ok()
            .map(|s| deref(self.doc, s))
            .and_then(|s| s.as_name().ok())
            .unwrap_or_default();
        let mut programs = Vec::new();
        if let Some(id) = stream(font, b"ToUnicode") {
            programs.push((id, Program::CharacterMap));
        }
        if subtype == b"Type0" {
            if let Some(id) = stream(font, b"Encoding") {
                programs.push((id, Program::CodeMap));
            }
        } else if subtype == b"Type1"
            && let Some(descriptor) = font
                .get(b"FontDescriptor")
                .ok()
                .and_then(|d| deref(self.doc, d).as_dict().ok())
            && let Some(id) = stream(descriptor, b"FontFile")
        {
            programs.push((id, Program::Type1));
        }
        programs
    }
}

/// One token of a character map's `bfrange` section, as far as the range count needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    /// A hexadecimal string, as `adobe_cmap_parser::as_code` reads it.
    Code(u32),
    Array,
    Other,
}

/// What [`check_program`] has seen of a font program so far.
#[derive(Debug, Default)]
struct Ranges {
    /// Inside `beginbfrange` … `endbfrange`.
    open: bool,
    /// Inside `beginbfchar` … `endbfchar`.
    chars_open: bool,
    group: Vec<Item>,
    /// Codes the ranges with a string destination span.
    codes: u64,
    /// Tokens the parser would build a value for.
    tokens: u64,
}

impl Ranges {
    /// One token. Every third at the top of a `bfrange` section closes a `low high
    /// destination` triple; a string destination spans every code from low to high, which
    /// the parser writes out.
    fn item(&mut self, item: Item, depth: usize) -> Result<(), Refusal> {
        self.tokens += 1;
        if !self.open || depth != 0 {
            return Ok(());
        }
        self.group.push(item);
        if let [first, second, third] = self.group.as_slice() {
            if let (Item::Code(low), Item::Code(high), Item::Code(_)) = (first, second, third)
                && high >= low
            {
                self.codes = self.codes.saturating_add(u64::from(high - low) + 1);
                if self.codes > MAX_FONT_CODES {
                    return Err(Refusal::FontMap { codes: self.codes });
                }
            }
            self.group.clear();
        }
        Ok(())
    }
}

/// Refuse a font program whose parser would recurse past [`MAX_FONT_NESTING`], or a
/// character map whose `bfrange` sections span more than [`MAX_FONT_CODES`], and return
/// what parsing it holds.
///
/// The parsers are `pom` grammars that recurse once per `[`, `<<`, `{` and nested `(`, and
/// stop at the first byte no rule can start with: the binary half of a Type 1 program, past
/// `eexec`, is never reached. This reads the same way, more permissively.
fn check_program(program: Program, bytes: &[u8]) -> Result<u64, Refusal> {
    let what = match program {
        Program::Type1 => "font program",
        Program::CharacterMap | Program::CodeMap => "font's character map",
    };
    let deep = |depth: usize| {
        if depth > MAX_FONT_NESTING {
            Err(Refusal::Recursion { what })
        } else {
            Ok(())
        }
    };
    let word = |c: u8| c.is_ascii_alphanumeric() || b"+-.*'\"".contains(&c);
    let mut depth = 0_usize;
    let mut at = 0_usize;
    let mut ranges = Ranges::default();
    while let Some(&c) = bytes.get(at) {
        let rest = bytes.get(at..).unwrap_or_default();
        match c {
            c if is_whitespace(c) => at += 1,
            b'%' => {
                at += rest
                    .iter()
                    .position(|&c| c == b'\r' || c == b'\n')
                    .unwrap_or(rest.len());
            }
            b'(' => {
                let mut nest = 0_usize;
                while let Some(&c) = bytes.get(at) {
                    at += 1;
                    match c {
                        b'\\' => at += 1,
                        b'(' => {
                            nest += 1;
                            deep(depth + nest)?;
                        }
                        b')' => {
                            nest = nest.saturating_sub(1);
                            if nest == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                ranges.item(Item::Other, depth)?;
            }
            b'<' if rest.starts_with(b"<<") => {
                ranges.item(Item::Other, depth)?;
                depth += 1;
                deep(depth)?;
                at += 2;
            }
            b'>' if rest.starts_with(b">>") => {
                depth = depth.saturating_sub(1);
                at += 2;
            }
            b'<' => {
                at += 1;
                let mut code: u32 = 0;
                let mut high: Option<u8> = None;
                let mut held: u64 = 0;
                while let Some(&c) = bytes.get(at) {
                    at += 1;
                    if c == b'>' {
                        break;
                    }
                    let Some(digit) = (c as char).to_digit(16) else {
                        continue;
                    };
                    let digit = digit as u8;
                    match high.take() {
                        Some(top) => {
                            code = (code << 8) | u32::from((top << 4) | digit);
                            held += 1;
                        }
                        None => high = Some(digit),
                    }
                }
                if (ranges.open || ranges.chars_open) && held > MAX_FONT_DESTINATION {
                    return Err(Refusal::FontDestination { bytes: held });
                }
                ranges.item(Item::Code(code), depth)?;
            }
            b'[' | b'{' => {
                ranges.item(Item::Array, depth)?;
                depth += 1;
                deep(depth)?;
                at += 1;
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                at += 1;
            }
            b'/' => {
                at += 1 + rest.iter().skip(1).take_while(|&&c| is_regular(c)).count();
                ranges.item(Item::Other, depth)?;
            }
            c if word(c) => {
                let len = rest.iter().take_while(|&&c| word(c)).count();
                match rest.get(..len).unwrap_or_default() {
                    b"beginbfrange" => {
                        ranges.tokens += 1;
                        ranges.open = true;
                        ranges.group.clear();
                    }
                    b"endbfrange" => {
                        ranges.tokens += 1;
                        ranges.open = false;
                    }
                    b"beginbfchar" => {
                        ranges.tokens += 1;
                        ranges.chars_open = true;
                    }
                    b"endbfchar" => {
                        ranges.tokens += 1;
                        ranges.chars_open = false;
                    }
                    _ => ranges.item(Item::Other, depth)?,
                }
                at += len;
            }
            // No rule of the grammar starts with this byte: the parser stops here.
            _ => break,
        }
    }
    Ok(ranges
        .tokens
        .saturating_mul(PROGRAM_TOKEN_COST)
        .saturating_add(ranges.codes.saturating_mul(PROGRAM_CODE_COST)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The version `Cargo.lock` resolves `name` to.
    fn locked_version(name: &str) -> String {
        let lock = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock"),
        )
        .expect("Cargo.lock is readable");
        let mut found = Vec::new();
        let mut lines = lock.lines();
        while let Some(line) = lines.next() {
            if line == format!("name = \"{name}\"") {
                let version = lines.next().unwrap_or_default();
                found.push(
                    version
                        .trim_start_matches("version = \"")
                        .trim_end_matches('"')
                        .to_string(),
                );
            }
        }
        assert_eq!(found.len(), 1, "Cargo.lock holds {name} {found:?} times");
        found.remove(0)
    }

    /// The guard's memory model is a set of constants measured on one version of each
    /// library (#271). A version change makes every constant unproven, so this fails until
    /// the model is measured again and the recorded versions are updated.
    /// What a picture is overwritten with decodes to nothing, whatever filter the picture
    /// names, in lopdf as in the guard.
    #[test]
    fn an_overwritten_picture_decodes_to_nothing() {
        for filter in ["FlateDecode", "LZWDecode", "ASCII85Decode"] {
            let mut dict = lopdf::Dictionary::new();
            dict.set("Filter", lopdf::Object::Name(filter.as_bytes().to_vec()));
            let stream = lopdf::Stream::new(dict, vec![BLANK; 4096]);
            let decoded = stream.decompressed_content().unwrap_or_default();
            assert!(decoded.is_empty(), "{filter}: {} bytes", decoded.len());
        }
    }

    #[test]
    fn pdf_guard_model_was_measured_on_the_locked_library_versions() {
        for (name, measured) in [
            ("lopdf", MEASURED_LOPDF_VERSION),
            ("pdf-extract", MEASURED_PDF_EXTRACT_VERSION),
        ] {
            let locked = locked_version(name);
            assert_eq!(
                locked, measured,
                "Cargo.lock resolves {name} to {locked}, but the PDF guard's memory model was \
                 measured on {measured} ({MEASURED_ON}). Measure it again and update the \
                 constants and the recorded versions: see \"Re-measuring the PDF guard\" in \
                 docs/01-program/SECURITY-MODEL.md"
            );
        }
    }

    fn entries(dict: &[u8]) -> (Entries, bool) {
        let mut work = u64::MAX;
        let mut text = b"1 0 obj ".to_vec();
        text.extend_from_slice(dict);
        text.extend_from_slice(b" stream\nDATA");
        let mut cursor = Cursor::new(&text, 7, &mut work);
        let entries = dictionary_after(&mut cursor)
            .unwrap()
            .expect("a dictionary");
        let stream = stream_data_start(&mut cursor).unwrap().is_some();
        (entries, stream)
    }

    fn spec(dict: &[u8]) -> StreamSpec {
        let (entries, stream) = entries(dict);
        assert!(stream, "a stream");
        spec_of(&entries).unwrap()
    }

    #[test]
    fn a_filter_hidden_behind_a_string_that_mentions_endobj_is_still_read() {
        let s = spec(b"<< /X (endobj stream >>) /Filter /FlateDecode >>");
        assert_eq!(s.filters, vec![Filter::Flate]);
    }

    #[test]
    fn an_escaped_name_is_the_name_it_escapes() {
        // `#44` is `D`: lopdf reads this as FlateDecode, so this must too.
        let s = spec(b"<< /Filter /Flate#44ecode >>");
        assert_eq!(s.filters, vec![Filter::Flate]);
    }

    #[test]
    fn a_comment_cannot_hide_the_filter_or_fake_one() {
        let s = spec(b"<< % /Filter /LZWDecode\n /Filter [/ASCII85Decode /FlateDecode] >>");
        assert_eq!(s.filters, vec![Filter::Ascii85, Filter::Flate]);
    }

    #[test]
    fn a_reference_value_does_not_derail_the_keys_after_it() {
        let s = spec(b"<< /Length 12 0 R /Filter /LZWDecode >>");
        assert_eq!(s.filters, vec![Filter::Lzw]);
    }

    #[test]
    fn a_reference_is_read_as_one_not_as_a_number() {
        let (found, _) = entries(b"<< /Length 12 0 R /Size 7 >>");
        assert_eq!(get(&found, b"Length"), Some(&Value::Reference(12)));
        assert_eq!(get(&found, b"Size"), Some(&Value::Integer(7)));
        // Numbers that are not followed by `R` are numbers.
        let (found, _) = entries(b"<< /W [1 2 1] >>");
        assert_eq!(
            get(&found, b"W"),
            Some(&Value::Array(vec![
                Value::Integer(1),
                Value::Integer(2),
                Value::Integer(1)
            ]))
        );
    }

    #[test]
    fn the_last_filter_key_wins_as_it_does_in_lopdf() {
        let s = spec(b"<< /Filter /ASCII85Decode /Filter /FlateDecode >>");
        assert_eq!(s.filters, vec![Filter::Flate]);
    }

    #[test]
    fn a_nested_dictionary_filter_is_not_the_streams_filter() {
        let s = spec(b"<< /Inner << /Filter /LZWDecode >> /Filter /FlateDecode >>");
        assert_eq!(s.filters, vec![Filter::Flate]);
    }

    #[test]
    fn values_under_other_keys_are_measured_but_not_kept() {
        let (found, _) = entries(b"<< /Kids [[] [] []] /Filter /FlateDecode >>");
        assert_eq!(found.len(), 1, "only /Filter is kept: {found:?}");
    }

    #[test]
    fn predictor_parameters_are_read_from_a_direct_dictionary() {
        let s = spec(b"<< /Filter /FlateDecode /DecodeParms << /Predictor 12 /Columns 4096 >> >>");
        assert_eq!(s.params.predictor_row(), Some(4096));
    }

    #[test]
    fn a_huge_predictor_row_is_refused_before_it_is_allocated() {
        let params = Params {
            predictor: Some(12),
            columns: Some(i64::MAX),
            colors: Some(i64::MAX),
            ..Params::default()
        };
        let meter = Meter::new(256 << 20);
        let row = params.predictor_row().unwrap();
        assert!(matches!(
            meter.check_row(row),
            Err(Refusal::PredictorRow { .. })
        ));
    }

    #[test]
    fn a_predictor_row_too_large_for_any_integer_saturates_instead_of_overflowing() {
        // (2^63)^2 / 8 * 2^63 is about 2^186: past u128, which an overflow-checked build
        // turned into a panic outside the parser's unwind guard.
        let params = Params {
            predictor: Some(12),
            columns: Some(i64::MAX),
            colors: Some(i64::MAX),
            bits_per_component: Some(i64::MAX),
            ..Params::default()
        };
        assert_eq!(params.predictor_row(), Some(u128::MAX));
    }

    #[test]
    fn ascii85_matches_the_reference_encoding() {
        // "Man " is the canonical ASCII85 example: 9jqo^
        let mut sink = Sink::new(usize::MAX, true);
        ascii85(b"9jqo^~>", &mut sink);
        assert_eq!(sink.kept.unwrap(), b"Man ");
    }

    #[test]
    fn ascii85_wraps_an_overflowing_sum_and_decodes_on_as_release_lopdf_does() {
        // `s8W-` is 50,529,027, which times 85 is exactly u32::MAX, so the fifth digit's
        // addition overflows. lopdf's release build wraps it to 0 and carries on.
        let mut sink = Sink::new(usize::MAX, true);
        let stage = ascii85(b"s8W-\"9jqo^~>", &mut sink);
        assert!(!stage.failed);
        assert_eq!(sink.kept.unwrap(), b"\0\0\0\0Man ");
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_decoder_stops_at_its_cap() {
        let compressed = zlib(&vec![b' '; 1 << 20]);
        let spec = StreamSpec {
            filters: vec![Filter::Flate],
            params: Params::default(),
        };
        let mut work = u64::MAX;
        let refused = expand(&compressed, &spec, &mut Meter::new(1000), &mut work, false);
        assert!(matches!(refused, Err(Refusal::OverBudget { budget: 1000 })));
    }

    #[test]
    fn a_predicted_stage_hands_its_rows_not_its_raw_output_to_the_next() {
        // Stage one inflates to rows of a filter byte and one data byte; the rows, without
        // their filter bytes, are a zlib stream of 64 KiB of zeros.
        let inner = zlib(&vec![0; 64 << 10]);
        let rows: Vec<u8> = inner.iter().flat_map(|&b| [0, b]).collect();
        let spec = StreamSpec {
            filters: vec![Filter::Flate, Filter::Flate],
            params: Params {
                predictor: Some(10),
                columns: Some(1),
                ..Params::default()
            },
        };
        let mut meter = Meter::new(1 << 30);
        let mut work = u64::MAX;
        let decoded = expand(&zlib(&rows), &spec, &mut meter, &mut work, true).unwrap();
        assert!(!decoded.failed);
        // The second stage inflated the zeros, and its predictor halved them.
        assert_eq!(decoded.bytes.unwrap().len(), 32 << 10);
        assert!(meter.used() > 64 << 10, "spent {}", meter.used());
    }

    #[test]
    fn decoder_input_is_charged_to_the_work_allowance() {
        // Whitespace decodes to nothing in ASCII85, so only the input can be charged.
        let spaces = vec![b' '; 10_000];
        let spec = StreamSpec {
            filters: vec![Filter::Ascii85],
            params: Params::default(),
        };
        let mut work = 5_000;
        let refused = expand(&spaces, &spec, &mut Meter::new(1 << 20), &mut work, false);
        assert!(matches!(refused, Err(Refusal::StructureTooCostly)));
    }

    #[test]
    fn a_length_chain_through_an_object_stream_is_refused_when_it_loops() {
        let edges: HashMap<u32, Vec<u32>> = [(1, vec![2]), (2, vec![1])].into_iter().collect();
        assert!(matches!(
            check_length_chains(&edges),
            Err(Refusal::Recursion { .. })
        ));
    }

    #[test]
    fn a_short_length_chain_is_allowed_and_a_long_one_is_not() {
        let chain =
            |n: u32| -> HashMap<u32, Vec<u32>> { (0..n).map(|i| (i, vec![i + 1])).collect() };
        assert!(check_length_chains(&chain(3)).is_ok());
        let limit = u32::try_from(MAX_LENGTH_CHAIN).unwrap();
        assert!(check_length_chains(&chain(limit)).is_ok());
        assert!(check_length_chains(&chain(limit + 1)).is_err());
    }

    #[test]
    fn a_real_character_map_passes() {
        let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
            /CMapName /Adobe-Identity-UCS def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
            2 beginbfrange <0000> <FFFF> <0000> <0041> <0043> [<0061> <0062> <0063>] endbfrange\n\
            1 beginbfchar <0003> <0020> endbfchar\nendcmap CMapName currentdict /CMap defineresource pop end end";
        assert!(check_program(Program::CharacterMap, cmap).is_ok());
    }

    #[test]
    fn a_character_map_nested_past_the_limit_is_refused() {
        let mut cmap = b"1 beginbfchar <01> ".to_vec();
        cmap.extend(std::iter::repeat_n(b'[', MAX_FONT_NESTING + 1));
        assert!(matches!(
            check_program(Program::CharacterMap, &cmap),
            Err(Refusal::Recursion { .. })
        ));
        let strings: Vec<u8> = std::iter::repeat_n(b'(', MAX_FONT_NESTING + 2).collect();
        assert!(check_program(Program::CharacterMap, &strings).is_err());
    }

    #[test]
    fn a_character_range_wider_than_any_font_is_refused() {
        let cmap = b"1 beginbfrange <00000000> <FFFFFFFF> <00000000> endbfrange";
        assert!(matches!(
            check_program(Program::CharacterMap, cmap),
            Err(Refusal::FontMap { .. })
        ));
        // An array destination lists every code, so its size is already in the bytes.
        let listed = b"1 beginbfrange <0000> <FFFF> [<0041>] endbfrange";
        assert!(check_program(Program::CharacterMap, listed).is_ok());
    }

    #[test]
    fn a_type1_program_is_read_only_up_to_its_binary_half() {
        let mut font =
            b"%!PS-AdobeFont-1.0\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\n\
            dup 65 /A put\nreadonly def\ncurrentfile eexec\n"
                .to_vec();
        // Binary after `eexec`, brackets and all: the parser never reaches it.
        font.extend([0x9b_u8, b'[', b'{', 0xe7].repeat(1024));
        assert!(check_program(Program::Type1, &font).is_ok());
        let mut deep = b"/Encoding ".to_vec();
        deep.extend(std::iter::repeat_n(b'{', MAX_FONT_NESTING + 1));
        assert!(check_program(Program::Type1, &deep).is_err());
    }
}

//! What a PDF would cost the parser, checked before the parser runs.
//!
//! Three things in lopdf and pdf-extract can take the whole process down on a file a portal
//! serves, and none of them can be caught once it starts. This module refuses each one
//! first.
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
//! the PNG predictor's row allocation) into a sink that stops at the budget.
//!
//! A hook on lopdf's loader would see parsed dictionaries, but only after it has inflated
//! the cross-reference stream. So the scan reads each `N G obj << … >> stream` itself, with
//! a tokenizer that follows lopdf's rules where they decide where a dictionary ends
//! (strings, comments, `#`-escaped names) and is more permissive than lopdf everywhere else:
//! a dictionary lopdf accepts gives the same `/Filter` here. Every `obj` keyword is parsed
//! forward on its own, because a sequential scan could be thrown out of step by a decoy and
//! lopdf does not read sequentially: it jumps to wherever the xref points. The total work of
//! those parses is capped, so a file built to make them expensive is refused.
//!
//! # What the raw bytes cannot show
//!
//! - **Encrypted documents.** lopdf 0.42 decrypts with the empty password while it loads,
//!   and in the same step inflates every object stream a cross-reference stream points
//!   into, with no hook in between. Ciphertext cannot be measured beforehand, so an
//!   encrypted file indexed by a cross-reference stream is refused unread (the raw scan
//!   reports both facts in [`Structure`]). An encrypted file with a classic `xref` table
//!   loads without inflating anything, and [`check_loaded_streams`] then measures every
//!   stream from lopdf's decrypted objects.
//! - **One stream drawn many times.** A page's `/Contents` may list the same stream a
//!   thousand times, and lopdf joins the copies into one buffer. [`check_page_contents`]
//!   charges each page for what it joins, repetitions included.
//! - **What parsing a page costs.** pdf-extract turns a page's content into operations that
//!   cost about fifty times its bytes (861 MB for a 16 MiB page, release build). A page past
//!   [`PAGE_SHARE`] of the budget is skipped, and reported, rather than parsed.
//!
//! # Recursion without a bottom
//!
//! pdf-extract follows `/Parent` to inherit page attributes and draws form XObjects by
//! recursing into them, and guards neither. A form that draws itself overflowed the stack
//! on 2026-12-07, and a stack overflow aborts the process: it is not a panic. This was not
//! in the audit; it was found while testing the budget. [`check_recursion`] walks both
//! graphs first.
//!
//! # What this does not bound
//!
//! CPU time. pdf-extract decodes a form again every time it is drawn, and lopdf re-inflates
//! an object stream for each compressed object it resolves while loading. Memory stays
//! within the budget for each of those; the number of repetitions does not. Time is the
//! caller's concern: `tn_mcp_common::off_the_workers` runs this on the blocking pool and
//! abandons it after its deadline.

use std::io::Write;

use lopdf::{Document, Object, ObjectId};

/// Why a document was refused before it was parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Decoding the streams would produce more than the budget.
    OverBudget {
        /// The budget, in bytes.
        budget: u64,
    },
    /// A PNG predictor would allocate rows larger than the budget allows.
    PredictorRow {
        /// Bytes per row the predictor would allocate.
        row_bytes: u128,
    },
    /// No page could be read: each one's content is larger than a page may be.
    PageTooLarge {
        /// The per-page limit, in bytes.
        page_budget: u64,
    },
    /// The file's structure costs more to check than any real document does.
    StructureTooCostly,
    /// Reading the document would recurse without end, or deeper than any real one.
    Recursion {
        /// What recurses: the page tree, or forms drawing forms.
        what: &'static str,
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
                "every page that could hold text has content expanding past {page_budget} bytes, \
                 which the parser would hold about fifty times over; refused before parsing"
            ),
            Self::StructureTooCostly => {
                "its object syntax costs more to check than any real document's; refused \
                 unparsed"
                    .to_owned()
            }
        }
    }
}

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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Params {
    predictor: Option<i64>,
    columns: Option<i64>,
    colors: Option<i64>,
    bits_per_component: Option<i64>,
    early_change: Option<i64>,
}

impl Params {
    /// Bytes per row the PNG predictor allocates (twice: this row and the previous one),
    /// or `None` when lopdf would not run it.
    ///
    /// Mirrors `lopdf::Stream::decompress_predictor`: predictors 10 to 15 only, and each
    /// factor clamped as lopdf clamps it. Computed in `u128` so no product can wrap.
    fn predictor_row(&self) -> Option<u128> {
        let predictor = self.predictor.unwrap_or(1);
        if !(10..=15).contains(&predictor) {
            return None;
        }
        let factor = |value: Option<i64>, floor: i64, default: i64| {
            u128::from(value.unwrap_or(default).max(floor).unsigned_abs())
        };
        let columns = factor(self.columns, 1, 1);
        let colors = factor(self.colors, 1, 1);
        let bits = factor(self.bits_per_component, 8, 8);
        Some(colors * bits / 8 * columns)
    }
}

/// The budget, spent as streams are decoded.
#[derive(Debug)]
pub(crate) struct Meter {
    budget: u64,
    remaining: u64,
}

impl Meter {
    pub(crate) fn new(budget: u64) -> Self {
        Self {
            budget,
            remaining: budget,
        }
    }

    /// The most a decoder may produce before it is known to be over: one byte past what is
    /// left, so reaching it is proof rather than a coincidence of sizes.
    fn cap(&self) -> usize {
        usize::try_from(self.remaining.saturating_add(1)).unwrap_or(usize::MAX)
    }

    fn charge(&mut self, bytes: usize) -> Result<(), Refusal> {
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        if bytes > self.remaining {
            self.remaining = 0;
            return Err(Refusal::OverBudget {
                budget: self.budget,
            });
        }
        self.remaining -= bytes;
        Ok(())
    }

    fn check_row(&self, row_bytes: u128) -> Result<(), Refusal> {
        if row_bytes.saturating_mul(2) > u128::from(self.remaining) {
            return Err(Refusal::PredictorRow { row_bytes });
        }
        Ok(())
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

/// Decode `input` the way lopdf would, into a sink that stops at its cap.
///
/// Errors from the decoders are not errors here: lopdf keeps whatever was produced before
/// one, so the count is what matters. The cap reached is likewise a normal return; the
/// caller's charge is what refuses.
fn decode(filter: Filter, input: &[u8], params: &Params, sink: &mut Sink) {
    match filter {
        Filter::Flate => {
            let zlib = std::io::copy(&mut flate2::read::ZlibDecoder::new(input), sink);
            // lopdf retries as raw deflate, skipping the zlib header, when zlib produced
            // nothing at all; a stream crafted for that path must be measured on it.
            if zlib.is_err() && sink.len == 0 && input.len() > 2 {
                let raw = input.get(2..).unwrap_or_default();
                let _ = std::io::copy(&mut flate2::read::DeflateDecoder::new(raw), sink);
            }
        }
        Filter::Lzw => {
            let early_change = params.early_change.is_none_or(|v| v != 0);
            let mut decoder = if early_change {
                weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            } else {
                weezl::decode::Decoder::new(weezl::BitOrder::Msb, 8)
            };
            let _ = decoder.into_stream(&mut *sink).decode_all(input);
        }
        Filter::Ascii85 => ascii85(input, sink),
        Filter::Unsupported => {}
    }
}

/// lopdf's ASCII85 decoder, writing into the sink instead of a vector.
fn ascii85(input: &[u8], sink: &mut Sink) {
    let mut buffer: u32 = 0;
    let mut count = 0_usize;
    for &ch in input {
        if ch == b'z' {
            if count != 0 {
                return;
            }
            if sink.write_all(&[0, 0, 0, 0]).is_err() {
                return;
            }
            continue;
        }
        if ch.is_ascii_whitespace() {
            continue;
        }
        if !(b'!'..=b'u').contains(&ch) {
            break;
        }
        let Some(next) = buffer
            .checked_mul(85)
            .and_then(|b| b.checked_add(u32::from(ch - b'!')))
        else {
            return;
        };
        buffer = next;
        count += 1;
        if count == 5 {
            if sink.write_all(&buffer.to_be_bytes()).is_err() {
                return;
            }
            buffer = 0;
            count = 0;
        }
    }
    if count > 0 {
        for _ in count..5 {
            let Some(next) = buffer.checked_mul(85).and_then(|b| b.checked_add(84)) else {
                return;
            };
            buffer = next;
        }
        let bytes = buffer.to_be_bytes();
        let _ = sink.write_all(bytes.get(..count - 1).unwrap_or_default());
    }
}

/// Charge everything decoding `input` through `filters` produces, stage by stage.
///
/// Every stage's output is charged, intermediate ones included, because lopdf holds each
/// in memory while it produces the next. A stage lopdf cannot decode ends the chain, as
/// it ends lopdf's.
fn expand(
    input: &[u8],
    filters: &[Filter],
    params: &Params,
    meter: &mut Meter,
) -> Result<(), Refusal> {
    let mut current: Option<Vec<u8>> = None;
    for (index, filter) in filters.iter().enumerate() {
        if *filter == Filter::Unsupported {
            break;
        }
        let data = current.as_deref().unwrap_or(input);
        let keep = index + 1 < filters.len();
        let mut sink = Sink::new(meter.cap(), keep);
        decode(*filter, data, params, &mut sink);
        meter.charge(sink.len)?;
        if matches!(filter, Filter::Flate | Filter::Lzw)
            && let Some(row) = params.predictor_row()
        {
            meter.check_row(row)?;
            // The predictor writes a second buffer the size of the first.
            meter.charge(sink.len)?;
        }
        current = sink.kept;
    }
    Ok(())
}

// --- the raw scan -------------------------------------------------------------------------

/// What one stream dictionary says about decoding, as far as lopdf reads it.
#[derive(Debug, Default, PartialEq, Eq)]
struct StreamSpec {
    filters: Vec<Filter>,
    params: Params,
}

/// A parsed value, kept only as far as `/Filter` and `/DecodeParms` need.
#[derive(Debug)]
enum Value {
    Name(Vec<u8>),
    Integer(i64),
    Array(Vec<Value>),
    Dictionary(Vec<(Vec<u8>, Value)>),
    Other,
}

/// A dictionary's entries in file order; lopdf keeps the last value of a repeated key.
type Entries = Vec<(Vec<u8>, Value)>;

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

/// A cursor over the raw bytes that charges every byte it moves past.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Bytes of parsing left for the whole document.
    work: &'a mut u64,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn starts_with(&self, prefix: &[u8]) -> bool {
        self.bytes
            .get(self.at..)
            .is_some_and(|rest| rest.starts_with(prefix))
    }

    fn advance(&mut self, n: usize) -> Result<(), Refusal> {
        let cost = u64::try_from(n).unwrap_or(u64::MAX);
        if cost > *self.work {
            return Err(Refusal::StructureTooCostly);
        }
        *self.work -= cost;
        self.at = self.at.saturating_add(n);
        Ok(())
    }

    /// lopdf's `space`: whitespace and `%` comments that end in an end-of-line.
    fn space(&mut self) -> Result<(), Refusal> {
        loop {
            match self.peek() {
                Some(c) if is_whitespace(c) => self.advance(1)?,
                Some(b'%') => {
                    let rest = self.bytes.get(self.at..).unwrap_or_default();
                    let Some(eol) = rest.iter().position(|&c| c == b'\r' || c == b'\n') else {
                        // A comment with no end-of-line is not a comment to lopdf.
                        return Ok(());
                    };
                    self.advance(eol)?;
                }
                _ => return Ok(()),
            }
        }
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

    /// One value. Anything not needed is skipped as [`Value::Other`], permissively.
    fn value(&mut self, depth: usize) -> Result<Option<Value>, Refusal> {
        if depth == 0 {
            return Ok(None);
        }
        let value = match self.peek() {
            None => return Ok(None),
            Some(b'/') => Value::Name(self.name()?),
            Some(b'(') => {
                self.literal_string()?;
                Value::Other
            }
            Some(b'<') if self.starts_with(b"<<") => match self.dictionary(depth - 1)? {
                Some(entries) => Value::Dictionary(entries),
                None => return Ok(None),
            },
            Some(b'<') => {
                let rest = self.bytes.get(self.at..).unwrap_or_default();
                let end = rest
                    .iter()
                    .position(|&c| c == b'>')
                    .map_or(rest.len(), |p| p + 1);
                self.advance(end)?;
                Value::Other
            }
            Some(b'[') => {
                self.advance(1)?;
                let mut items = Vec::new();
                loop {
                    self.space()?;
                    match self.peek() {
                        Some(b']') => {
                            self.advance(1)?;
                            break;
                        }
                        None => return Ok(None),
                        Some(_) => match self.value(depth - 1)? {
                            Some(item) => items.push(item),
                            None => return Ok(None),
                        },
                    }
                }
                Value::Array(items)
            }
            Some(c) if is_regular(c) => {
                let rest = self.bytes.get(self.at..).unwrap_or_default();
                let len = rest
                    .iter()
                    .position(|&c| !is_regular(c))
                    .unwrap_or(rest.len());
                let token = rest.get(..len).unwrap_or_default();
                self.advance(len)?;
                std::str::from_utf8(token)
                    .ok()
                    .and_then(|t| t.parse::<i64>().ok())
                    .map_or(Value::Other, Value::Integer)
            }
            // A stray delimiter (`)`, `>`, `{`, `}`): skip it rather than fail, which is
            // more permissive than lopdf and so can only ever see more streams.
            Some(_) => {
                self.advance(1)?;
                Value::Other
            }
        };
        Ok(Some(value))
    }

    /// A dictionary from its `<<`. Keys that are not names are skipped, which lets a
    /// reference (`12 0 R`) pass as three values without derailing the keys after it.
    fn dictionary(&mut self, depth: usize) -> Result<Option<Entries>, Refusal> {
        self.advance(2)?;
        let mut entries = Vec::new();
        loop {
            self.space()?;
            if self.starts_with(b">>") {
                self.advance(2)?;
                return Ok(Some(entries));
            }
            let Some(key) = self.value(depth)? else {
                return Ok(None);
            };
            let Value::Name(key) = key else { continue };
            self.space()?;
            if self.starts_with(b">>") {
                self.advance(2)?;
                return Ok(Some(entries));
            }
            let Some(value) = self.value(depth)? else {
                return Ok(None);
            };
            entries.push((key, value));
        }
    }
}

/// Read a stream dictionary's decoding entries the way lopdf's `Stream` reads them.
fn spec_of(entries: &[(Vec<u8>, Value)]) -> StreamSpec {
    // lopdf's dictionary keeps the last value set for a key.
    let last = |key: &[u8]| entries.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v);
    let filters = match last(b"Filter") {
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
        _ => Vec::new(),
    };
    let mut params = Params::default();
    if let Some(Value::Dictionary(decode)) = last(b"DecodeParms") {
        let int = |key: &[u8]| {
            decode
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| match v {
                    Value::Integer(i) => Some(*i),
                    _ => None,
                })
        };
        params = Params {
            predictor: int(b"Predictor"),
            columns: int(b"Columns"),
            colors: int(b"Colors"),
            bits_per_component: int(b"BitsPerComponent"),
            early_change: int(b"EarlyChange"),
        };
    }
    StreamSpec { filters, params }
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

/// The dictionary after `keyword_end`, if one opens there after whitespace.
fn dictionary_after(cursor: &mut Cursor<'_>) -> Result<Option<Entries>, Refusal> {
    cursor.space()?;
    if !cursor.starts_with(b"<<") {
        return Ok(None);
    }
    cursor.dictionary(MAX_DEPTH)
}

/// What the raw scan learned about the file's structure, beyond the budget it charged.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Structure {
    /// Some trailer or cross-reference dictionary has an `/Encrypt` entry.
    pub(crate) encrypted: bool,
    /// Some cross-reference offset leads somewhere other than an `xref` table, which lopdf
    /// then reads as a cross-reference *stream*: the only kind that can point into object
    /// streams.
    pub(crate) xref_stream: bool,
}

/// Charge every stream in the raw file to `meter`, as lopdf would decode it, and report
/// what the file's structure says about encryption and cross-reference streams.
///
/// # Errors
///
/// [`Refusal`] as soon as the budget is spent, a predictor row would not fit in what is
/// left, or the parses have cost more than four times the file plus a mebibyte.
pub(crate) fn scan_raw(bytes: &[u8], meter: &mut Meter) -> Result<Structure, Refusal> {
    let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let mut work = len.saturating_mul(4).saturating_add(1 << 20);
    let mut encrypted = false;
    let mut offsets: Vec<i64> = Vec::new();
    let mut note = |entries: &[(Vec<u8>, Value)]| {
        for (key, value) in entries {
            encrypted |= key == b"Encrypt";
            if (key == b"Prev" || key == b"XRefStm")
                && let Value::Integer(offset) = value
            {
                offsets.push(*offset);
            }
        }
    };

    let mut from = 0;
    while let Some(found) = find(bytes, from, b"obj") {
        from = found + 3;
        if found >= 3 && bytes.get(found - 3..found) == Some(b"end") {
            continue;
        }
        let mut cursor = Cursor {
            bytes,
            at: found + 3,
            work: &mut work,
        };
        let Some(entries) = dictionary_after(&mut cursor)? else {
            continue;
        };
        note(&entries);
        let Some(data_start) = stream_data_start(&mut cursor)? else {
            continue;
        };
        let spec = spec_of(&entries);
        if spec.filters.is_empty() {
            continue;
        }
        // To the end of the file rather than to `/Length`: each decoder stops at the end
        // of its own encoding, and reading further can only count more, never less.
        let data = bytes.get(data_start..).unwrap_or_default();
        expand(data, &spec.filters, &spec.params, meter)?;
    }

    // Classic trailers are not objects, so they are found by their own keyword.
    let mut from = 0;
    while let Some(found) = find(bytes, from, b"trailer") {
        from = found + 7;
        let mut cursor = Cursor {
            bytes,
            at: found + 7,
            work: &mut work,
        };
        if let Some(entries) = dictionary_after(&mut cursor)? {
            note(&entries);
        }
    }

    let mut from = 0;
    while let Some(found) = find(bytes, from, b"startxref") {
        from = found + 9;
        let rest = bytes.get(from..).unwrap_or_default();
        let digits: Vec<u8> = rest
            .iter()
            .skip_while(|c| is_whitespace(**c))
            .take_while(|c| c.is_ascii_digit())
            .copied()
            .collect();
        if let Some(offset) = std::str::from_utf8(&digits)
            .ok()
            .and_then(|d| d.parse().ok())
        {
            offsets.push(offset);
        }
    }

    // lopdf reads a table only where `xref` starts exactly at the offset; anything else
    // there is tried as an object, which is a cross-reference stream.
    let xref_stream = offsets.iter().any(|offset| {
        usize::try_from(*offset)
            .ok()
            .and_then(|o| bytes.get(o..))
            .is_some_and(|rest| !rest.starts_with(b"xref"))
    });
    Ok(Structure {
        encrypted,
        xref_stream,
    })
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
    for object in doc.objects.values() {
        if let Object::Stream(stream) = object {
            let spec = spec_of_stream(stream);
            expand(&stream.content, &spec.filters, &spec.params, meter)?;
        }
    }
    Ok(())
}

/// What one stream decodes to, in bytes, under `cap`.
fn decoded_len(stream: &lopdf::Stream, cap: u64) -> Result<u64, Refusal> {
    let spec = spec_of_stream(stream);
    if spec.filters.is_empty() {
        return Ok(u64::try_from(stream.content.len()).unwrap_or(u64::MAX));
    }
    let mut meter = Meter::new(cap);
    expand(&stream.content, &spec.filters, &spec.params, &mut meter)?;
    Ok(cap - meter.remaining)
}

/// How much of the budget one page's content may use: a sixty-fourth.
///
/// Memory scales with a page's content, not with the file. lopdf joins the content into one
/// buffer and pdf-extract parses it into operations, each a heap object. Measured in a
/// release build on 2026-12-07, a page of text operators inflating to 16 MiB peaked at
/// 861 MB and one of 30 MiB at 1.6 GB: about 53 times the content. A sixty-fourth of the
/// 256 MB budget is 4 MiB a page, about 215 MB at that ratio, and still hundreds of times a
/// page of text, which is tens of kilobytes. Maps and engraved drawings can pass it; those
/// pages are skipped and reported, and the rest of the document is read.
pub(crate) const PAGE_SHARE: u64 = 64;

/// Which pages are too large to parse, and how large a page may be.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PagePlan {
    /// Page numbers, from 1, whose content is past [`Self::page_budget`].
    pub(crate) too_large: std::collections::BTreeSet<u32>,
    /// The per-page limit, in bytes.
    pub(crate) page_budget: u64,
}

/// Charge each page for the content lopdf joins for it, repeated references included, and
/// name the pages too large to parse.
///
/// `get_page_content` concatenates every stream a page lists into one buffer, so a page
/// that lists one stream a thousand times costs a thousand decodes and one buffer a
/// thousand times its size. A page past its share of the budget ([`PAGE_SHARE`]) is not
/// refused but left out, so one map does not cost the whole report. The pages that will be
/// read must together fit four budgets, since each is decoded afresh; past that the
/// document is refused.
pub(crate) fn check_page_contents(doc: &Document, budget: u64) -> Result<PagePlan, Refusal> {
    let mut sizes: std::collections::BTreeMap<ObjectId, u64> = std::collections::BTreeMap::new();
    let mut total = Meter::new(budget.saturating_mul(4));
    let page_budget = budget / PAGE_SHARE;
    let mut plan = PagePlan {
        too_large: std::collections::BTreeSet::new(),
        page_budget,
    };
    for (number, page) in doc.get_pages() {
        let mut page_bytes: u64 = 0;
        for id in doc.get_page_contents(page) {
            let size = if let Some(size) = sizes.get(&id) {
                *size
            } else {
                let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) else {
                    continue;
                };
                let size = decoded_len(stream, budget)?;
                sizes.insert(id, size);
                size
            };
            page_bytes = page_bytes.saturating_add(size);
            if page_bytes > page_budget {
                break;
            }
        }
        if page_bytes > page_budget {
            plan.too_large.insert(number);
            continue;
        }
        let page_bytes = usize::try_from(page_bytes).unwrap_or(usize::MAX);
        total
            .charge(page_bytes)
            .map_err(|_| Refusal::OverBudget { budget })?;
    }
    Ok(plan)
}

// --- recursion ----------------------------------------------------------------------------

/// How many forms deep pdf-extract may be sent: forms drawing forms drawing forms.
///
/// Real documents nest a form or two. Each level is a `process_stream` frame, and a cycle
/// is unbounded: a form that draws itself overflowed the stack and aborted the process in
/// a probe on 2026-12-07, and a stack overflow is not a panic, so nothing catches it.
const MAX_FORM_DEPTH: usize = 32;

/// How far up `/Parent` the page attributes may be inherited from.
const MAX_PARENT_DEPTH: usize = 256;

/// Whose resources a content stream is drawn with, as pdf-extract chooses them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Resources {
    /// The page's, inherited up its `/Parent` chain.
    Page(ObjectId),
    /// A form's own `/Resources`.
    Form(ObjectId),
}

/// Refuse a document that would send pdf-extract into unbounded recursion.
///
/// pdf-extract recurses in two places and guards neither. `get_inherited` follows a page's
/// `/Parent` until it finds the key, so a loop in the page tree with the key missing never
/// ends. `Do` draws an XObject by processing its content with its own resources, or with
/// the caller's when it has none, so a form that draws itself, directly or through
/// others, never ends either. Both are walked here first, without recursion of our own
/// past [`MAX_FORM_DEPTH`].
///
/// Pages in `skip` are the ones [`check_page_contents`] found too large to parse; they are
/// never handed to pdf-extract, so their content is not decoded here either.
pub(crate) fn check_recursion(
    doc: &Document,
    skip: &std::collections::BTreeSet<u32>,
) -> Result<(), Refusal> {
    let pages = doc.get_pages();
    for page in pages.values() {
        let mut seen = std::collections::BTreeSet::new();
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

    let mut walk = FormWalk {
        doc,
        names: std::collections::BTreeMap::new(),
        done: std::collections::BTreeSet::new(),
        path: Vec::new(),
    };
    for (number, page) in &pages {
        if skip.contains(number) {
            continue;
        }
        let content = doc.get_page_content(*page).unwrap_or_default();
        let resources = Resources::Page(*page);
        for name in drawn_names(&content) {
            if let Some(form) = walk.xobject(resources, &name) {
                walk.visit(form, resources, 1)?;
            }
        }
    }
    Ok(())
}

/// The names a content stream draws with `Do`, in order, repeats removed.
fn drawn_names(content: &[u8]) -> Vec<Vec<u8>> {
    let Ok(parsed) = lopdf::content::Content::decode(content) else {
        return Vec::new();
    };
    let mut names: Vec<Vec<u8>> = parsed
        .operations
        .iter()
        .filter(|op| op.operator == "Do")
        .filter_map(|op| op.operands.first())
        .filter_map(|o| o.as_name().ok())
        .map(<[u8]>::to_vec)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// One reference followed, as pdf-extract's `maybe_deref` follows it.
fn deref<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    match object {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(object),
        other => other,
    }
}

struct FormWalk<'a> {
    doc: &'a Document,
    /// What each XObject's content draws, decoded once.
    names: std::collections::BTreeMap<ObjectId, Vec<Vec<u8>>>,
    /// States already shown to end.
    done: std::collections::BTreeSet<(ObjectId, Resources)>,
    /// States on the current path, to see a cycle as it closes.
    path: Vec<(ObjectId, Resources)>,
}

impl FormWalk<'_> {
    /// The resource dictionary a content stream is drawn with.
    fn dictionary(&self, resources: Resources) -> Option<&lopdf::Dictionary> {
        match resources {
            Resources::Page(page) => {
                // `get_inherited`, iteratively: the page, then up `/Parent`, bounded by
                // the walk above.
                let mut current = self.doc.get_dictionary(page).ok()?;
                for _ in 0..MAX_PARENT_DEPTH {
                    if let Ok(value) = current.get(b"Resources") {
                        return deref(self.doc, value).as_dict().ok();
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

    fn visit(&mut self, form: ObjectId, caller: Resources, depth: usize) -> Result<(), Refusal> {
        let own = self
            .doc
            .get_object(form)
            .ok()
            .and_then(|o| o.as_stream().ok())
            .is_some_and(|s| {
                s.dict
                    .get(b"Resources")
                    .ok()
                    .is_some_and(|r| deref(self.doc, r).as_dict().is_ok())
            });
        let resources = if own { Resources::Form(form) } else { caller };
        let state = (form, resources);
        if self.path.contains(&state) || depth > MAX_FORM_DEPTH {
            return Err(Refusal::Recursion {
                what: "forms drawing forms",
            });
        }
        if self.done.contains(&state) {
            return Ok(());
        }
        if !self.names.contains_key(&form) {
            let content = self
                .doc
                .get_object(form)
                .ok()
                .and_then(|o| o.as_stream().ok())
                .map(|s| {
                    if s.filters().is_ok() {
                        s.decompressed_content()
                            .unwrap_or_else(|_| s.content.clone())
                    } else {
                        s.content.clone()
                    }
                })
                .unwrap_or_default();
            self.names.insert(form, drawn_names(&content));
        }
        let names = self.names.get(&form).cloned().unwrap_or_default();
        self.path.push(state);
        for name in names {
            if let Some(child) = self.xobject(resources, &name) {
                self.visit(child, resources, depth + 1)?;
            }
        }
        self.path.pop();
        self.done.insert(state);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn spec(dict: &[u8]) -> StreamSpec {
        let mut work = u64::MAX;
        let mut text = b"1 0 obj ".to_vec();
        text.extend_from_slice(dict);
        text.extend_from_slice(b" stream\nDATA");
        let mut cursor = Cursor {
            bytes: &text,
            at: 7,
            work: &mut work,
        };
        let entries = dictionary_after(&mut cursor)
            .unwrap()
            .expect("a dictionary");
        assert!(
            stream_data_start(&mut cursor).unwrap().is_some(),
            "a stream"
        );
        spec_of(&entries)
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
    fn ascii85_matches_the_reference_encoding() {
        // "Man " is the canonical ASCII85 example: 9jqo^
        let mut sink = Sink::new(usize::MAX, true);
        ascii85(b"9jqo^~>", &mut sink);
        assert_eq!(sink.kept.unwrap(), b"Man ");
    }

    #[test]
    fn a_decoder_stops_at_its_cap() {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(&vec![b' '; 1 << 20]).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut meter = Meter::new(1000);
        let refused = expand(
            &compressed,
            &[Filter::Flate],
            &Params::default(),
            &mut meter,
        );
        assert_eq!(refused, Err(Refusal::OverBudget { budget: 1000 }));
    }
}

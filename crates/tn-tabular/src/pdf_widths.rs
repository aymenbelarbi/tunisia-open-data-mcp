//! Glyph widths written as ranges, rewritten in the form pdf-extract reads.
//!
//! A composite font lists its glyph widths in `/W`, in two forms that may be mixed (ISO
//! 32000-1, 9.7.4.3): `c [w1 w2 …]` gives one width per code from `c` on, and
//! `first last w` gives one width to a whole range. pdf-extract 0.12.1 reads the first form
//! and drops the second: it takes `first` for all three numbers, so the range is empty and
//! each of its glyphs keeps the default width, a full unit. The text then has every such
//! glyph about twice as wide as it is drawn, and the gap before the next column is gone
//! (#615). Files printed to PDF from Windows write their widths this way.
//!
//! The document is corrected in memory, before any page is read, so the published library
//! stays as it is. `tests/pdf_columns.rs` holds a test that fails once pdf-extract reads
//! ranges itself; this module can go then.

use std::collections::BTreeSet;

use lopdf::{Dictionary, Document, Object, ObjectId};

use crate::pdf_guard::{Meter, Refusal};

/// The character codes a composite font can have: its codes are two bytes long at most.
pub(crate) const MAX_CODES: u64 = 65_536;

/// How deep in one object a font is looked for. A page that holds its resources, their
/// fonts, and a font's descendants inline puts the widths five levels down.
const MAX_DEPTH: usize = 8;

/// Rewrite every width range of the document's composite fonts as a list.
///
/// A range of a few bytes becomes one object per code, so what is written is charged to
/// `meter` before it is written. An array that is neither form is left as it is.
pub(crate) fn write_out_ranges(doc: &mut Document, meter: &mut Meter) -> Result<(), Refusal> {
    let mut apart = BTreeSet::new();
    for object in doc.objects.values_mut() {
        look_in(object, 0, &mut apart, meter)?;
    }
    for id in apart {
        if let Some(Object::Array(widths)) = doc.objects.get_mut(&id)
            && let Some(list) = one_by_one(widths, meter)?
        {
            *widths = list;
        }
    }
    Ok(())
}

/// Correct the fonts inside one object, and note the width arrays kept in objects of their
/// own: each is corrected once, however many fonts share it.
fn look_in(
    object: &mut Object,
    depth: usize,
    apart: &mut BTreeSet<ObjectId>,
    meter: &mut Meter,
) -> Result<(), Refusal> {
    if depth > MAX_DEPTH {
        return Ok(());
    }
    match object {
        Object::Array(items) => {
            for item in items {
                look_in(item, depth + 1, apart, meter)?;
            }
            Ok(())
        }
        Object::Dictionary(entries) => look_in_entries(entries, depth, apart, meter),
        Object::Stream(stream) => look_in_entries(&mut stream.dict, depth, apart, meter),
        _ => Ok(()),
    }
}

fn look_in_entries(
    entries: &mut Dictionary,
    depth: usize,
    apart: &mut BTreeSet<ObjectId>,
    meter: &mut Meter,
) -> Result<(), Refusal> {
    let composite = entries
        .get(b"Subtype")
        .and_then(Object::as_name)
        .is_ok_and(|name| name.starts_with(b"CIDFontType"));
    if composite {
        match entries.get(b"W") {
            Ok(Object::Reference(id)) => {
                apart.insert(*id);
            }
            Ok(Object::Array(widths)) => {
                if let Some(list) = one_by_one(widths, meter)? {
                    entries.set("W", list);
                }
            }
            _ => {}
        }
    }
    for (_, value) in entries.iter_mut() {
        look_in(value, depth + 1, apart, meter)?;
    }
    Ok(())
}

/// A width array with each range written out, or `None` when there is nothing to write out.
fn one_by_one(widths: &[Object], meter: &mut Meter) -> Result<Option<Vec<Object>>, Refusal> {
    let mut list = Vec::new();
    let mut codes: u64 = 0;
    let mut found = false;
    let mut rest = widths;
    loop {
        rest = match rest {
            [] => return Ok(found.then_some(list)),
            [first, Object::Array(given), tail @ ..] => {
                meter.charge(given.len().saturating_mul(size_of::<Object>()))?;
                list.push(first.clone());
                list.push(Object::Array(given.clone()));
                tail
            }
            [first, last, width, tail @ ..] => {
                let (Ok(from), Ok(to)) = (first.as_i64(), last.as_i64()) else {
                    return Ok(None);
                };
                let Some(count) = to
                    .checked_sub(from)
                    .and_then(|span| u64::try_from(span).ok())
                    .map(|span| span.saturating_add(1))
                else {
                    return Ok(None);
                };
                codes = codes.saturating_add(count);
                if codes > MAX_CODES {
                    return Err(Refusal::FontWidths { codes });
                }
                let count = usize::try_from(count).unwrap_or(usize::MAX);
                meter.charge(count.saturating_mul(size_of::<Object>()))?;
                list.push(first.clone());
                list.push(Object::Array(vec![width.clone(); count]));
                found = true;
                tail
            }
            _ => return Ok(None),
        };
    }
}

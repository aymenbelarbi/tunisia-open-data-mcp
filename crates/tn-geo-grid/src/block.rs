//! One number out of a compressed block.
//!
//! A block is decompressed only as far as the row of the cell, and only that row is worked on.

use std::io::Read;

use crate::GridError;
use crate::header::{Cell, Compression, Grid, Predictor, Stored, unsigned};

const SHORT: GridError = GridError::Truncated("the row of the cell");
const DAMAGED: GridError = GridError::Damaged("a block cannot be decompressed");

/// The number that the block holds at `cell`, counted from the corner of the block, before the
/// scale. `None` where the file marks that there is no value.
pub(crate) fn value(
    grid: &Grid,
    block: &[u8],
    cell: Cell,
    sample: u32,
) -> Result<Option<f64>, GridError> {
    let wide = grid.stored.bytes() as usize;
    let samples = if grid.together {
        grid.samples as usize
    } else {
        1
    };
    let in_row = grid.block_columns as usize * samples;
    // No larger than the whole block, which was compared with its limit when the header was read.
    let row_bytes = in_row * wide;
    let wanted = row_bytes * (cell.row as usize + 1);
    let decoded = decompress(grid.compression, block, wanted)?;
    let row = decoded.get(wanted - row_bytes..).ok_or(SHORT)?;
    let at = cell.column as usize * samples + sample as usize;
    let bits = match grid.predictor {
        Predictor::None => number(row, at, wide, grid.little_endian),
        Predictor::Difference => summed(row, at, samples, wide, grid.little_endian),
        Predictor::FloatingPoint => gathered(row, at, samples, in_row, wide),
    }
    .ok_or(GridError::Truncated("the cell"))?;
    let value = interpret(bits, grid.stored);
    let none = value.is_nan()
        || grid
            .no_data
            .is_some_and(|mark| is_mark(value, mark, grid.stored));
    Ok((!none).then_some(value))
}

/// Whether a value is the file's mark for none. The mark is a decimal text, so it is rounded as
/// the values are before the two are compared.
#[allow(clippy::cast_possible_truncation, clippy::float_cmp)]
fn is_mark(value: f64, mark: f64, stored: Stored) -> bool {
    match stored {
        Stored::F32 => value as f32 == mark as f32,
        _ => value == mark,
    }
}

/// The bits of the number at `at`, counted in numbers from the start of the row.
fn number(row: &[u8], at: usize, wide: usize, little_endian: bool) -> Option<u64> {
    let from = at.checked_mul(wide)?;
    let bytes = row.get(from..from.checked_add(wide)?)?;
    Some(unsigned(bytes, little_endian))
}

/// Undo the differences: the number at `at` is the sum of those before it in the row that belong
/// to the same value of a cell.
fn summed(row: &[u8], at: usize, samples: usize, wide: usize, little_endian: bool) -> Option<u64> {
    (at % samples..=at)
        .step_by(samples)
        .try_fold(0_u64, |sum, index| {
            Some(sum.wrapping_add(number(row, index, wide, little_endian)?))
        })
}

/// Undo the preparation of fractions: the bytes of a row are differences, and the heaviest bytes
/// of all its numbers come first, then the next heaviest.
fn gathered(row: &[u8], at: usize, samples: usize, in_row: usize, wide: usize) -> Option<u64> {
    let mut sums = vec![0_u8; samples];
    let mut bits = 0_u64;
    let mut found = 0;
    for (index, byte) in row.iter().enumerate() {
        let sum = sums.get_mut(index % samples)?;
        *sum = sum.wrapping_add(*byte);
        if index == found * in_row + at {
            bits = (bits << 8) | u64::from(*sum);
            found += 1;
            if found == wide {
                return Some(bits);
            }
        }
    }
    None
}

/// The number that the bits spell. Those above its width are not looked at.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn interpret(bits: u64, stored: Stored) -> f64 {
    match stored {
        Stored::U8 => f64::from(bits as u8),
        Stored::I8 => f64::from(bits as u8 as i8),
        Stored::U16 => f64::from(bits as u16),
        Stored::I16 => f64::from(bits as u16 as i16),
        Stored::U32 => f64::from(bits as u32),
        Stored::I32 => f64::from(bits as u32 as i32),
        Stored::F32 => f64::from(f32::from_bits(bits as u32)),
        Stored::F64 => f64::from_bits(bits),
    }
}

/// The first `wanted` bytes of a block, decompressed.
fn decompress(compression: Compression, block: &[u8], wanted: usize) -> Result<Vec<u8>, GridError> {
    match compression {
        Compression::None => block.get(..wanted).map(<[u8]>::to_vec).ok_or(SHORT),
        Compression::Deflate => fill(flate2::bufread::ZlibDecoder::new(block), wanted),
        Compression::Lzw => {
            let mut decoder =
                weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8);
            let mut decoded = vec![0; wanted];
            let (mut read, mut written) = (0, 0);
            while written < wanted {
                let (Some(from), Some(to)) = (block.get(read..), decoded.get_mut(written..)) else {
                    return Err(DAMAGED);
                };
                let step = decoder.decode_bytes(from, to);
                read += step.consumed_in;
                written += step.consumed_out;
                match step.status {
                    Err(_) => return Err(DAMAGED),
                    Ok(_) if step.consumed_in == 0 && step.consumed_out == 0 => return Err(SHORT),
                    Ok(weezl::LzwStatus::Done) if written < wanted => return Err(SHORT),
                    Ok(_) => {}
                }
            }
            Ok(decoded)
        }
    }
}

/// The first `wanted` bytes of a stream.
fn fill(stream: impl Read, wanted: usize) -> Result<Vec<u8>, GridError> {
    let mut decoded = Vec::with_capacity(wanted);
    stream
        .take(wanted as u64)
        .read_to_end(&mut decoded)
        .map_err(|_| DAMAGED)?;
    if decoded.len() == wanted {
        Ok(decoded)
    } else {
        Err(SHORT)
    }
}

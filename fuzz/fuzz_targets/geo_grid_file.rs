//! A grid file made of untrusted bytes (#753): its header, its index and one block of it.
//!
//! What must hold: the reader asks for bytes a bounded number of times, never for more than its
//! own limit at once, and a file that is accepted answers for each of its corners.
#![no_main]

use tn_geo_grid::{Cell, FIRST_READ, Grid, GridError, MAX_BLOCK_BYTES, Parts, Span, Step};

fn until<T>(
    file: &[u8],
    parts: &mut Parts<Vec<u8>>,
    ask: impl Fn(&Parts<Vec<u8>>) -> Result<Step<T>, GridError>,
) -> Option<T> {
    for _ in 0..40 {
        match ask(parts) {
            Err(_) => return None,
            Ok(Step::Ready(answer)) => return Some(answer),
            Ok(Step::Needs(Span { first, length })) => {
                assert!(length <= MAX_BLOCK_BYTES.max(FIRST_READ), "{length}");
                let at = |place: u64| usize::try_from(place).map_or(file.len(), |to| to.min(file.len()));
                let bytes = file[at(first)..at(first.saturating_add(length))].to_vec();
                parts.add(Span { first, length }, bytes);
            }
        }
    }
    panic!("the reader never stops asking");
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| {
        let mut parts = Parts::default();
        let Some(grid) = until(data, &mut parts, Grid::read) else {
            return;
        };
        let (columns, rows) = grid.size();
        for (column, row) in [(0, 0), (columns - 1, 0), (0, rows - 1), (columns - 1, rows - 1)] {
            for sample in [0, grid.samples() - 1] {
                let _ = until(data, &mut parts, |parts| {
                    grid.look_up(parts, Cell { column, row }, sample)
                });
            }
        }
    });
});

//! One compressed block made of untrusted bytes (#753), in each test grid in turn.
//!
//! The rest of the file is good, so every run reaches the decoder. The first byte picks the grid,
//! the second the cell, and the others take the place of the first block.
#![no_main]

use tn_geo_grid::{Cell, FIRST_READ, Grid, Parts, Span, Step};

/// A grid, and where its first block begins and how long it is.
const GRIDS: [(&[u8], usize, usize); 6] = [
    (include_bytes!("../../fixtures/geo/grids/deflate-tiles.tif"), 444, 448),
    (include_bytes!("../../fixtures/geo/grids/big-tiles.tif"), 624, 423),
    (include_bytes!("../../fixtures/geo/grids/lzw-rows.tif"), 522, 99),
    (include_bytes!("../../fixtures/geo/grids/lzw-scaled.tif"), 624, 150),
    (include_bytes!("../../fixtures/geo/grids/four-values.tif"), 463, 269),
    (include_bytes!("../../fixtures/geo/grids/plain.tif"), 366, 1_920),
];

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let [which, place, block @ ..] = data else {
        return;
    };
    let which = usize::from(*which) % GRIDS.len();
    let (good, first, length) = GRIDS[which];
    tn_fuzz::contained(|| {
        let mut file = good.to_vec();
        for (at, byte) in block.iter().take(length).enumerate() {
            file[first + at] = *byte;
        }
        let mut parts = Parts::default();
        parts.add(
            Span {
                first: 0,
                length: FIRST_READ,
            },
            file,
        );
        let Ok(Step::Ready(grid)) = Grid::read(&parts) else {
            panic!("the header of test grid {which} is good");
        };
        // A cell of the first block: that of the rows is one row, the others have sixteen or more.
        let row = if which == 2 { 0 } else { u32::from(place / 16) };
        let column = u32::from(place % 16);
        for sample in [0, grid.samples() - 1] {
            let _ = grid.look_up(&parts, Cell { column, row }, sample);
        }
    });
});

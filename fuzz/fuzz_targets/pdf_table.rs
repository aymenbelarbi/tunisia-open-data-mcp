//! The PDF reader that keeps places, and the lines, columns and checks built on it (#568).
#![no_main]

use tn_tabular::pdf_table::{Columns, adds_up, is_growth, is_share, lines};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| {
        let read = tn_tabular::extract_placed_text(data, &tn_fuzz::limits(), &[1, 2, 3]);
        for page in read.iter().flat_map(|read| &read.pages) {
            let lines = lines(page, 2.6);
            for count in [2, 6, 13] {
                let everywhere = (f64::NEG_INFINITY, f64::INFINITY);
                let Some(columns) = Columns::of_complete_rows(&lines, everywhere, count, 2) else {
                    continue;
                };
                for cells in lines.iter().filter_map(|line| columns.cells(line).ok()) {
                    let numbers: Vec<_> = cells.iter().flatten().collect();
                    if let [one, other, rest @ ..] = numbers.as_slice() {
                        let _ = adds_up(one, rest);
                        for rate in rest {
                            let _ = is_share(one, other, rate);
                            let _ = is_growth(one, other, 16, rate);
                        }
                    }
                }
            }
        }
    });
});

//! The reader that gives each cell of an HTML table its column (#569), and the wholesale prices read
//! with it (#589), on arbitrary pages. The seeds are the recorded files of the observatory.
#![no_main]

use tn_publications::{Month, read_market_prices};

const JULY: Month = Month {
    year: 2026,
    month: 7,
};

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let html = String::from_utf8_lossy(data);
    tn_fuzz::contained(|| {
        for series in read_market_prices(&html, JULY).into_values().flatten() {
            // A value for each column or none, which is a heading.
            let whole = series
                .rows
                .iter()
                .all(|row| row.values.is_empty() || row.values.len() == series.columns.len());
            assert!(whole, "{:?}", series.rows);
        }
        let Ok(tables) = tn_html_crawl::read_tables(&html, "table", "a page") else {
            return;
        };
        for row in tables.iter().flatten() {
            // Left to right, and never two cells in one column.
            let apart = row
                .windows(2)
                .all(|pair| pair[0].column + pair[0].span <= pair[1].column);
            assert!(apart, "{row:?}");
        }
    });
});

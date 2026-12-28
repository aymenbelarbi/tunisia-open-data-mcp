//! The finance ministry's workbooks as `tn-publications-mcp` reads them: the cells in their
//! places, then the years, the units and the labels.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| {
        if let Ok(grid) =
            tn_tabular::read_grid(data, tn_tabular::TabularFormat::Xls, &tn_fuzz::limits(), None)
        {
            let _ = tn_html_crawl::publications::read_series(&grid);
        }
    });
});

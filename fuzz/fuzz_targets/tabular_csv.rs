//! `tn_tabular::parse` on arbitrary bytes, read as Csv.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| tn_tabular::parse(data, tn_tabular::TabularFormat::Csv, &tn_fuzz::limits()));
});

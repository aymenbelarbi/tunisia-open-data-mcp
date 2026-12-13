//! `tn_tabular::parse` on arbitrary bytes, read as Tsv.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| tn_tabular::parse(data, tn_tabular::TabularFormat::Tsv, &tn_fuzz::limits()));
});

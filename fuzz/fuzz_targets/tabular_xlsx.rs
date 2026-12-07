//! `tn_tabular::parse` on arbitrary bytes, read as Xlsx.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| tn_tabular::parse(data, tn_tabular::TabularFormat::Xlsx, &tn_fuzz::limits()));
});

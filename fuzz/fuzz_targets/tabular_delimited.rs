//! Separator and character-set detection and the delimited reader, on arbitrary bytes.
//!
//! The same input is read as CSV and as TSV, so the separator sniffer (which chooses between
//! a comma, a semicolon, a tab and a pipe whatever the format implies), the decoder (UTF-8,
//! Windows-1252, Windows-1256 and IBM850) and the cell cap all see it.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    for format in [tn_tabular::TabularFormat::Csv, tn_tabular::TabularFormat::Tsv] {
        tn_fuzz::contained(|| tn_tabular::parse(data, format, &tn_fuzz::limits()));
    }
});

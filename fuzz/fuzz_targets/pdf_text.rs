//! The PDF reader on arbitrary bytes: `pdf_guard`'s scan, lopdf and pdf-extract.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    tn_fuzz::contained(|| tn_tabular::extract_pdf_text(data, &tn_fuzz::limits()));
});

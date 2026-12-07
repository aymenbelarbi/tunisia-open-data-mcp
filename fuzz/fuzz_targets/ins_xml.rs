//! The INS portal's XML parsers on arbitrary text.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    tn_fuzz::contained(|| tn_ins_client::parse_structure(&text));
    tn_fuzz::contained(|| tn_ins_client::parse_dimension_elements(&text));
});

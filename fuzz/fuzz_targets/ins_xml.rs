//! The INS portal's XML parsers on arbitrary text: the catalogue, dimension elements,
//! series and data borders.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    tn_fuzz::contained(|| tn_ins_client::parse_structure(&text));
    // Walked and searched as well as parsed: a deep tree used to parse fine and abort the
    // process later, in the walk or the drop (#258).
    tn_fuzz::contained(|| {
        tn_ins_client::parse_dimension_elements(&text)
            .map(|dimension| (dimension.len(), dimension.search("n", 5).total_matched))
    });
    tn_fuzz::contained(|| tn_ins_client::parse_series(&text));
    tn_fuzz::contained(|| tn_ins_client::parse_borders(&text));
});

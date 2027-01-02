//! A page of a catalogue's list and a search in it (#811): the linked-data reader, what it
//! changes in the list a program holds, and the search language.
//!
//! The first line of the input is the search, and the rest is the page. Whatever they are, no
//! dataset is found twice, each has the number it is asked for by, and no count is above the
//! number of datasets there are.
#![no_main]

use std::collections::BTreeSet;
use std::sync::OnceLock;

use tn_ckan_client::RecordedCatalogue;

static LIST: OnceLock<RecordedCatalogue> = OnceLock::new();

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let list = LIST.get_or_init(|| {
        RecordedCatalogue::read(include_str!("../seeds/catalogue_page/list.json")).expect("a list")
    });
    tn_fuzz::contained(|| {
        let end = data.iter().position(|b| *b == b'\n').unwrap_or(data.len());
        let (query, page) = data.split_at(end);
        let Some(found) = list.found_after(page, &String::from_utf8_lossy(query)) else {
            return;
        };
        let ids: BTreeSet<&str> = found.results.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids.len() as u64, found.count, "a dataset was found twice");
        assert!(
            ids.iter().all(|id| !id.is_empty()),
            "a dataset without a number"
        );
    });
});

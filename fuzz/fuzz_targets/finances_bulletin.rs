//! The finance ministry's monthly bulletin (#577) and the full rainfall report (#587): the tables of a
//! recorded one with its words moved, changed and exchanged, and the page that lists the bulletins.
//!
//! `pdf_table` already covers the reading of the PDF itself. Here the changes start from what
//! that reading gives, so that nearly every input is still something like a report.
#![no_main]

use std::sync::OnceLock;

use tn_publications::{
    Kind, Month, PAGES, RAIN_PAGES, issues_of, read_bulletin, read_list, read_rain_report,
};
use tn_tabular::PlacedPages;

static BULLETIN: OnceLock<PlacedPages> = OnceLock::new();
static RAIN: OnceLock<PlacedPages> = OnceLock::new();

fn placed(pdf: &[u8], pages: std::ops::RangeInclusive<u32>) -> PlacedPages {
    let pages: Vec<u32> = pages.collect();
    let limits = tn_tabular::IngestLimits::default();
    tn_tabular::extract_placed_text(pdf, &limits, &pages).expect("a recorded report")
}

fn bulletin() -> PlacedPages {
    let pdf = include_bytes!("../../fixtures/publications/finances/bulletin-2025-12.pdf");
    BULLETIN.get_or_init(|| placed(pdf, PAGES)).clone()
}

fn rain() -> PlacedPages {
    let pdf = include_bytes!("../../fixtures/publications/onagri/pluviometrie-2026-12-25.pdf");
    RAIN.get_or_init(|| placed(pdf, RAIN_PAGES)).clone()
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    // The first byte says which report.
    let of_rain = data.first().is_some_and(|kind| kind % 2 == 1);
    let mut placed = if of_rain { rain() } else { bulletin() };
    tn_fuzz::contained(|| {
        let Some((kind, rest)) = data.split_first() else {
            return;
        };
        if *kind == b'<' {
            let html = String::from_utf8_lossy(data);
            let page = url::Url::parse("https://www.finances.gov.tn/fr/telechargement");
            if let Ok(list) = page.map(|page| read_list(&html, &page, 0)) {
                let _ = list.map(|list| issues_of(Kind::Bulletin, &list.entries));
            }
            return;
        }
        // Six bytes a change: which page and word, what to do, and with what.
        for change in rest.chunks_exact(6) {
            let count = placed.pages.len().max(1);
            let Some(page) = placed.pages.get_mut(usize::from(change[0]) % count) else {
                continue;
            };
            let count = page.pieces.len().max(1);
            let at = usize::from(u16::from_le_bytes([change[1], change[2]])) % count;
            let by = f64::from(i8::from_le_bytes([change[4]]));
            let other = usize::from(change[5]) % count;
            let words = page.pieces.get(other).map(|piece| piece.text.clone());
            let Some(piece) = page.pieces.get_mut(at) else {
                continue;
            };
            match change[3] % 6 {
                0 => {
                    piece.left += by;
                    piece.right += by;
                }
                1 => piece.up += by,
                2 => piece.right += by,
                3 => piece.text = words.unwrap_or_default(),
                4 => piece.text.push(char::from(change[5])),
                _ => {
                    page.pieces.remove(at);
                }
            }
        }
        let month = Month {
            year: 2025,
            month: 12,
        };
        let month_of_rain = Month {
            year: 2026,
            month: 12,
        };
        if of_rain {
            let _ = read_rain_report(&placed, month_of_rain, 25);
        } else {
            let _ = read_bulletin(&placed, month);
        }
    });
});

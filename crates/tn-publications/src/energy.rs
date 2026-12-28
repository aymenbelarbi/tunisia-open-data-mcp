//! The energy ministry's page of publications (#581).
//!
//! `docs/02-server-specs/MCP-12-energiemines-gov-tn-12.md` states the rules. Monthly reports,
//! yearly balances and other documents stand on one page, each link with its title.

use tn_html_crawl::{CrawlError, Expectation, harvest_links};
use url::Url;

use super::issues::{Entry, Kind, ListPage};

/// How many documents of each kind the page must hold: it had 86 and 22 on 2026-12-28, and the
/// ministry adds to them.
const AT_LEAST: [(Kind, &str, usize); 2] = [
    (
        Kind::EnergyReport,
        "titles that begin `Conjoncture énergétique`",
        80,
    ),
    (Kind::EnergyBalance, "titles of a yearly energy balance", 20),
];

/// Read the page.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when it links fewer reports or balances than it did: a page that
/// changed must not look like a ministry that withdrew them.
pub(crate) fn read_page(html: &str, page: &Url) -> Result<ListPage, CrawlError> {
    let any = Expectation::at_least(0, "documents");
    // In the page's order, which `harvest_files` does not keep.
    let entries: Vec<Entry> = harvest_links(html, page, "a[href]", &any)?
        .into_iter()
        .filter(|link| {
            let name = link.file_name().and_then(|name| name.rsplit_once('.'));
            name.is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("pdf"))
        })
        .filter_map(|link| {
            Some(Entry {
                title: link.text?,
                url: link.url,
            })
        })
        .collect();
    for (kind, selector, expected) in AT_LEAST {
        let found = entries
            .iter()
            .filter(|entry| kind.names(&entry.title))
            .count();
        if found < expected {
            return Err(CrawlError::ShapeChanged {
                describing: "the energy ministry's page of publications",
                selector: selector.to_owned(),
                found,
                expected,
            });
        }
    }
    Ok(ListPage { entries, last: 0 })
}

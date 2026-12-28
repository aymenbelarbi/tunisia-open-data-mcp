//! The agriculture observatory's lists of wholesale prices and of rainfall reports, the page of an
//! older month's prices (#589), and the search for the reports of a month or a year (#586).
//!
//! `docs/02-server-specs/MCP-13-onagri-nat-tn-13.md` states the rules.

use scraper::{ElementRef, Html, Selector};
use tn_html_crawl::{CrawlError, Expectation, harvest_links};
use tn_mcp_common::fold;
use url::Url;

use super::issues::{Entry, ListPage};

/// The names of the one site. Its pages link files under any of them, with `http` or `https`.
const NAMES: [&str; 4] = [
    "www.onagri.nat.tn",
    "onagri.nat.tn",
    "www.onagri.tn",
    "onagri.tn",
];

const LIST: &str = "the observatory's list of documents";

/// The search among the daily rainfall reports, by words of the title. It ignores accents and
/// capitals, and answers with the same page as the list, a hundred reports each.
const SEARCH: &str = "search_3/fr/181?limit=100";

/// The page of the site at `site` that lists the rainfall reports whose title has these words.
pub(crate) fn search_of(site: &Url, words: &str) -> Result<Url, CrawlError> {
    let mut page = site.join(SEARCH)?;
    page.query_pairs_mut().append_pair("titre", words);
    Ok(page)
}

/// The day of its first report, on the list of 2026-12-28.
pub(crate) const FIRST_REPORT: &str = "2 July 2014";

/// What the site writes in the only row of a search that finds nothing.
const NOTHING_FOUND: &str = "no_results_found";

/// Read a page of the list or of a search, whose first page is number 0 here and 1 on the site.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when the page does not show as many entries as it counts, and when
/// it has none and is not a search that says it found nothing.
pub(crate) fn read_list(html: &str, page: &Url, number: usize) -> Result<ListPage, CrawlError> {
    let document = Html::parse_document(html);
    let [counter, row, link] = ["#compteur", "table tbody tr", "td a[href]"].map(selector);
    let (counter, row, link) = (counter?, row?, link?);

    let is_search = page.query_pairs().any(|(name, _)| name == "titre");
    if is_search && found_nothing(&document, &counter, &row) {
        return Ok(ListPage {
            entries: Vec::new(),
            last: number,
        });
    }
    // `Affichage de 1 à 100 sur 190`.
    let counted = document
        .select(&counter)
        .next()
        .map(said)
        .and_then(|text| {
            let numbers: Vec<usize> = text
                .split_whitespace()
                .filter_map(|word| word.parse().ok())
                .collect();
            <[usize; 3]>::try_from(numbers).ok()
        })
        .ok_or_else(|| CrawlError::ShapeChanged {
            describing: LIST,
            selector: "#compteur".to_owned(),
            found: 0,
            expected: 1,
        })?;
    let [from, to, all] = counted;
    let expected = (to + 1).saturating_sub(from);

    let mut found = 0;
    let mut entries = Vec::new();
    for row in document.select(&row) {
        // The picture beside the title links the same file.
        let titled = row.select(&link).find(|link| !said(*link).is_empty());
        let Some(titled) = titled else { continue };
        found += 1;
        let url = titled
            .value()
            .attr("href")
            .and_then(|href| on_the_site(href, page));
        if let Some(url) = url {
            entries.push(Entry {
                title: said(titled),
                url,
            });
        }
    }
    if found != expected || found == 0 {
        return Err(CrawlError::ShapeChanged {
            describing: LIST,
            selector: "table tbody tr".to_owned(),
            found,
            expected: expected.max(1),
        });
    }
    // Every page but the last is as long as the first.
    let last = if to >= all { number } else { number + 1 };
    Ok(ListPage { entries, last })
}

/// Whether the page has its counter, empty, and the one row that says nothing was found.
fn found_nothing(document: &Html, counter: &Selector, row: &Selector) -> bool {
    let counts_nothing = document
        .select(counter)
        .next()
        .is_some_and(|counter| said(counter).is_empty());
    let rows: Vec<String> = document.select(row).map(said).collect();
    counts_nothing && matches!(rows.as_slice(), [only] if only.contains(NOTHING_FOUND))
}

/// The file that the page of an older month links: the one link to an HTML file that has words.
///
/// # Errors
///
/// [`CrawlError::Ambiguous`] when two links fit.
pub(crate) fn linked_file(html: &str, page: &Url) -> Result<Option<Url>, CrawlError> {
    let any = Expectation::at_least(0, "links");
    let mut files: Vec<Url> = harvest_links(html, page, "a[href]", &any)?
        .into_iter()
        .filter(|link| link.text.is_some())
        .filter(|link| {
            let name = link.file_name().and_then(|name| name.rsplit_once('.'));
            name.is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("html"))
        })
        .filter_map(|link| on_the_site(&link.href, page))
        .collect();
    files.sort();
    files.dedup();
    match (files.pop(), files.is_empty()) {
        (file, true) => Ok(file),
        (file, false) => Err(CrawlError::Ambiguous {
            describing: "the observatory's page of a month's prices",
            names: files.into_iter().chain(file).map(String::from).collect(),
        }),
    }
}

/// A link of the site, whichever of its names it is written with, on the site that `page` is of.
fn on_the_site(href: &str, page: &Url) -> Option<Url> {
    let url = page.join(href.trim()).ok()?;
    let ours = url.host_str() == page.host_str()
        || url.host_str().is_some_and(|host| NAMES.contains(&host));
    if !ours {
        return None;
    }
    let mut own = page.join(url.path()).ok()?;
    own.set_query(url.query());
    Some(own)
}

/// Whether an address is that of an entry's page and not of a file.
pub(crate) fn is_a_page(url: &Url) -> bool {
    url.path().starts_with("/post/")
}

/// Whether a title counts a part of a month: `1ere quinzaine`, `3ème Semaine`, `(15 يوما)`.
pub(crate) fn is_of_some_days(title: &str) -> bool {
    let title = fold(title);
    ["quinzaine", "semaine", "يوما", "النصف", "العشريه"]
        .iter()
        .any(|part| title.contains(part))
}

fn selector(text: &str) -> Result<Selector, CrawlError> {
    Selector::parse(text).map_err(|error| CrawlError::BadSelector {
        selector: text.to_owned(),
        detail: error.to_string(),
    })
}

/// The words of an element that a reader sees. The picture of a PDF file is drawn by a script.
fn said(element: ElementRef<'_>) -> String {
    let text: String = element
        .descendants()
        .filter(|node| {
            let parent = node.parent().and_then(|parent| parent.value().as_element());
            parent.is_none_or(|parent| parent.name() != "script")
        })
        .filter_map(|node| node.value().as_text())
        .map(|text| &**text)
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

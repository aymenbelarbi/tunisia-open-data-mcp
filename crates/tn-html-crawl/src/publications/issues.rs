//! The issues of a publication that comes out by the month: its list, and what a title says (#565).
//!
//! `docs/05-architecture/publications-program.md` states both rules: a link is resolved as a
//! browser does it, and a period is read from the title and from nothing else.

use std::collections::BTreeSet;

use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use tn_mcp_common::date::days_in_month;
use tn_mcp_common::fold;
use url::Url;

use super::bulletin::Month;
use crate::error::CrawlError;
use crate::harvest::base_of;

/// The days a document covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Period {
    /// The last month. First, so that periods sort by their end.
    pub last: Month,
    /// The first month.
    pub first: Month,
    /// The day, for a document of one day.
    pub day: Option<u8>,
}

impl Period {
    /// The first day, as `2025-01-01`.
    #[must_use]
    pub fn start(&self) -> String {
        date(self.first, self.day.unwrap_or(1))
    }

    /// The last day, as `2025-11-30`.
    #[must_use]
    pub fn end(&self) -> String {
        let last = days_in_month(self.last.year, self.last.month);
        date(self.last, self.day.unwrap_or(last))
    }
}

fn date(month: Month, day: u8) -> String {
    format!("{:04}-{:02}-{day:02}", month.year, month.month)
}

/// Read the period a title names, or nothing when it names none.
///
/// French and Tunisian Arabic months are read, whatever the accents and capitals. `à fin` counts
/// from January. Of two dates joined by `et` the later closes the period.
#[must_use]
pub fn period_of(title: &str) -> Option<Period> {
    let words = words(title);
    let at = words.iter().rposition(|word| year(word).is_some())?;
    let year = year(words.get(at)?)?;
    let before = words.get(..at)?;
    let through = before.iter().any(|word| is_to_the_end_of(word));

    let Some(month) = before.last().and_then(|word| month_of(word)) else {
        // `à fin 2019`: the whole year. A year that nothing introduces is not a period.
        let whole = before.last().is_some_and(|word| is_to_the_end_of(word));
        let of = |month| Month { year, month };
        return whole.then_some(Period {
            first: of(1),
            last: of(12),
            day: None,
        });
    };
    let last = Month { year, month };
    let day = before
        .iter()
        .rev()
        .skip(1)
        .find(|word| *word != "er")
        .and_then(|word| word.parse::<u8>().ok())
        .filter(|day| (1..=days_in_month(year, month)).contains(day));
    let first = if through && day.is_none() { 1 } else { month };
    Some(Period {
        first: Month { year, month: first },
        last,
        day,
    })
}

/// The words of a title, folded. `Janvier2022` is two.
fn words(title: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = None;
    for c in fold(title).chars() {
        let kind = c.is_alphanumeric().then_some(c.is_numeric());
        match (kind, words.last_mut()) {
            (Some(_), Some(word)) if before == Some(kind) => word.push(c),
            (Some(_), _) => words.push(c.to_string()),
            (None, _) => {}
        }
        before = Some(kind);
    }
    words
}

/// `à fin`, once written `Afin`, and its Arabic.
fn is_to_the_end_of(word: &str) -> bool {
    word == "fin" || word == "afin" || word == fold("موفى")
}

fn year(word: &str) -> Option<u16> {
    let year = word.parse().ok().filter(|_| word.len() == 4)?;
    (1990..2100).contains(&year).then_some(year)
}

/// The month a word names in French or in Tunisian Arabic.
fn month_of(word: &str) -> Option<u8> {
    const MONTHS: [[&str; 2]; 12] = [
        ["janvier", "جانفي"],
        ["fevrier", "فيفري"],
        ["mars", "مارس"],
        ["avril", "أفريل"],
        ["mai", "ماي"],
        ["juin", "جوان"],
        ["juillet", "جويلية"],
        ["aout", "أوت"],
        ["septembre", "سبتمبر"],
        ["octobre", "أكتوبر"],
        ["novembre", "نوفمبر"],
        ["decembre", "ديسمبر"],
    ];
    let index = MONTHS
        .iter()
        .position(|names| names.iter().any(|name| fold(name) == word))?;
    u8::try_from(index + 1).ok()
}

/// One document of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Its title, as the page gives it.
    pub title: String,
    /// Where it is.
    pub url: Url,
}

/// One page of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListPage {
    /// Its documents, in the page's order: the latest upload first.
    pub entries: Vec<Entry>,
    /// The number of the list's last page, counted from 0.
    pub last: usize,
}

/// How many documents the ministry puts on a page.
const A_PAGE: usize = 10;

/// Read one page of the finance ministry's list.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when a page that is not the last holds fewer than ten documents,
/// or the last holds none, and when a full page links no other page: a page that changed must not
/// look like a ministry that stopped.
pub fn read_list(html: &str, page: &Url, number: usize) -> Result<ListPage, CrawlError> {
    let document = Html::parse_document(html);
    let base = base_of(&document, page);
    let [item, title, link, pager] =
        [".wrpDocList", ".ttr", "a[href]", ".pager__item a[href]"].map(Selector::parse);
    let (Ok(item), Ok(title), Ok(link), Ok(pager)) = (item, title, link, pager) else {
        return Err(CrawlError::BadSelector {
            selector: ".wrpDocList".to_owned(),
            detail: "the list's selectors do not parse".to_owned(),
        });
    };

    let entries: Vec<Entry> = document
        .select(&item)
        .filter_map(|item| {
            let title = said(item.select(&title).next()?);
            let href = item.select(&link).next()?.value().attr("href")?;
            let url = base.join(href).ok()?;
            Some(Entry { title, url })
        })
        .collect();
    let linked = document
        .select(&pager)
        .filter_map(|link| base.join(link.value().attr("href")?).ok())
        .filter_map(|url| {
            let (_, number) = url.query_pairs().find(|(name, _)| name == "page")?;
            number.parse::<usize>().ok()
        })
        .max();
    let last = linked.unwrap_or(0).max(number);

    // A full first page that links no other has lost its links, not its other pages.
    let expected = match linked {
        None if entries.len() >= A_PAGE => entries.len() + 1,
        _ if number < last => A_PAGE,
        _ => 1,
    };
    if entries.len() < expected {
        return Err(CrawlError::ShapeChanged {
            describing: "the finance ministry's list of documents",
            selector: ".wrpDocList".to_owned(),
            found: entries.len(),
            expected,
        });
    }
    Ok(ListPage { entries, last })
}

fn said(element: ElementRef<'_>) -> String {
    let text: String = element.text().collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One issue of a publication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// The title, as the page gives it.
    pub title: String,
    /// The file.
    pub url: Url,
    /// What it covers.
    pub period: Period,
    /// Whether a later upload covers the same period.
    pub replaced: bool,
}

/// Whether a document is a monthly bulletin, by its title.
fn is_bulletin(entry: &Entry) -> bool {
    let title = fold(&entry.title);
    title.contains("resultats provisoir") && title.contains("execution")
}

/// The bulletins whose title names no month this reader knows. They are not offered as issues,
/// and an answer that could miss one of them says so.
#[must_use]
pub(super) fn undated(entries: &[Entry]) -> Vec<&Entry> {
    entries
        .iter()
        .filter(|entry| is_bulletin(entry) && period_of(&entry.title).is_none())
        .collect()
}

/// The monthly bulletins among the documents of a list, in the list's order.
///
/// The half-yearly reports, notes and citizen budgets of the same list are other documents.
/// A document that stands on two pages, because one was added while they were read, counts once.
#[must_use]
pub fn bulletins(entries: &[Entry]) -> Vec<Issue> {
    let mut files = BTreeSet::new();
    let mut periods = BTreeSet::new();
    entries
        .iter()
        .filter(|entry| is_bulletin(entry))
        .filter_map(|entry| Some((entry, period_of(&entry.title)?)))
        .filter(|(entry, _)| files.insert(entry.url.clone()))
        .map(|(entry, period)| Issue {
            title: entry.title.clone(),
            url: entry.url.clone(),
            period,
            replaced: !periods.insert(period),
        })
        .collect()
}

/// The months of a column that begins in January, such as `January-November`.
pub(crate) fn from_january(month: u8) -> String {
    match name(month) {
        "January" | "" => "January".to_owned(),
        last => format!("January-{last}"),
    }
}

/// The month's English name; empty for a number that is none.
pub(crate) fn name(month: u8) -> &'static str {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    usize::from(month)
        .checked_sub(1)
        .and_then(|index| NAMES.get(index))
        .copied()
        .unwrap_or("")
}

//! The issues of a publication: the list they stand on, and what a title says (#565, #578).
//!
//! `docs/05-architecture/publications-program.md` states both rules: a link is resolved as a
//! browser does it, and a period is read from the title and from nothing else.

use std::collections::BTreeSet;

use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use tn_mcp_common::date::days_in_month;
use tn_mcp_common::fold;
use url::Url;

use super::onagri::is_of_some_days;
use super::report_table::Month;
use tn_html_crawl::{CrawlError, base_of};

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
/// French and Tunisian Arabic months are read, whatever the accents and capitals, and
/// `لشهرأفريل`, "for the month of April", though it is written as one word. `à fin` counts
/// from January. Of two dates joined by `et` the later closes the period.
#[must_use]
pub fn period_of(title: &str) -> Option<Period> {
    let words = words(title);
    let at = words.iter().rposition(|word| year(word).is_some())?;
    let year = year(words.get(at)?)?;
    let before = words.get(..at)?;
    let through = before.iter().any(|word| is_to_the_end_of(word));

    let Some(month) = before.last().and_then(|word| {
        let word = word.strip_prefix(fold("لشهر").as_str()).unwrap_or(word);
        month_of(word)
    }) else {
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

pub(super) fn year(word: &str) -> Option<u16> {
    let year = word.parse().ok().filter(|_| word.len() == 4)?;
    (1990..2100).contains(&year).then_some(year)
}

/// The names of the months: French without accents, Tunisian Arabic, and the English ones that
/// titles have.
const MONTHS: [&[&str]; 12] = [
    &["janvier", "جانفي"],
    &["fevrier", "فيفري"],
    &["mars", "مارس"],
    &["avril", "أفريل"],
    &["mai", "ماي"],
    &["juin", "جوان"],
    &["juillet", "جويلية"],
    &["aout", "أوت"],
    &["septembre", "سبتمبر", "september"],
    &["octobre", "أكتوبر"],
    &["novembre", "نوفمبر"],
    &["decembre", "ديسمبر"],
];

/// The names a month has in titles with Latin letters, the usual one first: `decembre`.
pub(super) fn latin_names(month: u8) -> impl Iterator<Item = &'static str> {
    let names = usize::from(month)
        .checked_sub(1)
        .and_then(|index| MONTHS.get(index));
    names
        .into_iter()
        .flat_map(|names| names.iter().copied())
        .filter(|name| name.is_ascii())
}

/// The name of each month in Tunisian Arabic, from January.
pub(super) fn arabic_names() -> impl Iterator<Item = &'static str> {
    MONTHS
        .iter()
        .filter_map(|names| names.iter().copied().find(|name| !name.is_ascii()))
}

/// The month a word, folded, names in French or in Tunisian Arabic.
pub(super) fn month_of(word: &str) -> Option<u8> {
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
    /// What a caller passes: `2025-11`, `2026-12-25` for a daily report, or for a finance law
    /// `2027` or `2021-amending`.
    pub id: String,
    /// The title, as the page gives it.
    pub title: String,
    /// The file.
    pub url: Url,
    /// Earlier uploads with the same title.
    pub also_at: Vec<Url>,
    /// What it covers.
    pub period: Period,
    /// Whether a later upload covers the same period.
    pub replaced: bool,
}

/// The documents that one publication takes from a list, which holds others too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The monthly bulletin of provisional results.
    Bulletin,
    /// The finance law of a year, and the one that amends it.
    FinanceLaw,
    /// The report on half a year of the budget.
    HalfYearReport,
    /// The brochure on the State's debt.
    DebtBrochure,
    /// The energy ministry's monthly report, `Conjoncture énergétique`.
    EnergyReport,
    /// The national energy balance of a year, the ministry's report on it, or its review of
    /// several years.
    EnergyBalance,
    /// The prices of a month at the wholesale market of Bir El Kassaa.
    MarketPrices,
    /// The rain of a day, and of the season to that day.
    DailyRainfall,
    /// The water observatory's post on the alerts of a month, or of a whole year: `Carte de la
    /// soif`.
    WaterAlerts,
}

impl Kind {
    /// Whether a document is one of these, by its title.
    pub(crate) fn names(self, title: &str) -> bool {
        match self {
            Self::Bulletin => {
                let title = fold(title);
                title.contains("resultats provisoir") && title.contains("execution")
            }
            // A draft, a presentation or a report on the law begins with another word.
            Self::FinanceLaw => {
                let words = words(title);
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                let law = words
                    .strip_prefix(&["la", "version", "mise", "a", "jour", "de", "la"])
                    .unwrap_or(&words);
                matches!(law, ["loi", "de" | "des", "finances", ..])
            }
            Self::HalfYearReport => fold(title).contains("rapport semestriel"),
            Self::DebtBrochure => words(title).iter().any(|word| word == "brochure"),
            Self::EnergyReport => fold(title).starts_with("conjoncture energetique"),
            // The note on the ministry's method names the balance too, and no year.
            Self::EnergyBalance => {
                let title = fold(title);
                (title.contains("bilan national") || title.contains("bilan energetique"))
                    && words(&title).iter().any(|word| year(word).is_some())
            }
            // Half a month and a week are parts of a month that has a file of its own. Some have
            // no year.
            Self::MarketPrices => {
                let folded = fold(title);
                (folded.contains("mercuriale") || folded.contains(&fold("تطور التزويد")))
                    && !is_of_some_days(title)
            }
            // `Pluviométrie`, and once `Pluviométire`.
            Self::DailyRainfall => fold(title).starts_with("pluviomet"),
            // A feast is no month: `Ramadan 2021`, `Aid Al-Adhha 2025`.
            Self::WaterAlerts => {
                let title = fold(title);
                let feast = title.contains("ramadan") || title.contains("aid ");
                title.contains("carte de la soif") && !feast
            }
        }
    }

    /// The issue a title names and what it covers.
    fn read(self, title: &str) -> Option<(String, Period)> {
        match self {
            Self::FinanceLaw => {
                let words = words(title);
                let year = words.iter().rev().find_map(|word| year(word))?;
                let amends = words
                    .iter()
                    .any(|word| word == "complementaire" || word == "rectificative");
                let id = format!("{year}{}", if amends { "-amending" } else { "" });
                Some((id, months(year, 1, 12)))
            }
            // Its figures run from January, whether the title says so or names the month alone. A
            // bare year is that of December.
            Self::EnergyReport => {
                let last = period_of(title).map(|period| period.last).or_else(|| {
                    let year = words(title).iter().rev().find_map(|word| year(word))?;
                    Some(Month { year, month: 12 })
                })?;
                Some((month_id(last), months(last.year, 1, last.month)))
            }
            Self::EnergyBalance => {
                let words = words(title);
                let mut years = words.iter().filter_map(|word| year(word));
                let first = years.next()?;
                if let Some(last) = years.next_back() {
                    let period = Period {
                        first: Month {
                            year: first,
                            month: 1,
                        },
                        ..months(last, 1, 12)
                    };
                    return Some((format!("{first}-{last}"), period));
                }
                let report = words.first().is_some_and(|word| word == "rapport");
                let id = format!("{first}{}", if report { "-report" } else { "" });
                Some((id, months(first, 1, 12)))
            }
            Self::Bulletin | Self::HalfYearReport | Self::DebtBrochure | Self::MarketPrices => {
                let period = period_of(title).or_else(|| half_year(title))?;
                Some((month_id(period.last), period))
            }
            Self::DailyRainfall => {
                let period = period_of(title)?;
                Some((day_id(period.last, period.day?), period))
            }
            // `Carte de la soif - Octobre 2026`, and of a year `Carte de la soif - 2024`.
            Self::WaterAlerts => {
                if let Some(period) = period_of(title) {
                    return Some((month_id(period.last), period));
                }
                let year = words(title).iter().rev().find_map(|word| year(word))?;
                Some((year.to_string(), months(year, 1, 12)))
            }
        }
    }

    /// Whether an issue holds the table, and not only text. A report on a balance stands beside
    /// it, and so does the review of ten years. Prices before July 2021 are pictures and PDF files.
    pub(crate) fn has_table(self, id: &str) -> bool {
        match self {
            Self::EnergyBalance => !id.contains('-'),
            Self::MarketPrices => id >= "2021-07",
            Self::WaterAlerts => false,
            _ => true,
        }
    }

    /// Whether the publisher's list runs from the latest upload to the first.
    pub(crate) fn is_listed_in_order(self) -> bool {
        !matches!(self, Self::MarketPrices | Self::DailyRainfall)
    }

    /// Whether there is one for most days, so that one is found by a search and not by the list.
    pub(crate) fn is_daily(self) -> bool {
        self == Self::DailyRainfall
    }

    /// Whether there is one for each year.
    pub(crate) fn is_yearly(self) -> bool {
        matches!(self, Self::FinanceLaw | Self::EnergyBalance)
    }

    /// One of them, in an answer.
    pub(super) fn noun(self) -> &'static str {
        match self {
            Self::Bulletin => "monthly bulletin",
            Self::FinanceLaw => "finance law",
            Self::HalfYearReport => "half-yearly report",
            Self::DebtBrochure => "debt brochure",
            Self::EnergyReport => "monthly energy report",
            Self::EnergyBalance => "yearly energy balance",
            Self::MarketPrices => "monthly file of wholesale prices",
            Self::DailyRainfall => "daily rainfall report",
            Self::WaterAlerts => "post on the alerts of a month",
        }
    }
}

/// A month as an issue: `2025-11`.
pub(super) fn month_id(Month { year, month }: Month) -> String {
    format!("{year:04}-{month:02}")
}

/// A day as an issue: `2026-12-25`.
pub(super) fn day_id(month: Month, day: u8) -> String {
    format!("{}-{day:02}", month_id(month))
}

fn months(year: u16, first: u8, last: u8) -> Period {
    Period {
        first: Month { year, month: first },
        last: Month { year, month: last },
        day: None,
    }
}

/// `premier semestre 2024`, `deuxième semestre de l'année 2018`.
fn half_year(title: &str) -> Option<Period> {
    let words = words(title);
    let at = words.iter().position(|word| word == "semestre")?;
    let year = words.get(at..)?.iter().rev().find_map(|word| year(word))?;
    match words.get(at.checked_sub(1)?)?.as_str() {
        "premier" => Some(months(year, 1, 6)),
        "deuxieme" | "second" => Some(months(year, 7, 12)),
        _ => None,
    }
}

/// The documents of this kind whose title names no period this reader knows. They are not
/// offered as issues, and an answer that could miss one of them says so.
#[must_use]
pub(super) fn undated(kind: Kind, entries: &[Entry]) -> Vec<&Entry> {
    entries
        .iter()
        .filter(|entry| kind.names(&entry.title) && kind.read(&entry.title).is_none())
        .collect()
}

/// The issues of one kind among the documents of a list, in the list's order.
///
/// A document that stands on two pages, because one was added while they were read, counts once. A
/// file that the list has under two periods is an issue of each.
/// A second bulletin for a month is an issue that a later one replaced, since the ministry
/// corrects them. Of any other document, a second upload with the same title is another address
/// of the same issue.
#[must_use]
pub fn issues_of(kind: Kind, entries: &[Entry]) -> Vec<Issue> {
    let mut files = BTreeSet::new();
    let mut issues: Vec<Issue> = Vec::new();
    for entry in entries.iter().filter(|entry| kind.names(&entry.title)) {
        let Some((id, period)) = kind.read(&entry.title) else {
            continue;
        };
        if !files.insert((entry.url.clone(), id.clone())) {
            continue;
        }
        let same = issues
            .iter_mut()
            .find(|issue| kind != Kind::Bulletin && issue.title == entry.title);
        if let Some(issue) = same {
            issue.also_at.push(entry.url.clone());
            continue;
        }
        issues.push(Issue {
            replaced: issues.iter().any(|issue| issue.id == id),
            id,
            title: entry.title.clone(),
            url: entry.url.clone(),
            also_at: Vec::new(),
            period,
        });
    }
    issues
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

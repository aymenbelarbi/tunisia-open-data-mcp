//! The Central Bank's tables of rates and external accounts (#600).
//!
//! `docs/02-server-specs/MCP-15-bct-gov-tn-15.md` states the rules. The bank's site writes a table
//! for the dates it is asked for. An answer is read only when its columns are the ones known here,
//! or, for currencies, when every line has a value for every name.

use tn_html_crawl::{CrawlError, read_tables};
use tn_mcp_common::fold;
use url::Url;

use super::registry;
use super::table::{Gap, GapReason, LeftOut, Series, SeriesColumn, SeriesRow, Status};

/// Where the bank's tables are, as a path of its site.
pub(crate) const TABLES: &str = "bct/siteprod/";

/// A day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Day {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Day {
    pub(crate) const fn new(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// The day `count` days before (Howard Hinnant's day count, for years from 1970).
    pub(crate) fn before(self, count: u32) -> Self {
        Self::from_count(self.count().saturating_sub(u64::from(count)))
    }

    /// The day of a moment, in seconds since 1970.
    pub(crate) fn of_unix(seconds: u64) -> Self {
        Self::from_count(seconds / 86_400)
    }

    /// Days since 1 January 1970.
    pub(crate) fn count(self) -> u64 {
        let (month, day) = (u64::from(self.month), u64::from(self.day));
        let year = u64::from(self.year) - u64::from(month <= 2);
        let era = year / 400;
        let of_era = year - era * 400;
        let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        (era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year).saturating_sub(719_468)
    }

    fn from_count(days: u64) -> Self {
        let days = days + 719_468;
        let era = days / 146_097;
        let of_era = days - era * 146_097;
        let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let part = (5 * of_year + 2) / 153;
        let month = if part < 10 { part + 3 } else { part - 9 };
        let small = |number: u64| u8::try_from(number).unwrap_or(u8::MAX);
        Self {
            year: u16::try_from(year + era * 400 + u64::from(month <= 2)).unwrap_or(u16::MAX),
            month: small(month),
            day: small(of_year - (153 * part + 2) / 5 + 1),
        }
    }

    fn compact(self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }

    /// `31/12/2026`.
    fn printed(text: &str) -> Option<Self> {
        let mut parts = text.trim().split('/');
        let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
        let day = Self::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
        let fits = (1..=12).contains(&day.month)
            && (1..=tn_mcp_common::date::days_in_month(day.year, day.month)).contains(&day.day);
        (fits && parts.next().is_none()).then_some(day)
    }
}

impl std::fmt::Display for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// What a line of a table is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Every {
    /// A day.
    Day,
    /// A month.
    Month,
    /// A month, with flows counted from January.
    MonthFromJanuary,
    /// A year, with a column for each month.
    YearOfMonths,
    /// The end of a quarter.
    Quarter,
    /// A year.
    Year,
}

impl Every {
    /// How many columns are shown, and how many days back they are looked for, when no period is
    /// asked for. External accounts come out some three months late.
    pub(crate) const fn newest(self) -> (usize, u32) {
        match self {
            Self::Day => (10, 30),
            Self::Month => (6, 240),
            Self::MonthFromJanuary => (6, 540),
            Self::YearOfMonths => (12, 365),
            Self::Quarter => (6, 1_000),
            Self::Year => (10, 4_400),
        }
    }

    /// The whole lines that a period touches.
    pub(crate) fn around(self, from: Day, to: Day) -> (Day, Day) {
        let end =
            |year, month| Day::new(year, month, tn_mcp_common::date::days_in_month(year, month));
        match self {
            Self::Day => (from, to),
            Self::Month | Self::MonthFromJanuary => {
                (Day::new(from.year, from.month, 1), end(to.year, to.month))
            }
            Self::Quarter => (
                Day::new(from.year, (from.month - 1) / 3 * 3 + 1, 1),
                end(to.year, (to.month - 1) / 3 * 3 + 3),
            ),
            Self::YearOfMonths | Self::Year => {
                (Day::new(from.year, 1, 1), Day::new(to.year, 12, 31))
            }
        }
    }
}

/// One table of the bank's site.
#[derive(Debug)]
pub(crate) struct BankTable {
    /// Its number on the site, such as `PL203130` without the letters.
    pub code: &'static str,
    /// How many indicators are asked for. A number without one is ignored by the site.
    pub indicators: u16,
    pub every: Every,
    /// The first day with a line.
    pub first: Day,
    pub rows: Rows,
}

/// What the columns of the bank's table are.
#[derive(Debug)]
pub(crate) enum Rows {
    /// Currencies or amounts, named as the bank names them.
    Named,
    /// The twelve months of one rate, with its name.
    Months(&'static str),
    /// These, in this order.
    Known(&'static [Line]),
}

/// A known column: the bank's words, and what it is in English with its unit.
#[derive(Debug)]
pub(crate) struct Line {
    fr: &'static str,
    en: &'static str,
    unit: Option<&'static str>,
}

const fn line(fr: &'static str, en: &'static str) -> Line {
    Line { fr, en, unit: None }
}

const fn of_unit(fr: &'static str, en: &'static str, unit: &'static str) -> Line {
    Line {
        fr,
        en,
        unit: Some(unit),
    }
}

const MILLIONS: &str = "million TND";
const CHANGE: &str = "% against the same months of the year before";

/// External payments.
pub(crate) const PAYMENTS: &[Line] = &[
    of_unit(
        "Solde de la Balance courante (en MDT)",
        "current account balance",
        MILLIONS,
    ),
    of_unit(
        "Solde de la Balance courante (en % du PIB)",
        "current account balance",
        "% of GDP",
    ),
    of_unit(
        "Importations de marchandises CAF (en MDT)(1)",
        "imports of goods, CIF",
        MILLIONS,
    ),
    of_unit("Variation en%", "imports of goods, change", CHANGE),
    of_unit(
        "Exportations de marchandises FOB en (MDT)(1)",
        "exports of goods, FOB",
        MILLIONS,
    ),
    of_unit("Variation en%", "exports of goods, change", CHANGE),
    of_unit(
        "Taux de couverture (en %)",
        "exports as a share of imports",
        "%",
    ),
    of_unit(
        "Service de la dette extérieure à L.T(2)",
        "long-term external debt service",
        MILLIONS,
    ),
    of_unit(
        "Variation en%",
        "long-term external debt service, change",
        CHANGE,
    ),
    of_unit(
        "Avoirs nets en devises (en MDT)",
        "net foreign currency reserves",
        MILLIONS,
    ),
    of_unit(
        "Avoirs nets en devises (en jours d importation)",
        "net foreign currency reserves, in days of imports",
        "days",
    ),
];

/// The gross external debt by sector.
pub(crate) const EXTERNAL_DEBT: &[Line] = &[
    line("Administrations publiques", "general government"),
    line("Court terme", "general government, short term"),
    line(
        "Numéraire et dépôts",
        "general government, short term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "general government, short term: debt securities",
    ),
    line("Prêts", "general government, short term: loans"),
    line(
        "Crédits commerciaux et avances",
        "general government, short term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "general government, short term: other debt",
    ),
    line("Long terme", "general government, long term"),
    line(
        "Droits de tirage spéciaux (allocations)",
        "general government, long term: special drawing rights (allocations)",
    ),
    line(
        "Numéraire et dépôts",
        "general government, long term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "general government, long term: debt securities",
    ),
    line("Prêts", "general government, long term: loans"),
    line(
        "Crédits commerciaux et avances",
        "general government, long term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "general government, long term: other debt",
    ),
    line("Banque centrale", "central bank"),
    line("Court terme", "central bank, short term"),
    line(
        "Numéraire et dépôts",
        "central bank, short term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "central bank, short term: debt securities",
    ),
    line("Prêts", "central bank, short term: loans"),
    line(
        "Crédit commercial et avances",
        "central bank, short term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "central bank, short term: other debt",
    ),
    line("Long terme", "central bank, long term"),
    line(
        "Droits de tirage spéciaux (allocations)",
        "central bank, long term: special drawing rights (allocations)",
    ),
    line(
        "Numéraire et dépôts",
        "central bank, long term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "central bank, long term: debt securities",
    ),
    line("Prêts", "central bank, long term: loans"),
    line(
        "Crédits commerciaux et avances",
        "central bank, long term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "central bank, long term: other debt",
    ),
    line(
        "Institutions de dépôts, à l'exception de la Banque centrale",
        "banks other than the central bank",
    ),
    line("Court terme", "banks, short term"),
    line(
        "Numéraire et dépôts*",
        "banks, short term: currency and deposits",
    ),
    line("Titres de créance", "banks, short term: debt securities"),
    line("Prêts", "banks, short term: loans"),
    line(
        "Crédit commercial et avances",
        "banks, short term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "banks, short term: other debt",
    ),
    line("Long terme", "banks, long term"),
    line(
        "Numéraire et dépôts",
        "banks, long term: currency and deposits",
    ),
    line("Titres de créance", "banks, long term: debt securities"),
    line("Prêts", "banks, long term: loans"),
    line(
        "Crédits commerciaux et avances",
        "banks, long term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "banks, long term: other debt",
    ),
    line("Autres secteurs", "other sectors"),
    line("Court terme", "other sectors, short term"),
    line(
        "Numéraire et dépôts",
        "other sectors, short term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "other sectors, short term: debt securities",
    ),
    line("Prêts", "other sectors, short term: loans"),
    line(
        "Crédits commerciaux et avances",
        "other sectors, short term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "other sectors, short term: other debt",
    ),
    line("Long terme", "other sectors, long term"),
    line(
        "Numéraire et dépôts",
        "other sectors, long term: currency and deposits",
    ),
    line(
        "Titres de créance",
        "other sectors, long term: debt securities",
    ),
    line("Prêts", "other sectors, long term: loans"),
    line(
        "Crédits commerciaux et avances",
        "other sectors, long term: trade credit and advances",
    ),
    line(
        "Autres passifs sous forme de dette",
        "other sectors, long term: other debt",
    ),
    line(
        "Investissements directs : crédits interentreprises",
        "direct investment: loans between companies",
    ),
    line(
        "Passifs sous forme de dette des entreprises d’investissement direct envers les investisseurs directs",
        "direct investment: owed by companies to their direct investors",
    ),
    line(
        "Passifs sous forme de dette des investisseurs directs envers les entreprises d’investissement direct",
        "direct investment: owed by direct investors to their companies",
    ),
    line(
        "Passifs sous forme de dette entre entreprises sœurs",
        "direct investment: owed between sister companies",
    ),
    line("Position Dette Exterieure Brute", "gross external debt"),
];

const MONTHS: [&str; 12] = [
    "Janvier",
    "Février",
    "Mars",
    "Avril",
    "Mai",
    "Juin",
    "Juillet",
    "Août",
    "Septembre",
    "Octobre",
    "Novembre",
    "Décembre",
];

const MONTHS_EN: [&str; 12] = [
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

impl BankTable {
    /// The first day worth asking for.
    pub(crate) fn first_asked(&self) -> Day {
        self.every.around(self.first, self.first).0
    }

    /// The address that gives the table for the lines between two days.
    pub(crate) fn export(&self, site: &Url, from: Day, to: Day) -> Result<Url, CrawlError> {
        let mut url = site.join(TABLES)?.join("stat_mens_csv.jsp")?;
        let codes: String = (1..=self.indicators)
            .map(|number| format!(",'V{}{number:03}'", self.code))
            .collect();
        url.set_query(Some(&format!(
            "pilote=PL{}&cat='0'{codes}&db={}&df={}&la=",
            self.code,
            from.compact(),
            to.compact()
        )));
        Ok(url)
    }

    /// Read an answer of the site.
    pub(crate) fn read(&self, html: &str) -> Result<Series, CrawlError> {
        // The two tables with text, of the four that stand in one another.
        let tables = read_tables(html, "table[style*='font-size']", PAGE)?;
        let [dates, values] = tables.as_slice() else {
            return Err(changed(
                "a table of dates and one of values",
                tables.len(),
                2,
            ));
        };
        let days: Vec<Day> = texts(dates.get(1..).unwrap_or_default())
            .into_iter()
            .map(|row| Day::printed(row.first().map_or("", String::as_str)))
            .collect::<Option<_>>()
            .ok_or_else(|| changed("a date in every line", 0, 1))?;
        let mut lines = texts(values).into_iter();
        let names = lines.next().unwrap_or_default();
        let mut lines: Vec<Vec<String>> = lines.collect();
        // Without a date the table has an empty line.
        while lines.len() > days.len() && lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        if lines.len() != days.len() {
            return Err(changed(
                "a line of values for every date",
                lines.len(),
                days.len(),
            ));
        }
        // An empty cell at the end of a line is not in it, and a missing one would move the others.
        let cells = CELLS_AROUND + days.len() + names.len() * (days.len() + 1);
        let found = html.matches("<td").count();
        if found != cells {
            return Err(changed("a value for every name and date", found, cells));
        }
        for line in &mut lines {
            line.resize(names.len(), String::new());
        }
        self.check(&names)?;
        Ok(self.series(&names, &days, &lines))
    }

    fn check(&self, names: &[String]) -> Result<(), CrawlError> {
        let known: Vec<&str> = match &self.rows {
            Rows::Named if names.is_empty() => return Err(changed("a name for a column", 0, 1)),
            Rows::Named => return Ok(()),
            Rows::Months(_) => MONTHS.to_vec(),
            Rows::Known(lines) => lines.iter().map(|line| line.fr).collect(),
        };
        if known.len() != names.len() {
            return Err(changed("the known columns", names.len(), known.len()));
        }
        match known
            .iter()
            .zip(names)
            .find(|(known, name)| plain(known) != plain(name))
        {
            Some((known, _)) => Err(changed(&format!("a column `{known}`"), 0, 1)),
            None => Ok(()),
        }
    }

    fn series(&self, names: &[String], days: &[Day], lines: &[Vec<String>]) -> Series {
        let mut gaps = Vec::new();
        let mut figure = |text: &str, line: usize, column: usize| {
            let read = number(text);
            if read.is_none() && !matches!(text, "" | "-") {
                gaps.push(Gap {
                    at: format!("{}:{}", line + 1, column + 1),
                    reason: GapReason::Unreadable,
                });
            }
            read
        };
        let (columns, rows) = if let Rows::Months(name) = self.rows {
            let mut columns = Vec::new();
            let mut values = Vec::new();
            for (line, (day, cells)) in days.iter().zip(lines).enumerate() {
                for (month, text) in (1_u8..).zip(cells) {
                    let value = figure(text, line, usize::from(month) - 1);
                    // The months to come are empty.
                    if value.is_some() {
                        columns.push(SeriesColumn {
                            label: format!("{} {}", month_name(MONTHS, month), day.year),
                            name: Some(format!("{}-{month:02}", day.year)),
                            year: day.year,
                            months: None,
                            status: Status::Result,
                            at: (columns.len() + 1).to_string(),
                        });
                        values.push(value);
                    }
                }
            }
            (columns, vec![row(name.to_owned(), 1, None, values)])
        } else {
            let columns = (1..)
                .zip(days)
                .map(|(at, day)| self.column(at, *day))
                .collect();
            let rows = (1..)
                .zip(names)
                .map(|(at, name)| {
                    let values = lines
                        .iter()
                        .enumerate()
                        .map(|(line, cells)| {
                            cells
                                .get(at - 1)
                                .and_then(|text| figure(text, line, at - 1))
                        })
                        .collect();
                    let known = match &self.rows {
                        Rows::Known(lines) => lines.get(at - 1),
                        _ => None,
                    };
                    let label = known.map_or_else(
                        || name.trim().to_owned(),
                        |line| format!("{} ({})", name.trim(), line.en),
                    );
                    row(label, at, known.and_then(|line| line.unit), values)
                })
                .collect();
            (columns, rows)
        };
        Series {
            sheet: format!("PL{}", self.code),
            unit: None,
            columns,
            rows,
            notes: Vec::new(),
            gaps,
            left_out: LeftOut::default(),
        }
    }

    fn column(&self, at: usize, day: Day) -> SeriesColumn {
        let month = format!("{}-{:02}", day.year, day.month);
        let (name, months) = match self.every {
            Every::Day => (day.to_string(), None),
            Every::Year => (day.year.to_string(), None),
            Every::MonthFromJanuary => {
                let to = month_name(MONTHS_EN, day.month);
                let months = if day.month == 1 {
                    to.to_owned()
                } else {
                    format!("January-{to}")
                };
                (month, Some(months))
            }
            Every::Month | Every::Quarter | Every::YearOfMonths => (month, None),
        };
        SeriesColumn {
            label: format!("{:02}/{:02}/{}", day.day, day.month, day.year),
            name: Some(name),
            year: day.year,
            months,
            status: Status::Result,
            at: at.to_string(),
        }
    }
}

fn month_name(names: [&'static str; 12], month: u8) -> &'static str {
    names
        .get(usize::from(month) - 1)
        .copied()
        .unwrap_or_default()
}

fn row(label: String, at: usize, unit: Option<&str>, values: Vec<Option<f64>>) -> SeriesRow {
    SeriesRow {
        number: None,
        label,
        at,
        unit: unit.map(str::to_owned),
        of: None,
        values,
        printed: None,
    }
}

const PAGE: &str = "the central bank's table";

/// The cells of an answer that hold no name, date or value: the two halves, the heading of the
/// dates, and the one that frames the values.
const CELLS_AROUND: usize = 4;

fn changed(what: &str, found: usize, expected: usize) -> CrawlError {
    CrawlError::ShapeChanged {
        describing: PAGE,
        selector: what.to_owned(),
        found,
        expected,
    }
}

/// The cells of each row by their place, the empty ones between them included.
fn texts(rows: &[Vec<tn_html_crawl::Cell>]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| {
            let width = row.last().map_or(0, |cell| cell.column + cell.span);
            let mut texts = vec![String::new(); width];
            for cell in row {
                if let Some(place) = texts.get_mut(cell.column) {
                    place.clone_from(&cell.text);
                }
            }
            texts
        })
        .collect()
}

/// A name without accents, capitals, spaces and the star of a footnote.
fn plain(name: &str) -> String {
    fold(name).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// `-4442,6`. Nothing else is taken for a number.
fn number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, part) = digits.split_once(',').unwrap_or((digits, "0"));
    let all = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    (all(whole) && all(part))
        .then(|| text.replace(',', ".").parse().ok())
        .flatten()
}

/// Read an answer of the bank's site as the table of a publication such as `bct/daily-rates`.
///
/// # Errors
///
/// [`CrawlError::ShapeChanged`] when it is not that table, and [`CrawlError::InvalidArgument`] when
/// the publication is not one of the bank's.
pub fn read_bank_table(html: &str, publication: &str) -> Result<Series, CrawlError> {
    match registry::find(publication).map(|publication| publication.source) {
        Some(registry::Source::Bank(table)) => table.read(html),
        _ => Err(CrawlError::InvalidArgument {
            what: format!("`{publication}` is not a table of the central bank"),
        }),
    }
}

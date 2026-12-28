//! The observatory's monthly file of wholesale prices (#589).
//!
//! `docs/02-server-specs/MCP-13-onagri-nat-tn-13.md` states the rules. A value's column is known by
//! its place in the table, never by counting the cells of its row, and each printed change is held
//! against the two values beside it.

use std::collections::BTreeSet;

use tn_html_crawl::{Cell, read_tables};
use tn_mcp_common::fold;

use super::issues::{month_of, name, year};
use super::layouts::Table;
use super::report_table::{Month, Refused, Tables, Why};
use super::table::{LeftOut, LeftOutRow, Series, SeriesColumn, SeriesRow, Status};

/// The one table of a file.
pub(crate) const PRICES: Table = Table {
    id: "prices",
    title: "معدل التطور الجملي للتزويد و الأسعار لأهم المواد الأساسية بالسوق ذات المصلحة الوطنية ببئر القصعة",
    title_en: "Wholesale prices and quantities of fruit, vegetables and fish at Bir El Kassaa",
    words: "tomato tomatoes potato potatoes onion onions pepper peaches apples dates oranges lemon \
            watermelon sardines mullet tomates pommes terre oignons piment pêches dattes citron \
            pastèque sardine rouget طماطم بطاطا بطاطة بصل فلفل خوخ تفاح دقلة برتقال قارص دلاع سردينة تريلية",
    unit: "prices in millimes per kilogram (1,000 millimes are 1 TND), quantities in tonnes in the \
           month, changes in percent",
    note: Some(
        "These are average wholesale prices at one market, Bir El Kassaa near Tunis; a shop asks \
         more. Compare the two years within one file only: the file of the year before mostly \
         has another figure for the same month, and the observatory does not say why. `days` is \
         the number of days a product was seen. Products are named as the file names them, and a \
         name can stand twice.",
    ),
    layouts: &[],
};

/// The three groups of products, in the file's order.
const GROUPS: [(&str, &str); 3] = [
    ("الغلال", "Fruit"),
    ("الخضر", "Vegetables"),
    ("الأسماك", "Fish"),
];

const DAYS: &str = "عدد الملاحظات (الأيام)";
const PRICE_CHANGE: &str = "معدل التطور الجملي للأسعار";
const PRICE: &str = "معدل الأسعار (مليم/كلغ)";
const SUPPLY_CHANGE: &str = "معدل التطور الجملي للتزويد";
const QUANTITY: &str = "الكمية/شهر (طن)";

const COLUMNS: usize = 7;

/// A product's name and its values, one for each column.
type Product = (String, [Option<f64>; COLUMNS]);

/// A first column and how many it covers.
type Place = (usize, usize);

/// Where the report program puts what stands on a page. A value is centred under its heading and
/// can reach under the next, so both places are pinned.
struct Form {
    /// The five headings with a meaning, in the order of [`HEADINGS`].
    headings: [Place; 5],
    /// The two years, twice.
    years: [Place; 4],
    /// The first column of each value.
    values: [usize; COLUMNS],
    /// The first column of a product's name.
    name: usize,
}

const HEADINGS: [&str; 5] = [DAYS, PRICE_CHANGE, PRICE, SUPPLY_CHANGE, QUANTITY];

/// The two forms of the 51 files read on 2026-12-28. The second is that of the first page of five
/// files of 2021.
const FORMS: [Form; 2] = [
    Form {
        headings: [(1, 3), (4, 3), (7, 6), (14, 2), (16, 3)],
        years: [(8, 1), (10, 2), (16, 1), (17, 2)],
        values: [3, 5, 7, 10, 14, 16, 17],
        name: 19,
    },
    Form {
        headings: [(1, 3), (4, 3), (7, 6), (14, 2), (16, 7)],
        years: [(8, 1), (10, 2), (16, 3), (19, 4)],
        values: [3, 5, 7, 10, 14, 16, 19],
        name: 23,
    },
];

const PRICE_PAIR: [usize; 3] = [1, 2, 3];
const QUANTITY_PAIR: [usize; 3] = [4, 5, 6];

/// Read the file of a month.
#[must_use]
pub fn read_market_prices(html: &str, month: Month) -> Tables {
    let read = series(html, month).map_err(|why| Refused { page: None, why });
    Tables::from([(PRICES.id, read)])
}

fn unknown(what: impl Into<String>) -> Why {
    Why::UnknownLayout(what.into())
}

fn series(html: &str, month: Month) -> Result<Series, Why> {
    let tables = read_tables(html, "table.jrPage", "the observatory's price file")
        .map_err(|error| unknown(error.to_string()))?;
    let mut rows = Vec::new();
    let mut left_out = Vec::new();
    let mut failed = Vec::new();
    let mut products = 0_usize;
    let mut groups: Vec<&str> = Vec::new();
    let mut dated = false;
    let pages = tables.len();
    for table in &tables {
        let head = Head::read(table, month)?;
        dated |= head.dated;
        // Each page names its group again, also when one takes two pages.
        let mut in_a_group = false;
        for row in table.iter().skip(head.length) {
            if let Some((group, english)) = group_of(row) {
                in_a_group = true;
                if groups.last() != Some(&group) {
                    groups.push(group);
                    rows.push(SeriesRow {
                        number: None,
                        label: format!("{group} / {english}"),
                        at: rows.len() + left_out.len() + 1,
                        unit: None,
                        of: None,
                        values: Vec::new(),
                        printed: None,
                    });
                }
                continue;
            }
            let Some((label, values)) = head.product(row)? else {
                continue;
            };
            if !in_a_group {
                return Err(unknown(format!("{label} stands in no group of products")));
            }
            products += 1;
            let wrong = disagreement(&values);
            if let Some(why) = wrong {
                failed.push(format!("{label}: {why}"));
                left_out.push(LeftOutRow { label, why });
                continue;
            }
            rows.push(SeriesRow {
                number: None,
                label,
                at: rows.len() + left_out.len() + 1,
                unit: None,
                of: None,
                values: values.into(),
                printed: None,
            });
        }
    }
    if tables.is_empty() {
        return Err(unknown("the file has no table of prices"));
    }
    if !dated {
        return Err(unknown("the file does not say which month it is for"));
    }
    if groups != GROUPS.map(|(group, _)| group) {
        return Err(unknown(format!(
            "the groups are {} and not {}",
            groups.join(", "),
            GROUPS.map(|(group, _)| group).join(", ")
        )));
    }
    if products == 0 {
        return Err(unknown("the file has no table of prices with a product"));
    }
    if failed.len() * 10 > products {
        return Err(Why::FailedChecks(failed));
    }
    Ok(Series {
        sheet: format!("{pages} pages"),
        unit: Some(PRICES.unit.to_owned()),
        columns: columns(month),
        rows,
        notes: Vec::new(),
        gaps: Vec::new(),
        left_out: LeftOut {
            rows: left_out,
            ..LeftOut::default()
        },
    })
}

fn columns(Month { year, month }: Month) -> Vec<SeriesColumn> {
    let before = year.saturating_sub(1);
    let labelled = [
        (DAYS.to_owned(), "days".to_owned(), year),
        (PRICE_CHANGE.to_owned(), "price change".to_owned(), year),
        (
            format!("{PRICE} {before}"),
            format!("price {before}"),
            before,
        ),
        (format!("{PRICE} {year}"), format!("price {year}"), year),
        (SUPPLY_CHANGE.to_owned(), "quantity change".to_owned(), year),
        (
            format!("{QUANTITY} {before}"),
            format!("quantity {before}"),
            before,
        ),
        (
            format!("{QUANTITY} {year}"),
            format!("quantity {year}"),
            year,
        ),
    ];
    labelled
        .into_iter()
        .enumerate()
        .map(|(at, (label, named, year))| SeriesColumn {
            label,
            name: Some(named),
            year,
            months: Some(name(month).to_owned()),
            status: Status::Result,
            at: (at + 1).to_string(),
        })
        .collect()
}

/// What stands over the products of one page.
struct Head {
    /// Whether this page names the month: the first one does.
    dated: bool,
    form: &'static Form,
    /// How many rows it takes.
    length: usize,
}

impl Head {
    fn read(table: &[Vec<Cell>], month: Month) -> Result<Self, Why> {
        // The years stand last, over the values.
        let at = table
            .iter()
            .position(|row| row.len() == 4 && row.iter().all(|cell| year(&cell.text).is_some()))
            .ok_or_else(|| unknown("a page has no line with the two years"))?;
        let over: Vec<&Cell> = table.iter().take(at).flatten().collect();
        let years: Vec<&Cell> = table.iter().skip(at).take(1).flatten().collect();

        let before = month.year.saturating_sub(1);
        let wanted = [before, month.year, before, month.year].map(|year| year.to_string());
        if !years.iter().map(|cell| &cell.text).eq(&wanted) {
            return Err(unknown(format!(
                "the years over the values are {} and not {}",
                printed(&years, ", "),
                wanted.join(", ")
            )));
        }

        // The first page says what the file is, of which month and of how many days.
        let dated = is_of_month(&over, month)?;

        let mut headings: Vec<Place> = Vec::new();
        for words in HEADINGS {
            let mut fits = over.iter().filter(|cell| cell.text == words);
            let (Some(cell), None) = (fits.next(), fits.next()) else {
                return Err(unknown(format!(
                    "the headings are {} and `{words}` is not once among them",
                    printed(&over, " | ")
                )));
            };
            headings.push(place(cell));
        }
        let years: Vec<Place> = years.into_iter().map(place).collect();
        let form = FORMS
            .iter()
            .find(|form| headings == form.headings && years == form.years)
            .ok_or_else(|| {
                unknown(format!(
                    "the headings stand in other columns: {headings:?}, the years in {years:?}"
                ))
            })?;
        Ok(Self {
            dated,
            form,
            length: at + 1,
        })
    }

    /// A product and its values; nothing for an empty row and for the foot of the page.
    fn product(&self, row: &[Cell]) -> Result<Option<Product>, Why> {
        if is_foot(row) {
            return Ok(None);
        }
        let row: Vec<&Cell> = row.iter().collect();
        let Some((label, values)) = row
            .split_last()
            .filter(|(label, _)| label.column == self.form.name)
        else {
            return Err(unknown(format!(
                "a row has no name of a product: {}",
                printed(&row, " | ")
            )));
        };
        let mut read = [None; COLUMNS];
        for cell in values {
            let column = self
                .form
                .values
                .iter()
                .zip(&mut read)
                .enumerate()
                .find(|(_, (column, _))| **column == cell.column);
            let Some((at, (_, value))) = column else {
                return Err(unknown(format!(
                    "`{}` in the row of {} stands under no heading",
                    cell.text, label.text
                )));
            };
            let percent = at == PRICE_PAIR[0] || at == QUANTITY_PAIR[0];
            *value = Some(number(&cell.text, percent).ok_or_else(|| {
                unknown(format!(
                    "`{}` in the row of {} is not a number of its column",
                    cell.text, label.text
                ))
            })?);
        }
        if read.first().copied().flatten().is_none() {
            return Err(unknown(format!("the row of {} has no days", label.text)));
        }
        Ok(Some((label.text.clone(), read)))
    }
}

fn place(cell: &Cell) -> Place {
    (cell.column, cell.span)
}

fn printed(cells: &[&Cell], between: &str) -> String {
    let texts: Vec<&str> = cells.iter().map(|cell| cell.text.as_str()).collect();
    texts.join(between)
}

/// Whether what stands over a page names this month; `false` when it names none.
fn is_of_month(over: &[&Cell], month: Month) -> Result<bool, Why> {
    let words: Vec<String> = over
        .iter()
        .flat_map(|cell| cell.text.split_whitespace())
        .map(fold)
        .collect();
    if words.iter().any(|word| word.contains(&fold("يوما"))) {
        return Err(unknown(
            "the file counts some days of the month and not all",
        ));
    }
    let months: BTreeSet<u8> = words.iter().filter_map(|word| month_of(word)).collect();
    let years: BTreeSet<u16> = words.iter().filter_map(|word| year(word)).collect();
    if months.is_empty() && years.is_empty() {
        return Ok(false);
    }
    if months.iter().eq([&month.month]) && years.iter().eq([&month.year]) {
        return Ok(true);
    }
    let months: Vec<&str> = months.iter().map(|month| name(*month)).collect();
    let years: Vec<String> = years.iter().map(u16::to_string).collect();
    Err(unknown(format!(
        "the file is for {} {}, and its title says {} {}",
        months.join(", "),
        years.join(", "),
        name(month.month),
        month.year
    )))
}

/// The group a row names: one that has nothing else.
fn group_of(row: &[Cell]) -> Option<(&'static str, &'static str)> {
    let [only] = row else { return None };
    GROUPS.into_iter().find(|(group, _)| *group == only.text)
}

/// `3 من` and `صفحة 1`, which count the pages, and the day the file was made: `août 04, 2026`.
fn is_foot(row: &[Cell]) -> bool {
    row.iter().all(|cell| {
        let words: Vec<&str> = cell.text.split_whitespace().collect();
        match words.as_slice() {
            [count, "من"] | ["صفحة", count] => count.parse::<u16>().is_ok(),
            [month, day, of] => {
                month_of(&fold(month)).is_some()
                    && day.trim_end_matches(',').parse::<u8>().is_ok()
                    && year(of).is_some()
            }
            _ => false,
        }
    })
}

/// `4 235`, `27` or, for a change, `-44 %`.
fn number(text: &str, percent: bool) -> Option<f64> {
    let digits = if percent {
        text.strip_suffix('%')?.trim_end()
    } else {
        text
    };
    let (negative, digits) = match digits.strip_prefix('-') {
        Some(digits) if percent => (true, digits),
        _ => (false, digits),
    };
    let groups: Vec<&str> = digits.split(' ').collect();
    let grouped = groups.iter().enumerate().all(|(at, group)| {
        let whole = !group.is_empty() && group.bytes().all(|byte| byte.is_ascii_digit());
        whole && (at == 0 || group.len() == 3)
    });
    let value: u32 = grouped.then(|| groups.concat().parse().ok())??;
    let value = f64::from(value);
    Some(if negative { -value } else { value })
}

/// What a row's printed changes say that its values do not.
fn disagreement(values: &[Option<f64>; COLUMNS]) -> Option<String> {
    let of = |[change, before, this]: [usize; 3]| {
        [change, before, this].map(|at| values.get(at).copied().flatten())
    };
    // A price is printed to the millime, a quantity to the tonne: half of one is lost.
    [(of(PRICE_PAIR), "price"), (of(QUANTITY_PAIR), "quantity")]
        .into_iter()
        .find_map(|(three, what)| {
            let [change, before, this] = three;
            let (Some(change), Some(before), Some(this)) = (change, before, this) else {
                return change.map(|change| {
                    format!("the change of the {what}, {change} %, stands without its two values")
                });
            };
            let percent = |this: f64, before: f64| (this / before - 1.0) * 100.0;
            let least = percent((this - 0.5).max(0.0), before + 0.5) - 1.0;
            let most = if before > 0.5 {
                percent(this + 0.5, before - 0.5) + 1.0
            } else {
                f64::INFINITY
            };
            (!(least..=most).contains(&change)).then(|| {
                format!(
                    "the change of the {what} is printed as {change} %, and {before} to {this} \
                     is another"
                )
            })
        })
}

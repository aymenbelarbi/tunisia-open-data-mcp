//! The energy ministry's monthly report: energy from January to a month (#582).
//!
//! `docs/02-server-specs/MCP-12-energiemines-gov-tn-12.md` states the rules. Every table has the
//! same head: a whole year, then the months since January of a year long ago, of last year and of
//! this one, then the growth between the last two and the yearly growth since the first. A page is
//! read when its heading, its head and its rows are those of [`super::energy_layouts`]; its
//! figures are then compared with the totals and the growth rates printed with them (ADR-0026).

use tn_tabular::pdf_table::{Columns, PageLine, PrintedNumber, is_growth, lines};
use tn_tabular::{PlacedPages, PlacedText};

use super::energy_layouts::TABLES;
use super::issues::name;
use super::layouts::{Layout, Table};
use super::report_table::{
    Cells, Found, Heading, Headings, Month, PageRead, Tables, Why, WrongRate, beside, complete,
    judged, latin, middle, plain, says, tables_of, text_of, unreadable,
};
use super::table::{LeftOutRow, Note, Status};

/// The pages that can hold the tables: all but the cover and the contents, as many as are read
/// with their places. A report has some 39.
pub const ENERGY_PAGES: std::ops::RangeInclusive<u32> = 4..=40;

/// How far apart two baselines of one row may lie, in points.
const APART: f64 = 2.6;

/// How far a footnote mark may stand above the line it belongs to, in points: 2.6 to 3.9 in the
/// reports read. The marks sometimes carry figures of their row.
const MARK_WITHIN: f64 = 4.5;

/// How far above the years the table's heading may stand, in points.
const HEADING_WITHIN: f64 = 110.0;

/// How many years in a line make it the head of a table. The first can stand a little lower.
const YEARS: usize = 2;

/// What a column of amounts covers. The months run from January to that of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Span {
    WholeOfLastYear,
    MonthsLongAgo,
    MonthsOfLastYear,
    MonthsOfThisYear,
}

/// The columns of a table, from the left of the page.
#[derive(Debug)]
struct Form {
    amounts: &'static [Span],
    /// The growth rates after them, each with the amounts that this year's are compared with.
    rates: &'static [(&'static str, Span)],
    /// The amounts in the order of an answer, from the oldest.
    order: &'static [usize],
    /// How the unit is written over the table, when it is not the table's own.
    unit: Option<&'static str>,
    /// Whether the rows stand in the order of the layout.
    ordered: bool,
    /// Which of the tables that stand side by side on the page this is.
    beside: usize,
}

/// Most tables.
const FULL: Form = Form {
    amounts: &[
        Span::WholeOfLastYear,
        Span::MonthsLongAgo,
        Span::MonthsOfLastYear,
        Span::MonthsOfThisYear,
    ],
    rates: &[
        ("Var (%)", Span::MonthsOfLastYear),
        ("TCAM (%)", Span::MonthsLongAgo),
    ],
    // The whole year stands first on the page, before the months of a year long ago.
    order: &[1, 0, 2, 3],
    unit: None,
    ordered: true,
    beside: 0,
};

/// Crude oil by field, whose totals come in tonnes and in oil equivalent.
const BY_FIELD: Form = Form {
    amounts: &[
        Span::WholeOfLastYear,
        Span::MonthsOfLastYear,
        Span::MonthsOfThisYear,
    ],
    rates: &[("Var (%)", Span::MonthsOfLastYear)],
    order: &[0, 1, 2],
    unit: Some("kt et ktep"),
    ordered: false,
    beside: 0,
};

/// One of the three tables of trade, which share the names of the rows.
const fn trade(beside: usize, unit: &'static str) -> Form {
    Form {
        amounts: &[Span::MonthsOfLastYear, Span::MonthsOfThisYear],
        rates: &[("Var (%)", Span::MonthsOfLastYear)],
        order: &[0, 1],
        unit: Some(unit),
        ordered: true,
        beside,
    }
}

const IN_TONNES: Form = trade(0, "kt");
const IN_ENERGY: Form = trade(1, "ktep-pci");
const IN_DINARS: Form = trade(2, "MDT");

impl Span {
    const fn name(self) -> &'static str {
        match self {
            Self::WholeOfLastYear => "last year as a whole",
            Self::MonthsLongAgo => "a year long ago",
            Self::MonthsOfLastYear => "last year",
            Self::MonthsOfThisYear => "this year",
        }
    }
}

fn form(table: &Table) -> &'static Form {
    match table.id {
        "crude-oil" => &BY_FIELD,
        "trade-tonnes" => &IN_TONNES,
        "trade-energy" => &IN_ENERGY,
        "trade-value" => &IN_DINARS,
        _ => &FULL,
    }
}

/// How many complete rows show where the columns stand.
const COMPLETE_ROWS: usize = 4;

/// The tables whose page says in its text, and not in a note, that the figures of this year are
/// partly estimated: half of the sales at low voltage.
const SAID_IN_THE_TEXT: [&str; 1] = ["electricity-sales"];

/// What the page after the table of electricity says of its total, in English.
const OWN_USE: &str = "the ministry counts what producers make for their own use in the national \
                       production from January 2024 on, and leaves it out of the totals before";

/// How a heading says that a column is a whole year. Two reports break the long word before its
/// last letter.
const REALISED: [&str; 3] = ["realise", "realisation", "realisatio"];

/// The months as a heading names them, without accents.
const MONTHS: [&str; 12] = [
    "janvier",
    "fevrier",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "aout",
    "septembre",
    "octobre",
    "novembre",
    "decembre",
];

/// Every table of a report, or why it is not served, by the table's id.
#[must_use]
pub fn read_energy_report(placed: &PlacedPages, issue: Month) -> Tables {
    let read: Vec<(u32, Vec<PageLine>)> = placed
        .pages
        .iter()
        .map(|page| (page.number, lines(page, APART)))
        .collect();
    let unreadable = unreadable(placed, &ENERGY_PAGES);
    tables_of(TABLES, &read, &unreadable, |table, layout, page, number| {
        let (heading, years) = headed(layout, page)?;
        Some(read_page(
            table, layout, page, heading, years, number, issue,
        ))
    })
}

/// The line of the table's heading and the line of its years.
fn headed(layout: &Layout, lines: &[PageLine]) -> Option<(usize, usize)> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.words.iter().filter(|w| year(w).is_some()).count() >= YEARS)
        .find_map(|(years, line)| {
            // The last heading above the years: the page's own title can have the same words.
            let heading = lines.iter().take(years).rposition(|above| {
                above.up - line.up < HEADING_WITHIN && says(&text_of(above), layout.heading)
            })?;
            Some((heading, years))
        })
}

/// The table, or how many of its rows are missing and why it is refused.
fn read_page(
    table: &'static Table,
    layout: &'static Layout,
    lines: &[PageLine],
    heading: usize,
    years: usize,
    number: u32,
    issue: Month,
) -> PageRead {
    let unknown = |what: String| (layout.rows.len(), Why::UnknownLayout(what));
    let form = form(table);
    let says_so_above = lines.get(heading).map(text_of).unwrap_or_default();
    let whole = lines;
    let own = only_one(form, lines, years).map_err(unknown)?;
    let lines = own.as_slice();
    // Where the rows have no order, any of them can be the first.
    let openings = layout
        .rows
        .get(..if form.ordered { 1 } else { layout.rows.len() });
    let openings = openings.unwrap_or_default();
    let under: Vec<PageLine> = with_their_marks(lines.get(years + 1..).unwrap_or_default());
    let top = under
        .iter()
        .position(|line| {
            let text = text_of(line);
            openings.iter().any(|row| row.is_named(&text))
        })
        .ok_or_else(|| {
            let label = openings.first().map_or("", |row| row.label);
            unknown(format!("no row `{label}`"))
        })?;
    let (rest_of_head, body) = under.split_at(top);
    let head = lines
        .get(heading + 1..=years)
        .unwrap_or_default()
        .iter()
        .chain(rest_of_head);
    let head = read_head(table, layout, form, head, issue).map_err(unknown)?;

    // The table ends at the words that stand under it, or where its first row comes again: gas is
    // given twice, in two units, and the second is not always named. Those words run under the
    // tables beside it too, so they are looked for on the whole page.
    let label = |line: &PageLine| plain(&beside(line, |middle| middle < head.edge));
    let opening = body.first().map(label);
    let again = body
        .iter()
        .skip(1)
        .find(|line| Some(label(line)) == opening);
    let words = whole.iter().skip(years + 1).find(|line| {
        let text = text_of(line);
        layout.ends.iter().any(|end| says(&text, end))
    });
    let end = again.into_iter().chain(words).map(|line| line.up);
    let end = end.fold(f64::NEG_INFINITY, f64::max);
    let rows: Vec<PageLine> = body.iter().filter(|line| line.up > end).cloned().collect();
    let below: Vec<PageLine> = whole
        .iter()
        .filter(|line| line.up <= end)
        .cloned()
        .collect();
    let rows = without_marks(&rows);
    let columns = Columns::of_complete_rows(
        &rows,
        (head.edge, f64::INFINITY),
        form.amounts.len() + form.rates.len(),
        COMPLETE_ROWS,
    )
    .ok_or_else(|| unknown("the columns of figures cannot be told apart".to_owned()))?;
    for (index, piece) in head.pieces.iter().enumerate() {
        if columns.column_of(piece) != Some(index) {
            let text = piece.text.trim();
            return Err(unknown(format!("`{text}` does not stand over a column")));
        }
    }

    let found = walk(layout, form, &rows, &columns, head.edge);
    complete(layout, &found)?;
    let wrong = wrong_rates(&found, &head).map_err(|why| (0, Why::FailedChecks(vec![why])))?;
    let notes = notes(&below);
    let says_so = |text: &str| {
        let text = plain(text);
        text.contains("provisoire") || text.contains("estime")
    };
    let provisional = notes.iter().any(|note| says_so(&note.text))
        || says_so(&says_so_above)
        || (SAID_IN_THE_TEXT.contains(&table.id)
            && below.iter().any(|line| says_so(&text_of(line))));
    let headings = head.headings(provisional);
    let mut series = judged(table, layout, number, &headings, &found, &wrong)?;
    series.notes = notes;
    if table.id == "electricity" && found.rows.contains_key("own-solar") {
        series.notes.push(Note {
            mark: "total".to_owned(),
            text: OWN_USE.to_owned(),
            cells: Vec::new(),
        });
    }
    if table
        .layouts
        .first()
        .is_some_and(|first| first.heading != layout.heading)
    {
        let printed = TABLES
            .iter()
            .find(|other| plain(other.title) == layout.heading)
            .map_or(layout.heading, |other| other.title);
        series.notes.push(Note {
            mark: "heading".to_owned(),
            text: format!("the page is headed `{printed}`, and its rows are those of this table"),
            cells: Vec::new(),
        });
    }
    // The rates belong to no year, so they are only shown as they are printed.
    let read = layout
        .rows
        .iter()
        .filter(|row| found.rows.contains_key(row.key));
    for (row, key) in series.rows.iter_mut().zip(read.map(|row| row.key)) {
        let (Some(printed), Some(rates)) = (&mut row.printed, found.rates.get(key)) else {
            continue;
        };
        for rate in rates {
            printed.push_str(" | ");
            printed.push_str(rate.as_ref().map_or("", |rate| rate.text.as_str()));
        }
    }
    Ok(series)
}

// ------------------------------------------------------------------ the head

/// What stands over the figures.
struct Head {
    form: &'static Form,
    /// The years and the headings of the growth rates, from the left.
    pieces: Vec<PlacedText>,
    /// The year of each column of amounts.
    years: Vec<u16>,
    /// The month those that are not a whole year run to.
    month: u8,
    /// Where the labels end and the figures begin.
    edge: f64,
}

impl Head {
    fn headings(&self, provisional: bool) -> Headings {
        let columns = self
            .years
            .iter()
            .zip(self.form.amounts)
            .zip(&self.pieces)
            .map(|((year, span), piece)| {
                let period = match (span, self.month) {
                    (Span::WholeOfLastYear, _) => format!("Réalisé en {year}"),
                    (_, 1) => format!("Janvier {year}"),
                    (_, month) => {
                        let month = MONTHS.get(usize::from(month) - 1).copied();
                        format!("A fin {} {year}", month.unwrap_or_default())
                    }
                };
                Heading {
                    name: None,
                    piece: piece.clone(),
                    year: *year,
                    through: (*span != Span::WholeOfLastYear).then_some(self.month),
                    status: if provisional && *span == Span::MonthsOfThisYear {
                        Status::Provisional
                    } else {
                        Status::Result
                    },
                    label: period,
                }
            })
            .collect();
        Headings {
            columns,
            order: self.form.order.to_vec(),
        }
    }
}

/// Read the head, and refuse whatever is not in the head of every report.
fn read_head<'a>(
    table: &Table,
    layout: &Layout,
    form: &'static Form,
    lines: impl Iterator<Item = &'a PageLine>,
    issue: Month,
) -> Result<Head, String> {
    let mut years: Vec<(u16, PlacedText)> = Vec::new();
    let mut rates: Vec<Option<PlacedText>> = vec![None; form.rates.len()];
    let mut whole_year: Option<f64> = None;
    let mut month: Option<u8> = None;
    let mut unit: Option<String> = None;
    for piece in lines.flat_map(|line| &line.words) {
        let text = plain(&piece.text);
        // `Réalisé 2023`, in one piece in some reports, says both.
        if REALISED.iter().any(|word| text.starts_with(word)) {
            whole_year = Some(middle(piece));
        }
        let packed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(year) = year(piece) {
            years.push((year, piece.clone()));
        } else if let Some(place) = rate_of(form, &packed).and_then(|place| rates.get_mut(place)) {
            *place = Some(piece.clone());
        } else if text == "champ" && !form.ordered {
            // Over the names of the fields.
        } else if REALISED
            .iter()
            .any(|word| text == *word || text == format!("{word} en"))
            || layout.heading.split(' ').next() == Some(text.trim_end_matches('*'))
        {
            // `VENTES**` under `VENTES D'ELECTRICITE` says nothing new.
        } else if let Some(named) = month_of(&text) {
            month = Some(named);
        } else if let Some(named) = unit_of(&packed) {
            unit = Some(named.to_owned());
        } else if latin(&text) {
            return Err(format!("the heading `{}` is not known", piece.text.trim()));
        }
    }

    match unit {
        Some(unit) if unit == plain(form.unit.unwrap_or(table.unit)).replace(' ', "") => {}
        Some(unit) => return Err(format!("the unit is `{unit}`, not `{}`", table.unit)),
        None => return Err("the unit is not printed".to_owned()),
    }
    years.sort_by(|a, b| a.1.left.total_cmp(&b.1.left));
    let printed: Vec<u16> = years.iter().map(|(year, _)| *year).collect();
    let this = printed.last().copied().unwrap_or_default();
    let fits = |(year, span): (&u16, &Span)| match span {
        Span::WholeOfLastYear | Span::MonthsOfLastYear => year + 1 == this,
        Span::MonthsLongAgo => year + 1 < this,
        Span::MonthsOfThisYear => *year == this,
    };
    if printed.len() != form.amounts.len() || !printed.iter().zip(form.amounts).all(fits) {
        let spans: Vec<&str> = form.amounts.iter().map(|span| span.name()).collect();
        return Err(format!(
            "the years {printed:?} are not {}",
            spans.join(", ")
        ));
    }
    let month = month.ok_or("nothing says to which month the figures run")?;
    if (this, month) != (issue.year, issue.month) {
        return Err(format!(
            "the figures run to {} {this}, and the report's title says {} {}",
            name(month),
            name(issue.month),
            issue.year
        ));
    }
    if let Some(at) = rates.iter().position(Option::is_none) {
        let (name, _) = form
            .rates
            .get(at)
            .copied()
            .unwrap_or(("", Span::MonthsOfLastYear));
        return Err(format!("`{name}` is missing"));
    }
    let mut pieces: Vec<PlacedText> = years.into_iter().map(|(_, piece)| piece).collect();
    pieces.extend(rates.into_iter().flatten());
    let middles: Vec<f64> = pieces.iter().map(middle).collect();
    let pitch = middles
        .windows(2)
        .filter_map(|pair| Some(pair.last()? - pair.first()?))
        .fold(f64::INFINITY, f64::min);
    let left = middles.first().copied().unwrap_or_default();
    if pitch <= 0.0 {
        return Err("the headings do not stand side by side".to_owned());
    }
    if form.amounts.contains(&Span::WholeOfLastYear)
        && whole_year.is_none_or(|place| (place - left).abs() > pitch / 2.0)
    {
        return Err("nothing says that the first column is a whole year".to_owned());
    }
    Ok(Head {
        form,
        pieces,
        years: printed,
        month,
        edge: left - pitch / 2.0,
    })
}

/// Which growth rate a heading names, without its blanks: `var(%)`, `tcam(%)` or `tcam%)`.
fn rate_of(form: &Form, packed: &str) -> Option<usize> {
    let word = |text: &str| {
        text.split(['(', '%'])
            .next()
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    if !packed.ends_with("%)") {
        return None;
    }
    form.rates
        .iter()
        .position(|(name, _)| word(&plain(name)) == word(packed))
}

/// The unit of `unite:ktep-pci`, or of `quantite(kt)` and `valeur(mdt)` over the tables of trade.
fn unit_of(packed: &str) -> Option<&str> {
    let inside = |word: &str| packed.strip_prefix(word)?.strip_suffix(')');
    packed
        .strip_prefix("unite:")
        .or_else(|| inside("quantite("))
        .or_else(|| inside("valeur("))
}

/// The lines with only the table asked for and the names of the rows, where several tables stand
/// side by side. Each has its years and its growth rate.
fn only_one(form: &Form, lines: &[PageLine], years: usize) -> Result<Vec<PageLine>, String> {
    let head = lines
        .get(years)
        .map_or(&[] as &[PlacedText], |line| &line.words);
    let width = form.amounts.len() + form.rates.len();
    let own = form.beside * width..(form.beside + 1) * width;
    if form.beside == 0 && head.len() <= width {
        return Ok(lines.to_vec());
    }
    let middles: Vec<f64> = head.iter().map(middle).collect();
    let (Some(first), Some(second)) = (middles.get(own.start), middles.get(own.start + 1)) else {
        return Err("a table that stands beside others is missing".to_owned());
    };
    let halfway = |left: usize| Some((middles.get(left)? + middles.get(left + 1)?) / 2.0);
    let left = first - (second - first) / 2.0;
    let left = own
        .start
        .checked_sub(1)
        .and_then(halfway)
        .map_or(left, |border| border.max(left));
    let right = halfway(own.end - 1).unwrap_or(f64::INFINITY);
    let names = middles.first().map_or(left, |first| {
        first - (second - middles.get(own.start).unwrap_or(first)) / 2.0
    });
    let kept = |word: &&PlacedText| {
        let middle = middle(word);
        middle < names || (left <= middle && middle < right)
    };
    Ok(lines
        .iter()
        .map(|line| PageLine {
            up: line.up,
            words: line.words.iter().filter(kept).cloned().collect(),
        })
        .collect())
}

/// A year as a heading writes it, `2025`, `en 2025` or `Réalisé 2025`.
fn year(piece: &PlacedText) -> Option<u16> {
    let text = plain(&piece.text);
    let text = REALISED
        .iter()
        .find_map(|word| text.strip_prefix(word))
        .unwrap_or_else(|| text.strip_prefix("n ").unwrap_or(&text))
        .trim();
    let text = text.strip_prefix("en ").unwrap_or(text);
    let year = text.parse::<u16>().ok().filter(|_| text.len() == 4)?;
    (1990..2100).contains(&year).then_some(year)
}

/// The month of `a fin octobre`, or of `janvier` alone.
fn month_of(plain: &str) -> Option<u8> {
    let named = match plain.strip_prefix("a fin ").or(plain.strip_prefix("fin ")) {
        Some(named) => named,
        None if plain == "janvier" => plain,
        None => return None,
    };
    let index = MONTHS.iter().position(|month| *month == named)?;
    u8::try_from(index + 1).ok()
}

// ------------------------------------------------------------------ the rows

/// Put each line of footnote marks or of bare figures with the line that has the name of the row
/// they belong to: the one under it, or the one over it when that has no figure of its own.
fn with_their_marks(lines: &[PageLine]) -> Vec<PageLine> {
    let bare = |line: &PageLine| !text_of(line).contains(|c: char| c.is_ascii_digit());
    // `M.L.D` names a field and has no word.
    let names = |line: &PageLine| {
        let text = text_of(line);
        latin(&text) || (text.contains(char::is_alphabetic) && bare(line))
    };
    let add = |line: &mut PageLine, words: &[PlacedText]| {
        line.words.extend(words.iter().cloned());
        line.words.sort_by(|a, b| a.left.total_cmp(&b.left));
    };
    let mut out: Vec<PageLine> = Vec::with_capacity(lines.len());
    let mut held: Option<&PageLine> = None;
    for (index, line) in lines.iter().enumerate() {
        if let Some(marks) = held.take() {
            let mut whole = line.clone();
            add(&mut whole, &marks.words);
            out.push(whole);
            continue;
        }
        if !names(line) {
            let near = |other: &PageLine| (other.up - line.up).abs() < MARK_WITHIN && names(other);
            if lines.get(index + 1).is_some_and(near) {
                held = Some(line);
                continue;
            }
            if let Some(over) = out.last_mut().filter(|over| near(over) && bare(over)) {
                add(over, &line.words);
                continue;
            }
        }
        out.push(line.clone());
    }
    out
}

/// The rows without their footnote marks. `(3)` can stand close to the first column, and it would
/// pass for a number in parentheses.
fn without_marks(lines: &[PageLine]) -> Vec<PageLine> {
    let is_mark = |piece: &PlacedText| {
        let text = piece.text.trim();
        text.starts_with('(')
            && text.ends_with(')')
            && text.len() >= 3
            && text.split(['(', ')', ' ']).all(|inside| {
                inside.len() <= 1 && inside.chars().all(|c| c == '*' || c.is_ascii_digit())
            })
    };
    lines
        .iter()
        .map(|line| PageLine {
            up: line.up,
            words: line
                .words
                .iter()
                .filter(|word| !is_mark(word))
                .cloned()
                .collect(),
        })
        .collect()
}

/// Go down the page and give each line of figures its row.
///
/// The rows come in the layout's order, so `Gaz naturel` under the demand is not taken for the
/// one under the resources.
fn walk(
    layout: &'static Layout,
    form: &Form,
    lines: &[PageLine],
    columns: &Columns,
    edge: f64,
) -> Found {
    let mut found = Found::default();
    let mut next = 0;
    let mut place = 0;
    for line in lines {
        let cells = columns
            .cells(line)
            .map_err(|fault| fault.to_string())
            .and_then(|cells| apart(cells, form.amounts.len()));
        // A name over other rows, or a row whose cells are painted grey, beside the dash of a rate.
        if let Ok((amounts, _)) = &cells
            && amounts.iter().flatten().next().is_none()
        {
            continue;
        }
        place += 1;
        let label = beside(line, |middle| middle < edge);
        let named = layout
            .rows
            .iter()
            .enumerate()
            .skip(next)
            .filter(|(_, row)| form.ordered || !found.rows.contains_key(row.key))
            .find(|(_, row)| row.is_named(&label));
        let Some((position, row)) = named else {
            let before = layout
                .rows
                .iter()
                .take(if form.ordered { next } else { usize::MAX });
            let again = before.filter(|row| row.is_named(&label)).find(|row| {
                let first = found.rows.get(row.key).map(|(_, amounts)| amounts);
                first.is_some_and(|first| cells.as_ref().is_ok_and(|(other, _)| other != first))
            });
            if let Some(row) = again {
                found.rows.remove(row.key);
                found.rates.remove(row.key);
                let why = "the page prints it twice, with other figures".to_owned();
                found.faulty.insert(row.key, why);
            } else if latin(&label) {
                found.unknown.push(LeftOutRow {
                    label,
                    why: "this server does not know the row".to_owned(),
                });
            }
            continue;
        };
        if form.ordered {
            next = position + 1;
        }
        match cells {
            Ok((amounts, rates)) => {
                found.rows.insert(row.key, (place, amounts));
                if rates.iter().any(Option::is_some) {
                    found.rates.insert(row.key, rates);
                }
            }
            Err(fault) => {
                found.faulty.insert(row.key, fault);
            }
        }
    }
    found
}

/// The amounts of a row and its growth rates. A percentage is no amount, and an amount no rate.
fn apart(mut cells: Cells, amounts: usize) -> Result<(Cells, Cells), String> {
    let rates = cells.split_off(amounts.min(cells.len()));
    if let Some(rate) = cells.iter().flatten().find(|cell| cell.percent) {
        return Err(format!(
            "`{}`, a percentage, stands in the column of a year",
            rate.text
        ));
    }
    let amount = |cell: &&PrintedNumber| cell.value.is_some() && !cell.percent;
    if let Some(amount) = rates.iter().flatten().find(amount) {
        return Err(format!(
            "`{}`, which is no percentage, stands in the column of a growth rate",
            amount.text
        ));
    }
    Ok((cells, rates))
}

// ------------------------------------------------------------------ the checks

/// The growth rates that do not fit their figures, or what is wrong when most of a column do not.
///
/// `Var (%)` compares this year with the last, `TCAM (%)` gives the yearly growth since the first
/// of the three. Two years under each other's heading would still add up; their rates do not fit.
fn wrong_rates(found: &Found, head: &Head) -> Result<Vec<WrongRate>, String> {
    let spans = head.form.amounts;
    let mut wrong = Vec::new();
    for (index, (heading, against)) in head.form.rates.iter().enumerate() {
        let Some(than) = spans.iter().position(|span| span == against) else {
            continue;
        };
        let years = match (head.years.get(than), head.years.last()) {
            (Some(then), Some(this)) => u32::from(this - then),
            _ => continue,
        };
        let checked: Vec<(&'static str, &PrintedNumber, bool)> = found
            .rates
            .iter()
            .filter_map(|(row, rates)| {
                let (_, amounts) = found.rows.get(row)?;
                let rate = rates.get(index)?.as_ref()?;
                let now = amounts.last()?.as_ref()?;
                let before = amounts.get(than)?.as_ref()?;
                Some((*row, rate, is_growth(now, before, years, rate)?))
            })
            .collect();
        let right = checked.iter().filter(|(_, _, fits)| *fits).count();
        if checked.len() >= 3 && right * 2 < checked.len() {
            return Err(format!(
                "most of the growth rates under `{heading}` do not fit the years they compare"
            ));
        }
        wrong.extend(checked.iter().filter(|(_, _, fits)| !fits).map(
            |(row, rate, _)| -> WrongRate {
                let why = format!("it does not fit the growth of {} beside it", rate.text);
                (*row, spans.len() - 1, why)
            },
        ));
    }
    Ok(wrong)
}

// ------------------------------------------------------------------ the notes

/// The notes under a table, each once: `(1) pétrole brut + condensat`, `** hors autoproduction`.
/// The page of trade has two that are marked `(1)`.
/// A line that goes on in small letters under a note that has not ended is part of it.
fn notes(lines: &[PageLine]) -> Vec<Note> {
    let mut notes: Vec<Note> = Vec::new();
    let mut open = false;
    for line in lines {
        let text = text_of(line);
        let text = text.trim();
        if text.chars().count() < 3 {
            // The `er` of `1er janvier`, a line of its own.
            continue;
        }
        if std::mem::take(&mut open)
            && text.starts_with(char::is_lowercase)
            && let Some(note) = notes.last_mut()
        {
            note.text = format!("{} {text}", note.text);
            open = !text.ends_with(['.', ')']);
            continue;
        }
        let inside = text.strip_prefix('(').and_then(|text| text.split_once(')'));
        let (mark, rest) = match inside {
            Some((inside, rest)) => (format!("({inside})"), rest),
            None => {
                let rest = text.trim_start_matches('*');
                (text.chars().take_while(|c| *c == '*').collect(), rest)
            }
        };
        let is_mark = match inside {
            Some((inside, _)) => {
                inside == "*" || (inside.len() == 1 && inside.chars().all(|c| c.is_ascii_digit()))
            }
            None => !mark.is_empty(),
        };
        let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ");
        let known = |note: &Note| note.mark == mark && note.text.starts_with(&rest);
        if !is_mark || !latin(&rest) || notes.iter().any(known) {
            continue;
        }
        notes.push(Note {
            mark,
            text: rest,
            cells: Vec::new(),
        });
        open = !text.ends_with(['.', ')']);
    }
    notes
}

//! The energy ministry's `Bilan National de l'Energie`: one page, one year, a row for each use and
//! a column for each form of energy (#583).
//!
//! `docs/02-server-specs/MCP-12-energiemines-gov-tn-12.md` states the rules. Every figure stands in
//! two sums: across its row, where the forms of energy add up to all energy, and down its column,
//! where the uses add up to what there was. The rows are held against the first here and against
//! the second in [`super::report_table`].

use std::ops::RangeInclusive;

use tn_mcp_common::fold;
use tn_tabular::pdf_table::{PageLine, PrintedNumber, adds_up, lines};
use tn_tabular::{PlacedPages, PlacedText};

use super::energy_layouts::BALANCES;
use super::layouts::{Layout, Table};
use super::report_table::{
    Cells, Found, Heading, Headings, Month, PageRead, Tables, Why, complete, judged, middle,
    tables_of, text_of, unreadable,
};
use super::table::{LeftOutRow, Note, Status};

/// The pages that can hold the table: the only one until 2014, and since then the second, in
/// French. The same table follows in English and in Arabic.
pub const BALANCE_PAGES: RangeInclusive<u32> = 1..=2;

/// How far apart two baselines of one line may lie, in points. The headings are 2.8 apart.
const APART: f64 = 2.0;

/// Pieces of a word that stand this close, in points, are one word.
const TOUCHING: f64 = 1.2;

/// A form of energy, and so a column.
struct Energy {
    /// Its name in an answer.
    name: &'static str,
    label: &'static str,
    /// The heading in small letters, without accents and blanks.
    printed: &'static [&'static str],
    part_of: Option<&'static str>,
    /// Whether the balance of every year has it.
    always: bool,
}

const fn energy(
    name: &'static str,
    label: &'static str,
    printed: &'static [&'static str],
    part_of: Option<&'static str>,
) -> Energy {
    Energy {
        name,
        label,
        printed,
        part_of,
        always: true,
    }
}

const fn at_times(mut energy: Energy) -> Energy {
    energy.always = false;
    energy
}

const ALL: &str = "all energy";
const PRODUCTS: &str = "petroleum products";
const RENEWABLES: &str = "renewables";

const FORMS: &[Energy] = &[
    energy(ALL, "Total tous produits", &["totaltousproduits"], None),
    at_times(energy("coke", "Coke", &["coke"], Some(ALL))),
    energy("crude oil", "Pétrole brut", &["petrolebrut"], Some(ALL)),
    at_times(energy(
        "primary LPG",
        "GPL primaire",
        &["gplprimaire"],
        Some(ALL),
    )),
    at_times(energy(
        "natural gas liquids",
        "Liquides de gaz",
        &["liquidesdegaz"],
        Some(ALL),
    )),
    energy(
        PRODUCTS,
        "Total Produits Pétroliers",
        &["totalproduitspetroliers"],
        Some(ALL),
    ),
    at_times(energy(
        "refinery gas",
        "Gaz de raffinage",
        &["gazderaffinage"],
        Some(PRODUCTS),
    )),
    energy("LPG", "GPL", &["gpl"], Some(PRODUCTS)),
    energy("petrol", "Essences", &["essences"], Some(PRODUCTS)),
    energy(
        "kerosene",
        "Pétrole lampant",
        &["petrolelampant"],
        Some(PRODUCTS),
    ),
    energy("jet fuel", "Jet fuels", &["jetfuels"], Some(PRODUCTS)),
    energy("naphtha", "Naphtha", &["naphtha"], Some(PRODUCTS)),
    energy("diesel", "Gasoil", &["gasoil"], Some(PRODUCTS)),
    energy("fuel oil", "Fuel oil", &["fueloil"], Some(PRODUCTS)),
    energy("petroleum coke", "PETCOKE", &["petcoke"], Some(PRODUCTS)),
    energy(
        "other petroleum products",
        "Autres produits",
        &["autresproduits"],
        Some(PRODUCTS),
    ),
    energy("natural gas", "Gaz naturel", &["gaznaturel"], Some(ALL)),
    energy(
        RENEWABLES,
        "Total Energies Renouvelables",
        &["totalenergierenouvelables", "totalenergiesrenouvelables"],
        Some(ALL),
    ),
    energy(
        "solar heat",
        "Solaire thermique",
        &["solairethermique"],
        Some(RENEWABLES),
    ),
    energy(
        "solar power",
        "Solaire photovoltaique",
        &["solairephotovoltaique"],
        Some(RENEWABLES),
    ),
    at_times(energy(
        "geothermal",
        "Géothermie",
        &["geothermie"],
        Some(RENEWABLES),
    )),
    energy("biomass", "Biomasse", &["biomasse"], Some(RENEWABLES)),
    energy(
        "wind",
        "Energie éolienne",
        &["energieeolienne"],
        Some(RENEWABLES),
    ),
    energy(
        "hydro",
        "Energie hydraulique",
        &["energiehydraulique"],
        Some(RENEWABLES),
    ),
    at_times(energy(
        "other fuels",
        "Other fuels",
        &["otherfuels"],
        Some(ALL),
    )),
    energy("heat", "Chaleur", &["chaleur"], Some(ALL)),
    energy("electricity", "Electricité", &["electricite"], Some(ALL)),
];

/// The balance of a year, or why it is not served.
#[must_use]
pub fn read_energy_balance(placed: &PlacedPages, issue: Month) -> Tables {
    let read: Vec<(u32, Vec<PageLine>)> = placed
        .pages
        .iter()
        .map(|page| (page.number, lines(page, APART)))
        .collect();
    let edition = read.iter().find_map(|(_, lines)| edition(lines));
    let unreadable = unreadable(placed, &BALANCE_PAGES);
    tables_of(
        BALANCES,
        &read,
        &unreadable,
        |table, layout, page, number| {
            let (heading, year) = headed(page)?;
            let read = read_page(table, layout, page, heading, year, number, issue);
            Some(read.map(|mut series| {
                series.notes.extend(edition.clone());
                series
            }))
        },
    )
}

/// The line `Bilan national de l'énergie 2025`, and its year. The title of the document, `Bilan
/// National de l'Energie de la Tunisie pour 2025`, is another line.
fn headed(lines: &[PageLine]) -> Option<(usize, u16)> {
    lines.iter().enumerate().find_map(|(index, line)| {
        let text = packed(&text_of(line));
        let year = text.strip_prefix("bilannationaldelenergie")?;
        Some((index, year.parse().ok().filter(|_| year.len() == 4)?))
    })
}

/// `Version 2 : Novembre 2026`, on the title page: the ministry corrects a balance for years.
fn edition(lines: &[PageLine]) -> Option<Note> {
    let line = lines
        .iter()
        .map(text_of)
        .rfind(|text| packed(text).starts_with("version"))?;
    Some(Note {
        mark: "edition".to_owned(),
        text: line.split_whitespace().collect::<Vec<_>>().join(" "),
        cells: Vec::new(),
    })
}

/// In small letters, without accents, blanks and signs: some headings are drawn in pieces.
fn packed(text: &str) -> String {
    fold(text)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

fn read_page(
    table: &'static Table,
    layout: &'static Layout,
    lines: &[PageLine],
    heading: usize,
    year: u16,
    number: u32,
    issue: Month,
) -> PageRead {
    let unknown = |what: String| (layout.rows.len(), Why::UnknownLayout(what));
    if year != issue.year {
        return Err(unknown(format!(
            "the table is headed {year}, and the document's title says {}",
            issue.year
        )));
    }
    let under = lines.get(heading + 1..).unwrap_or_default();
    let top = under
        .iter()
        .position(|line| {
            let first = layout.rows.first();
            first.is_some_and(|row| {
                let text = packed(&text_of(line));
                row.marks.iter().any(|mark| text.starts_with(mark))
            })
        })
        .ok_or_else(|| {
            let label = layout.rows.first().map_or("", |row| row.label);
            unknown(format!("no row `{label}`"))
        })?;
    let (head, body) = under.split_at(top);
    let columns = read_head(head).map_err(unknown)?;
    let found = walk(layout, body, &columns);
    complete(layout, &found)?;
    let headings = Headings {
        order: (0..columns.len()).collect(),
        columns: columns
            .into_iter()
            .map(|column| Heading {
                piece: column.piece,
                name: Some(column.energy.name),
                year,
                through: None,
                status: Status::Result,
                label: column.energy.label.to_owned(),
            })
            .collect(),
    };
    judged(table, layout, number, &headings, &found, &[])
}

// ------------------------------------------------------------------ the head

struct Column {
    energy: &'static Energy,
    /// The heading, as wide as its widest line.
    piece: PlacedText,
}

/// The columns, from the left. A heading takes up to three lines, and what stands under each other
/// is one heading.
fn read_head(head: &[PageLine]) -> Result<Vec<Column>, String> {
    // The unit stands between the headings and the first row.
    let unit = head
        .iter()
        .position(|line| line.words.iter().any(|word| packed(&word.text) == "ktep"))
        .ok_or("the unit is not printed, or is not ktep")?;
    // `Tunisie 2025` stands over the table, and nothing that is not a heading under it.
    let title = head
        .iter()
        .position(|line| packed(&text_of(line)).starts_with("tunisie"))
        .map_or(0, |title| title + 1);
    let mut pieces: Vec<(usize, &PlacedText)> = head
        .get(title..unit)
        .unwrap_or_default()
        .iter()
        .enumerate()
        .flat_map(|(line, words)| words.words.iter().map(move |word| (line, word)))
        .collect();
    pieces.sort_by(|a, b| a.1.left.total_cmp(&b.1.left));

    let mut groups: Vec<(PlacedText, Vec<(usize, &PlacedText)>)> = Vec::new();
    for (line, piece) in pieces {
        let last = groups.last_mut().filter(|(whole, parts)| {
            let on_its_line = parts.iter().any(|(other, _)| *other == line);
            piece.left < whole.right || (on_its_line && piece.left - whole.right < TOUCHING)
        });
        match last {
            Some((whole, parts)) => {
                whole.right = whole.right.max(piece.right);
                parts.push((line, piece));
            }
            None => groups.push((piece.clone(), vec![(line, piece)])),
        }
    }

    let mut columns: Vec<Column> = Vec::new();
    for (mut piece, mut parts) in groups {
        parts.sort_by_key(|(line, _)| *line);
        let words: Vec<&str> = parts.iter().map(|(_, part)| part.text.trim()).collect();
        piece.text = words.join(" ");
        let text = packed(&piece.text);
        if columns.is_empty() && text == "en1000tep" {
            continue;
        }
        let energy = FORMS
            .iter()
            .find(|energy| energy.printed.contains(&text.as_str()))
            .ok_or_else(|| format!("the heading `{}` is not known", piece.text))?;
        if columns.iter().any(|known| known.energy.name == energy.name) {
            return Err(format!("two columns are headed `{}`", energy.label));
        }
        columns.push(Column { energy, piece });
    }
    let missing: Vec<&str> = FORMS
        .iter()
        .filter(|energy| energy.always)
        .filter(|energy| !columns.iter().any(|known| known.energy.name == energy.name))
        .map(|energy| energy.label)
        .collect();
    if missing.is_empty() {
        Ok(columns)
    } else {
        Err(format!("no column `{}`", missing.join("`, `")))
    }
}

// ------------------------------------------------------------------ the rows

/// Go down the page and give each line its row, in the layout's order: `Raffineries` stands under
/// what goes into transformation and again under what comes out.
fn walk(layout: &'static Layout, body: &[PageLine], columns: &[Column]) -> Found {
    let mut found = Found::default();
    let first = columns.first().map_or(0.0, |column| middle(&column.piece));
    let mut next = 0;
    for (place, line) in body.iter().enumerate() {
        let figure = |word: &PlacedText| word.right > first && number(word).is_some();
        let labels = line.words.iter().position(figure);
        let (label, figures) = line.words.split_at(labels.unwrap_or(line.words.len()));
        let text: String = label.iter().map(|word| word.text.as_str()).collect();
        let named = packed(&text);
        let row = layout
            .rows
            .iter()
            .enumerate()
            .skip(next)
            .find(|(_, row)| row.marks.contains(&named.as_str()));
        if let Some((position, _)) = row {
            next = position + 1;
        }
        if figures.is_empty() {
            continue;
        }
        match (row, cells(figures, columns)) {
            (Some((_, row)), Ok(cells)) => {
                found.rows.insert(row.key, (place + 1, cells));
            }
            (Some((_, row)), Err(fault)) => {
                found.faulty.insert(row.key, fault);
            }
            (None, _) => found.unknown.push(LeftOutRow {
                label: text.trim().to_owned(),
                why: "this server does not know the row".to_owned(),
            }),
        }
        if next == layout.rows.len() {
            break;
        }
    }
    found
}

/// A figure. A zero of 2015 has a star that no note explains.
fn number(word: &PlacedText) -> Option<PrintedNumber> {
    PrintedNumber::read(word).or_else(|| {
        let text = word.text.trim().strip_suffix('*')?.trim_end().to_owned();
        PrintedNumber::read(&PlacedText {
            text,
            ..word.clone()
        })
    })
}

/// The figures of a line, each in its column, when they add up across it.
///
/// Figures stand at the right of their column and headings in its middle, so a figure belongs to
/// the last heading whose middle lies left of its right edge.
fn cells(figures: &[PlacedText], columns: &[Column]) -> Result<Cells, String> {
    let mut cells: Cells = vec![None; columns.len()];
    for word in figures {
        let number = number(word).ok_or_else(|| format!("`{}` is no number", word.text.trim()))?;
        let column = columns
            .iter()
            .rposition(|column| middle(&column.piece) < word.right);
        let Some(cell) = column.and_then(|column| cells.get_mut(column)) else {
            return Err(format!("`{}` stands in no column", word.text.trim()));
        };
        if let Some(other) = cell {
            return Err(format!(
                "two numbers, `{}` and `{}`, stand in one column",
                other.text, number.text
            ));
        }
        *cell = Some(number);
    }
    for (total, whole) in columns.iter().zip(&cells) {
        let parts: Vec<&PrintedNumber> = columns
            .iter()
            .zip(&cells)
            .filter(|(column, _)| column.energy.part_of == Some(total.energy.name))
            .filter_map(|(_, cell)| cell.as_ref())
            .collect();
        if let Some(whole) = whole
            && !parts.is_empty()
            && adds_up(whole, &parts) == Some(false)
        {
            return Err(format!(
                "its {} are printed as {}, which is not the sum of the columns that make them up",
                total.energy.name, whole.text
            ));
        }
    }
    Ok(cells)
}

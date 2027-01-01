//! The tables of the monthly energy report, from recorded pages (#582).
//!
//! `second-reader-energy.tsv` holds the figures as Poppler finds them, line by line. It is written
//! without this project's code (`fixtures/publications/README.md`).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod publisher_sites;

use std::collections::BTreeMap;

use publisher_sites::{Site, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::ToolErrorKind;
use tn_publications::{
    ENERGY_PAGES, Month, PublicationFetchArgs, PublicationSearchArgs, ReadTableArgs, ReadTextArgs,
    Refused, Series, SeriesRow, Why, read_energy_report,
};
use tn_tabular::{IngestLimits, PlacedPages, PlacedText};

type Tables = BTreeMap<&'static str, Result<Series, Refused>>;

const REPORT: &str = "energiemines/monthly-report";

const OCTOBER_2026: (&str, Month) = ("conjoncture-2026-10.pdf", month(2026, 10));
const MARCH_2024: (&str, Month) = ("conjoncture-2024-03.pdf", month(2024, 3));
const SEPTEMBER_2017: (&str, Month) = ("conjoncture-2017-09.pdf", month(2017, 9));

const fn month(year: u16, month: u8) -> Month {
    Month { year, month }
}

fn placed(name: &str) -> PlacedPages {
    let pages: Vec<u32> = ENERGY_PAGES.collect();
    let bytes = recorded_of("energiemines", name);
    tn_tabular::extract_placed_text(&bytes, &IngestLimits::default(), &pages)
        .expect("the recorded report is read")
}

fn read((name, month): (&str, Month)) -> Tables {
    read_energy_report(&placed(name), month)
}

fn table<'a>(tables: &'a Tables, id: &str) -> &'a Series {
    match &tables[id] {
        Ok(series) => series,
        Err(refused) => panic!("{id}: {refused:?}"),
    }
}

fn why<'a>(tables: &'a Tables, id: &str) -> &'a Why {
    match &tables[id] {
        Err(refused) => &refused.why,
        Ok(_) => panic!("{id} was read"),
    }
}

/// A row as a reader sees it: the row it belongs to, its label and its values.
type Shown<'a> = (Option<&'a str>, &'a str, Vec<Option<f64>>);

fn rows(series: &Series) -> Vec<Shown<'_>> {
    let french = |row: &'_ SeriesRow| -> usize { row.label.find(" / ").expect("two languages") };
    let label = |at: usize| {
        let row = series.rows.iter().find(|row| row.at == at).expect("a row");
        &row.label[..french(row)]
    };
    series
        .rows
        .iter()
        .map(|row| {
            (
                row.of.map(label),
                &row.label[..french(row)],
                row.values.clone(),
            )
        })
        .collect()
}

fn row<'a>(series: &'a Series, label: &str) -> &'a SeriesRow {
    let found = series.rows.iter().find(|row| row.label.contains(label));
    found.unwrap_or_else(|| panic!("no row `{label}`"))
}

/// The report of October 2026 with every text of one page passed through `change`.
fn changed(page: u32, change: impl Fn(&mut PlacedText)) -> Tables {
    let mut placed = placed(OCTOBER_2026.0);
    // The recording holds blank pages in place of those that were cut.
    placed.pages.retain(|page| !page.pieces.is_empty());
    for piece in placed
        .pages
        .iter_mut()
        .filter(|p| p.number == page)
        .flat_map(|p| &mut p.pieces)
    {
        change(piece);
    }
    read_energy_report(&placed, OCTOBER_2026.1)
}

fn replace(page: u32, from: &str, to: &str) -> Tables {
    let found = std::cell::Cell::new(0);
    let tables = changed(page, |piece| {
        if piece.text.trim() == from {
            piece.text = to.to_owned();
            found.set(found.get() + 1);
        }
    });
    assert!(found.get() > 0, "`{from}` is not on page {page}");
    tables
}

/// The report of October 2026 without the line of one page that holds `label`.
fn without(page: u32, label: &str) -> Tables {
    let mut placed = placed(OCTOBER_2026.0);
    placed.pages.retain(|page| !page.pieces.is_empty());
    let page = placed
        .pages
        .iter_mut()
        .find(|p| p.number == page)
        .unwrap_or_else(|| panic!("page {page} is not recorded"));
    let up = page
        .pieces
        .iter()
        .find(|piece| piece.text.trim() == label)
        .unwrap_or_else(|| panic!("`{label}` is not on the page"))
        .up;
    page.pieces.retain(|piece| (piece.up - up).abs() > 4.0);
    read_energy_report(&placed, OCTOBER_2026.1)
}

// ------------------------------------------------------------------ the primary energy balance

/// A row typed from the image of a page: what it is part of, its label in French, and its figures
/// from the left: last year, then the months of a year long ago, of last year and of this one.
type Typed<'a> = (Option<&'a str>, &'a str, [f64; 4]);

fn same_as_typed(series: &Series, typed: &[Typed<'_>]) {
    let found = rows(series);
    let labels: Vec<&str> = found.iter().map(|(_, label, _)| *label).collect();
    assert_eq!(found.len(), typed.len(), "{labels:?}");
    for ((of, label, values), (typed_of, typed_label, [year, long_ago, last, this])) in
        found.into_iter().zip(typed)
    {
        assert_eq!((of, label), (*typed_of, *typed_label));
        // `f64::NAN` stands for a figure that is printed and left out.
        let typed = [long_ago, year, last, this].map(|v| (!v.is_nan()).then_some(*v));
        assert_eq!(values, typed, "{label}");
    }
}

/// Every figure of page 5, typed from the image of the page, from its left to its right.
#[test]
fn the_balance_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let balance = table(&tables, "balance");
    let keys: Vec<String> = balance.columns.iter().map(|c| c.key()).collect();
    assert_eq!(
        keys,
        [
            "January-October 2015 result",
            "2025 result",
            "January-October 2025 result",
            "January-October 2026 provisional",
        ]
    );
    let places: Vec<&str> = balance.columns.iter().map(|c| c.at.as_str()).collect();
    assert_eq!(places, ["2", "1", "3", "4"]);
    let (resources, gas, demand) = (Some("Ressources"), Some("Gaz naturel"), Some("Demande"));
    let typed: [Typed; 13] = [
        (None, "Ressources", [3391.0, 4366.0, 2851.0, 2774.0]),
        (resources, "Pétrole", [1238.0, 2023.0, 1045.0, 1035.0]),
        (resources, "GPL primaire", [131.0, 196.0, 109.0, 97.0]),
        (resources, "Gaz naturel", [1926.0, 2109.0, 1615.0, 1505.0]),
        (gas, "Production de gaz", [1133.0, 1844.0, 948.0, 955.0]),
        (gas, "Redevance", [793.0, 265.0, 668.0, 551.0]),
        (resources, "Electricité primaire", [96.0, 39.0, 82.0, 137.0]),
        (None, "Demande", [9639.0, 7525.0, 8134.0, 8697.0]),
        (
            demand,
            "Demande de produits pétroliers",
            [4702.0, 3867.0, 3908.0, 4254.0],
        ),
        (
            demand,
            "Demande de gaz naturel",
            [4842.0, 3619.0, 4144.0, 4307.0],
        ),
        (
            demand,
            "Demande d'électricité primaire",
            [96.0, 39.0, 82.0, 137.0],
        ),
        (
            None,
            "Solde avec comptabilisation de la redevance",
            [-6248.0, -3158.0, -5283.0, -5923.0],
        ),
        (
            None,
            "Solde sans comptabilisation de la redevance",
            [-7041.0, -3423.0, -5950.0, -6474.0],
        ),
    ];
    same_as_typed(balance, &typed);
    assert_eq!(balance.sheet, "page 5");
    assert_eq!(balance.unit.as_deref(), Some("ktep-pci"));
    assert!(balance.left_out.values.is_empty() && balance.left_out.rows.is_empty());
}

/// The growth rates are printed and named by no year, so they stay in the line as printed. That of
/// `GPL primaire` stands half a line higher than its figures.
#[test]
fn a_row_keeps_its_growth_rates_as_printed() {
    let tables = read(OCTOBER_2026);
    let balance = table(&tables, "balance");
    for (label, printed) in [
        ("Ressources", "3391 | 4366 | 2851 | 2774 | -3% | -4%"),
        ("GPL primaire", "131 | 196 | 109 | 97 | -11% | -6%"),
        ("Solde avec", "-6248 | -3158 | -5283 | -5923"),
    ] {
        assert_eq!(row(balance, label).printed.as_deref(), Some(printed));
    }
}

#[test]
fn the_notes_under_the_table_are_given() {
    let tables = read(OCTOBER_2026);
    let notes = &table(&tables, "balance").notes;
    let marks: Vec<&str> = notes.iter().map(|note| note.mark.as_str()).collect();
    assert_eq!(marks, ["(1)", "(2)", "(3)", "(4)", "(5)", "(*)"]);
    assert_eq!(
        notes[2].text,
        "DEFICIT en considerant la redevance comme étant une ressource nationale"
    );
    assert_eq!(
        notes[5].text,
        "Données provisoires pour le mois d'octobre 2026"
    );
}

/// In some reports the footnote marks of a row carry its figures; in those of 2017 the columns are
/// numbered and the digits grouped.
#[test]
fn the_older_forms_are_read_too() {
    for (report, columns, label, values) in [
        (
            MARCH_2024,
            [
                "January-March 2010 result",
                "2023 result",
                "January-March 2023 result",
                "January-March 2024 provisional",
            ],
            "Pétrole",
            [980.0, 1599.0, 397.0, 385.0],
        ),
        (
            SEPTEMBER_2017,
            [
                "January-September 2010 result",
                "2016 result",
                "January-September 2016 result",
                "January-September 2017 result",
            ],
            "Ressources",
            [6111.0, 5349.0, 3963.0, 3503.0],
        ),
    ] {
        let tables = read(report);
        let balance = table(&tables, "balance");
        let keys: Vec<String> = balance.columns.iter().map(|c| c.key()).collect();
        assert_eq!(keys, columns);
        assert_eq!(balance.rows.len(), 13, "{}", report.0);
        assert_eq!(row(balance, label).values, values.map(Some));
        assert!(
            balance.left_out.values.is_empty(),
            "{:?}",
            balance.left_out.values
        );
    }
}

// ------------------------------------------------------------------ electricity

/// Every figure of page 32. What was available to the local market does not follow from the
/// figures above it in two columns, so those two are left out.
#[test]
fn the_electricity_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let electricity = table(&tables, "electricity");
    let steg = Some("STEG");
    same_as_typed(
        electricity,
        &[
            (None, "STEG", [19510.0, 12702.0, 16630.0, 17326.0]),
            (steg, "Fuel et gasoil", [18.0, 874.0, 18.0, 60.0]),
            (steg, "Gaz naturel", [19183.0, 11375.0, 16346.0, 17110.0]),
            (steg, "Hydraulique", [13.0, 64.0, 11.0, 14.0]),
            (steg, "Eolienne", [259.0, 388.0, 224.0, 111.0]),
            (steg, "Solaire", [37.0, 0.0, 32.0, 32.0]),
            (None, "IPP, gaz naturel", [0.0, 2719.0, 0.0, 0.0]),
            (None, "IPP, solaire", [81.0, 0.0, 60.0, 523.0]),
            (None, "Autoproducteurs, solaire", [721.0, 0.0, 622.0, 910.0]),
            (None, "Achat tiers", [221.0, 69.0, 177.0, 177.0]),
            (
                None,
                "Production nationale",
                [20533.0, 15490.0, 17489.0, 18936.0],
            ),
            (None, "Echanges", [26.5, -33.0, 24.0, 27.0]),
            (
                None,
                "Achat Sonelgaz (Algérie) et Gecol (Libye)",
                [2461.0, 0.0, 2188.0, 2331.0],
            ),
            (None, "Ventes Gecol (Libye)", [0.0, 47.0, 0.0, 0.0]),
            (
                None,
                "Disponible pour le marché local",
                [f64::NAN, f64::NAN, 19701.0, 21293.0],
            ),
        ],
    );
    assert_eq!(electricity.unit.as_deref(), Some("GWh"));
    assert_eq!(electricity.sheet, "page 32");
    let left: Vec<&str> = electricity
        .left_out
        .values
        .iter()
        .map(|value| value.printed.as_str())
        .collect();
    assert_eq!(left, ["21810", "15490"]);
    assert_eq!(
        electricity.columns[3].key(),
        "January-October 2026 provisional"
    );
}

/// Page 35. The page says that half of the sales at low voltage are estimated.
#[test]
fn the_sales_of_electricity_of_october_2026_are_read() {
    let tables = read(OCTOBER_2026);
    let sales = table(&tables, "electricity-sales");
    let total = Some("Total des ventes");
    same_as_typed(
        sales,
        &[
            (total, "Haute tension", [1351.0, 1169.0, 1126.0, 1092.0]),
            (total, "Moyenne tension", [7107.0, 5522.0, 5984.0, 6110.0]),
            (total, "Basse tension", [9068.0, 5813.0, 7267.0, 7658.0]),
            (
                None,
                "Total des ventes",
                [17526.0, 12504.0, 14378.0, 14859.0],
            ),
        ],
    );
    let [note] = sales.notes.as_slice() else {
        panic!("{:?}", sales.notes);
    };
    assert_eq!(note.mark, "**");
    assert_eq!(
        note.text,
        "sans tenir compte des ventes à la Libye et hors autoproduction consommée"
    );
    assert_eq!(
        sales.columns[3].status,
        tn_publications::Status::Provisional
    );
}

/// The report of 2017 has fewer producers and no trade with the neighbours.
#[test]
fn the_older_electricity_tables_have_fewer_rows() {
    let labels = |report| -> Vec<String> {
        let tables = read(report);
        let series = table(&tables, "electricity");
        assert!(series.left_out.rows.is_empty(), "{:?}", series.left_out);
        rows(series)
            .iter()
            .map(|(_, label, _)| (*label).to_owned())
            .collect()
    };
    let old = labels(SEPTEMBER_2017);
    assert_eq!(old.len(), 8, "{old:?}");
    assert_eq!(old[7], "Production nationale");
    // The ministry left the line of the national production out of this one.
    let march = labels(MARCH_2024);
    assert_eq!(march.len(), 14, "{march:?}");
    assert!(!march.contains(&"Production nationale".to_owned()));
}

/// In June 2026 the ministry left out the independent producers' gas, 1554 GWh in 2015. The total
/// of that year is then more than the rows printed, and still right.
#[test]
fn a_total_is_not_held_against_a_row_that_is_not_printed() {
    let tables = without(32, "IPP (GAZ NATUREL)");
    let electricity = table(&tables, "electricity");
    assert_eq!(rows(electricity).len(), 14);
    let national = row(electricity, "Production nationale");
    assert_eq!(
        national.values[0],
        Some(15490.0),
        "{:?}",
        electricity.left_out
    );
}

/// Until the end of 2023 the ministry's totals leave out what producers make for their own use.
/// Both ways of counting are right, and the table says which years are which.
#[test]
fn a_total_without_the_own_producers_is_accepted_and_explained() {
    // 20533 with the 721 GWh of the own producers, 19812 without them.
    let tables = changed(32, |piece| {
        let text = piece.text.trim();
        if text == "20533" {
            piece.text = "19812".to_owned();
        }
    });
    let electricity = table(&tables, "electricity");
    let national = row(electricity, "Production nationale");
    assert_eq!(
        national.values[1],
        Some(19812.0),
        "{:?}",
        electricity.left_out
    );
    let own = row(electricity, "Autoproducteurs, solaire");
    assert_eq!(own.values[1], Some(721.0));
    assert!(
        electricity
            .notes
            .iter()
            .any(|note| note.text.contains("own use") && note.text.contains("January 2024")),
        "{:?}",
        electricity.notes
    );
}

/// The report of November 2022 prints what was available twice, with two figures for 2021.
#[test]
fn a_row_printed_twice_with_other_figures_is_left_out() {
    let tables = changed(32, |piece| {
        if piece.text.trim() == "Echanges" {
            piece.text = "Production nationale".to_owned();
        }
    });
    let electricity = table(&tables, "electricity");
    assert!(
        !rows(electricity)
            .iter()
            .any(|(_, label, _)| *label == "Production nationale")
    );
    let why = electricity
        .left_out
        .rows
        .iter()
        .find(|row| row.label.contains("Production nationale"))
        .map(|row| row.why.as_str());
    assert!(
        why.is_some_and(|why| why.contains("twice")),
        "{:?}",
        electricity.left_out
    );
}

/// Five reports, the one of May 2026 among them, print the heading of the sales over this table.
#[test]
fn the_production_under_the_heading_of_the_sales_is_read_and_said() {
    let tables = replace(32, "PRODUCTION D'ELECTRICITE", "VENTES D'ELECTRICITE");
    let electricity = table(&tables, "electricity");
    assert_eq!(rows(electricity).len(), 15);
    assert!(
        electricity
            .notes
            .iter()
            .any(|note| note.text.contains("headed `Ventes d'électricité`")),
        "{:?}",
        electricity.notes
    );
    assert_eq!(table(&tables, "electricity-sales").sheet, "page 35");
    // Under its own heading there is nothing to say.
    let tables = read(OCTOBER_2026);
    let notes = &table(&tables, "electricity").notes;
    assert!(
        !notes.iter().any(|note| note.text.contains("headed")),
        "{notes:?}"
    );
}

/// From 2020 to 2022 the head of the sales says `VENTES**` once more.
#[test]
fn a_heading_that_is_repeated_in_the_head_is_known() {
    let tables = replace(35, "(a)", "VENTES**");
    assert_eq!(rows(table(&tables, "electricity-sales")).len(), 4);
}

/// Until 2023 the first note runs over two lines, and its sense turns on the second.
#[test]
fn a_note_that_runs_over_two_lines_is_whole() {
    let first = "(1)En tenant compte de la production de la centrale de Tozeur uniquement , la production des \
                 toitures photovoltaiques n'est pas";
    let tables = changed(32, |piece| {
        if piece.text.starts_with("(1) la production") {
            piece.text = first.to_owned();
        } else if piece.text.starts_with("(2) Production national+") {
            piece.text = "comptabilisée.".to_owned();
        }
    });
    let notes: Vec<(&str, &str)> = table(&tables, "electricity")
        .notes
        .iter()
        .map(|note| (note.mark.as_str(), note.text.as_str()))
        .collect();
    let whole = "En tenant compte de la production de la centrale de Tozeur uniquement , la production des toitures \
                 photovoltaiques n'est pas comptabilisée.";
    assert_eq!(notes[..2], [("(1)", whole), ("(3)", "Provisoire")]);
}

// ------------------------------------------------------------------ trade

/// The right third of page 8, in million dinars.
#[test]
fn the_value_of_the_trade_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let value = table(&tables, "trade-value");
    let (exports, imports) = (Some("Exportations"), Some("Importations"));
    let (crude, lpg, products, gas) = (
        Some("Pétrole brut"),
        Some("GPL des champs"),
        Some("Produits pétroliers"),
        Some("Gaz naturel"),
    );
    let typed: [(Option<&str>, &str, [i32; 2]); 23] = [
        (None, "Exportations", [2049, 2602]),
        (exports, "Pétrole brut", [1539, 1506]),
        (crude, "ETAP", [997, 1142]),
        (crude, "Partenaires", [543, 364]),
        (exports, "GPL des champs", [21, 26]),
        (lpg, "ETAP", [21, 26]),
        (exports, "Produits pétroliers", [488, 1070]),
        (products, "Fuel oil (BTS)", [239, 598]),
        (products, "Virgin naphta", [250, 472]),
        (products, "Pétrole", [0, 0]),
        (exports, "Redevance en gaz exportée", [0, 0]),
        (None, "Importations", [11121, 15581]),
        (imports, "Pétrole brut", [1049, 1496]),
        (imports, "Produits pétroliers", [6473, 10098]),
        (products, "GPL", [855, 1169]),
        (products, "Gasoil ordinaire", [2062, 3304]),
        (products, "Gasoil sans soufre", [933, 1623]),
        (products, "Jet", [564, 1006]),
        (products, "Essence sans plomb", [1558, 2485]),
        (products, "Fuel oil (HTS)", [147, 155]),
        (products, "Coke de pétrole", [355, 356]),
        (imports, "Gaz naturel", [3599, 3987]),
        (gas, "Redevance totale", [0, 0]),
    ];
    let found = rows(value);
    assert_eq!(found.len(), typed.len() + 1);
    for ((of, label, values), (typed_of, typed_label, typed)) in found.iter().zip(typed) {
        assert_eq!((*of, *label), (typed_of, typed_label));
        assert_eq!(*values, typed.map(|v| Some(f64::from(v))), "{label}");
    }
    assert_eq!(found[23], (gas, "Achat", vec![Some(3599.0), Some(3987.0)]));
    assert_eq!(value.unit.as_deref(), Some("million TND"));
    let columns: Vec<String> = value
        .columns
        .iter()
        .map(tn_publications::SeriesColumn::key)
        .collect();
    assert_eq!(
        columns,
        [
            "January-October 2025 result",
            "January-October 2026 provisional"
        ]
    );
    assert_eq!(value.sheet, "page 8");
    // The trade is not that of the customs, and a note under the page says so.
    assert!(
        value
            .notes
            .iter()
            .any(|note| note.text.contains("déclarations douanières")),
        "{:?}",
        value.notes
    );
}

/// The same goods in oil equivalent and in tonnes. A cell painted grey holds nothing: the partners'
/// exports are given in value only.
#[test]
fn the_trade_is_read_in_its_other_units_too() {
    let tables = read(OCTOBER_2026);
    let energy = table(&tables, "trade-energy");
    assert_eq!(energy.unit.as_deref(), Some("ktep-pci"));
    let imports = row(energy, "Importations");
    assert_eq!(imports.values, [7148.0, 7318.0].map(Some));
    assert_eq!(
        row(energy, "Gaz naturel").values,
        [3056.0, 3021.0].map(Some)
    );
    assert_eq!(row(energy, "Achat").values, [2388.0, 2470.0].map(Some));
    assert!(
        !rows(energy)
            .iter()
            .any(|(_, label, _)| *label == "Exportations")
    );
    let tonnes = table(&tables, "trade-tonnes");
    assert_eq!(tonnes.unit.as_deref(), Some("kt"));
    assert_eq!(row(tonnes, "GPL des champs").values, [15.7, 17.6].map(Some));
    assert_eq!(
        row(tonnes, "Gasoil ordinaire").values,
        [978.0, 977.0].map(Some)
    );
    let labels: Vec<&str> = rows(tonnes).iter().map(|(_, label, _)| *label).collect();
    assert!(!labels.contains(&"Gaz naturel"), "{labels:?}");
    assert!(!labels.contains(&"Partenaires"), "{labels:?}");
}

/// One unit's figures under another's heading would pass for a sum in dinars.
#[test]
fn trade_under_another_unit_is_refused() {
    let tables = replace(8, "Valeur (MDT)", "Valeur (MUSD)");
    assert!(
        matches!(why(&tables, "trade-value"), Why::UnknownLayout(what) if what.contains("musd"))
    );
    assert!(tables["trade-energy"].is_ok());
    let tables = replace(8, "Quantité (kt)", "Quantité (ktep-PCI)");
    assert!(matches!(
        why(&tables, "trade-tonnes"),
        Why::UnknownLayout(_)
    ));
}

/// In 2020 the figures of three rows stand a little under their names, with the dash of an empty
/// growth rate beside the name.
#[test]
fn figures_a_little_under_their_name_are_its_own() {
    let tables = changed(8, |piece| {
        if piece.text.trim() == "Essence Sans Pb" {
            piece.up += 3.0;
        }
    });
    let petrol = row(table(&tables, "trade-value"), "Essence sans plomb");
    assert_eq!(petrol.values, [1558.0, 2485.0].map(Some));
}

// ------------------------------------------------------------------ crude oil

/// Every figure of page 17: last year, then January to October of last year and of this one.
#[test]
fn the_crude_oil_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let oil = table(&tables, "crude-oil");
    let typed: [(&str, [i32; 3]); 25] = [
        ("El Borma", [166, 138, 132]),
        ("Ashtart", [92, 84, 76]),
        ("Hasdrubal", [64, 55, 47]),
        ("Adam", [89, 74, 73]),
        ("M.L.D", [46, 39, 30]),
        ("El Hajeb et Guebiba", [77, 64, 54]),
        ("Cherouq", [41, 35, 29]),
        ("Miskar", [40, 34, 34]),
        ("Cercina", [70, 58, 61]),
        ("Barka", [3, 3, 0]),
        ("Franig, Baguel et Tarfa", [25, 23, 11]),
        ("Oued Zar", [37, 31, 30]),
        ("Gherib", [44, 38, 22]),
        ("Nawara", [46, 37, 31]),
        ("Halk el Manzel", [45, 38, 32]),
        ("Sidi Marzoug", [123, 93, 212]),
        ("Autres", [182, 159, 123]),
        ("Total pétrole", [1191, 1005, 996]),
        ("Total pétrole", [1219, 1029, 1021]),
        ("Total pétrole et condensat", [1209, 1021, 1010]),
        ("Total pétrole et condensat", [1238, 1045, 1035]),
        ("Total GPL primaire", [120, 99, 88]),
        ("Total GPL primaire", [131, 109, 97]),
        (
            "Total pétrole, condensat et GPL primaire",
            [1328, 1120, 1098],
        ),
        (
            "Total pétrole, condensat et GPL primaire",
            [1370, 1154, 1132],
        ),
    ];
    let found = rows(oil);
    assert_eq!(found.len(), typed.len());
    for ((of, label, values), (typed_label, typed)) in found.into_iter().zip(typed) {
        assert_eq!(label, typed_label);
        assert_eq!(values, typed.map(|v| Some(f64::from(v))), "{label}");
        assert_eq!(of.is_some(), !label.starts_with("Total"), "{label}");
    }
    // The same oil in tonnes and in its equivalent: each row says which.
    assert_eq!(oil.unit.as_deref(), Some("kt"));
    let units: Vec<Option<&str>> = oil.rows[17..]
        .iter()
        .map(|row| row.unit.as_deref())
        .collect();
    assert_eq!(
        units,
        [
            None,
            Some("ktep"),
            None,
            Some("ktep"),
            None,
            Some("ktep"),
            None,
            Some("ktep")
        ]
    );
    let columns: Vec<String> = oil
        .columns
        .iter()
        .map(tn_publications::SeriesColumn::key)
        .collect();
    assert_eq!(
        columns,
        [
            "2025 result",
            "January-October 2025 result",
            "January-October 2026 provisional"
        ]
    );
    assert_eq!(oil.sheet, "page 17");
}

/// In nine reports the figures of a field stand a little above its name, `M.L.D` among them.
#[test]
fn a_name_of_single_letters_gets_its_figures() {
    let tables = changed(17, |piece| {
        if piece.text.trim() == "M.L.D" {
            // Its figures stand at 566.6.
            piece.up = 563.2;
        }
    });
    let oil = table(&tables, "crude-oil");
    assert_eq!(row(oil, "M.L.D").values[2], Some(30.0));
    assert_eq!(row(oil, "Total pétrole").values[2], Some(996.0));
}

/// The fields come in another order in 2017, and two have closed since.
#[test]
fn the_fields_of_2017_are_read_whatever_their_order() {
    let tables = read(SEPTEMBER_2017);
    let oil = table(&tables, "crude-oil");
    assert!(oil.left_out.rows.is_empty(), "{:?}", oil.left_out);
    // Ashtart stands above El Borma on this page.
    assert_eq!(row(oil, "Ashtart").values, [293.0, 232.0, 164.0].map(Some));
    assert!(row(oil, "Ashtart").at < row(oil, "El Borma").at);
    assert!(
        rows(oil)
            .iter()
            .any(|(_, label, _)| *label == "Bir Ben Tartar")
    );
}

/// Last year and this one change places under heads that stay: the rates give it away.
#[test]
fn two_exchanged_years_of_oil_are_refused() {
    let tables = changed(17, |piece| {
        let by = match piece.left {
            _ if piece.up > 640.0 || piece.up < 160.0 => return,
            left if (370.0..400.0).contains(&left) => 64.0,
            left if (434.0..462.0).contains(&left) => -64.0,
            _ => return,
        };
        piece.left += by;
        piece.right += by;
    });
    let Why::FailedChecks(which) = why(&tables, "crude-oil") else {
        panic!("{:?}", tables["crude-oil"]);
    };
    assert!(which[0].contains("Var (%)"), "{which:?}");
}

// ------------------------------------------------------------------ gas and petroleum products

/// Page 20 gives the table twice, by the lower and by the higher heating value of gas. The first
/// is read, in the unit of the primary energy balance.
#[test]
fn the_gas_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let gas = table(&tables, "gas");
    let (total, national) = (
        Some("Production nationale et forfait fiscal"),
        Some("Production nationale"),
    );
    let wells = "Franig B. T., Sabria, Ghrib et Sidi Marzoug";
    same_as_typed(
        gas,
        &[
            (
                None,
                "Production nationale et forfait fiscal",
                [1926.0, 2109.0, 1615.0, 1505.0],
            ),
            (
                total,
                "Production nationale",
                [1133.0, 1844.0, 948.0, 955.0],
            ),
            (national, "Miskar", [294.0, 586.0, 251.0, 256.0]),
            (
                national,
                "Gaz commercial du Sud",
                [184.0, 268.0, 151.0, 160.0],
            ),
            (national, "Gaz Chergui", [111.0, 197.0, 90.0, 94.0]),
            (national, "Hasdrubal", [144.0, 590.0, 121.0, 107.0]),
            (national, "Maamoura et Baraka", [8.0, 84.0, 8.0, 0.0]),
            (national, wells, [123.0, 118.0, 100.0, 144.0]),
            (national, "Chalbia et Benefsej", [35.0, 0.0, 35.0, 21.0]),
            (national, "Nawara", [234.0, 0.0, 191.0, 173.0]),
            (
                total,
                "Redevance totale (forfait fiscal)",
                [793.0, 265.0, 668.0, 551.0],
            ),
            (None, "Achats", [2824.0, 1862.0, 2388.0, 2470.0]),
        ],
    );
    assert_eq!(gas.unit.as_deref(), Some("ktep-pci"));
    assert_eq!(gas.sheet, "page 20");
    assert_eq!(gas.notes.len(), 6, "{:?}", gas.notes);
}

/// Page 27, given twice in the same way.
#[test]
fn the_demand_for_gas_of_october_2026_is_read() {
    let tables = read(OCTOBER_2026);
    let gas = table(&tables, "gas-demand");
    let (demand, other) = (Some("Demande"), Some("Hors production d'électricité"));
    same_as_typed(
        gas,
        &[
            (None, "Demande", [4842.0, 3906.0, 4144.0, 4307.0]),
            (
                demand,
                "Production d'électricité",
                [3542.0, 2883.0, 3055.0, 3212.0],
            ),
            (
                demand,
                "Hors production d'électricité",
                [1300.0, 1023.0, 1089.0, 1094.0],
            ),
            (other, "Haute pression", [339.0, 233.0, 283.0, 286.0]),
            (
                other,
                "Moyenne et basse pression",
                [961.0, 790.0, 806.0, 808.0],
            ),
        ],
    );
    assert_eq!(gas.unit.as_deref(), Some("ktep-pci"));
    assert_eq!(gas.sheet, "page 27");
}

/// Nine reports do not print the unit of the second table. It begins where the first row comes again.
#[test]
fn the_second_table_of_gas_is_not_read_into_the_first() {
    let tables = replace(27, "Unité: ktep-pcs", " ");
    let demand = row(table(&tables, "gas-demand"), "Demande");
    assert_eq!(demand.values[3], Some(4307.0));
    // Without the unit of the first, nothing says which of the two it is.
    let tables = replace(27, "Unité : ktep-pci", " ");
    assert!(
        matches!(why(&tables, "gas-demand"), Why::UnknownLayout(what) if what.contains("unit"))
    );
}

/// From January to August 2023 the head of the demand for gas still says 2021 and 2022.
#[test]
fn years_that_were_not_brought_up_to_date_are_refused() {
    for (page, id) in [(20, "gas"), (25, "petroleum-products"), (27, "gas-demand")] {
        let tables = changed(page, |piece| match piece.text.trim() {
            "2025" => piece.text = "2024".to_owned(),
            "2026" => piece.text = "2025".to_owned(),
            _ => {}
        });
        assert!(
            matches!(why(&tables, id), Why::UnknownLayout(_)),
            "{id}: {:?}",
            tables[id]
        );
    }
}

/// Two reports break the word `Réalisation` over two lines.
#[test]
fn a_word_broken_in_the_head_is_known() {
    let mut placed = placed(OCTOBER_2026.0);
    placed.pages.retain(|page| !page.pieces.is_empty());
    let page = placed.pages.iter_mut().find(|p| p.number == 25).unwrap();
    for piece in &mut page.pieces {
        match piece.text.trim() {
            "Réalisation" => piece.text = "Réalisatio".to_owned(),
            "en 2025" => piece.text = "n en 2025".to_owned(),
            _ => {}
        }
    }
    let tables = read_energy_report(&placed, OCTOBER_2026.1);
    assert_eq!(rows(table(&tables, "petroleum-products")).len(), 18);
}

/// Page 25, whose note calls the last month an estimate.
#[test]
fn the_petroleum_products_of_october_2026_are_read() {
    let tables = read(OCTOBER_2026);
    let products = table(&tables, "petroleum-products");
    let (total, petrol, diesel, fuel) = (
        Some("Total"),
        Some("Essences"),
        Some("Gasoil"),
        Some("Fuel"),
    );
    same_as_typed(
        products,
        &[
            (total, "GPL", [753.0, 482.0, 609.0, 598.0]),
            (total, "Essences", [942.0, 523.0, 787.0, 927.0]),
            (petrol, "Essence super", [0.0, 0.0, 0.0, 0.0]),
            (petrol, "Essence sans plomb", [930.0, 523.0, 777.0, 912.0]),
            (petrol, "Essence premium", [13.0, 0.0, 11.0, 15.0]),
            (total, "Pétrole lampant", [10.0, 42.0, 8.0, 9.0]),
            (total, "Gasoil", [2090.0, 1665.0, 1729.0, 1897.0]),
            (diesel, "Gasoil ordinaire", [1555.0, 1431.0, 1287.0, 1388.0]),
            (diesel, "Gasoil sans soufre", [527.0, 233.0, 435.0, 500.0]),
            (diesel, "Gasoil premium", [8.0, 0.0, 7.0, 9.0]),
            (total, "Fuel", [143.0, 251.0, 126.0, 119.0]),
            (fuel, "STEG et STIR", [23.0, 44.0, 17.0, 26.0]),
            (fuel, "Hors STEG et STIR", [120.0, 208.0, 108.0, 93.0]),
            (total, "Fuel gaz (STIR)", [0.0, 0.0, 0.0, 0.0]),
            (total, "Jet", [293.0, 187.0, 259.0, 292.0]),
            (total, "Coke de pétrole", [470.0, 518.0, 391.0, 411.0]),
            (None, "Total", [4702.0, 3667.0, 3908.0, 4254.0]),
            (
                None,
                "Consommation finale (hors STEG et STIR)",
                [4679.0, 3624.0, 3891.0, 4228.0],
            ),
        ],
    );
    assert_eq!(products.unit.as_deref(), Some("ktep"));
    assert_eq!(products.sheet, "page 25");
    assert_eq!(
        products.columns[3].status,
        tn_publications::Status::Provisional
    );
}

// ------------------------------------------------------------------ against the second reader

#[test]
fn every_row_is_a_line_the_second_reader_found() {
    let known = String::from_utf8(recorded_of("", "second-reader-energy.tsv")).expect("utf-8");
    let mut lines: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for line in known.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        lines
            .entry((fields[0].to_owned(), format!("page {}", fields[1])))
            .or_default()
            .push(compact(fields[2]));
    }
    let mut figures = 0;
    for report in [OCTOBER_2026, MARCH_2024, SEPTEMBER_2017] {
        for (id, series) in read(report) {
            // The report of 2017 has no table of sales and none of products.
            if report.1.year == 2017 && ["electricity-sales", "petroleum-products"].contains(&id) {
                assert!(series.is_err());
                continue;
            }
            let series = series.unwrap_or_else(|refused| panic!("{id}: {refused:?}"));
            let known = &lines[&(format!("energiemines/{}", report.0), series.sheet.clone())];
            for row in &series.rows {
                // The growth rates may stand on another line than the figures.
                let count = series.columns.len();
                let printed = row.printed.as_deref().expect("a row keeps its print");
                let printed: Vec<&str> = printed.split(" | ").take(count).collect();
                let printed = compact(&printed.join("|"));
                assert!(
                    // Trade has three tables side by side on one line.
                    known.iter().any(|line| line.starts_with(&printed)
                        || (id.starts_with("trade") && line.contains(&printed))),
                    "{}, {}: {} {printed}",
                    report.0,
                    series.sheet,
                    row.label
                );
                figures += count;
            }
        }
    }
    assert!(figures >= 1200, "{figures}");
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

// ------------------------------------------------------------------ what is refused

/// Each change is one a next report could bring. None may give a figure under a wrong heading.
#[test]
fn a_head_that_is_not_the_pinned_one_is_refused() {
    for (from, to, says) in [
        ("2025", "2024", "the years"),
        ("2015", "2027", "the years"),
        ("A fin octobre", "A fin septembre", "run to September 2026"),
        ("A fin octobre", "Octobre", "the heading `Octobre`"),
        ("Var (%)", "Part (%)", "the heading `Part (%)`"),
        ("Unité: ktep-pci", "Unité: ktep-pcs", "the unit"),
        ("Unité: ktep-pci", " ", "the unit"),
        ("Réalisé en", "Prévu en", "the heading `Prévu en`"),
        ("BILAN D'ENERGIE PRIMAIRE", "BILAN", "no page is headed"),
        ("RESSOURCES", "PRODUCTION", "`PRODUCTION`"),
        ("Redevance", "Forfait", "no row `Redevance"),
    ] {
        let tables = replace(5, from, to);
        match why(&tables, "balance") {
            Why::UnknownLayout(what) => assert!(what.contains(says), "{from}: {what}"),
            other => panic!("{from}: {other:?}"),
        }
    }
}

/// The report of March 2021 writes the word in full.
#[test]
fn a_label_written_in_full_is_the_same_row() {
    let tables = replace(5, "Elec primaire", "Electricité primaire");
    assert_eq!(rows(table(&tables, "balance")).len(), 13);
}

/// The figures of January to October 2025 and 2026 change places under heads that stay. Every sum
/// still holds, and the growth rates give it away.
#[test]
fn two_exchanged_years_are_refused() {
    let tables = changed(5, |piece| {
        let figure = piece.up < 625.0 && piece.up > 350.0;
        let by = match piece.left {
            left if figure && (345.0..372.0).contains(&left) => 53.5,
            left if figure && (398.0..420.0).contains(&left) => -53.5,
            _ => return,
        };
        piece.left += by;
        piece.right += by;
    });
    let Why::FailedChecks(which) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(which[0].contains("Var (%)"), "{which:?}");
}

/// The head moves most of a column to the left and the figures stay.
#[test]
fn a_year_that_stands_over_no_column_is_refused() {
    let tables = changed(5, |piece| {
        if piece.up > 640.0 && piece.up < 690.0 {
            piece.left -= 40.0;
            piece.right -= 40.0;
        }
    });
    let Why::UnknownLayout(what) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(what.contains("does not stand over a column"), "{what}");
}

#[test]
fn a_report_of_another_month_than_its_title_says_is_refused() {
    let tables = read((OCTOBER_2026.0, month(2025, 10)));
    let Why::UnknownLayout(what) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(what.contains("2025"), "{what}");
}

/// A figure that does not make its total is left out, and the rest of the table stays.
#[test]
fn a_figure_that_does_not_add_up_is_left_out() {
    let tables = replace(5, "2774", "2874");
    let balance = table(&tables, "balance");
    let [left] = balance.left_out.values.as_slice() else {
        panic!("{:?}", balance.left_out);
    };
    assert_eq!(
        (left.label.as_str(), left.printed.as_str()),
        ("Ressources / Resources", "2874")
    );
    assert_eq!(left.column, "January-October 2026 provisional");
    assert_eq!(row(balance, "Ressources").values[3], None);
    assert_eq!(row(balance, "Pétrole").values[3], Some(1035.0));
}

/// A growth rate under a year is no figure of that year.
#[test]
fn a_percentage_among_the_figures_is_not_a_figure() {
    let tables = replace(5, "1615", "16%");
    let balance = table(&tables, "balance");
    let [left] = balance.left_out.rows.as_slice() else {
        panic!("{:?}", balance.left_out);
    };
    assert_eq!(left.label, "Gaz naturel / Natural gas");
    assert!(left.why.contains("16%"), "{}", left.why);
}

/// In the reports of 2023 the mark `(3)` stands so close to the first column that it could be the
/// number 3 in parentheses.
#[test]
fn a_footnote_mark_is_not_a_figure() {
    let tables = changed(5, |piece| {
        if ["(3)", "(4)"].contains(&piece.text.trim()) && piece.up > 350.0 {
            piece.left += 28.0;
            piece.right += 28.0;
        }
    });
    let balance = table(&tables, "balance");
    assert!(balance.left_out.rows.is_empty(), "{:?}", balance.left_out);
    assert_eq!(row(balance, "Solde avec").values[1], Some(-6248.0));
}

#[test]
fn a_page_that_is_a_picture_is_named() {
    let mut placed = placed(OCTOBER_2026.0);
    for page in &mut placed.pages {
        page.pieces.clear();
    }
    let tables = read_energy_report(&placed, OCTOBER_2026.1);
    let Why::Unreadable(pages) = why(&tables, "balance") else {
        panic!("{:?}", tables["balance"]);
    };
    assert!(pages.contains(&5), "{pages:?}");
}

// ------------------------------------------------------------------ in an answer

fn asked(table: Option<&str>, issue: Option<&str>) -> ReadTableArgs {
    ReadTableArgs {
        publication: REPORT.to_owned(),
        issue: issue.map(str::to_owned),
        table: table.map(str::to_owned),
        first_year: None,
        find: None,
        limit: None,
        offset: None,
    }
}

#[tokio::test]
async fn the_deficit_is_one_call_away() {
    let server = Site::start().server();
    let Json(answer) = server
        .read_publication_table(Parameters(asked(None, None)))
        .await
        .expect("read");
    let data = &answer.data;
    assert_eq!(data.table.as_deref(), Some("balance"));
    assert_eq!(data.title, "Primary energy balance");
    let deficit = data
        .rows
        .iter()
        .find(|row| row.label.starts_with("Solde avec comptabilisation"))
        .expect("the deficit");
    assert_eq!(
        deficit.values["January-October 2026 provisional"],
        Some(-5923.0)
    );
    assert_eq!(answer.source.portal, "energiemines");
    let url = answer.source.url.as_deref().expect("an address");
    assert!(url.ends_with("octobre_2026.pdf#page=5"), "{url}");
}

#[tokio::test]
async fn what_is_not_a_table_is_still_read_as_text() {
    let server = Site::start().server();
    let Json(answer) = server
        .read_publication_text(Parameters(ReadTextArgs {
            publication: REPORT.to_owned(),
            issue: None,
            find: Some("sidi marzoug".to_owned()),
            from_page: None,
            pages: None,
        }))
        .await
        .expect("read");
    assert_eq!(answer.data.found_on.as_deref(), Some([17, 20].as_slice()));

    let failure = server
        .read_publication_table(Parameters(asked(Some("prices"), None)))
        .await
        .map(|_| ())
        .expect_err("no such table");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert!(said(&failure).contains("balance"), "{}", said(&failure));
    assert!(
        said(&failure).contains("read_publication_text"),
        "{}",
        said(&failure)
    );
}

/// A question about the deficit finds the table; the report itself keeps its place and its id.
#[tokio::test]
async fn a_search_finds_the_table_and_the_report() {
    let server = Site::start().server();
    let found = async |query: &str| -> Vec<String> {
        let hits = server
            .search(Parameters(PublicationSearchArgs {
                query: query.to_owned(),
            }))
            .await
            .expect("searched")
            .0;
        hits.results.into_iter().map(|hit| hit.id).collect()
    };
    let table = "energiemines:sheet:monthly-report_balance";
    for query in ["déficit énergétique", "energy deficit", "العجز الطاقي"] {
        let ids = found(query).await;
        assert_eq!(ids[0], table, "{query}: {ids:?}");
        assert!(ids.contains(&"energiemines:sheet:monthly-report".to_owned()));
    }
    for (query, table) in [
        ("electricity from the sun and the wind", "electricity"),
        ("production d'électricité", "electricity"),
        ("إنتاج الكهرباء", "electricity"),
        ("ventes d'électricité", "electricity-sales"),
        (
            "what does the country pay for energy imports",
            "trade-value",
        ),
        ("واردات الطاقة", "trade-value"),
        ("importations de gaz en ktep", "trade-energy"),
        ("crude oil production by field", "crude-oil"),
        ("إنتاج النفط الخام", "crude-oil"),
        ("natural gas production by field", "gas"),
        ("إنتاج الغاز الطبيعي", "gas"),
        ("demande de gaz naturel", "gas-demand"),
        ("consumption of petrol and diesel", "petroleum-products"),
        ("استهلاك المواد البترولية", "petroleum-products"),
    ] {
        let ids = found(query).await;
        let wanted = format!("energiemines:sheet:monthly-report_{table}");
        assert_eq!(ids[0], wanted, "{query}: {ids:?}");
    }
    let document = server
        .fetch(Parameters(PublicationFetchArgs {
            id: table.to_owned(),
        }))
        .await
        .expect("fetched")
        .0;
    assert!(
        document.text.contains("| 2025 result: 793"),
        "{}",
        document.text
    );
}

/// The figures that `tests/assistant-questions/questions.json` expects of a question on energy or
/// on prices are those of the recorded files (#584, #591).
#[tokio::test]
async fn the_questions_about_energy_and_prices_expect_the_files_figures() {
    let server = Site::start().server();
    let file = recorded_of("../../tests/assistant-questions", "questions.json");
    let file: serde_json::Value = serde_json::from_slice(&file).expect("json");
    let mut checked = 0;
    for question in file["questions"].as_array().expect("questions") {
        let group = &question["group"];
        if group != "energy" && group != "prices" {
            continue;
        }
        let id = &question["id"];
        let text = |of: &serde_json::Value| of.as_str().expect("a text").to_owned();
        let asked = ReadTableArgs {
            publication: text(&question["publication"]),
            limit: Some(200),
            ..asked(question["table"].as_str(), None)
        };
        let Json(answer) = server
            .read_publication_table(Parameters(asked))
            .await
            .expect("read");
        let list = |name: &str| question[name].as_array().expect("a list").clone();
        for ((row, column), figure) in list("rows")
            .iter()
            .zip(&list("columns"))
            .zip(&list("figures"))
        {
            let found = answer.data.rows.iter().find(|held| held.label == text(row));
            let value = found.unwrap_or_else(|| panic!("{id}: no row {row}"));
            let value = value
                .values
                .get(&text(column))
                .unwrap_or_else(|| panic!("{id}: no {column} in {:?}", value.values));
            assert_eq!(value.map(f64::abs), figure.as_f64(), "{id}: {row}");
            checked += 1;
        }
    }
    assert_eq!(checked, 40);
}

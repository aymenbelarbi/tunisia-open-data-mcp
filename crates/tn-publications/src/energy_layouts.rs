//! What each table of the monthly energy report looks like: its heading, its rows and its sums
//! (#582).
//!
//! The words were read on the reports of 2017 to October 2026. `marks` are the words that name a row on
//! the page, without accents or capitals. Labels are the ministry's own in French, spelled out,
//! with their English meaning.

use super::layouts::{Layout, Row, Table, row};

/// The tables, in the report's order.
pub(crate) const TABLES: &[Table] = &[Table {
    id: "balance",
    title: "Bilan d'énergie primaire",
    title_en: "Primary energy balance",
    words: "deficit resources supply demand balance royalty pipeline primary \
            déficit énergétique solde ressources demande redevance indépendance \
            العجز الطاقي ميزان الطاقة الأولية الموارد الطلب الإتاوة",
    unit: "ktep-pci",
    layouts: &[Layout {
        heading: "bilan d'energie primaire",
        rows: BALANCE,
        sums: &[
            ("resources", &["oil", "lpg", "gas", "electricity"]),
            ("gas", &["gas-production", "royalty"]),
            (
                "demand",
                &["oil-demand", "gas-demand", "electricity-demand"],
            ),
            ("resources", &["demand", "with-royalty"]),
            ("with-royalty", &["without-royalty", "royalty"]),
        ],
        ends: &[
            "demande des produits petroliers",
            "le gaz naturel est comptabilise",
        ],
    }],
}];

const BALANCE: &[Row] = &[
    row("resources", "Ressources / Resources", &["ressources"]),
    row("oil", "Pétrole / Oil", &["petrole"]).of("resources"),
    row("lpg", "GPL primaire / Primary LPG", &["gpl primaire"]).of("resources"),
    row("gas", "Gaz naturel / Natural gas", &["gaz naturel"]).of("resources"),
    row(
        "gas-production",
        "Production de gaz / Gas production",
        &["production"],
    )
    .of("gas"),
    row(
        "royalty",
        "Redevance / Royalty in gas on the Algerian pipeline",
        &["redevance"],
    )
    .of("gas"),
    row(
        "electricity",
        "Electricité primaire / Primary electricity",
        &["elec primaire"],
    )
    .of("resources"),
    row("demand", "Demande / Demand", &["demande"]),
    row(
        "oil-demand",
        "Demande de produits pétroliers / Demand for petroleum products",
        &["produits petroliers"],
    )
    .of("demand"),
    row(
        "gas-demand",
        "Demande de gaz naturel / Demand for natural gas",
        &["gaz naturel"],
    )
    .of("demand"),
    row(
        "electricity-demand",
        "Demande d'électricité primaire / Demand for primary electricity",
        &["elec primaire"],
    )
    .of("demand"),
    row(
        "with-royalty",
        "Solde avec comptabilisation de la redevance / Balance, the royalty counted as a \
         national resource",
        &["avec comptabilisation de la redevance"],
    ),
    row(
        "without-royalty",
        "Solde sans comptabilisation de la redevance / Balance, the royalty not counted",
        &["sans comptabilisation de la redevance"],
    ),
];

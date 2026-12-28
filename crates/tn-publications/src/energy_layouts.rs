//! What each table of the monthly energy report looks like: its heading, its rows and its sums
//! (#582).
//!
//! The words were read on the reports of 2017 to October 2026. `marks` are the words that name a row on
//! the page, without accents or capitals. Labels are the ministry's own in French, spelled out,
//! with their English meaning.

use super::layouts::{Layout, Row, Table, row};

/// The tables, in the report's order.
pub(crate) const TABLES: &[Table] = &[
    Table {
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
    },
    Table {
        id: "electricity",
        title: "Production d'électricité",
        title_en: "Electricity produced, by producer and source",
        words: "power generation solar sun wind hydro renewable gas-fired producers imports algeria \
                libya steg ipp électricité solaire éolien éolienne hydraulique renouvelables \
                autoproducteurs échanges sonelgaz gecol importations algérie libye \
                إنتاج الكهرباء الشمسية الرياح الطاقات المتجددة الستاغ واردات الجزائر ليبيا",
        unit: "GWh",
        layouts: &[
            Layout {
                heading: "production d'electricite",
                rows: ELECTRICITY,
                sums: ELECTRICITY_SUMS,
                ends: ELECTRICITY_ENDS,
            },
            // The heading of the sales stands over this table too in five of the reports read,
            // the one of May 2026 among them.
            Layout {
                heading: "ventes d'electricite",
                rows: ELECTRICITY,
                sums: ELECTRICITY_SUMS,
                ends: ELECTRICITY_ENDS,
            },
        ],
    },
    Table {
        id: "electricity-sales",
        title: "Ventes d'électricité",
        title_en: "Electricity sold, by voltage",
        words: "sales sold customers consumption voltage high medium low \
                ventes vendue clients consommation tension haute moyenne basse \
                مبيعات الكهرباء استهلاك الجهد",
        unit: "GWh",
        layouts: &[Layout {
            heading: "ventes d'electricite",
            rows: ELECTRICITY_SALES,
            sums: &[("total", &["high", "medium", "low"])],
            ends: &["sans tenir compte", "les ventes d"],
        }],
    },
];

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
        &["elec primaire", "electricite primaire"],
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
        &["elec primaire", "electricite primaire"],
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

const ELECTRICITY: &[Row] = &[
    row("steg", "STEG / STEG, the national company", &["steg"]),
    row(
        "steg-fuel",
        "Fuel et gasoil / From fuel oil and diesel",
        &["fuel"],
    )
    .of("steg"),
    row(
        "steg-gas",
        "Gaz naturel / From natural gas",
        &["gaz naturel"],
    )
    .unless(&["ipp"])
    .of("steg"),
    row("steg-hydro", "Hydraulique / From water", &["hydraulique"]).of("steg"),
    row("steg-wind", "Eolienne / From wind", &["eolienne"]).of("steg"),
    // Not in the reports of 2017.
    row("steg-solar", "Solaire / From the sun", &["solaire"])
        .unless(&["ipp", "autoproducteurs"])
        .of("steg")
        .maybe(),
    // Some reports of 2025 and 2026 leave this line out, though it is not nothing in 2015.
    row(
        "ipp-gas",
        "IPP, gaz naturel / Independent producers, from natural gas",
        &["ipp (gaz naturel)"],
    )
    .at_times(),
    // Since 2023.
    row(
        "ipp-solar",
        "IPP, solaire / Independent producers, from the sun",
        &["ipp solaire"],
    )
    .maybe(),
    row(
        "own-solar",
        "Autoproducteurs, solaire / Producers for their own use, from the sun",
        &["autoproducteurs solaire"],
    )
    .maybe(),
    row(
        "third-parties",
        "Achat tiers / Bought from third parties",
        &["achat tiers"],
    ),
    // The report of March 2024 leaves this line out.
    row(
        "national",
        "Production nationale / National production",
        &["production nationale"],
    )
    .at_times(),
    // In the reports of 2020 and 2021, in place of the trade and of what was available.
    row(
        "for-local-market",
        "Production pour le marché local / Production for the local market",
        &["production pour marche local", "net tunisie"],
    )
    .maybe(),
    // Trade with the neighbours stands here since October 2021.
    row(
        "exchanges",
        "Echanges / Exchanges with the neighbouring grids, net",
        &["echanges"],
    )
    .at_times(),
    row(
        "from-algeria-and-libya",
        "Achat Sonelgaz (Algérie) et Gecol (Libye) / Bought from Algeria and Libya",
        &["achat sonelgaz (algerie) & gecol"],
    )
    .maybe(),
    row(
        "from-algeria",
        "Achat Sonelgaz (Algérie) / Bought from Algeria",
        &["achat sonelgaz"],
    )
    .unless(&["gecol"])
    .maybe(),
    row(
        "from-libya",
        "Achat Gecol (Libye) / Bought from Libya",
        &["achat gecol"],
    )
    .maybe(),
    row(
        "to-libya",
        "Ventes Gecol (Libye) / Sold to Libya",
        &["ventes gecol"],
    )
    .maybe(),
    row(
        "available",
        "Disponible pour le marché local / Available to the local market",
        &["disponible pour marche local"],
    )
    .maybe(),
];

const ELECTRICITY_SUMS: &[(&str, &[&str])] = &[
    (
        "steg",
        &[
            "steg-fuel",
            "steg-gas",
            "steg-hydro",
            "steg-wind",
            "steg-solar",
        ],
    ),
    (
        "national",
        &[
            "steg",
            "ipp-gas",
            "ipp-solar",
            "?own-solar",
            "third-parties",
        ],
    ),
    (
        "available",
        &[
            "national",
            "exchanges",
            "from-algeria-and-libya",
            "from-algeria",
            "from-libya",
            "-to-libya",
        ],
    ),
];

const ELECTRICITY_ENDS: &[&str] = &[
    "la production des autoproducteurs",
    "en tenant compte de la production",
    "hors autoproduction",
    "la production totale d'electricite",
    "la production nationale d'electricite",
];

const ELECTRICITY_SALES: &[Row] = &[
    row("high", "Haute tension / High voltage", &["haute tension"]).of("total"),
    row(
        "medium",
        "Moyenne tension / Medium voltage",
        &["moyenne tension"],
    )
    .of("total"),
    row("low", "Basse tension / Low voltage", &["basse tension"]).of("total"),
    row("total", "Total des ventes / Total sales", &["total ventes"]),
];

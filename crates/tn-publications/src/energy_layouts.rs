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
        id: "gas",
        title: "Ressources en gaz naturel",
        title_en: "Natural gas: production by field, royalty and purchases",
        words: "gas natural production field fields resources royalty purchases algeria algerian pipeline \
                miskar chergui hasdrubal maamoura baraka franig sabria ghrib nawara chalbia \
                gaz naturel production champ champs gisement concession redevance forfait fiscal achats \
                algérie algérien gazoduc \
                إنتاج الغاز الطبيعي حقول الموارد الإتاوة شراءات الجزائر",
        unit: "ktep-pci",
        layouts: &[Layout {
            heading: "ressources en gaz naturel",
            rows: GAS,
            sums: &[
                ("with-royalty", &["national", "royalty"]),
                (
                    "national",
                    &[
                        "miskar",
                        "south",
                        "chergui",
                        "hasdrubal",
                        "maamoura",
                        "franig",
                        "bibene",
                        "nawara-chalbia",
                        "chalbia",
                        "nawara",
                    ],
                ),
            ],
            // The table comes again under it, by the higher heating value.
            ends: &["ktep-pcs"],
        }],
    },
    Table {
        id: "petroleum-products",
        title: "Consommation des produits pétroliers",
        title_en: "Petroleum products used, by product",
        words: "petroleum products consumption demand petrol gasoline diesel gasoil fuel oil lpg \
                kerosene jet coke used \
                produits pétroliers consommation demande essence essences gasoil gpl fuel pétrole \
                lampant kérosène carburants coke \
                استهلاك المواد البترولية البنزين القازوال المحروقات غاز البترول المسال الكيروزان",
        unit: "ktep",
        layouts: &[Layout {
            heading: "consommation des produits petroliers",
            rows: PRODUCTS,
            sums: &[
                (
                    "petrol",
                    &["petrol-super", "petrol-unleaded", "petrol-premium"],
                ),
                (
                    "diesel",
                    &["diesel-ordinary", "diesel-low", "diesel-premium"],
                ),
                ("fuel", &["fuel-steg", "fuel-other"]),
                (
                    "total",
                    &[
                        "lpg",
                        "petrol",
                        "kerosene",
                        "diesel",
                        "fuel",
                        "refinery-gas",
                        "jet",
                        "coke",
                    ],
                ),
                ("total", &["final", "fuel-steg", "refinery-gas"]),
            ],
            ends: &["est estimee", "la demande nationale"],
        }],
    },
    Table {
        id: "gas-demand",
        title: "Demande de gaz naturel",
        title_en: "Demand for natural gas",
        words: "gas natural demand consumption power stations pressure high medium low customers \
                gaz naturel demande consommation centrales pression haute moyenne basse clients \
                الطلب على الغاز الطبيعي استهلاك الغاز محطات الضغط",
        unit: "ktep-pci",
        layouts: &[Layout {
            heading: "demande de gaz naturel",
            rows: GAS_DEMAND,
            sums: &[
                ("demand", &["power", "other"]),
                ("other", &["high", "lower"]),
            ],
            ends: &["ktep-pcs"],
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

const GAS: &[Row] = &[
    row(
        "with-royalty",
        "Production nationale et forfait fiscal / National production and the royalty in gas",
        &["f.fiscal"],
    ),
    row(
        "national",
        "Production nationale / National production",
        &["production nationale"],
    )
    .unless(&["f.fiscal"])
    .of("with-royalty"),
    row("miskar", "Miskar / Miskar", &["miskar"]).of("national"),
    row(
        "south",
        "Gaz commercial du Sud / Commercial gas of the South",
        &["gaz com sud"],
    )
    .of("national"),
    row("chergui", "Gaz Chergui / Chergui", &["gaz chergui"]).of("national"),
    row("hasdrubal", "Hasdrubal / Hasdrubal", &["hasdrubal"]).of("national"),
    row(
        "maamoura",
        "Maamoura et Baraka / Maamoura and Baraka",
        &["maamoura et baraka"],
    )
    .of("national"),
    // The reports name Ghrib since it sells, in November 2017, and Sidi Marzoug since October 2021.
    row(
        "franig",
        "Franig B. T., Sabria, Ghrib et Sidi Marzoug / Franig, Baguel, Tarfa, Sabria, Ghrib and Sidi Marzoug",
        &["franig"],
    )
    .of("national"),
    // Until February 2020.
    row("bibene", "El Bibene / El Bibene", &["el bibene"])
        .of("national")
        .maybe(),
    // One line in two reports of 2024.
    row(
        "nawara-chalbia",
        "Nawara et Chalbia / Nawara and Chalbia",
        &["nawara et chalbia"],
    )
    .of("national")
    .maybe(),
    // Benefsej with it since May 2025.
    row(
        "chalbia",
        "Chalbia et Benefsej / Chalbia and Benefsej",
        &["chalbia"],
    )
    .unless(&["nawara"])
    .of("national")
    .maybe(),
    // Since March 2020.
    row("nawara", "Nawara / Nawara", &["nawara"])
        .unless(&["chalbia"])
        .of("national")
        .maybe(),
    row(
        "royalty",
        "Redevance totale (forfait fiscal) / Royalty in gas on the Algerian pipeline",
        &["redevance totale"],
    )
    .of("with-royalty"),
    row("bought", "Achats / Bought from Algeria", &["achats"]),
];

const PRODUCTS: &[Row] = &[
    row("lpg", "GPL / LPG", &["gpl"]).of("total"),
    row("petrol", "Essences / Petrol", &["essences"]).of("total"),
    row(
        "petrol-super",
        "Essence super / Leaded petrol",
        &["essence super"],
    )
    .of("petrol")
    .maybe(),
    row(
        "petrol-unleaded",
        "Essence sans plomb / Unleaded petrol",
        &["essence sans pb"],
    )
    .of("petrol"),
    row(
        "petrol-premium",
        "Essence premium / Premium petrol",
        &["essence premium"],
    )
    .of("petrol"),
    row(
        "kerosene",
        "Pétrole lampant / Kerosene",
        &["petrole lampant"],
    )
    .of("total"),
    row("diesel", "Gasoil / Diesel", &["gasoil"])
        .unless(&["ordinaire", "ss", "premium"])
        .of("total"),
    row(
        "diesel-ordinary",
        "Gasoil ordinaire / Ordinary diesel",
        &["gasoil ordinaire"],
    )
    .of("diesel"),
    row(
        "diesel-low",
        "Gasoil sans soufre / Low-sulphur diesel",
        &["gasoil ss"],
    )
    .of("diesel"),
    row(
        "diesel-premium",
        "Gasoil premium / Premium diesel",
        &["gasoil premium"],
    )
    .of("diesel"),
    row("fuel", "Fuel / Fuel oil", &["fuel"])
        .unless(&["gaz"])
        .of("total"),
    row(
        "fuel-steg",
        "STEG et STIR / Fuel oil of the electricity company and the refinery",
        &["steg & stir"],
    )
    .unless(&["hors"])
    .of("fuel"),
    row(
        "fuel-other",
        "Hors STEG et STIR / Fuel oil of others",
        &["hors (steg & stir)"],
    )
    .of("fuel"),
    row(
        "refinery-gas",
        "Fuel gaz (STIR) / Refinery gas",
        &["fuel gaz"],
    )
    .of("total"),
    row("jet", "Jet / Jet fuel", &["jet"]).of("total"),
    row(
        "coke",
        "Coke de pétrole / Petroleum coke",
        &["coke de petrole"],
    )
    .of("total"),
    row("total", "Total / Total", &["total"]),
    row(
        "final",
        "Consommation finale (hors STEG et STIR) / Final consumption, without the electricity company and the refinery",
        &["cons finale"],
    ),
];

const GAS_DEMAND: &[Row] = &[
    row("demand", "Demande / Demand", &["demande"]),
    row(
        "power",
        "Production d'électricité / For making electricity",
        &["production d'electricite"],
    )
    .of("demand"),
    row(
        "other",
        "Hors production d'électricité / For everything else",
        &["hors prod elec"],
    )
    .of("demand"),
    row(
        "high",
        "Haute pression / High pressure",
        &["haute pression"],
    )
    .of("other"),
    row(
        "lower",
        "Moyenne et basse pression / Medium and low pressure",
        &["moy&basse pression"],
    )
    .of("other"),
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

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
        note: None,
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
        id: "trade-value",
        title: "Exportation et importation des produits énergétiques, en valeur",
        title_en: "Energy exports and imports, in value",
        words: "imports exports trade value cost bill pay paid price dinars million deficit commercial \
                importations exportations valeur facture coût balance commerciale déficit dinars \
                واردات صادرات الطاقة قيمة فاتورة الميزان التجاري الطاقي مليون دينار",
        unit: "million TND",
        note: None,
        layouts: TRADE,
    },
    Table {
        id: "trade-energy",
        title: "Exportation et importation des produits énergétiques, en équivalent pétrole",
        title_en: "Energy exports and imports, in oil equivalent",
        words: "imports exports trade quantity oil equivalent ktep energy \
                importations exportations quantité équivalent pétrole ktep \
                كمية واردات صادرات الطاقة مكافئ نفط",
        unit: "ktep-pci",
        note: None,
        layouts: TRADE,
    },
    Table {
        id: "trade-tonnes",
        title: "Exportation et importation des produits énergétiques, en tonnes",
        title_en: "Energy exports and imports, in tonnes",
        words: "imports exports trade quantity weight tonnes kt \
                importations exportations quantité poids tonnes \
                كمية واردات صادرات الطاقة طن",
        unit: "kt",
        note: None,
        layouts: TRADE,
    },
    Table {
        id: "crude-oil",
        title: "Production des principaux champs pétroliers",
        title_en: "Crude oil: production by field, with condensate and LPG",
        words: "oil crude petroleum production field fields wells condensate lpg barrels \
                borma ashtart hasdrubal adam guebiba cherouq miskar cercina gherib nawara halk \
                manzel sidi marzoug \
                pétrole brut production champ champs gisement concession condensat gpl \
                إنتاج النفط الخام البترول حقول الحقول البرمة عشتار سيدي مرزوق",
        unit: "kt",
        note: None,
        layouts: &[Layout {
            heading: "principaux champs petroliers",
            rows: CRUDE,
            sums: &[
                (
                    "oil",
                    &[
                        "borma",
                        "ashtart",
                        "hasdrubal",
                        "adam",
                        "mld",
                        "guebiba",
                        "cherouq",
                        "miskar",
                        "cercina",
                        "barka",
                        "franig",
                        "ouedzar",
                        "gherib",
                        "nawara",
                        "halk",
                        "marzoug",
                        "maamoura",
                        "tartar",
                        "others",
                    ],
                ),
                ("lpg", &["lpg-fields", "lpg-gabes"]),
                ("all", &["with-condensate", "lpg"]),
                ("all-ktep", &["with-condensate-ktep", "lpg-ktep"]),
            ],
            ends: &[
                "la production du mois",
                "valeurs estimees",
                "la production nationale",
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
        note: None,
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
        note: None,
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
        note: None,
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
        note: None,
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
        note: None,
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

/// The page gives trade three times side by side: in tonnes, in oil equivalent and in dinars. Most
/// rows lack one of the three, or both quantities.
const TRADE: &[Layout] = &[Layout {
    heading: "exportation et importation des produits energetiques",
    rows: GOODS,
    sums: &[
        ("exports", &["x-crude", "x-lpg", "x-products", "x-royalty"]),
        ("x-crude", &["x-crude-etap", "x-crude-partners"]),
        ("x-lpg", &["x-lpg-etap", "x-lpg-partners"]),
        ("x-products", &["x-fuel", "x-naphtha", "x-kerosene"]),
        ("imports", &["crude", "products", "gas"]),
        (
            "products",
            &[
                "lpg",
                "diesel",
                "diesel-low",
                "jet",
                "petrol",
                "fuel",
                "kerosene",
                "white-spirit",
                "coke",
            ],
        ),
        ("gas", &["royalty", "bought"]),
    ],
    ends: &[
        "y compris condensats",
        "redevance recue",
        "les exportations des produits",
    ],
}];

const GOODS: &[Row] = &[
    row("exports", "Exportations / Exports", &["exportations"]).maybe(),
    row("x-crude", "Pétrole brut / Crude oil", &["petrole brut"])
        .of("exports")
        .maybe(),
    row(
        "x-crude-etap",
        "ETAP / ETAP, the national company",
        &["etap"],
    )
    .of("x-crude")
    .at_times(),
    row(
        "x-crude-partners",
        "Partenaires / Its partners",
        &["partenaires"],
    )
    .of("x-crude")
    .at_times(),
    row(
        "x-lpg",
        "GPL des champs / LPG of the fields",
        &["gpl champs"],
    )
    .of("exports")
    .maybe(),
    row("x-lpg-etap", "ETAP / ETAP, the national company", &["etap"])
        .of("x-lpg")
        .at_times(),
    row(
        "x-lpg-partners",
        "Partenaires / Its partners",
        &["partenaires"],
    )
    .of("x-lpg")
    .maybe(),
    row(
        "x-products",
        "Produits pétroliers / Petroleum products",
        &["produits petroliers"],
    )
    .of("exports"),
    row(
        "x-fuel",
        "Fuel oil (BTS) / Low-sulphur fuel oil",
        &["fuel oil (bts)"],
    )
    .of("x-products"),
    row(
        "x-naphtha",
        "Virgin naphta / Virgin naphtha",
        &["virgin naphta"],
    )
    .of("x-products"),
    // Since 2024.
    row("x-kerosene", "Pétrole / Kerosene", &["petrole"])
        .unless(&["brut", "lampant"])
        .of("x-products")
        .maybe(),
    row(
        "x-royalty",
        "Redevance en gaz exportée / Royalty in gas, exported",
        &["redevance gaz exporte"],
    )
    .of("exports")
    .maybe(),
    row("imports", "Importations / Imports", &["importations"]).maybe(),
    row("crude", "Pétrole brut / Crude oil", &["petrole brut"])
        .of("imports")
        .maybe(),
    row(
        "products",
        "Produits pétroliers / Petroleum products",
        &["produits petroliers"],
    )
    .of("imports"),
    row("lpg", "GPL / LPG", &["gpl"]).of("products"),
    row(
        "diesel",
        "Gasoil ordinaire / Ordinary diesel",
        &["gasoil ordinaire"],
    )
    .of("products"),
    row(
        "diesel-low",
        "Gasoil sans soufre / Low-sulphur diesel",
        &["gasoil s.s."],
    )
    .of("products"),
    row("jet", "Jet / Jet fuel", &["jet"]).of("products"),
    row(
        "petrol",
        "Essence sans plomb / Unleaded petrol",
        &["essence sans pb"],
    )
    .of("products"),
    row(
        "fuel",
        "Fuel oil (HTS) / High-sulphur fuel oil",
        &["fuel oil (hts)"],
    )
    .of("products"),
    row(
        "kerosene",
        "Pétrole lampant / Kerosene",
        &["petrole lampant"],
    )
    .of("products")
    .maybe(),
    row(
        "white-spirit",
        "White spirit / White spirit",
        &["white spirit"],
    )
    .of("products")
    .maybe(),
    // The report of February 2020 leaves it out.
    row(
        "coke",
        "Coke de pétrole / Petroleum coke",
        &["coke de petrole"],
    )
    .of("products")
    .at_times(),
    row("gas", "Gaz naturel / Natural gas", &["gaz naturel"])
        .of("imports")
        .maybe(),
    row(
        "royalty",
        "Redevance totale / Royalty in gas on the Algerian pipeline",
        &["redevance totale"],
    )
    .of("gas")
    .maybe(),
    row("bought", "Achat / Bought from Algeria", &["achat"])
        .of("gas")
        .maybe(),
];

/// The fields, which come and go. Their order on the page is not always this one.
const CRUDE: &[Row] = &[
    row("borma", "El Borma / El Borma", &["el borma"])
        .of("oil")
        .maybe(),
    row("ashtart", "Ashtart / Ashtart", &["ashtart"])
        .of("oil")
        .maybe(),
    row("hasdrubal", "Hasdrubal / Hasdrubal", &["hasdrubal"])
        .of("oil")
        .maybe(),
    row("adam", "Adam / Adam", &["adam"]).of("oil").maybe(),
    row("mld", "M.L.D / M.L.D", &["m.l.d"]).of("oil").maybe(),
    row(
        "guebiba",
        "El Hajeb et Guebiba / El Hajeb and Guebiba",
        &["el hajeb/guebiba"],
    )
    .of("oil")
    .maybe(),
    row("cherouq", "Cherouq / Cherouq", &["cherouq"])
        .of("oil")
        .maybe(),
    row("miskar", "Miskar / Miskar", &["miskar"])
        .of("oil")
        .maybe(),
    row("cercina", "Cercina / Cercina", &["cercina"])
        .of("oil")
        .maybe(),
    row("barka", "Barka / Barka", &["barka"]).of("oil").maybe(),
    row(
        "franig",
        "Franig, Baguel et Tarfa / Franig, Baguel and Tarfa",
        &["franig/bag/tarfa"],
    )
    .of("oil")
    .maybe(),
    row("ouedzar", "Oued Zar / Oued Zar", &["ouedzar"])
        .of("oil")
        .maybe(),
    row("gherib", "Gherib / Gherib", &["gherib"])
        .of("oil")
        .maybe(),
    row("nawara", "Nawara / Nawara", &["nawara"])
        .of("oil")
        .maybe(),
    row(
        "halk",
        "Halk el Manzel / Halk el Manzel",
        &["halk el manzel"],
    )
    .of("oil")
    .maybe(),
    row("marzoug", "Sidi Marzoug / Sidi Marzoug", &["sidi marzoug"])
        .of("oil")
        .maybe(),
    row("maamoura", "Maamoura / Maamoura", &["maamoura"])
        .of("oil")
        .maybe(),
    row(
        "tartar",
        "Bir Ben Tartar / Bir Ben Tartar",
        &["bir ben tartar"],
    )
    .of("oil")
    .maybe(),
    row("others", "Autres / Other fields", &["autres"])
        .of("oil")
        .maybe(),
    row("oil", "Total pétrole / Crude oil", &["total petrole (kt)"]),
    row(
        "oil-ktep",
        "Total pétrole / Crude oil",
        &["total petrole (ktep)"],
    )
    .in_ktep(),
    row(
        "with-condensate",
        "Total pétrole et condensat / Crude oil and condensate",
        &["total petrole et condensat (kt)"],
    ),
    row(
        "with-condensate-ktep",
        "Total pétrole et condensat / Crude oil and condensate",
        &["total petrole brut et condensat (ktep)"],
    )
    .in_ktep(),
    // The first two are printed apart in 2017. The report of February 2020 has the total in ktep only.
    row(
        "lpg-fields",
        "GPL des champs / LPG of the fields",
        &["gpl champs (kt)"],
    )
    .of("lpg")
    .maybe(),
    row(
        "lpg-gabes",
        "GPL de Gabès / LPG of Gabès",
        &["gpl gabes (kt)"],
    )
    .of("lpg")
    .maybe(),
    row(
        "lpg",
        "Total GPL primaire / Primary LPG",
        &["total gpl primaire (kt)"],
    )
    .at_times(),
    row(
        "lpg-ktep",
        "Total GPL primaire / Primary LPG",
        &["total gpl primaire (ktep)"],
    )
    .in_ktep(),
    row(
        "all",
        "Total pétrole, condensat et GPL primaire / Crude oil, condensate and primary LPG",
        &["condensat + gpl primaire (kt)"],
    ),
    row(
        "all-ktep",
        "Total pétrole, condensat et GPL primaire / Crude oil, condensate and primary LPG",
        &["condensat + gpl primaire (ktep)"],
    )
    .in_ktep(),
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

/// The one table of the ministry's yearly balance. Its headings and labels are drawn in pieces, so
/// a row is known by its whole label in small letters, without accents and blanks.
pub(crate) const BALANCES: &[Table] = &[Table {
    id: "balance",
    title: "Bilan national de l'énergie",
    title_en: "National energy balance of a year, by use and form of energy",
    words: "final consumption gross inland primary production import export transformation losses \
            industry chemicals cement minerals paper textiles transport road rail air pipeline homes \
            households shops hotels farming agriculture fishing sector use uses used \
            annual year yearly \
            consommation finale intérieure brute production primaire importation exportation \
            transformation pertes industrie chimie papier textiles transport routes foyers \
            domestiques commerce agriculture pêche secteur annuel année \
            الاستهلاك النهائي الإنتاج الأولي الصناعة النقل المنازل الأسر التجارة الفلاحة القطاع \
            السنوي السنة",
    unit: "ktep",
    note: Some(
        "By the ministry's note on method, biomass is a projection from a survey of 1997, how \
         diesel, LPG, kerosene and fuel oil are shared among the sectors is an estimate, and the \
         gas that Algeria leaves as a royalty counts as an import, which it does not in the \
         monthly report.",
    ),
    layouts: &[Layout {
        heading: "",
        rows: USES,
        sums: &[
            (
                "gross",
                &[
                    "production",
                    "recovered",
                    "imports",
                    "stocks",
                    "-exports",
                    "-bunkers",
                ],
            ),
            (
                "in",
                &["in-power", "in-own", "in-refineries", "in-charcoal"],
            ),
            (
                "out",
                &["out-power", "out-own", "out-refineries", "out-charcoal"],
            ),
            ("moved", &["between", "recycled", "transferred", "returned"]),
            (
                "available",
                &["gross", "-in", "out", "moved", "-branch", "-losses"],
            ),
            ("raw", &["raw-chemicals", "raw-other"]),
            ("final", &["industry", "transport", "buildings"]),
            (
                "industry",
                &[
                    "steel",
                    "metals",
                    "chemicals",
                    "minerals",
                    "mining",
                    "food",
                    "textiles",
                    "paper",
                    "machines",
                    "other-industry",
                ],
            ),
            ("transport", &["rail", "road", "air", "pipeline"]),
            ("buildings", &["homes", "shops", "farming"]),
            ("difference", &["available", "-raw", "-final"]),
        ],
        ends: &[],
    }],
}];

const USES: &[Row] = &[
    row(
        "production",
        "Production primaire / Primary production",
        &["productionprimaire"],
    )
    .of("gross"),
    row("recovered", "Récupération / Recovered", &["recuperation"])
        .of("gross")
        .maybe(),
    row("imports", "Importation / Imports", &["importation"]).of("gross"),
    row(
        "stocks",
        "Variation des stocks / Stock changes",
        &["variationdesstocks"],
    )
    .of("gross"),
    row("exports", "Exportations / Exports", &["exportations"]).of("gross"),
    row(
        "bunkers",
        "Soutes internationales / International bunkers",
        &["soutesinternationales", "soutessinternationales"],
    )
    .of("gross")
    .maybe(),
    row(
        "gross",
        "Consommation intérieure brute / Gross inland consumption",
        &["consommationinterieurebrute", "consommationinterieurbrute"],
    ),
    row(
        "in",
        "Entrées en transformation / Transformation input",
        &["entreesentransformation"],
    ),
    row(
        "in-power",
        "Centrales thermiques, activité principale / Power stations, input",
        &["centralesthermiquesactiviteprincipale"],
    )
    .of("in")
    .maybe(),
    row(
        "in-own",
        "Centrales thermiques, autoproduction / Self-producers, input",
        &["centralesthermiquesautoproduction"],
    )
    .of("in")
    .maybe(),
    row(
        "in-refineries",
        "Raffineries / Refineries, input",
        &["raffineries"],
    )
    .of("in")
    .maybe(),
    row(
        "in-charcoal",
        "Production de charbon de bois / Charcoal making, input",
        &["productiondecharbondebois"],
    )
    .of("in")
    .maybe(),
    row(
        "out",
        "Sortie de transformation / Transformation output",
        &["sortiedetransformation"],
    ),
    row(
        "out-power",
        "Centrales thermiques, activité principale / Power stations, output",
        &["centralesthermiquesactiviteprincipale"],
    )
    .of("out")
    .maybe(),
    row(
        "out-own",
        "Centrales thermiques, autoproduction / Self-producers, output",
        &["centralesthermiquesautoproduction"],
    )
    .of("out")
    .maybe(),
    row(
        "out-refineries",
        "Raffineries / Refineries, output",
        &["raffineries"],
    )
    .of("out")
    .maybe(),
    row(
        "out-charcoal",
        "Production de charbon de bois / Charcoal making, output",
        &["productiondecharbondebois"],
    )
    .of("out")
    .maybe(),
    row(
        "moved",
        "Echanges, transferts, restitutions / Exchanges, transfers, returns",
        &["echangestransferrestitutions"],
    )
    .maybe(),
    row(
        "between",
        "Echanges entre produits / Exchanges between products",
        &["echangesentreproduits"],
    )
    .of("moved")
    .maybe(),
    row(
        "recycled",
        "Produits recyclés / Products recycled",
        &["produitsrecycles"],
    )
    .of("moved")
    .maybe(),
    row(
        "transferred",
        "Produits transférés / Products transferred",
        &["produitstransferes"],
    )
    .of("moved")
    .maybe(),
    row(
        "returned",
        "Restitutions de la pétrochimie / Returns from petrochemicals",
        &["restitutionsdelapetrochimie"],
    )
    .of("moved")
    .maybe(),
    row(
        "branch",
        "Consommation de la branche Energie / Used by the energy industry itself",
        &["consommationdelabrancheenergie"],
    )
    .maybe(),
    row("losses", "Pertes / Losses", &["pertes"]).maybe(),
    row(
        "available",
        "Disponible pour consommation finale / Available for final use",
        &["disponiblepourconsomfinale"],
    ),
    row(
        "raw",
        "Consommation finale non énergétique / Final use as a raw material",
        &["consommationfinalenonenergetique"],
    )
    .maybe(),
    row(
        "raw-chemicals",
        "Chimie / Chemical industry, as a raw material",
        &["chimie"],
    )
    .of("raw")
    .maybe(),
    row(
        "raw-other",
        "Autres / Others, as a raw material",
        &["autres"],
    )
    .of("raw")
    .maybe(),
    row(
        "final",
        "Consommation finale énergétique / Final energy use",
        &["consommationfinaleenergetique"],
    ),
    row("industry", "Industrie / Industry", &["industrie"]).of("final"),
    row(
        "steel",
        "Fabrications métalliques, sidérurgie comprise / Metal products and steel",
        &[
            "fabricationsmetalliquesycomprissiderurgie",
            "metalliqueycomprissiderurgie",
            "siderurgie",
        ],
    )
    .of("industry")
    .maybe(),
    row(
        "metals",
        "Métaux non ferreux / Non-ferrous metals",
        &["metauxnonferreux"],
    )
    .of("industry")
    .maybe(),
    row("chemicals", "Chimie / Chemicals", &["chimie"])
        .of("industry")
        .maybe(),
    row(
        "minerals",
        "Produits minéraux non métalliques / Non-metallic mineral products",
        &["produitsminerauxnonmetalliques"],
    )
    .of("industry")
    .maybe(),
    row("mining", "Extraction / Mining", &["extraction"])
        .of("industry")
        .maybe(),
    row(
        "food",
        "Alimentation, boisson, tabac / Food, drink and tobacco",
        &["alimentationboissontabac"],
    )
    .of("industry")
    .maybe(),
    row(
        "textiles",
        "Textiles, cuir, habillement / Textiles, leather and clothing",
        &["textilescuirhabillement"],
    )
    .of("industry")
    .maybe(),
    row(
        "paper",
        "Papier et imprimerie / Paper and printing",
        &["papieretimprimerie"],
    )
    .of("industry")
    .maybe(),
    row(
        "machines",
        "Fabrications mécaniques et électriques / Machines and electrical goods",
        &[
            "fabricationsmecaniquesetelectriques",
            "fabricationsmecaniquesetelectrique",
        ],
    )
    .of("industry")
    .maybe(),
    row(
        "other-industry",
        "Autres industries / Other industries",
        &["autresindustries"],
    )
    .of("industry")
    .maybe(),
    row("transport", "Transport / Transport", &["transport"]).of("final"),
    row("rail", "Ferroviaire / Rail", &["ferorviaires"])
        .of("transport")
        .maybe(),
    row("road", "Routes / Road", &["routes"])
        .of("transport")
        .maybe(),
    row("air", "Aériens / Air", &["aeriens"])
        .of("transport")
        .maybe(),
    row("pipeline", "Pipeline / Pipelines", &["pipeline"])
        .of("transport")
        .maybe(),
    row(
        "buildings",
        "Foyers domestiques, commerce, administration, etc. / Homes, commerce, public offices, farms",
        &[
            "foyersdomestiquescommerceadmetc",
            "foyersdomestiquescommerceadm",
        ],
    )
    .of("final"),
    row("homes", "Foyers domestiques / Homes", &["foyersdomestiques"])
        .of("buildings")
        .maybe(),
    row(
        "shops",
        "Commerce, administration, hôtels, etc. / Commerce, public offices, hotels",
        &["commerceadmhotelsetc"],
    )
    .of("buildings")
    .maybe(),
    row(
        "farming",
        "Agriculture et pêche / Farming and fishing",
        &["agricultureetpeche", "agriculture"],
    )
    .of("buildings")
    .maybe(),
    row(
        "difference",
        "Ecart statistique / Statistical difference",
        &["ecartstatistique"],
    ),
];

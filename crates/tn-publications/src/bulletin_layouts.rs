//! What each table of the monthly bulletin looks like: its heading, its rows and its sums (#577).
//!
//! Two forms are pinned, the one used since the bulletin of December 2021 and the one before it.
//! Where the rows did not change there is one. The words were read on 35 bulletins, from early
//! 2018 to December 2025. A row that is not here is named in the answer and not served.
//!
//! `marks` are the words that name a row on the page, without accents or capitals. Labels are the
//! ministry's own in French, spelled out, with their English meaning.

/// A table of the bulletin.
#[derive(Debug)]
pub(crate) struct Table {
    /// What a caller passes as `table`.
    pub id: &'static str,
    /// The heading, for a refusal and for the list.
    pub title: &'static str,
    /// What it is, in English.
    pub title_en: &'static str,
    /// French, Arabic and English words a question may use, beside those of the titles.
    pub words: &'static str,
    pub unit: &'static str,
    /// The forms it has had, the present one first.
    pub layouts: &'static [Layout],
}

/// One form of a table.
#[derive(Debug)]
pub(crate) struct Layout {
    /// Words that stand over the table. Empty when the page has no heading.
    pub heading: &'static str,
    /// The rows, from the top.
    pub rows: &'static [Row],
    /// Each total with its parts, by key.
    pub sums: &'static [(&'static str, &'static [&'static str])],
    /// Words that begin what stands under the table.
    pub ends: &'static [&'static str],
}

/// One row.
#[derive(Debug)]
pub(crate) struct Row {
    pub key: &'static str,
    pub label: &'static str,
    pub marks: &'static [&'static str],
    /// Words that tell another row with the same marks.
    pub unless: &'static [&'static str],
    pub unit: Unit,
    pub of: Of,
    /// Whether a page without it is another table.
    pub required: bool,
}

/// What a row belongs to.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Of {
    Nothing,
    /// It is a part of this row.
    Row(&'static str),
    /// It is `part` in percent of `whole`.
    Share {
        part: &'static str,
        whole: &'static str,
    },
}

/// The unit of a row.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Unit {
    /// The table's.
    Table,
    PercentOfGdp,
    PercentOfDebt,
}

impl Unit {
    pub(crate) const fn is_share(self) -> bool {
        !matches!(self, Self::Table)
    }

    pub(crate) const fn name(self) -> Option<&'static str> {
        match self {
            Self::Table => None,
            Self::PercentOfGdp => Some("% of GDP"),
            Self::PercentOfDebt => Some("% of the outstanding debt"),
        }
    }
}

/// The words that open the bulletin's second part, where the same tables come again in the form
/// of the International Monetary Fund.
pub(crate) const IMF_PRESENTATION: &str = "selon les normes internationales";

const MILLIONS: &str = "million TND";

/// A row every page has.
const fn row(key: &'static str, label: &'static str, marks: &'static [&'static str]) -> Row {
    Row {
        key,
        label,
        marks,
        unless: &[],
        unit: Unit::Table,
        of: Of::Nothing,
        required: true,
    }
}

impl Row {
    const fn of(mut self, key: &'static str) -> Self {
        self.of = Of::Row(key);
        self
    }

    /// A row that some pages leave empty or do not have.
    const fn maybe(mut self) -> Self {
        self.required = false;
        self
    }

    const fn unless(mut self, words: &'static [&'static str]) -> Self {
        self.unless = words;
        self
    }

    /// A share of GDP. The page does not give the GDP, so it is not checked.
    const fn of_gdp(mut self) -> Self {
        self.unit = Unit::PercentOfGdp;
        self.required = false;
        self
    }

    const fn share(mut self, part: &'static str, whole: &'static str) -> Self {
        self.unit = Unit::PercentOfDebt;
        self.of = Of::Share { part, whole };
        self.required = false;
        self
    }
}

const TAX_BURDEN: &[&str] = &["pression fiscale"];

/// The tables, in the bulletin's order.
pub(crate) const TABLES: &[Table] = &[
    Table {
        id: "balance",
        title: "Equilibre du Budget de l'Etat",
        title_en: "Budget balance and its financing",
        words: "deficit surplus revenue expenditure financing treasury gdp overview summary \
                déficit solde budgétaire financement ressources charges pib عجز الميزانية رصيد \
                التمويل موارد نفقات توازن",
        unit: MILLIONS,
        layouts: &[
            Layout {
                heading: "equilibre du budget",
                rows: BALANCE,
                sums: &[
                    ("revenue", &["tax", "non-tax", "grants"]),
                    (
                        "expenditure",
                        &[
                            "wages",
                            "running",
                            "interventions",
                            "investment",
                            "financial",
                            "interest",
                            "unallocated",
                        ],
                    ),
                    ("interest", &["interest-domestic", "interest-foreign"]),
                    ("resources", &["borrowing", "other-resources"]),
                    ("borrowing", &["borrowing-domestic", "borrowing-foreign"]),
                    ("uses", &["principal", "deficit", "advances"]),
                    ("principal", &["principal-domestic", "principal-foreign"]),
                ],
                ends: &[],
            },
            Layout {
                // The bulletins of September 2019 to 2020 print no heading over it.
                heading: "",
                rows: BALANCE_BEFORE_2021,
                sums: &[
                    ("total-resources", &["revenue", "borrowing-and-treasury"]),
                    ("revenue", &["tax", "non-tax"]),
                    ("borrowing-and-treasury", &["borrowing", "treasury"]),
                    ("expenditure", &["without-principal", "principal"]),
                    (
                        "without-principal",
                        &["management", "interest", "capital", "lending"],
                    ),
                    ("interest", &["interest-domestic", "interest-foreign"]),
                    (
                        "financing",
                        &[
                            "confiscated",
                            "privatisation-and-grants",
                            "financing-domestic",
                            "financing-foreign",
                        ],
                    ),
                ],
                ends: &[],
            },
        ],
    },
    Table {
        id: "tax-revenue",
        title: "Recettes Fiscales",
        title_en: "Tax revenue by tax",
        words: "taxes income corporate wages customs duties vat excise impôts directs \
                indirects revenu salaires sociétés douanes tva consommation المداخيل الجبائية \
                الأداءات الضرائب القيمة المضافة المعاليم الديوانية",
        unit: MILLIONS,
        layouts: &[Layout {
            heading: "recettes fiscales",
            rows: TAX,
            sums: &[
                ("direct", &["income", "companies"]),
                ("income", &["wages", "other-income"]),
                ("companies", &["oil", "other-companies"]),
                ("indirect", &["customs", "vat", "excise", "other-indirect"]),
                ("total", &["direct", "indirect"]),
                ("total", &["collected-inside", "collected-at-customs"]),
            ],
            ends: &["evolution mensuelle", "monthly evolution"],
        }],
    },
    Table {
        id: "non-tax-revenue",
        title: "Recettes Non Fiscales",
        title_en: "Non-tax revenue",
        words: "non tax oil gas pipeline dividends state companies grants privatisation \
                confiscated carburants redevance gazoduc participations dons confisqués \
                المداخيل غير الجبائية النفط الغاز المساهمات الهبات",
        unit: MILLIONS,
        layouts: &[
            Layout {
                heading: "recettes non fiscales",
                rows: NON_TAX,
                sums: &[(
                    "total",
                    &["oil", "gas", "holdings", "privatisation", "other"],
                )],
                ends: &["evolution mensuelle", "monthly evolution"],
            },
            Layout {
                heading: "recettes non fiscales",
                rows: NON_TAX_BEFORE_2021,
                sums: &[(
                    "total",
                    &[
                        "oil",
                        "gas",
                        "holdings",
                        "grants",
                        "privatisation",
                        "loans-repaid",
                        "other",
                    ],
                )],
                ends: &["evolution mensuelle", "monthly distribution"],
            },
        ],
    },
    Table {
        id: "expenditure",
        title: "Dépenses du Budget de l'Etat",
        title_en: "State expenditure",
        words: "spending wages salaries wage bill investment subsidies fuel food transport \
                compensation rémunération salaires gestion interventions investissement \
                subventions carburants نفقات الأجور التدخلات الاستثمار الدعم المحروقات المواد \
                الأساسية",
        unit: MILLIONS,
        layouts: &[
            Layout {
                heading: "depenses",
                rows: EXPENDITURE,
                sums: &[
                    (
                        "charges",
                        &[
                            "wages",
                            "running",
                            "interventions",
                            "investment",
                            "financial",
                            "interest",
                            "unallocated",
                        ],
                    ),
                    ("lending", &["on-lending", "advances"]),
                    ("total", &["charges", "lending"]),
                    ("subsidies", &["food", "fuel", "transport"]),
                ],
                ends: &["structure des depenses", "les depenses du budget"],
            },
            Layout {
                heading: "depenses",
                rows: EXPENDITURE_BEFORE_2021,
                sums: &[
                    (
                        "management",
                        &["wages", "goods", "transfers", "unallocated"],
                    ),
                    (
                        "capital",
                        &[
                            "direct-investment",
                            "public-financing",
                            "foreign-loans",
                            "treasury-funds",
                            "capital-unallocated",
                        ],
                    ),
                    ("lending", &["on-lending", "advances"]),
                    ("total", &["management", "capital", "lending"]),
                    ("subsidies", &["food", "fuel", "transport"]),
                ],
                ends: &["classification economique"],
            },
        ],
    },
    Table {
        id: "treasury-operations",
        title: "Opérations de trésorerie",
        title_en: "Treasury operations",
        words: "treasury deposits net financing trésorerie dépôts financement net \
                amortissement عمليات الخزينة الإيداعات التمويل الصافي",
        unit: MILLIONS,
        layouts: &[Layout {
            heading: "operations de tresorerie",
            rows: TREASURY,
            sums: &[
                ("foreign-drawings", &["foreign", "foreign-repaid"]),
                ("domestic", &["long", "bills", "deposits"]),
                ("long-borrowed", &["long", "long-repaid"]),
                ("bills-borrowed", &["bills", "bills-repaid"]),
                ("deposits", &["other-resources", "loans-repaid"]),
                ("total", &["foreign", "domestic"]),
            ],
            ends: &[],
        }],
    },
    Table {
        id: "borrowing",
        title: "Ressources d'emprunt",
        title_en: "State borrowing by lender",
        words: "loans borrow lenders world bank imf afreximbank african development bank \
                treasury bills bonds national loan emprunts prêteurs fmi bird bad bons trésor \
                emprunt national القروض الاقتراض المقرضون صندوق النقد البنك العالمي رقاع \
                الخزينة",
        unit: MILLIONS,
        layouts: &[Layout {
            heading: "ressources d'emprunt",
            rows: BORROWING,
            sums: &[
                (
                    "domestic",
                    &["bills-52", "bta", "zero", "national", "other"],
                ),
                ("foreign", &["budget-draws", "projects", "on-lending"]),
                ("budget-draws", &["support", "market"]),
                ("total", &["domestic", "foreign"]),
                ("bills-borrowed", &["bills", "bills-repaid"]),
            ],
            ends: &[],
        }],
    },
    Table {
        id: "public-debt",
        title: "Dette publique",
        title_en: "Public debt service and outstanding debt",
        words: "debt repayment principal interest outstanding stock service dette \
                remboursement intérêts encours خدمة الدين العمومي أصل الدين الفوائد حجم الدين",
        unit: MILLIONS,
        layouts: &[Layout {
            heading: "dette publique",
            rows: DEBT,
            sums: &[
                ("service", &["service-domestic", "service-foreign"]),
                ("service", &["principal", "interest"]),
                (
                    "service-domestic",
                    &["principal-domestic", "interest-domestic"],
                ),
                (
                    "service-foreign",
                    &["principal-foreign", "interest-foreign"],
                ),
                ("principal", &["principal-domestic", "principal-foreign"]),
                ("interest", &["interest-domestic", "interest-foreign"]),
                ("outstanding", &["domestic", "foreign"]),
            ],
            ends: &[
                "encours de la dette exterieure",
                "par devises",
                "outstanding by",
            ],
        }],
    },
];

const BALANCE: &[Row] = &[
    row(
        "revenue",
        "Ressources budgétaires / Budget revenue",
        &["les ressources budgetaires"],
    ),
    row(
        "tax",
        "Recettes fiscales / Tax revenue",
        &["recettes fiscales"],
    )
    .of("revenue"),
    row("burden", "Pression fiscale / Tax burden", TAX_BURDEN).of_gdp(),
    row(
        "non-tax",
        "Recettes non fiscales / Non-tax revenue",
        &["recettes non fiscales"],
    )
    .of("revenue"),
    row("grants", "Dons / Grants", &["dons"]).of("revenue"),
    row(
        "expenditure",
        "Charges budgétaires / Budget expenditure",
        &["les charges budgetaires"],
    ),
    row(
        "wages",
        "Dépenses de rémunération / Wages",
        &["remuneration"],
    )
    .of("expenditure"),
    row(
        "running",
        "Dépenses de gestion / Goods and services",
        &["depenses de gestion"],
    )
    .of("expenditure"),
    row(
        "interventions",
        "Dépenses d'interventions / Transfers",
        &["d'intervention"],
    )
    .of("expenditure"),
    row(
        "investment",
        "Dépenses d'investissement / Investment",
        &["d'investissement"],
    )
    .of("expenditure"),
    row(
        "financial",
        "Dépenses des opérations financières / Capital transfers",
        &["operations financieres"],
    )
    .of("expenditure"),
    row(
        "interest",
        "Charges de financement (intérêts de la dette) / Interest on the debt",
        &["charges de financement"],
    )
    .of("expenditure"),
    row(
        "interest-domestic",
        "Intérêts, dette intérieure / Interest, domestic debt",
        &["dette interieure"],
    )
    .of("interest"),
    row(
        "interest-foreign",
        "Intérêts, dette extérieure / Interest, foreign debt",
        &["dette exterieure"],
    )
    .of("interest"),
    row(
        "unallocated",
        "Dépenses non réparties / Unallocated credits",
        &["non reparties"],
    )
    .of("expenditure")
    .maybe(),
    row(
        "balance",
        "Solde budgétaire, hors privatisation, dons et revenus confisqués / Budget balance, \
         without privatisation, grants and confiscated assets",
        &["solde budgetaire"],
    ),
    row("balance-gdp", "Solde budgétaire / Budget balance", &["pib"]).of_gdp(),
    row(
        "resources",
        "Ressources de trésorerie / Treasury resources",
        &["les ressources de tresorerie"],
    ),
    row(
        "borrowing",
        "Ressources d'emprunts / Borrowing",
        &["ressources d'emprunt"],
    )
    .of("resources"),
    row(
        "borrowing-domestic",
        "Emprunts intérieurs / Domestic borrowing",
        &["emprunts interieurs"],
    )
    .of("borrowing"),
    row(
        "borrowing-foreign",
        "Emprunts extérieurs / Foreign borrowing",
        &["emprunts exterieurs"],
    )
    .of("borrowing"),
    row(
        "other-resources",
        "Autres ressources de trésorerie / Other treasury resources",
        &["autres ressources de tresorerie"],
    )
    .of("resources"),
    row(
        "uses",
        "Charges de trésorerie / Treasury expenses",
        &["les charges de tresorerie"],
    ),
    row(
        "principal",
        "Remboursement du principal / Debt principal repaid",
        &["remboursement du principal"],
    )
    .of("uses"),
    row(
        "principal-domestic",
        "Principal, dette intérieure / Principal, domestic debt",
        &["dette interieure"],
    )
    .of("principal"),
    row(
        "principal-foreign",
        "Principal, dette extérieure / Principal, foreign debt",
        &["dette exterieure"],
    )
    .of("principal"),
    row(
        "deficit",
        "Financement du déficit, y compris dons et revenus confisqués / Financing of the deficit, \
         with grants and confiscated assets",
        &["financement du deficit"],
    )
    .of("uses"),
    row(
        "advances",
        "Prêts et avances nets du trésor / Net treasury lending",
        &["avances nets du tresor"],
    )
    .of("uses"),
    row(
        "debt-gdp",
        "Encours de la dette publique / Outstanding public debt",
        &["encours de la dette publique"],
    )
    .of_gdp(),
];

const BALANCE_BEFORE_2021: &[Row] = &[
    row(
        "total-resources",
        "Total recettes / Total resources",
        &["total recettes"],
    )
    .unless(&["propres"])
    .maybe(),
    row(
        "revenue",
        "Total recettes propres / Own revenue",
        &["recettes propres"],
    ),
    row(
        "tax",
        "Recettes fiscales / Tax revenue",
        &["recettes fiscales"],
    )
    .of("revenue"),
    row("burden", "Pression fiscale / Tax burden", TAX_BURDEN).of_gdp(),
    row(
        "non-tax",
        "Recettes non fiscales / Non-tax revenue",
        &["recettes non fiscales"],
    )
    .of("revenue"),
    row(
        "borrowing-and-treasury",
        "Ressources d'emprunt et trésorerie / Borrowing and treasury deposits",
        &["d'emprunt et tresorerie"],
    ),
    row(
        "borrowing",
        "Ressources d'emprunts / Borrowing",
        &["ressources d'emprunts"],
    )
    .of("borrowing-and-treasury"),
    row(
        "treasury",
        "Ressources de trésorerie / Treasury deposits",
        &["ressources de tresorerie"],
    )
    .of("borrowing-and-treasury"),
    row(
        "expenditure",
        "Total dépenses / Total expenditure",
        &["total depenses"],
    ),
    row(
        "without-principal",
        "Dépenses hors principal / Expenditure without debt principal",
        &["hors principal"],
    )
    .of("expenditure"),
    row(
        "management",
        "Dépenses de gestion / Running expenditure",
        &["depenses de gestion"],
    )
    .of("without-principal"),
    row(
        "interest",
        "Intérêts de la dette / Interest on the debt",
        &["interets de la dette"],
    )
    .of("without-principal"),
    row(
        "interest-domestic",
        "Intérêts, dette intérieure / Interest, domestic debt",
        &["dette interieure"],
    )
    .of("interest"),
    row(
        "interest-foreign",
        "Intérêts, dette extérieure / Interest, foreign debt",
        &["dette exterieure"],
    )
    .of("interest"),
    row(
        "capital",
        "Dépenses en capital / Capital expenditure",
        &["depenses en capital"],
    )
    .of("without-principal"),
    row("lending", "Prêts / Lending", &["lending"]).of("without-principal"),
    row(
        "principal",
        "Remboursement du principal / Debt principal repaid",
        &["remboursement du principal"],
    )
    .of("expenditure"),
    row(
        "balance",
        "Solde budgétaire, hors privatisation, dons et revenus confisqués / Budget balance, \
         without privatisation, grants and confiscated assets",
        &["solde budgetaire"],
    ),
    row(
        "balance-gdp",
        "Solde budgétaire / Budget balance",
        &["du pib"],
    )
    .of_gdp(),
    row(
        "financing",
        "Financement / Financing",
        &["financing / financement"],
    ),
    row(
        "confiscated",
        "Revenus confisqués / Confiscated assets",
        &["revenus confisques"],
    )
    .of("financing"),
    row(
        "privatisation-and-grants",
        "Privatisation et dons / Privatisation and grants",
        &["privatisation"],
    )
    .of("financing"),
    row(
        "financing-domestic",
        "Financement intérieur net / Net domestic financing",
        &["financement interieur"],
    )
    .of("financing"),
    row(
        "financing-foreign",
        "Financement extérieur net / Net foreign financing",
        &["financement exterieur"],
    )
    .of("financing"),
    row(
        "debt-gdp",
        "Encours de la dette publique / Outstanding public debt",
        &["encours de la dette publique"],
    )
    .of_gdp(),
];

const TAX: &[Row] = &[
    row(
        "direct",
        "Impôts directs / Direct taxes",
        &["impots directs"],
    )
    .of("total"),
    row(
        "income",
        "Impôts sur le revenu / Income tax",
        &["impots sur le revenu"],
    )
    .of("direct"),
    row(
        "wages",
        "Rémunérations et salaires / Income tax on wages",
        &["remunerations et salaires"],
    )
    .of("income"),
    row(
        "other-income",
        "Autres recettes / Income tax on other income",
        &["other revenues"],
    )
    .of("income"),
    row(
        "companies",
        "Impôts sur les sociétés / Corporate income tax",
        &["impots sur les societes"],
    )
    .of("direct"),
    row(
        "oil",
        "Sociétés pétrolières / Oil companies",
        &["societes petrolieres"],
    )
    .of("companies"),
    row(
        "other-companies",
        "Sociétés non pétrolières / Other companies",
        &["societes non petrolieres"],
    )
    .of("companies"),
    row(
        "indirect",
        "Impôts indirects / Indirect taxes",
        &["impots indirects"],
    )
    .unless(&["autres"])
    .of("total"),
    row(
        "customs",
        "Droits de douanes / Customs duties",
        &["droits de douane"],
    )
    .of("indirect"),
    row("vat", "TVA / Value-added tax", &["tva"]).of("indirect"),
    row(
        "excise",
        "Droits de consommation / Excise duties",
        &["droits de consommation"],
    )
    .of("indirect"),
    row(
        "other-indirect",
        "Autres impôts indirects / Other indirect taxes",
        &["autres impots indirects"],
    )
    .of("indirect"),
    row("total", "Total / Total tax revenue", &["total"]),
    row(
        "collected-inside",
        "Régime intérieur / Collected inside the country",
        &["regime interieur"],
    )
    .of("total"),
    row(
        "collected-at-customs",
        "Régime douanier / Collected at customs",
        &["regime douanier"],
    )
    .of("total"),
    row("burden", "Pression fiscale / Tax burden", TAX_BURDEN)
        .unless(&["sans petrole"])
        .of_gdp(),
    row(
        "burden-without-oil",
        "Pression fiscale sans pétrole / Tax burden without oil",
        &["sans petrole"],
    )
    .of_gdp(),
];

const OIL: &[&str] = &["commercialisation des carburants"];

const NON_TAX: &[Row] = &[
    row(
        "oil",
        "Revenus de commercialisation des carburants / Oil revenue",
        OIL,
    )
    .of("total")
    .maybe(),
    row(
        "gas",
        "Redevance gazoduc / Gas pipeline fee",
        &["redevance gazoduc"],
    )
    .of("total"),
    row(
        "holdings",
        "Revenus des participations / Income from state holdings",
        &["revenus des participations"],
    )
    .of("total"),
    row(
        "privatisation",
        "Revenu de la privatisation / Privatisation",
        &["revenu de la privatisation"],
    )
    .of("total")
    .maybe(),
    row(
        "other",
        "Autres recettes non fiscales / Other non-tax revenue",
        &["autres recettes non fiscales"],
    )
    .of("total"),
    row(
        "confiscated",
        "Dont revenus confisqués / Of which confiscated assets",
        &["revenus confisques"],
    )
    .of("other")
    .maybe(),
    row("total", "Total / Total non-tax revenue", &["total"]),
    row(
        "grants",
        "Pour mémoire : dons / For memory: grants",
        &["dons"],
    )
    .maybe(),
    row(
        "loans-repaid",
        "Pour mémoire : recouvrement du principal des prêts / For memory: loan principal repaid to \
         the state",
        &["recouvrement principal"],
    )
    .maybe(),
];

const NON_TAX_BEFORE_2021: &[Row] = &[
    row(
        "oil",
        "Revenus de commercialisation des carburants / Oil revenue",
        OIL,
    )
    .of("total"),
    row(
        "gas",
        "Redevance gazoduc / Gas pipeline fee",
        &["redevance gazoduc"],
    )
    .of("total"),
    row(
        "holdings",
        "Revenus des participations / Income from state holdings",
        &["revenus des participations"],
    )
    .of("total"),
    row(
        "grants",
        "Dons extérieurs / Foreign grants",
        &["dons exterieurs"],
    )
    .of("total"),
    row(
        "privatisation",
        "Revenu de la privatisation / Privatisation",
        &["revenu de la privatisation"],
    )
    .of("total")
    .maybe(),
    row(
        "loans-repaid",
        "Recouvrement du principal des prêts / Loan principal repaid to the state",
        &["recouvrement principal"],
    )
    .of("total"),
    row(
        "other",
        "Autres recettes non fiscales / Other non-tax revenue",
        &["autres recettes non fiscales"],
    )
    .of("total"),
    row(
        "confiscated",
        "Dont revenus confisqués / Of which confiscated assets",
        &["revenus confisques"],
    )
    .of("other")
    .maybe(),
    row(
        "confiscated-cash",
        "Liquidité confisquée / Confiscated cash",
        &["liquidite confisquee"],
    )
    .of("other")
    .maybe(),
    row("4g", "Concession 4G / 4G licence", &["4g concession"])
        .of("other")
        .maybe(),
    row("total", "Total / Total non-tax revenue", &["total"]),
];

/// The three lines under the subsidies, in parentheses on the page.
const FOOD: Row = row(
    "food",
    "Produits de base / Subsidies: basic goods",
    &["produits de base"],
)
.of("subsidies")
.maybe();
const FUEL: Row = row("fuel", "Carburants / Subsidies: fuel", &["carburants"])
    .of("subsidies")
    .maybe();
const TRANSPORT: Row = row(
    "transport",
    "Transport / Subsidies: transport",
    &["transport"],
)
.of("subsidies")
.maybe();

const EXPENDITURE: &[Row] = &[
    row(
        "charges",
        "Charges budgétaires / Budget expenditure",
        &["les charges budgetaires"],
    )
    .of("total"),
    row("wages", "Rémunération / Wages", &["remuneration"]).of("charges"),
    row(
        "running",
        "Dépenses de gestion / Goods and services",
        &["depenses de gestion"],
    )
    .of("charges"),
    row(
        "interventions",
        "Dépenses d'interventions / Transfers",
        &["d'intervention"],
    )
    .of("charges"),
    row(
        "investment",
        "Dépenses d'investissement / Investment",
        &["d'investissement"],
    )
    .of("charges"),
    row(
        "financial",
        "Dépenses des opérations financières / Capital transfers",
        &["operations financieres"],
    )
    .of("charges"),
    row(
        "interest",
        "Charges de financement (intérêts de la dette) / Interest on the debt",
        &["charges de financement"],
    )
    .of("charges"),
    row(
        "unallocated",
        "Dépenses non réparties / Unallocated credits",
        &["non reparties"],
    )
    .of("charges")
    .maybe(),
    row("lending", "Prêts / Lending", &["lending"])
        .unless(&["net lending"])
        .of("total"),
    row(
        "on-lending",
        "Prêts extérieurs rétrocédés aux entreprises publiques / Foreign loans passed on to state \
         companies",
        &["retrocedes"],
    )
    .of("lending"),
    row(
        "advances",
        "Prêts et avances nets du trésor / Net treasury lending",
        &["avances nets du tresor"],
    )
    .of("lending")
    .maybe(),
    row("total", "Total / Total expenditure", &["total"]),
    row(
        "subsidies",
        "Dont compensation / Of which subsidies",
        &["dont compensation"],
    )
    .maybe(),
    FOOD,
    FUEL,
    TRANSPORT,
];

const EXPENDITURE_BEFORE_2021: &[Row] = &[
    row(
        "management",
        "Dépenses de gestion / Running expenditure",
        &["depenses de gestion"],
    )
    .of("total"),
    row("wages", "Rémunérations / Wages", &["remunerations"]).of("management"),
    row(
        "goods",
        "Biens et services / Goods and services",
        &["biens & services"],
    )
    .of("management"),
    row(
        "transfers",
        "Interventions et transferts / Transfers",
        &["interventions & transferts"],
    )
    .of("management"),
    row(
        "unallocated",
        "Gestion, dépenses non réparties / Running, unallocated credits",
        &["non reparties"],
    )
    .of("management")
    .maybe(),
    row(
        "capital",
        "Dépenses en capital / Capital expenditure",
        &["depenses en capital"],
    )
    .of("total"),
    row(
        "direct-investment",
        "Investissements directs / Direct investment",
        &["investissements directs"],
    )
    .of("capital"),
    row(
        "public-financing",
        "Financement public / Capital transfers",
        &["financement public"],
    )
    .of("capital"),
    row(
        "foreign-loans",
        "Emprunts extérieurs pour projets de l'Etat / Expenditure on foreign loans",
        &[
            "emprunts exterieurs pour projet",
            "expenditure on foreign loans",
        ],
    )
    .of("capital"),
    row(
        "treasury-funds",
        "Fonds du trésor / Treasury funds",
        &["fonds du tresor"],
    )
    .of("capital"),
    row(
        "capital-unallocated",
        "Capital, dépenses non réparties / Capital, unallocated credits",
        &["non reparties"],
    )
    .of("capital")
    .maybe(),
    row("lending", "Prêts / Lending", &["lending"])
        .unless(&["net lending"])
        .of("total"),
    row(
        "on-lending",
        "Prêts extérieurs rétrocédés aux entreprises publiques / Foreign loans passed on to state \
         companies",
        &["retrocedes"],
    )
    .of("lending"),
    row(
        "advances",
        "Prêts et avances nets du trésor / Net treasury lending",
        &["avances nets du tresor"],
    )
    .of("lending")
    .maybe(),
    row(
        "total",
        "Total / Total expenditure without debt service",
        &["total"],
    ),
    row(
        "subsidies",
        "Dont compensation / Of which subsidies",
        &["dont compensation"],
    )
    .maybe(),
    FOOD,
    FUEL,
    TRANSPORT,
];

const TREASURY: &[Row] = &[
    row(
        "foreign",
        "Financement extérieur net / Net foreign financing",
        &["financement exterieur net"],
    )
    .of("total"),
    row(
        "foreign-drawings",
        "Tirages extérieurs / Foreign drawings",
        &["tirages"],
    )
    .of("foreign"),
    row(
        "foreign-repaid",
        "Amortissement, dette extérieure / Foreign debt repaid",
        &["amortissement"],
    )
    .of("foreign"),
    row(
        "domestic",
        "Financement intérieur net / Net domestic financing",
        &["financement interieur net"],
    )
    .of("total"),
    row(
        "long",
        "Emprunts intérieurs nets de plus d'un an / Net domestic borrowing over one year",
        &["emprunts interieurs nets"],
    )
    .of("domestic"),
    row(
        "long-borrowed",
        "Souscription, plus d'un an / Borrowed, over one year",
        &["souscription"],
    )
    .of("long"),
    row(
        "long-repaid",
        "Amortissement, plus d'un an / Repaid, over one year",
        &["amortissement"],
    )
    .of("long"),
    row(
        "bills",
        "BTC de moins d'un an, nets / Net treasury bills under one year",
        &["btc"],
    )
    .of("domestic"),
    row(
        "bills-borrowed",
        "Souscription, BTC / Borrowed, treasury bills",
        &["souscription"],
    )
    .of("bills"),
    row(
        "bills-repaid",
        "Amortissement, BTC / Repaid, treasury bills",
        &["amortissement"],
    )
    .of("bills"),
    row(
        "deposits",
        "Dépôts au trésor / Treasury deposits",
        &["depots au tresor"],
    )
    .of("domestic"),
    row(
        "other-resources",
        "Autres ressources de trésorerie / Other net treasury resources",
        &["autres ressources de tresorerie"],
    )
    .of("deposits"),
    row(
        "loans-repaid",
        "Recouvrement du principal des prêts / Loan principal repaid to the state",
        &["recouvrement principal"],
    )
    .of("deposits"),
    row("total", "Total / Total net financing", &["total"]),
];

const fn lender(key: &'static str, label: &'static str, marks: &'static [&'static str]) -> Row {
    row(key, label, marks).of("support").maybe()
}

const BORROWING: &[Row] = &[
    row(
        "domestic",
        "Emprunts intérieurs / Domestic borrowing",
        &["emprunts interieurs"],
    )
    .unless(&["autres"])
    .of("total"),
    row(
        "bills-52",
        "Bons du trésor à 52 semaines / 52-week treasury bills",
        &["treasury bills ct"],
    )
    .of("domestic")
    .maybe(),
    row(
        "bta",
        "Bons du trésor assimilables (BTA) / Treasury bonds (BTA)",
        &["bta"],
    )
    .of("domestic"),
    row(
        "zero",
        "Bons du trésor zéro coupon / Zero-coupon bonds",
        &["zero coupon"],
    )
    .of("domestic")
    .maybe(),
    row(
        "national",
        "Emprunt national / National loan",
        &["emprunt national"],
    )
    .of("domestic")
    .maybe(),
    row(
        "other",
        "Autres emprunts intérieurs / Other domestic borrowing",
        &["autres emprunts interieurs"],
    )
    .of("domestic")
    .maybe(),
    row(
        "foreign",
        "Emprunts extérieurs / Foreign borrowing",
        &["emprunts exterieurs"],
    )
    .unless(&["affectes"])
    .of("total"),
    row(
        "budget-draws",
        "Tirages budgétisés / Drawings for the budget",
        &["tirages budgetises"],
    )
    .of("foreign"),
    row(
        "support",
        "Appui budgétaire / Budget support",
        &["appui budgetaire"],
    )
    .of("budget-draws")
    .maybe(),
    lender("bird", "BIRD / World Bank (IBRD)", &["bird"]),
    lender("bad", "BAD / African Development Bank", &["bad"]),
    lender("afd", "AFD / French Development Agency", &["afd"]),
    lender("imf", "FMI / International Monetary Fund", &["fmi"]),
    lender("amf", "FMA / Arab Monetary Fund", &["fma"]),
    lender("turkey", "Appui bilatéral, Turquie / Turkey", &["turquie"]),
    lender(
        "libya",
        "Appui bilatéral, Libye / Libya",
        &["lybie", "libye"],
    ),
    lender(
        "algeria",
        "Appui bilatéral, Algérie / Algeria",
        &["algerie"],
    ),
    lender(
        "eu",
        "Union européenne / European Union",
        &["union europeenne"],
    ),
    lender("kfw", "KFW / KfW, Germany", &["kfw"]),
    lender("jica", "JICA / JICA, Japan", &["jica"]),
    lender(
        "saudi",
        "Arabie saoudite / Saudi Arabia",
        &["arabie saoudite"],
    ),
    lender("italy", "Italie / Italy", &["italy", "italie"]),
    lender(
        "bilateral",
        "Coopération bilatérale / Bilateral cooperation",
        &["cooperation bilaterale"],
    ),
    lender("afreximbank", "Afreximbank", &["afreximbank"]),
    row(
        "market",
        "Marché financier / Financial markets",
        &["marche financier"],
    )
    .of("budget-draws")
    .maybe(),
    row("qatar", "Qatar", &["qatar"]).of("market").maybe(),
    row(
        "us",
        "Garantie américaine / United States guarantee",
        &["garantie americaine"],
    )
    .of("market")
    .maybe(),
    row(
        "jbic",
        "Garantie JBIC / JBIC guarantee, Japan",
        &["garantie jbic"],
    )
    .of("market")
    .maybe(),
    row(
        "market-other",
        "Autres, marché financier / Other, financial markets",
        &["autres"],
    )
    .of("market")
    .maybe(),
    // In early 2020 Italy stands under the financial markets.
    lender("italy-below", "Italie / Italy", &["italy"]),
    row(
        "projects",
        "Emprunts extérieurs affectés / Foreign loans tied to projects",
        &["emprunts exterieurs affectes", "affected foreign loans"],
    )
    .of("foreign"),
    row(
        "on-lending",
        "Prêts extérieurs rétrocédés aux entreprises publiques / Foreign loans passed on to state \
         companies",
        &["retrocedes"],
    )
    .of("foreign"),
    row(
        "cereals",
        "Dont Office des céréales / Of which the cereals board",
        &["office des cereales"],
    )
    .of("on-lending")
    .maybe(),
    row("sukuk", "Sukuk", &["sukuk"]).of("foreign").maybe(),
    row("total", "Total / Total borrowing", &["total"]),
    row(
        "bills",
        "Pour mémoire : BTC de moins d'un an, nets / For memory: net treasury bills under one year",
        &["btc"],
    )
    .maybe(),
    row(
        "bills-borrowed",
        "Souscription, BTC / Borrowed, treasury bills",
        &["souscription"],
    )
    .of("bills")
    .maybe(),
    row(
        "bills-repaid",
        "Amortissement, BTC / Repaid, treasury bills",
        &["amortissement"],
    )
    .of("bills")
    .maybe(),
];

const DEBT: &[Row] = &[
    row(
        "service",
        "Service de la dette publique / Public debt service",
        &["service de la dette"],
    ),
    row(
        "service-domestic",
        "Service, dette intérieure / Debt service, domestic",
        &["dette interieure"],
    )
    .of("service"),
    row(
        "service-foreign",
        "Service, dette extérieure / Debt service, foreign",
        &["dette exterieure"],
    )
    .of("service"),
    row(
        "principal",
        "Remboursement du principal / Principal repaid",
        &["remboursement du principal"],
    )
    .of("service"),
    row(
        "principal-domestic",
        "Principal, dette intérieure / Principal, domestic debt",
        &["dette interieure"],
    )
    .of("principal"),
    row(
        "principal-foreign",
        "Principal, dette extérieure / Principal, foreign debt",
        &["dette exterieure"],
    )
    .of("principal"),
    row("interest", "Intérêts / Interest", &["interets"]).of("service"),
    row(
        "interest-domestic",
        "Intérêts, dette intérieure / Interest, domestic debt",
        &["dette interieure"],
    )
    .of("interest"),
    row(
        "interest-foreign",
        "Intérêts, dette extérieure / Interest, foreign debt",
        &["dette exterieure"],
    )
    .of("interest"),
    row(
        "outstanding",
        "Encours de la dette publique / Outstanding public debt",
        &["outstanding public debt"],
    ),
    row(
        "outstanding-gdp",
        "Encours de la dette publique / Outstanding public debt",
        &["gdp"],
    )
    .of_gdp(),
    row(
        "domestic",
        "Encours, dette intérieure / Outstanding, domestic debt",
        &["dette interieure"],
    )
    .of("outstanding"),
    row(
        "domestic-share",
        "Part de la dette intérieure / Share of domestic debt",
        &["part"],
    )
    .share("domestic", "outstanding"),
    row(
        "foreign",
        "Encours, dette extérieure / Outstanding, foreign debt",
        &["dette exterieure"],
    )
    .of("outstanding"),
    row(
        "foreign-share",
        "Part de la dette extérieure / Share of foreign debt",
        &["part"],
    )
    .share("foreign", "outstanding"),
];

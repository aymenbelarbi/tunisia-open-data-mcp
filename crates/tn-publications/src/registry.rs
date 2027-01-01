//! The fixed list of publications, and the words that find one (#566).
//!
//! What stands here was read in the files, and `publications_server.rs` checks it against them.
//! A publication that must not be served for now gets its reason in `withheld`; the others are
//! not touched by it.

use std::collections::BTreeSet;

use tn_mcp_common::fold;

use super::bank::{self, BankTable, Day, Every, PAYMENTS, Rows};
use super::bulletin::{PAGES, read_bulletin};
use super::energy_balance::{BALANCE_PAGES, read_energy_balance};
use super::energy_report::{ENERGY_PAGES, read_energy_report};
use super::issues::Kind;
use super::layouts::Table;
use super::market_prices::{PRICES, read_market_prices};
use super::procurement::List;
use super::publisher::Publisher;
use super::rain_report::{RAIN_PAGES, read_rain_report};
use super::report_table::{Month, Tables};
use super::trade::{self, Records};
use tn_tabular::PlacedPages;

/// How a publication is found and read.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Source {
    /// One workbook that the publisher replaces. Its name holds this word from one year to the
    /// next, in lower case.
    Workbook(&'static str),
    /// A report a month or a year, whose pages hold tables.
    Reports(&'static Reports),
    /// Documents on such a list that are read as text, page by page.
    Texts(Kind),
    /// A table that the bank's site writes for the dates it is asked for.
    Bank(&'static BankTable),
    /// Notices, one by one, that the site searches itself.
    Notices(List),
    /// Files of one page, each a subject of its own, all about this year. They are read as text.
    Files(u16),
    /// Lines of foreign trade, found by product, country, direction and month.
    Trade(Records),
}

/// How the tables of a report are read.
#[derive(Debug)]
pub(crate) struct Reports {
    /// What an issue is.
    pub kind: Kind,
    /// The tables.
    pub tables: &'static [Table],
    /// The adapter that reads them.
    pub read: Reader,
    /// Whether a report says more than its tables, so that a search offers its text too.
    pub more_as_text: bool,
}

/// What a file is, and the adapter that finds its tables.
#[derive(Debug)]
pub(crate) enum Reader {
    /// A PDF, of which these pages can hold them.
    Pdf(
        std::ops::RangeInclusive<u32>,
        fn(&PlacedPages, Month) -> Tables,
    ),
    /// A PDF that is named by a day, and that the adapter holds against it.
    PdfOfDay(
        std::ops::RangeInclusive<u32>,
        fn(&PlacedPages, Month, u8) -> Tables,
    ),
    /// A web page.
    Html(fn(&str, Month) -> Tables),
}

const BULLETINS: Reports = Reports {
    kind: Kind::Bulletin,
    tables: super::bulletin_layouts::TABLES,
    read: Reader::Pdf(PAGES, read_bulletin),
    more_as_text: false,
};

const ENERGY_REPORTS: Reports = Reports {
    kind: Kind::EnergyReport,
    tables: super::energy_layouts::TABLES,
    read: Reader::Pdf(ENERGY_PAGES, read_energy_report),
    more_as_text: true,
};

const ENERGY_BALANCES: Reports = Reports {
    kind: Kind::EnergyBalance,
    tables: super::energy_layouts::BALANCES,
    read: Reader::Pdf(BALANCE_PAGES, read_energy_balance),
    more_as_text: true,
};

const MARKET_PRICES: Reports = Reports {
    kind: Kind::MarketPrices,
    tables: &[PRICES],
    read: Reader::Html(read_market_prices),
    more_as_text: false,
};

const DAILY_RAIN: Reports = Reports {
    kind: Kind::DailyRainfall,
    tables: super::rain_report::TABLES,
    read: Reader::PdfOfDay(RAIN_PAGES, read_rain_report),
    more_as_text: true,
};

/// The bank's tables, in the order of the list.
const fn table_of(
    code: &'static str,
    indicators: u16,
    every: Every,
    first: Day,
    rows: Rows,
) -> BankTable {
    BankTable {
        code,
        indicators,
        every,
        first,
        rows,
    }
}

static DAILY_RATES: BankTable =
    table_of("203130", 4, Every::Day, Day::new(2004, 1, 2), Rows::Named);
static MONTHLY_RATES: BankTable = table_of(
    "213010",
    30,
    Every::Month,
    Day::new(2000, 1, 31),
    Rows::Named,
);
static YEARLY_RATES: BankTable = table_of(
    "212010",
    30,
    Every::Year,
    Day::new(2000, 12, 31),
    Rows::Named,
);
static MONEY_MARKET: BankTable = table_of(
    "203105",
    12,
    Every::YearOfMonths,
    Day::new(1987, 12, 31),
    Rows::Months("Taux moyen du marché monétaire (TMM) (money market average rate)"),
);
static POLICY_RATE: BankTable = table_of(
    "203260",
    12,
    Every::YearOfMonths,
    Day::new(1987, 12, 31),
    Rows::Months("Taux d'intérêt directeur de la BCT (central bank policy rate)"),
);
static SAVINGS_RATE: BankTable = table_of(
    "203250",
    12,
    Every::YearOfMonths,
    Day::new(1987, 12, 31),
    Rows::Months("Taux de rémunération de l'épargne (TRE) (savings rate)"),
);
static OPERATIONS: BankTable =
    table_of("203080", 20, Every::Day, Day::new(2000, 1, 1), Rows::Named);
static EXTERNAL_PAYMENTS: BankTable = table_of(
    "237010",
    11,
    Every::MonthFromJanuary,
    Day::new(2018, 1, 31),
    Rows::Known(PAYMENTS),
);
static EXTERNAL_DEBT: BankTable = table_of(
    "130200",
    59,
    Every::Quarter,
    Day::new(2018, 3, 31),
    Rows::Known(bank::EXTERNAL_DEBT),
);

/// One series of one publisher.
#[derive(Debug)]
pub(crate) struct Publication {
    /// `publisher/series`: what a caller passes.
    pub id: &'static str,
    /// Who publishes it.
    pub publisher: Publisher,
    /// What it is, in English.
    pub title: &'static str,
    /// The publisher's own title, as it stands on the page.
    pub title_fr: &'static str,
    /// The rows, in English.
    pub holds: &'static str,
    /// The unit of its figures.
    pub unit: &'static str,
    /// The first year with a column.
    pub first_year: u16,
    /// The page that links the file, as a path of the publisher's site.
    pub page: &'static str,
    /// How it is found and read.
    pub source: Source,
    /// French, Arabic and English words a question may use, beside those of the titles.
    pub words: &'static str,
    /// What is wrong in the publisher's own figures, with the year it stands in.
    pub known_faults: &'static [(u16, &'static str)],
    /// What a reader must know about the whole of it.
    pub note: Option<&'static str>,
    /// Why it is not served for now.
    pub withheld: Option<&'static str>,
}

const RESOURCES: &str = "fr/les-indicateurs/ressources";
const SPENDING: &str = "fr/les-indicateurs/depenses";
/// The ministry's documents on resources and balances, ten a page.
const DOCUMENTS: &str = "fr/telechargement?field_secteur_et_domaines_target_id=75";
/// Its documents on the public debt.
const DEBT: &str = "fr/telechargement?field_secteur_et_domaines_target_id=76";
/// Its finance laws, with their drafts and annexes.
const LAWS: &str = "fr/telechargement?field_secteur_et_domaines_target_id=80";

/// The energy ministry's page of publications.
const ENERGY: &str = "fr/tc/publications/";

/// The observatory's list of the market's documents, a hundred a page.
const MARKET: &str = "Marche-de-gros-bir-el-kasaa/fr/62?limit=100";

/// Its list of rainfall reports, a hundred a page.
const RAIN: &str = "Pluviometrie-journaliere/fr/181?limit=100";

const PAYMENTS_NOTE: &str = "Flows run from January to the month; the reserves are those at the end of \
    it. Trade is counted as the statistics institute counts it, and the debt service includes the \
    interest on bonds sold abroad, as the bank notes under its table.";

const TENDERS_NOTE: &str = "The site is the national procurement portal and holds what buyers put on \
    it; its counts say nothing about all public purchases.";

const AWARDS_NOTE: &str = "Amounts stand on the page of each award, not in the list, so they cannot be \
    added up here. A person who won a contract is not named. The list holds what buyers put on the \
    portal; its counts say nothing about all public purchases.";

/// The first year of both databases in the harmonised system.
const PARTNERS_SINCE: u16 = 1988;

/// Said with every answer of the water observatory: its figures are counted from reports.
const ALERTS_NOTE: &str = "These figures count what citizens reported on the observatory's site. They are \
    not a measurement of the network: a cut that nobody reported is not in them, and a governorate with \
    many alerts can be one where more people know the site. Say so with any figure. The title names the \
    month; the first line of some posts names another. In 2022 the figures of February to May stand in a \
    picture, which is not read.";

const FILES_NOTE: &str = "Each file is a workbook or a leaflet on one subject. A page of text is a part of a \
    sheet: the number before each row is the row's own in the sheet, and the rows above the figures \
    stand on every page. Names of places are the institute's. Say which file and sheet a figure is from.";

const SURVEY_NOTE: &str = "The four workbooks are the survey's published tables. The raw answers of \
    households are archives (`.rar`): they are listed and not read. A page of text is a part of a \
    sheet: the number before each row is the row's own in the sheet.";

const TRADE_NOTE: &str = "One line of the institute's file is one product, one country, one direction and \
    one month. The file has no total, and none is made here: for totals of Tunisia's trade read \
    `bct/external-payments`. The institute can replace past months.";

const PARTNER_NOTE: &str = "This is the other country's record, not Tunisia's. The two differ for known \
    reasons: an import is usually valued with freight and insurance and an export without; goods \
    arrive later than they leave; goods sold on through a third country are recorded under another \
    partner; each customs service chooses the product's code. No difference is computed here.";

const DEBT_NOTE: &str = "This is the debt of the whole country, companies included, and not that of the \
    State alone: for that, read `general government` here or `finances/debt-service`. The bank \
    revises past quarters, so an older copy can differ. The table does not print its unit.";

/// Every publication this program reads.
pub(crate) const PUBLICATIONS: &[Publication] = &[
    Publication {
        id: "finances/public-finance-indicators",
        publisher: Publisher::Finances,
        title: "Budget deficit, tax burden and public debt",
        title_fr: "Synthèse des Résultats des Finances Publiques (Budget de l'Etat)",
        holds: "The budget deficit, the tax burden (`Pression Fiscale`) and the outstanding \
                public debt, with their share of GDP.",
        unit: "million TND, and fraction of GDP",
        first_year: 1986,
        page: "fr/les-indicateurs/synthese-des-resultats-des-finances-publiques-budget-de-letat",
        source: Source::Workbook("indicateurs"),
        words: "budget deficit surplus balance gdp ratio debt indicators \
                déficit budgétaire solde pression fiscale encours dette publique pib indicateurs \
                عجز الميزانية الضغط الجبائي الدين العمومي الناتج المحلي مؤشرات المالية العمومية",
        known_faults: &[(
            2014,
            "In the budget law of 2014 the ministry's deficit in dinars (cell AF8) and as a \
             share of GDP (AF10) do not agree: with the GDP that the debt in the same column \
             implies, the first would be 6.9% of GDP and not 5.7%.",
        )],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/tax-revenue",
        publisher: Publisher::Finances,
        title: "Tax revenue by tax",
        title_fr: "Recettes Fiscales",
        holds: "Direct taxes (wages, other income, oil companies, other companies), indirect \
                taxes (customs duties, VAT, consumption duties, others), the total, and its split \
                between domestic and customs collection.",
        unit: "million TND",
        first_year: 1986,
        page: RESOURCES,
        source: Source::Workbook("recettes_fiscales"),
        words: "tax taxes revenue receipts income corporate wages customs duties vat excise \
                recettes fiscales impôts directs indirects revenu salaires sociétés droits douanes \
                tva consommation \
                المداخيل الجبائية الأداءات الضرائب الأداء على القيمة المضافة الضريبة على الدخل \
                الشركات المعاليم الديوانية معلوم الاستهلاك",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/non-tax-revenue",
        publisher: Publisher::Finances,
        title: "Non-tax revenue",
        title_fr: "Recettes Non Fiscales (*)",
        holds: "Oil revenue, the gas pipeline fee, income from state holdings, foreign grants, \
                privatisation, repaid principal, confiscated assets and other non-tax revenue.",
        unit: "million TND",
        first_year: 1986,
        page: RESOURCES,
        source: Source::Workbook("recettes_non_fiscales"),
        words: "non tax revenue oil petroleum gas pipeline fee dividends state companies grants \
                privatisation privatization confiscated \
                recettes non fiscales revenus pétroliers redevance gazoduc participations dons \
                privatisation confisqués \
                المداخيل غير الجبائية النفط البترول أنبوب الغاز المساهمات الهبات التخصيص المصادرة",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/borrowing",
        publisher: Publisher::Finances,
        title: "State borrowing at home and abroad",
        title_fr: "Ressources d'emprunt",
        holds: "Domestic borrowing (Treasury bills and bonds, the national loan, others), foreign \
                borrowing (budget loans, loans tied to projects, loans passed on), and the total.",
        unit: "million TND",
        first_year: 1986,
        page: RESOURCES,
        source: Source::Workbook("emprunts"),
        words: "borrowing borrow loans treasury bills bonds national loan foreign domestic external \
                ressources emprunt emprunts intérieurs extérieurs bons de trésor assimilables \
                emprunt national tirages prêts \
                القروض الداخلية الخارجية الاقتراض رقاع الخزينة القرض الرقاعي الوطني",
        known_faults: &[
            (
                2014,
                "In the 2014 budget law and its amendment the ministry's `Emprunts Extérieurs` \
                 (cells AF22 and AG22) leaves out the line `Autres` below it (AF30 and AG30), \
                 which the total counts.",
            ),
            (
                2015,
                "In the 2015 budget law and its amendment the ministry's `Emprunts Extérieurs` \
                 (cells AI22 and AJ22) leaves out the line `Autres` below it (AI30 and AJ30), \
                 which the total counts.",
            ),
        ],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/expenditure",
        publisher: Publisher::Finances,
        title: "State expenditure by economic type",
        title_fr: "Répartition Economique des Dépenses",
        holds: "Operating expenditure (public wages, running costs of services, `Interventions \
                Publiques`), capital expenditure, loans and the total. No row is named after \
                subsidies.",
        unit: "million TND",
        first_year: 1986,
        page: SPENDING,
        source: Source::Workbook("depenses"),
        words: "expenditure spending expenses wages salaries wage bill payroll public sector \
                investment capital operating subsidies \
                dépenses fonctionnement rémunérations masse salariale salaires publiques \
                interventions équipement investissements développement subventions compensation \
                نفقات الدولة المصاريف الأجور كتلة الأجور التدخلات العمومية الاستثمار التنمية الدعم",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/debt-service",
        publisher: Publisher::Finances,
        title: "Public debt service and outstanding debt",
        title_fr: "Service de la Dette Publique",
        holds: "Debt service, split into principal and interest and into domestic and foreign \
                debt; the outstanding debt, its share of GDP and its domestic and foreign parts.",
        unit: "million TND",
        first_year: 1986,
        page: SPENDING,
        source: Source::Workbook("dette"),
        words: "debt service repayment repay principal interest outstanding stock domestic foreign \
                external service dette publique remboursement principal intérêts intérieure \
                extérieure encours structure \
                خدمة الدين العمومي تسديد أصل الدين الفوائد الدين الداخلي الخارجي",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/monthly-budget",
        publisher: Publisher::Finances,
        title: "State budget month by month",
        title_fr: "Résultats Provisoires de l'Exécution du Budget de l'Etat",
        holds: "Revenue, expenditure, borrowing and debt from January to the end of a month, \
                beside the same months of the year before, the budget law and full earlier years. \
                One bulletin a month, seven tables each.",
        unit: "million TND",
        first_year: 2018,
        page: DOCUMENTS,
        source: Source::Reports(&BULLETINS),
        words: "month monthly months provisional execution budget since january latest \
                mois mensuel mensuelle provisoires exécution bulletin \
                شهر شهري شهرية النتائج الوقتية تنفيذ ميزانية الدولة نشرية",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/finance-laws",
        publisher: Publisher::Finances,
        title: "Finance laws",
        title_fr: "Loi de finances",
        holds: "The text of the finance law of each year, which sets the budget and changes the \
                taxes, and of the laws that amend it during a year. Most are in Arabic. The \
                ministry's page also has drafts and annexes, which are not read here.",
        unit: "as the text states",
        first_year: 2001,
        page: LAWS,
        source: Source::Texts(Kind::FinanceLaw),
        words: "finance law act article articles tax measures exemption amending supplementary \
                loi finances article chapitre mesures fiscales exonération complémentaire \
                rectificative \
                قانون المالية فصل فصول أحكام إجراءات جبائية إعفاء تنقيح تعديلي تكميلي",
        known_faults: &[],
        note: Some(
            "The files of 15 laws cannot be read here (checked on 28 December 2026): those of \
             2001 to 2007, 2009 to 2011, 2014, 2016, 2017 and 2019, whose fonts name the wrong \
             letters or none, and 2013-amending, which is a scan. A person can read them at the \
             address that `list_publication_issues` gives.",
        ),
        withheld: None,
    },
    Publication {
        id: "finances/budget-reports",
        publisher: Publisher::Finances,
        title: "Half-yearly reports on the budget",
        title_fr: "Rapport semestriel de l'exécution du budget de l'Etat",
        holds: "The ministry's own account of how the budget went, twice a year: revenue, \
                expenditure and debt with the reasons it gives for the changes. In Arabic.",
        unit: "as the text states",
        first_year: 2015,
        page: DOCUMENTS,
        source: Source::Texts(Kind::HalfYearReport),
        words: "half yearly semester report reasons explanation comments execution \
                rapport semestriel semestre commentaires explication exécution \
                تقرير نصف سنوي سداسي سداسية تنفيذ الميزانية تفسير",
        known_faults: &[],
        note: Some(
            "Checked on 28 December 2026: the report of 2021-06 is a scan and cannot be read here. \
             In those from 2022-06 to 2024-12 the fonts name some letters wrongly or not at all, so \
             quote their words from the page itself.",
        ),
        withheld: None,
    },
    Publication {
        id: "finances/debt-brochures",
        publisher: Publisher::Finances,
        title: "Brochures on the State's debt",
        title_fr: "Brochure mensuelle de la dette de l'Etat",
        holds: "Outstanding debt by lender, currency, instrument and rate, and its service, at \
                the end of a month.",
        unit: "as the text states",
        first_year: 2012,
        page: DEBT,
        source: Source::Texts(Kind::DebtBrochure),
        words: "debt brochure lenders creditors currency currencies euro dollar yen instrument \
                rate maturity \
                dette brochure bailleurs créanciers devises instruments taux maturité échéance \
                الدين العمومي نشرية الدائنون المقرضون العملات",
        known_faults: &[],
        note: Some(
            "The ministry has put no brochure on its list since the one for December 2021 \
             (checked on 28 December 2026). For later years, read `finances/debt-service` and the \
             table `public-debt` of `finances/monthly-budget`.",
        ),
        withheld: None,
    },
    Publication {
        id: "energiemines/monthly-report",
        publisher: Publisher::Energy,
        title: "Energy balance, production, demand and trade month by month",
        title_fr: "Conjoncture énergétique",
        holds: "The energy observatory's report: the primary energy balance and the deficit, oil \
                and gas production by field, demand by product, electricity produced and sold, \
                energy trade in quantity and value, and the prices of Brent, fuels, gas and \
                electricity. In French, some 39 pages.",
        unit: "as each table states",
        first_year: 2017,
        page: ENERGY,
        source: Source::Reports(&ENERGY_REPORTS),
        words: "energy deficit oil crude petroleum gas production fields demand consumption \
                electricity power renewable solar wind imports exports brent fuel gasoline diesel \
                price independence monthly month \
                énergie énergétique déficit bilan pétrole brut gaz naturel redevance champs \
                demande consommation électricité renouvelables solaire éolien importations \
                exportations carburants essence gasoil gpl prix mensuel mois \
                الطاقة العجز الطاقي الميزان النفط الخام الغاز الطبيعي إنتاج الحقول الطلب استهلاك \
                الكهرباء الطاقات المتجددة واردات صادرات المحروقات البنزين أسعار",
        known_faults: &[],
        note: Some(
            "Figures run from January to the month of the report; they are not those of the month \
             alone. The deficit is printed twice: with the royalty in gas for the Algerian \
             pipeline counted as a national resource, and without it. `ktep-pci` is a thousand \
             tonnes of oil equivalent, natural gas counted by its lower heating value. Only the \
             tables in `tables` are read with `read_publication_table`; everything else is in the \
             text that `read_publication_text` returns, where a row is one line and an empty cell \
             leaves no trace, so check the column on the page. The \
             ministry's page has no report of 2018, four of 2017, one of 2019 and none of January \
             2020 (checked on 28 December 2026).",
        ),
        withheld: None,
    },
    Publication {
        id: "energiemines/annual-balance",
        publisher: Publisher::Energy,
        title: "National energy balance of a year",
        title_fr: "Bilan National de l'Energie",
        holds: "Where each form of energy comes from and who uses it, for one year: production, \
                trade, transformation and final use by sector, with a column for each form. For \
                some years also the ministry's report on the balance, as text.",
        unit: "ktep",
        first_year: 2010,
        page: ENERGY,
        source: Source::Reports(&ENERGY_BALANCES),
        words: "energy balance annual yearly final consumption sector industry transport \
                residential transformation \
                énergie bilan national annuel année consommation finale secteur industrie transport \
                résidentiel transformation \
                الميزان الطاقي الوطني السنوي الاستهلاك النهائي القطاع الصناعة النقل السكني",
        known_faults: &[],
        note: Some(
            "The balance of a year is `2025`, read with `read_publication_table`. The ministry's \
             report on it is `2025-report` (2020 to 2023 and 2025) and its review of ten years \
             `2010-2019`: both are text, for `read_publication_text`. The ministry \
             corrects a balance for years after it comes out, so the copies of 2015 and 2016 in \
             the national catalogue, made in 2017 and 2018, hold older figures.",
        ),
        withheld: None,
    },
    Publication {
        id: "onagri/wholesale-prices",
        publisher: Publisher::Agriculture,
        title: "Wholesale prices of fruit, vegetables and fish",
        title_fr: "Mercuriale Bir El Kassaa",
        holds: "Average price and quantity of each product at the wholesale market of Bir El Kassaa, \
                near Tunis, in one month and in the same month of the year before.",
        unit: "millimes per kilogram, and tonnes in the month",
        first_year: 2021,
        page: MARKET,
        source: Source::Reports(&MARKET_PRICES),
        words: "wholesale market price prices food fruit fruits vegetable vegetables fish cost \
                quantity supply monthly month agriculture \
                marché gros mercuriale prix légumes fruits poisson poissons quantité \
                approvisionnement mensuel mois agriculture bir el kassaa \
                سوق الجملة أسعار سعر الأسعار الخضر الغلال الأسماك السمك التزويد الكميات بئر القصعة",
        known_faults: &[],
        note: Some(
            "Wholesale, one market, one month at a time. Files that are read go from July 2021 to \
             July 2026, without January to March 2022 and September 2022 to July 2023; that of \
             August 2024 cannot be opened from outside the observatory. Each file also has the \
             same month of the year before (checked on 28 December 2026).",
        ),
        withheld: None,
    },
    Publication {
        id: "onagri/daily-rainfall",
        publisher: Publisher::Agriculture,
        title: "Daily rainfall by region and station",
        title_fr: "Pluviométrie journalière",
        holds: "Rain at some 120 stations in the 24 hours before a report. A full report also has \
                the rain of the month and of the farming season so far, each beside its usual value \
                and that of last season, for every station, the six regions and the country.",
        unit: "millimetres",
        first_year: 2014,
        page: RAIN,
        source: Source::Reports(&DAILY_RAIN),
        words: "rain rains rainfall fell daily day season station weather water drought dry wet \
                governorate region \
                pluie pluies pluviométrie pluviometrie quantité tombée journalière jour saison \
                sécheresse eau météo gouvernorat région \
                الأمطار أمطار المطر مطر كميات نزول اليوم الموسم المحطات الجفاف الولاية الجهات",
        known_faults: &[],
        note: Some(
            "Amounts are in millimetres. A report is named by the day in its title. It counts the 24 hours to 7 in the morning of \
             that day, so the rain of 24 December is in the report of the 25th. 8 of the 26 full \
             reports of 2026 have the last day they count (`الى غاية`) in their title and not their \
             own (`نشرية يوم`): the columns of the tables say which days they count. In the text the \
             13 columns are numbered from right to left, as `at` in a table. The other reports with \
             the same title are only a list of the last 24 hours, for the stations where it rained, \
             each governorate named before its stations: 125 of the 151 of 2026 (checked on 28 \
             December 2026). They are read as text. Some days have no report.",
        ),
        withheld: None,
    },
    Publication {
        id: "bct/daily-rates",
        publisher: Publisher::CentralBank,
        title: "Exchange rates of a day",
        title_fr: "Cours quotidiens des principales monnaies cotées sur le marché interbancaire",
        holds: "The interbank rate of the dollar, the euro, the yen and the Moroccan dirham, for each \
                working day since 2 January 2004.",
        unit: "TND for 1 dollar, 1 euro, 1,000 yen or 10 dirhams",
        first_year: 2004,
        page: "bct/siteprod/tableau_statistique_q.jsp?params=PL203130",
        source: Source::Bank(&DAILY_RATES),
        words: "exchange rate rates currency dollar euro yen dirham dinar day daily today interbank \
                taux change cours devise monnaie quotidien jour dollar euro dinar \
                سعر الصرف أسعار الصرف الدولار الأورو اليورو الين الدرهم الدينار اليوم اليومي",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/monthly-rates",
        publisher: Publisher::CentralBank,
        title: "Exchange rates, monthly averages",
        title_fr: "Moyennes des cours du marché interbancaire (mensuel)",
        holds: "The average interbank rate of some 20 currencies in each month since January 2000.",
        unit: "TND for the number of units that each name gives",
        first_year: 2000,
        page: "bct/siteprod/tableau_statistique.jsp?params=PL213010",
        source: Source::Bank(&MONTHLY_RATES),
        words: "exchange rate rates average currency currencies dollar euro pound sterling yen franc \
                riyal dirham dinar month monthly interbank \
                taux change moyenne cours devise devises monnaie mensuel mois livre sterling franc \
                سعر الصرف معدل أسعار العملات الدولار الأورو اليورو الجنيه الريال الشهر الشهري",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/yearly-rates",
        publisher: Publisher::CentralBank,
        title: "Exchange rates, yearly averages",
        title_fr: "Moyennes des cours du marché interbancaire (annuel)",
        holds: "The average interbank rate of some 20 currencies in each year since 2000.",
        unit: "TND; the table prints no number of units, and its rates fit those of `bct/monthly-rates`",
        first_year: 2000,
        page: "bct/siteprod/tableau_statistique_a.jsp?params=PL212010",
        source: Source::Bank(&YEARLY_RATES),
        words: "exchange rate rates average currency currencies dollar euro pound sterling yen franc \
                riyal dirham dinar year yearly annual interbank \
                taux change moyenne cours devise devises monnaie annuel année livre sterling franc \
                سعر الصرف معدل أسعار العملات الدولار الأورو اليورو الجنيه الريال السنة السنوي",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/money-market-rate",
        publisher: Publisher::CentralBank,
        title: "Money market rate (TMM)",
        title_fr: "Taux moyen du marché monétaire (TMM)",
        holds: "The average money market rate of each month, to which most bank loans are tied.",
        unit: "% a year",
        first_year: 1987,
        page: "bct/siteprod/tableau_statistique_a.jsp?params=PL203105",
        source: Source::Bank(&MONEY_MARKET),
        words: "interest rate rates tmm money market loan loans credit borrowing month \
                taux intérêt marché monétaire crédit crédits prêt emprunt mois \
                نسبة الفائدة معدل السوق النقدية القروض القرض الفائدة الشهر",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/policy-rate",
        publisher: Publisher::CentralBank,
        title: "Policy interest rate of the Central Bank",
        title_fr: "Taux d'intérêt directeur de la BCT",
        holds: "The bank's key rate in each month.",
        unit: "% a year",
        first_year: 1987,
        page: "bct/siteprod/tableau_statistique_a.jsp?params=PL203260",
        source: Source::Bank(&POLICY_RATE),
        words: "interest rate policy key rate central bank monetary inflation month \
                taux intérêt directeur banque centrale politique monétaire mois \
                نسبة الفائدة المديرية البنك المركزي السياسة النقدية الشهر",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/savings-rate",
        publisher: Publisher::CentralBank,
        title: "Savings rate (TRE)",
        title_fr: "Taux de rémunération de l'épargne (TRE)",
        holds: "The rate paid on savings accounts in each month.",
        unit: "% a year",
        first_year: 1987,
        page: "bct/siteprod/tableau_statistique_a.jsp?params=PL203250",
        source: Source::Bank(&SAVINGS_RATE),
        words: "interest rate savings saving account accounts deposit month tre \
                taux intérêt rémunération épargne compte dépôt mois \
                نسبة الفائدة الادخار حساب الادخار الإيداع الشهر",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/monetary-operations",
        publisher: Publisher::CentralBank,
        title: "Monetary policy operations of a day",
        title_fr: "Opérations de politique monétaire",
        holds: "What the bank lent to the banks and took from them on each day since 1 January 2000: \
                tenders, open market, swaps, overnight lending and deposits, and the total of \
                refinancing.",
        unit: "thousand TND",
        first_year: 2000,
        page: "bct/siteprod/tableau_statistique_q.jsp?params=PL203080",
        source: Source::Bank(&OPERATIONS),
        words: "refinancing liquidity tender open market swap overnight lending deposit banks money \
                refinancement liquidité appel offres open market swap prêt dépôt banques monétaire \
                إعادة تمويل السيولة البنوك السوق المفتوحة طلب العروض السياسة النقدية",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "bct/external-payments",
        publisher: Publisher::CentralBank,
        title: "Current account, trade, external debt service and currency reserves",
        title_fr: "Principaux indicateurs de paiements extérieurs",
        holds: "The current account balance, imports and exports of goods, service of the long-term \
                external debt and net foreign currency reserves, also in days of imports, month by \
                month since January 2018.",
        unit: "as each row states",
        first_year: 2018,
        page: "bct/siteprod/tableau_statistique.jsp?params=PL237010",
        source: Source::Bank(&EXTERNAL_PAYMENTS),
        words: "current account deficit balance payments imports exports trade reserves reserve \
                foreign currency days import external debt service coverage \
                balance courante déficit paiements extérieurs importations exportations commerce \
                avoirs devises réserves jours dette extérieure couverture \
                الميزان الجاري العجز الدفوعات الخارجية الواردات الصادرات التجارة الاحتياطي العملة \
                الأجنبية أيام توريد الدين الخارجي",
        known_faults: &[],
        note: Some(PAYMENTS_NOTE),
        withheld: None,
    },
    Publication {
        id: "bct/external-debt",
        publisher: Publisher::CentralBank,
        title: "Gross external debt by sector",
        title_fr: "Position de la dette extérieure brute",
        holds: "What the State, the Central Bank, the banks and companies owe abroad at the end of each \
                quarter since March 2018, short and long term, by kind of debt.",
        unit: "million TND",
        first_year: 2018,
        page: "bct/siteprod/tableau_statistique.jsp?params=PL130200",
        source: Source::Bank(&EXTERNAL_DEBT),
        words: "external foreign debt gross private public companies banks sector short long term \
                loans securities deposits quarter \
                dette extérieure brute privée publique entreprises banques secteur court long terme \
                prêts titres dépôts trimestre \
                الدين الخارجي الخام الخاص العمومي المؤسسات البنوك قصير طويل الأجل القروض الثلاثي",
        known_faults: &[],
        note: Some(DEBT_NOTE),
        withheld: None,
    },
    Publication {
        id: "marchespublics/tenders",
        publisher: Publisher::Procurement,
        title: "Calls for tenders of public bodies",
        title_fr: "Appels d'offres",
        holds: "What ministries, municipalities, hospitals and state companies want to buy: the \
                subject, the buyer, the day of publication and the last day for offers.",
        unit: "as the text states",
        first_year: 2010,
        page: "fr/appels-doffres",
        source: Source::Notices(List::Tenders),
        words: "public procurement tender tenders call bid bids contract contracts buy purchase \
                works supplies services offer deadline \
                marchés publics appel appels offres avis consultation achat travaux fournitures \
                services acheteur public date limite \
                الصفقات العمومية صفقات طلب عروض طلبات العروض مناقصة شراءات أشغال التزود المشتري العمومي",
        known_faults: &[],
        note: Some(TENDERS_NOTE),
        withheld: None,
    },
    Publication {
        id: "marchespublics/awards",
        publisher: Publisher::Procurement,
        title: "Results of public tenders",
        title_fr: "Résultats des appels d'offres",
        holds: "How tenders ended: awarded, unsuccessful or cancelled, with the subject and the \
                buyer; for one award, its amount with and without taxes and the firm that won.",
        unit: "as the text states",
        first_year: 2010,
        page: "fr/resultats",
        source: Source::Notices(List::Awards),
        words: "public procurement award awards awarded won winner contract contracts amount firm \
                result results unsuccessful cancelled \
                marchés publics résultat résultats attribution attribué attributaire montant \
                infructueux annulé entreprise \
                الصفقات العمومية نتائج إسناد الصفقة صاحب الصفقة الفائز مبلغ الشركة غير مثمر إلغاء",
        known_faults: &[],
        note: Some(AWARDS_NOTE),
        withheld: None,
    },
    Publication {
        id: "ins/census-2024",
        publisher: Publisher::Statistics,
        title: "Census of 2024: population, households and dwellings",
        title_fr: "Recensement Général de la Population et de l'Habitat 2024",
        holds: "Population by sector, age and sex; households and their size by governorate; dwellings \
                and their connection to water, electricity and sewers by district; a leaflet for each \
                governorate.",
        unit: "as the text states",
        first_year: 2024,
        page: "enquetes/recensement-general-de-la-population-et-de-lhabitat-2024",
        source: Source::Files(2024),
        words: "census population inhabitants people households household size dwellings housing homes \
                governorate delegation sector age sex men women connection \
                recensement habitants ménages taille logements gouvernorat délégation secteur âge sexe \
                raccordement \
                التعداد العام للسكان والسكنى السكان عدد الأسر حجم الأسرة المساكن الولاية المعتمدية \
                العمادة السن الجنس",
        known_faults: &[],
        note: Some(FILES_NOTE),
        withheld: None,
    },
    Publication {
        id: "ins/census-2024-themes",
        publisher: Publisher::Statistics,
        title: "Census of 2024 by subject: water, energy, schooling, disability, migration, work",
        title_fr: "Recensement Général de la Population et de l'Habitat 2024 : analyses thématiques",
        holds: "One file a subject: marital status, schooling and illiteracy, children, disability, \
                dwellings and their rooms, drinking water, lighting, cooking and heating, household \
                goods, migration, older people, health cover, internet and computers, employment.",
        unit: "as the text states",
        first_year: 2024,
        page: "enquetes/recensement-general-de-la-population-et-de-lhabitat-2024-analyses-thematiques",
        source: Source::Files(2024),
        words: "census subjects marital school schooling illiteracy education children disability \
                disabled dwelling rooms kitchen toilet drinking water source lighting cooking heating \
                waste sewage equipment goods car migration emigrants immigrants elderly older health \
                cover social security internet computer employment unemployment unemployed \
                recensement matrimonial scolarisation analphabétisme instruction enfants handicap \
                logement pièces cuisine toilette eau potable boisson éclairage cuisson chauffage \
                déchets eaux usées équipement biens migration interne externe personnes âgées \
                couverture sanitaire sociale internet ordinateur emploi chômage \
                التعداد الحالة الزوجية التمدرس الأمية التعليم الأطفال الإعاقة المسكن الغرف ماء الشرب \
                الإنارة الطبخ التدفئة الفضلات التجهيزات الهجرة المسنون التغطية الصحية الاجتماعية \
                الأنترنات الحاسوب التشغيل البطالة",
        known_faults: &[],
        note: Some(FILES_NOTE),
        withheld: None,
    },
    Publication {
        id: "ins/household-survey-2021",
        publisher: Publisher::Statistics,
        title: "Household budget and living standards survey of 2021",
        title_fr: "Enquête Nationale sur le Budget, la Consommation et le Niveau de vie des ménages 2021",
        holds: "Population by band of spending, level of spending by product, yearly spending per \
                person by product, and access to shared services.",
        unit: "as the text states",
        first_year: 2021,
        page: "enquetes/enquete-nationale-sur-le-budget-la-consommation-et-le-niveau-de-vie-des-menages-2021",
        source: Source::Files(2021),
        words: "household survey spending expenditure consumption living standards poverty food person \
                product access services \
                enquête ménages budget dépense dépenses consommation niveau de vie pauvreté \
                alimentation personne tranche produit accès services collectifs \
                المسح الوطني حول ميزانية الأسر الاستهلاك الإنفاق مستوى العيش الفقر التغذية الفرد",
        known_faults: &[],
        note: Some(SURVEY_NOTE),
        withheld: None,
    },
    Publication {
        id: "ins/trade",
        publisher: Publisher::Statistics,
        title: "Tunisia's exports and imports by product and country",
        title_fr: "Commerce extérieur par produit et par pays",
        holds: "For each product of six digits, each country, each direction and each month since January \
                2020: the quantity and the value.",
        unit: "kg and TND",
        first_year: trade::FIRST_YEAR,
        page: "sites/default/files-ftp3/files/commerce_exterieur/Index_NSH10.html",
        source: Source::Trade(Records::Institute),
        words: "foreign trade export exports exported import imports imported product goods country \
                partner customs code harmonised system hs \
                commerce extérieur exportations importations exporté importé produit produits pays \
                partenaire code nsh douane \
                التجارة الخارجية صادرات الصادرات واردات الواردات تصدير توريد منتوج المنتوجات البلد \
                الشريك",
        known_faults: &[],
        note: Some(TRADE_NOTE),
        withheld: None,
    },
    Publication {
        id: "eurostat/trade",
        publisher: Publisher::Eurostat,
        title: "What European Union countries recorded of their trade with Tunisia",
        title_fr: "EU trade since 1988 by HS2-4-6 and CN8 (DS-045409)",
        holds: "For a product and a member state, or the whole Union, each month since 1988: the \
                quantity and the value it declared.",
        unit: "100 kg and EUR",
        first_year: PARTNERS_SINCE,
        page: "eurostat/databrowser/view/ds-045409/default/table",
        source: Source::Trade(Records::Eurostat),
        words: "european union partner mirror recorded declared trade imports exports euro \
                union européenne partenaire miroir déclaré commerce importations exportations \
                الاتحاد الأوروبي الشريك التجارة الواردات الصادرات اليورو",
        known_faults: &[],
        note: Some(PARTNER_NOTE),
        withheld: None,
    },
    Publication {
        id: "comtrade/trade",
        publisher: Publisher::Comtrade,
        title: "What other countries recorded of their trade with Tunisia",
        title_fr: "UN Comtrade, annual and monthly goods trade, harmonised system",
        holds: "For a product and a country, or all of them, a year or a month since 1988: the \
                quantity and the value it reported to the United Nations.",
        unit: "kg and USD",
        first_year: PARTNERS_SINCE,
        page: "public/v1/preview/C/A/HS",
        source: Source::Trade(Records::Comtrade),
        words: "united nations partner mirror recorded reported trade imports exports dollar world \
                nations unies partenaire miroir déclaré commerce importations exportations monde \
                الأمم المتحدة الشريك التجارة الواردات الصادرات الدولار العالم",
        known_faults: &[],
        note: Some(PARTNER_NOTE),
        withheld: None,
    },
    Publication {
        id: "watchwater/monthly-alerts",
        publisher: Publisher::WaterObservatory,
        title: "Water cuts and other water problems that citizens reported, by month",
        title_fr: "Carte de la soif",
        holds: "How many alerts an association received in the month from citizens: cuts and \
                disturbances, leaks, water of bad quality and protests, with the governorates that had \
                the most. Also one post for each whole year from 2020. Not official figures.",
        unit: "as the text states",
        first_year: 2021,
        page: "fr/blog/publications/",
        source: Source::Texts(Kind::WaterAlerts),
        words: "water cut cuts outage shortage thirst map alerts alert reported citizens leak leaks \
                quality protest protests governorate drinking tap \
                carte de la soif coupure coupures eau potable perturbation pénurie fuite fuites qualité \
                signalement signalements alerte alertes citoyennes mouvements protestation robinet \
                خريطة العطش انقطاع انقطاعات الماء مياه الشرب اضطراب تسربات جودة تبليغ احتجاج احتجاجات",
        known_faults: &[],
        note: Some(ALERTS_NOTE),
        withheld: None,
    },
];

/// The publication with this id.
pub(crate) fn find(id: &str) -> Option<&'static Publication> {
    PUBLICATIONS.iter().find(|p| p.id == id.trim())
}

/// The ids of the publications that `serves` accepts, for a refusal and for a schema.
pub(crate) fn ids(serves: impl Fn(&Publication) -> bool) -> Vec<&'static str> {
    PUBLICATIONS
        .iter()
        .filter(|p| serves(p))
        .map(|p| p.id)
        .collect()
}

impl Publication {
    /// The tables of an issue. A workbook is one table and has no name for it, and a text has
    /// none.
    pub(crate) fn tables(&self) -> &'static [Table] {
        match self.source {
            Source::Reports(reports) => reports.tables,
            _ => &[],
        }
    }

    /// What its issues are, when it has some.
    pub(crate) fn kind(&self) -> Option<Kind> {
        match self.source {
            Source::Reports(reports) => Some(reports.kind),
            Source::Texts(kind) => Some(kind),
            _ => None,
        }
    }

    /// Whether its figures are given as tables.
    pub(crate) fn has_tables(&self) -> bool {
        matches!(
            self.source,
            Source::Workbook(_) | Source::Reports(_) | Source::Bank(_)
        )
    }

    /// Whether a search offers its text beside its tables.
    pub(crate) fn has_more_as_text(&self) -> bool {
        matches!(self.source, Source::Reports(reports) if reports.more_as_text)
    }

    /// Whether its files have pages, so that their text can be read.
    pub(crate) fn has_pages(&self) -> bool {
        match self.source {
            Source::Reports(reports) => !matches!(reports.read, Reader::Html(_)),
            Source::Texts(_) | Source::Files(_) => true,
            _ => false,
        }
    }

    /// Whether it is more than one document.
    pub(crate) fn has_issues(&self) -> bool {
        self.kind().is_some() || matches!(self.source, Source::Files(_))
    }
}

/// What `search` finds and `fetch` reads: a publication, and which of its tables.
pub(crate) type Document = (&'static Publication, Option<&'static Table>);

/// Every table there is, publication by publication, and every publication that is read whole: the
/// workbooks and the texts, and a report whose text says more than its tables.
pub(crate) fn documents() -> Vec<Document> {
    PUBLICATIONS
        .iter()
        .flat_map(|publication| {
            let tables = publication.tables();
            let whole = tables.is_empty() || publication.has_more_as_text();
            let whole = whole.then_some((publication, None));
            // A table answers a question in one call, so of equal finds it comes first.
            tables
                .iter()
                .map(move |table| (publication, Some(table)))
                .chain(whole)
        })
        .collect()
}

/// The tables a question is about, best first.
///
/// Each word of the question counts for more the fewer tables it fits, so that "debt" in "debt
/// repayment" does not outweigh "repayment". A question none of whose words is known matches
/// nothing, and an empty one everything, as on the other servers.
pub(crate) fn search(query: &str) -> Vec<Document> {
    let documents = documents();
    if query.trim().is_empty() {
        return documents;
    }
    let vocabulary: Vec<BTreeSet<String>> = documents
        .iter()
        .map(|(p, table)| {
            let own = table.map_or_else(String::new, |t| {
                format!("{} {} {} {}", t.id, t.title, t.title_en, t.words)
            });
            // What the publication holds is not all in this table when the rest of it is a text.
            if table.is_some() && p.has_more_as_text() {
                return words(&own);
            }
            words(&format!(
                "{} {} {} {} {own}",
                p.id, p.title, p.title_fr, p.words
            ))
        })
        .collect();
    let mut scores = vec![0.0_f64; documents.len()];
    for word in words(query) {
        let fits: Vec<bool> = vocabulary
            .iter()
            .map(|known| known.iter().any(|k| same_word(k, &word)))
            .collect();
        let count = u32::try_from(fits.iter().filter(|fit| **fit).count()).unwrap_or(u32::MAX);
        for (score, _) in scores.iter_mut().zip(&fits).filter(|(_, fit)| **fit) {
            *score += 1.0 / f64::from(count);
        }
    }
    let mut found: Vec<(f64, Document)> = scores
        .into_iter()
        .zip(documents)
        .filter(|(score, _)| *score > 0.0)
        .collect();
    // Stable: equal scores keep the order of the list.
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|(_, document)| document).collect()
}

/// The words of a text that can tell one publication from another.
fn words(text: &str) -> BTreeSet<String> {
    /// In every title or in every question.
    const COMMON: [&str; 19] = [
        "finances", "the", "and", "for", "des", "les", "sur", "aux", "how", "much", "what", "does",
        "state", "etat", "tunisia", "tunisie", "selon", "par", "حسب",
    ];
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        // The Arabic article is written with its noun.
        .map(|word| word.strip_prefix("ال").unwrap_or(word))
        .filter(|word| word.chars().count() >= 3 && !COMMON.contains(word))
        .map(str::to_owned)
        .collect()
}

/// `wage` and `wages`, `emprunt` and `emprunts`: one begins with the other and adds little.
fn same_word(one: &str, other: &str) -> bool {
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    short == long
        || (short.chars().count() >= 4
            && long.starts_with(short)
            && long.chars().count() - short.chars().count() <= 2)
}

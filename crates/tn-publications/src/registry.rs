//! The fixed list of publications, and the words that find one (#566).
//!
//! What stands here was read in the files, and `publications_server.rs` checks it against them.
//! A publication that must not be served for now gets its reason in `withheld`; the others are
//! not touched by it.

use std::collections::BTreeSet;

use tn_mcp_common::fold;

use super::bulletin::{PAGES, read_bulletin};
use super::energy_balance::{BALANCE_PAGES, read_energy_balance};
use super::energy_report::{ENERGY_PAGES, read_energy_report};
use super::issues::Kind;
use super::layouts::Table;
use super::market_prices::{PRICES, read_market_prices};
use super::publisher::Publisher;
use super::rain_report::{RAIN_PAGES, read_rain_report};
use super::report_table::{Month, Tables};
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
            Source::Workbook(_) | Source::Texts(_) => &[],
            Source::Reports(reports) => reports.tables,
        }
    }

    /// What its issues are, when it has some.
    pub(crate) fn kind(&self) -> Option<Kind> {
        match self.source {
            Source::Workbook(_) => None,
            Source::Reports(reports) => Some(reports.kind),
            Source::Texts(kind) => Some(kind),
        }
    }

    /// Whether its figures are given as tables.
    pub(crate) fn has_tables(&self) -> bool {
        !matches!(self.source, Source::Texts(_))
    }

    /// Whether a search offers its text beside its tables.
    pub(crate) fn has_more_as_text(&self) -> bool {
        matches!(self.source, Source::Reports(reports) if reports.more_as_text)
    }

    /// Whether its files have pages, so that their text can be read.
    pub(crate) fn has_pages(&self) -> bool {
        match self.source {
            Source::Workbook(_) => false,
            Source::Reports(reports) => !matches!(reports.read, Reader::Html(_)),
            Source::Texts(_) => true,
        }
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
    const COMMON: [&str; 16] = [
        "finances", "the", "and", "for", "des", "les", "sur", "aux", "how", "much", "what", "does",
        "state", "etat", "tunisia", "tunisie",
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

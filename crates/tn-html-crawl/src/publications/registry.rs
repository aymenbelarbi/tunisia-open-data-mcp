//! The fixed list of publications, and the words that find one (#566).
//!
//! What stands here was read in the files, and `publications_server.rs` checks it against them.
//! A publication that must not be served for now gets its reason in `withheld`; the others are
//! not touched by it.

use std::collections::BTreeSet;

use tn_mcp_common::fold;

use super::bulletin_layouts::{TABLES, Table};
use super::issues::Kind;

/// How a publication is found and read.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Source {
    /// One workbook that the publisher replaces. Its name holds this word from one year to the
    /// next, in lower case.
    Workbook(&'static str),
    /// One bulletin a month, on a list of several pages.
    Bulletins(&'static [Table]),
    /// Documents on such a list that are read as text, page by page.
    Texts(Kind),
}

/// One series of one publisher.
#[derive(Debug)]
pub(crate) struct Publication {
    /// `publisher/series`: what a caller passes.
    pub id: &'static str,
    /// Who publishes it.
    pub publisher: &'static str,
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

const MINISTRY: &str = "Ministère des Finances";
const RESOURCES: &str = "fr/les-indicateurs/ressources";
const SPENDING: &str = "fr/les-indicateurs/depenses";
/// The ministry's documents on resources and balances, ten a page.
const DOCUMENTS: &str = "fr/telechargement?field_secteur_et_domaines_target_id=75";
/// Its documents on the public debt.
const DEBT: &str = "fr/telechargement?field_secteur_et_domaines_target_id=76";
/// Its finance laws, with their drafts and annexes.
const LAWS: &str = "fr/telechargement?field_secteur_et_domaines_target_id=80";

/// Every publication this program reads.
pub(crate) const PUBLICATIONS: &[Publication] = &[
    Publication {
        id: "finances/public-finance-indicators",
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
        title: "State budget month by month",
        title_fr: "Résultats Provisoires de l'Exécution du Budget de l'Etat",
        holds: "Revenue, expenditure, borrowing and debt from January to the end of a month, \
                beside the same months of the year before, the budget law and full earlier years. \
                One bulletin a month, seven tables each.",
        unit: "million TND",
        first_year: 2018,
        page: DOCUMENTS,
        source: Source::Bulletins(TABLES),
        words: "month monthly months provisional execution budget since january latest \
                mois mensuel mensuelle provisoires exécution bulletin \
                شهر شهري شهرية النتائج الوقتية تنفيذ ميزانية الدولة نشرية",
        known_faults: &[],
        note: None,
        withheld: None,
    },
    Publication {
        id: "finances/finance-laws",
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
        publisher: MINISTRY,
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
            Source::Bulletins(tables) => tables,
        }
    }

    /// What its issues are, when it has some.
    pub(crate) fn kind(&self) -> Option<Kind> {
        match self.source {
            Source::Workbook(_) => None,
            Source::Bulletins(_) => Some(Kind::Bulletin),
            Source::Texts(kind) => Some(kind),
        }
    }

    /// Whether its figures are given as tables.
    pub(crate) fn has_tables(&self) -> bool {
        !matches!(self.source, Source::Texts(_))
    }

    /// Whether its files have pages, so that their text can be read.
    pub(crate) fn has_pages(&self) -> bool {
        self.kind().is_some()
    }
}

/// What `search` finds and `fetch` reads: a publication, and which of its tables.
pub(crate) type Document = (&'static Publication, Option<&'static Table>);

/// Every table there is, publication by publication, and every publication without any.
pub(crate) fn documents() -> Vec<Document> {
    PUBLICATIONS
        .iter()
        .flat_map(|publication| {
            let tables = publication.tables();
            let whole = tables.is_empty().then_some((publication, None));
            whole
                .into_iter()
                .chain(tables.iter().map(move |table| (publication, Some(table))))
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

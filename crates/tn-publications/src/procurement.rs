//! The notices of the public procurement site (#602).
//!
//! `docs/02-server-specs/MCP-16-marchespublics-gov-tn-16.md` states the rules, and ADR-0028 what is
//! not given: the name of a person who won a contract. What an award's page says under a label that
//! is not known here is named and not given, so that a new label cannot bring a name with it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_html_crawl::{CrawlError, read_tables};
use url::Url;

/// The two lists of the site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum List {
    Tenders,
    Awards,
}

impl List {
    /// Its page, which also answers with its lines.
    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Tenders => "fr/appels-doffres",
            Self::Awards => "fr/resultats",
        }
    }
}

/// One notice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Notice {
    /// Its id. An award's goes into `award`.
    pub id: String,
    /// When it was published, as the site writes it.
    pub published: String,
    /// What is bought, in the language the buyer wrote.
    pub subject: String,
    /// The part of it, when the award is for one of several lots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot: Option<String>,
    /// The public body that buys.
    pub buyer: String,
    /// Until when offers were taken. Of a tender.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closes: Option<String>,
    /// Whether only small firms may offer. Of a tender.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_firms_only: Option<bool>,
    /// The tender it ends. Of an award.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tender: Option<String>,
    /// `awarded`, `unsuccessful` or `cancelled`. Of an award.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// The site's page of it.
    pub page: String,
}

/// A firm that won.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Winner {
    /// Its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
    /// Its number in the national register of companies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry_number: Option<String>,
    /// Whether it is a small or medium firm, as the page writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_firm: Option<String>,
    /// Its country.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nationality: Option<String>,
    /// Its region.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

/// What the page of one award says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Award {
    /// The tender it ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tender: Option<String>,
    /// The day of its publication, as printed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// What is bought.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The part of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lot: Option<String>,
    /// The public body that buys.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buyer: Option<String>,
    /// How it ended, as printed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// The amount without taxes, as printed (`Montant HT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_tax: Option<String>,
    /// The amount with taxes, as printed (`Montant TTC`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_tax: Option<String>,
    /// The firms that won.
    pub winners: Vec<Winner>,
    /// What the page says and this answer does not, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub withheld: Vec<String>,
}

/// The lines of an answer, and how many there are in all.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Lines {
    pub notices: Vec<Notice>,
    pub total: usize,
}

#[derive(Deserialize)]
struct Feed {
    #[serde(rename = "recordsFiltered")]
    total: usize,
    data: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct TenderLine {
    id: String,
    title_fr: String,
    publication_date: String,
    #[serde(rename = "tenderPeriod_endDate")]
    closes: Option<String>,
    organization: Organization,
    plan: Option<Plan>,
}

#[derive(Deserialize)]
struct Organization {
    name_fr: String,
}

#[derive(Deserialize)]
struct Plan {
    #[serde(rename = "reservedSME")]
    small_firms_only: Option<bool>,
}

#[derive(Deserialize)]
struct AwardLine {
    id: String,
    publication_date: String,
    award_category: Option<u32>,
    lot: Lot,
}

#[derive(Deserialize)]
struct Lot {
    title_fr: Option<String>,
    tender: LotTender,
}

#[derive(Deserialize)]
struct LotTender {
    id: String,
    title_fr: String,
    organization: Organization,
}

const SITE: &str = "https://www.marchespublics.gov.tn/";
const FEED: &str = "the procurement site's list";
const PAGE: &str = "the procurement site's page of an award";

fn changed(describing: &'static str, what: String) -> CrawlError {
    CrawlError::ShapeChanged {
        describing,
        selector: what,
        found: 0,
        expected: 1,
    }
}

/// The address of the lines of a list.
pub(crate) fn lines_at(
    site: &Url,
    list: List,
    words: Option<&str>,
    (from, to): (Option<String>, Option<String>),
    (offset, limit): (usize, usize),
) -> Result<Url, CrawlError> {
    let mut url = site.join(list.path())?;
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("draw", "1")
            .append_pair("start", &offset.to_string())
            .append_pair("length", &limit.to_string());
        for (name, value) in [
            ("keywords", words.map(str::to_owned)),
            ("publication_date_from", from),
            ("publication_date_to", to),
        ] {
            if let Some(value) = value {
                query.append_pair(name, &value);
            }
        }
    }
    Ok(url)
}

/// Read the lines of a list.
pub(crate) fn read_lines(list: List, bytes: &[u8]) -> Result<Lines, CrawlError> {
    let feed: Feed = serde_json::from_slice(bytes)
        .map_err(|error| changed(FEED, format!("JSON with its lines: {error}")))?;
    let line = |error: serde_json::Error| changed(FEED, format!("a line: {error}"));
    let page = |id: &str| format!("{SITE}{}/{id}", list.path());
    let notices = feed.data.into_iter().map(|value| {
        Ok(match list {
            List::Tenders => {
                let tender: TenderLine = serde_json::from_value(value).map_err(line)?;
                Notice {
                    page: page(&tender.id),
                    id: tender.id,
                    published: tender.publication_date,
                    subject: tender.title_fr,
                    lot: None,
                    buyer: tender.organization.name_fr,
                    closes: tender.closes,
                    small_firms_only: tender.plan.and_then(|plan| plan.small_firms_only),
                    tender: None,
                    outcome: None,
                }
            }
            List::Awards => {
                let award: AwardLine = serde_json::from_value(value).map_err(line)?;
                let tender = award.lot.tender;
                Notice {
                    page: page(&award.id),
                    id: award.id,
                    published: award.publication_date,
                    lot: award.lot.title_fr.filter(|lot| *lot != tender.title_fr),
                    subject: tender.title_fr,
                    buyer: tender.organization.name_fr,
                    closes: None,
                    small_firms_only: None,
                    tender: Some(tender.id),
                    // The site's own search form names the three.
                    outcome: match award.award_category {
                        Some(157) => Some("awarded".to_owned()),
                        Some(158) => Some("unsuccessful".to_owned()),
                        Some(156) => Some("cancelled".to_owned()),
                        _ => None,
                    },
                }
            }
        })
    });
    Ok(Lines {
        notices: notices.collect::<Result<_, CrawlError>>()?,
        total: feed.total,
    })
}

/// Whether this is the id of an award: it goes into an address.
pub(crate) fn is_award(id: &str) -> bool {
    id.strip_prefix("Award-").is_some_and(|number| {
        (1..=12).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit())
    })
}

/// Read the page of an award: a table of labels and values, in which the lines about a winner
/// follow one another.
pub(crate) fn read_award(html: &str) -> Result<Award, CrawlError> {
    let tables = read_tables(html, "table.table-bordered", PAGE)?;
    let rows = tables
        .first()
        .ok_or_else(|| changed(PAGE, "its table".to_owned()))?;
    let mut award = Award::default();
    // Each winner, and what the page says it is.
    let mut winners: Vec<(Option<String>, Winner)> = Vec::new();
    for row in rows {
        let (Some(label), value) = (row.first(), row.get(1)) else {
            continue;
        };
        let Some(value) = value.map(|cell| cell.text.clone()) else {
            continue;
        };
        let value = Some(value);
        let label = label.text.as_str();
        match label {
            "Id" => award.tender = value,
            "Date de publication" => award.published = value,
            "Objet" => award.subject = value,
            "Objet Lot/Article" => award.lot = value,
            "Acheteur public" => award.buyer = value,
            "Catégorie de résultat" => award.outcome = value,
            "Montant HT" => award.before_tax = value,
            "Montant TTC" => award.with_tax = value,
            // `individuel` or a group: the winners follow.
            "Attributaire" => {}
            "Personnalité juridique" => winners.push((value, Winner::default())),
            "Raison sociale fr" | "RNE" | "PME" | "Nationalité" | "Région" => {
                if winners.is_empty() {
                    winners.push((None, Winner::default()));
                }
                if let Some((_, winner)) = winners.last_mut() {
                    match label {
                        "Raison sociale fr" => winner.company = value,
                        "RNE" => winner.registry_number = value,
                        "PME" => winner.small_firm = value,
                        "Nationalité" => winner.nationality = value,
                        _ => winner.region = value,
                    }
                }
            }
            other => award.withheld.push(format!(
                "`{other}`: this label is not known here, and could name a person"
            )),
        }
    }
    if award.tender.is_none() || award.subject.is_none() {
        return Err(changed(PAGE, "the lines `Id` and `Objet`".to_owned()));
    }
    award.lot = award.lot.filter(|lot| Some(lot) != award.subject.as_ref());
    for (kind, winner) in winners {
        match kind.as_deref() {
            Some("Personne morale") => award.winners.push(winner),
            Some("Personne physique") => award
                .withheld
                .push("the winner is a person, whom the page names".to_owned()),
            _ => award.withheld.push(
                "a winner: the page does not say whether it is a company or a person".to_owned(),
            ),
        }
    }
    Ok(award)
}

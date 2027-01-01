//! Foreign trade, line by line (#595, #612).
//!
//! `docs/02-server-specs/MCP-14-ins-tn-14.md` and `MCP-20-partner-trade-records-20.md` state the
//! rules. A line is found by its product, country, direction and month, all of them exact. Nothing is
//! added up: the institute prints no total in its file, and two countries' records of one shipment
//! are two records.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_html_crawl::CrawlError;
use tn_mcp_common::fold;
use url::Url;

use super::countries::{Country, of_comtrade};

/// Who recorded the trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Records {
    /// Tunisia's statistics institute.
    Institute,
    /// Eurostat, for the member states of the Union.
    Eurostat,
    /// UN Comtrade, for the others.
    Comtrade,
}

/// Which way the goods went. Named by where they go and not as an export or an import, because one
/// country's export is the other's import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    /// Tunisia sold them and the other country imported them.
    FromTunisia,
    /// Tunisia imported them and the other country sold them.
    ToTunisia,
}

/// One line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TradeLine {
    /// The other country, as the source names it; in English for Eurostat and UN Comtrade.
    pub partner: String,
    /// Its number in ISO 3166-1, or the institute's own for what is no country. 0 for the European
    /// Union.
    pub partner_code: u16,
    /// The month, as `2026-01`, or the year.
    pub period: String,
    /// The quantity, in `quantity_unit`. `null` when the source gives none.
    pub quantity: Option<f64>,
    /// The value, in `value_unit`. `null` when the source gives none.
    pub value: Option<f64>,
    /// Whether UN Comtrade estimated the quantity.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quantity_estimated: bool,
}

/// Where the institute's trade files are.
const FILES: &str = "sites/default/files-ftp3/files/commerce_exterieur/data/";

/// The first year of the institute's files.
pub(crate) const FIRST_YEAR: u16 = 2020;

const FILE: &str = "the institute's trade file";
const NAMES: &str = "the institute's list of products";
const COUNTRIES: &str = "the institute's list of countries";
const EUROSTAT: &str = "Eurostat's answer";
const COMTRADE: &str = "UN Comtrade's answer";

/// The file of a year.
pub(crate) fn year_at(site: &Url, year: u16) -> Result<Url, CrawlError> {
    Ok(site.join(FILES)?.join(&format!("commerce_{year}.csv"))?)
}

/// The lists of products and countries.
pub(crate) fn names_at(site: &Url) -> Result<(Url, Url), CrawlError> {
    let files = site.join(FILES)?;
    Ok((files.join("nsh.csv")?, files.join("pays.csv")?))
}

/// A line of the institute's file, as small as it can be kept: a year has some 300,000.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct FileLine {
    product: u32,
    partner: u16,
    flow: Flow,
    month: u8,
    quantity: Option<f64>,
    value: Option<f64>,
}

/// A year of the institute's file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TradeYear {
    lines: Vec<FileLine>,
}

fn changed(describing: &'static str, what: String) -> CrawlError {
    CrawlError::ShapeChanged {
        describing,
        selector: what,
        found: 0,
        expected: 1,
    }
}

/// `1340600,405`. An empty cell is no figure.
fn figure(text: &str) -> Option<Option<f64>> {
    if text.is_empty() {
        return Some(None);
    }
    let plain = text
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b',' || b == b'-');
    let number = plain
        .then(|| text.replace(',', ".").parse().ok())
        .flatten()?;
    Some(Some(number))
}

impl TradeYear {
    /// Read a file.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, CrawlError> {
        let text =
            std::str::from_utf8(bytes).map_err(|_| changed(FILE, "text in UTF-8".to_owned()))?;
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let head = "NSH6;Pays;Flux;Mois;Quantite;Valeur";
        if lines.next().map(str::trim_end) != Some(head) {
            return Err(changed(FILE, format!("the columns `{head}`")));
        }
        let read = |(number, line): (usize, &str)| {
            let wrong = || changed(FILE, format!("line {number} as the others: `{line}`"));
            let mut cells = line.trim_end().split(';');
            let mut cell = || cells.next().ok_or_else(wrong);
            let product = cell()?;
            if product.len() != 6 {
                return Err(wrong());
            }
            let product = product.parse().map_err(|_| wrong())?;
            let partner = cell()?.parse().map_err(|_| wrong())?;
            let flow = match cell()? {
                "Export" => Flow::FromTunisia,
                "Import" => Flow::ToTunisia,
                _ => return Err(wrong()),
            };
            let month = cell()?
                .parse()
                .ok()
                .filter(|month| (1..=12).contains(month));
            let quantity = figure(cell()?).ok_or_else(wrong)?;
            let value = figure(cell()?).ok_or_else(wrong)?;
            Ok(FileLine {
                product,
                partner,
                flow,
                month: month.ok_or_else(wrong)?,
                quantity,
                value,
            })
        };
        let lines: Vec<FileLine> = (2..)
            .zip(lines)
            .filter(|(_, line)| !line.trim().is_empty())
            .map(read)
            .collect::<Result<_, _>>()?;
        if lines.is_empty() {
            return Err(changed(FILE, "lines".to_owned()));
        }
        Ok(Self { lines })
    }

    /// The lines with these four keys; without a country or a month, those of every one.
    pub(crate) fn lines(
        &self,
        product: u32,
        partner: Option<u16>,
        flow: Flow,
        month: Option<u8>,
    ) -> Vec<FileLine> {
        let fits = |line: &&FileLine| {
            line.product == product
                && line.flow == flow
                && partner.is_none_or(|partner| line.partner == partner)
                && month.is_none_or(|month| line.month == month)
        };
        let mut found: Vec<FileLine> = self.lines.iter().filter(fits).copied().collect();
        // By month. Within one the order is the file's.
        found.sort_by_key(|line| line.month);
        found
    }

    /// The products that begin with these digits and have a line.
    fn products(&self, prefix: &str) -> Vec<u32> {
        let mut found: Vec<u32> = self.lines.iter().map(|line| line.product).collect();
        found.sort_unstable();
        found.dedup();
        found.retain(|product| format!("{product:06}").starts_with(prefix));
        found
    }

    /// The memory it takes.
    pub(crate) fn approximate_bytes(&self) -> usize {
        self.lines.capacity() * size_of::<FileLine>()
    }
}

/// The institute's names of products and countries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct TradeNames {
    products: BTreeMap<u32, String>,
    countries: BTreeMap<u16, String>,
}

/// What a caller asked for that the file does not have, and what it has.
pub(crate) struct NotKnown(pub String);

impl TradeNames {
    /// Read the two lists.
    pub(crate) fn read(products: &[u8], countries: &[u8]) -> Result<Self, CrawlError> {
        let rows = |bytes: &[u8], describing: &'static str, head: &[&str]| {
            let plain = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            let mut reader = csv::ReaderBuilder::new()
                .delimiter(b';')
                .flexible(true)
                .from_reader(plain);
            let found = reader
                .headers()
                .map(|found| found.iter().eq(head.iter().copied()));
            if !found.unwrap_or(false) {
                return Err(changed(
                    describing,
                    format!("the columns `{}`", head.join(";")),
                ));
            }
            // A line that cannot be read costs a name and no figure.
            Ok(reader
                .into_records()
                .filter_map(Result::ok)
                .collect::<Vec<_>>())
        };
        let products = rows(
            products,
            NAMES,
            &[
                "NSH2",
                "Libelle_NSH2",
                "NSH4",
                "Libelle_NSH4",
                "NSH6",
                "Libelle_NSH6",
            ],
        )?;
        let countries = rows(countries, COUNTRIES, &["CodePays", "LibellePays"])?;
        let name = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(Self {
            products: products
                .iter()
                .filter_map(|row| Some((row.get(4)?.parse().ok()?, name(row.get(5)?))))
                .collect(),
            countries: countries
                .iter()
                .filter_map(|row| Some((row.get(0)?.parse().ok()?, name(row.get(1)?))))
                .collect(),
        })
    }

    pub(crate) fn product(&self, product: u32) -> Option<&str> {
        self.products.get(&product).map(String::as_str)
    }

    /// A country's name in the institute's list.
    pub(crate) fn country(&self, number: u16) -> String {
        self.countries
            .get(&number)
            .cloned()
            .unwrap_or_else(|| format!("code {number}"))
    }

    /// The number of a code or a name of the institute's own, such as `AVITAILLEMENT`.
    pub(crate) fn numbered(&self, name: &str) -> Option<u16> {
        let asked = fold(name);
        if let Ok(number) = asked.trim().parse() {
            return self.countries.contains_key(&number).then_some(number);
        }
        self.countries
            .iter()
            .find(|(_, known)| fold(known) == asked.trim())
            .map(|(number, _)| *number)
    }

    /// The six digits a caller means, if they have a line or a name.
    pub(crate) fn find(&self, year: &TradeYear, asked: &str) -> Result<u32, NotKnown> {
        let listed = |products: &[u32]| -> String {
            let some = products.iter().take(15).map(|product| {
                let name = self.product(*product).unwrap_or("no name");
                let short: String = name.chars().take(70).collect();
                format!("{product:06} {short}")
            });
            some.collect::<Vec<_>>().join("; ")
        };
        let digits = digits_of(asked);
        if let Some(digits) = digits {
            let exact = digits.parse::<u32>().ok().filter(|_| digits.len() == 6);
            if let Some(product) = exact
                && (self.products.contains_key(&product) || !year.products(&digits).is_empty())
            {
                return Ok(product);
            }
            let near = |length: usize| digits.get(..length).map(|start| year.products(start));
            let like = match digits.len() {
                6.. => near(6)
                    .filter(|found| !found.is_empty())
                    .or_else(|| near(4)),
                _ => near(digits.len()),
            };
            let like = like.unwrap_or_default();
            return Err(NotKnown(format!(
                "`product` is six digits of the harmonised system that the institute's file has, not \
                 `{}`. {}",
                asked.trim(),
                if like.is_empty() {
                    "No product begins with these digits.".to_owned()
                } else {
                    format!("Near it: {}.", listed(&like))
                }
            )));
        }
        let folded = fold(asked);
        let words: Vec<&str> = folded
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() > 2)
            .collect();
        let found: Vec<u32> = self
            .products
            .iter()
            .filter(|(_, name)| {
                let name = fold(name);
                !words.is_empty() && words.iter().all(|word| name.contains(word))
            })
            .map(|(product, _)| *product)
            .collect();
        match found.as_slice() {
            [one] => Ok(*one),
            [] => Err(NotKnown(format!(
                "no product of the institute's list is named `{}`. Its names are in French. Give the \
                 six digits of the harmonised system, or one French word.",
                asked.trim()
            ))),
            several => Err(NotKnown(format!(
                "{} products have these words. Give the six digits of one: {}.",
                several.len(),
                listed(several)
            ))),
        }
    }

    /// A line of the file as an answer gives it.
    pub(crate) fn line(&self, year: u16, line: &FileLine) -> TradeLine {
        TradeLine {
            partner: self.country(line.partner),
            partner_code: line.partner,
            period: format!("{year}-{:02}", line.month),
            quantity: line.quantity,
            value: line.value,
            quantity_estimated: false,
        }
    }
}

/// `1509.20` and `1509 20` are `150920`. `None` for words.
pub(crate) fn digits_of(asked: &str) -> Option<String> {
    let plain: String = asked
        .chars()
        .filter(|c| !matches!(c, '.' | ' ' | '\u{a0}'))
        .collect();
    (!plain.is_empty() && plain.bytes().all(|b| b.is_ascii_digit())).then_some(plain)
}

/// The member states of the Union, by their letters in ISO 3166-1.
const MEMBERS: [&str; 27] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// Whether Eurostat has a country's own record.
pub(crate) fn is_member(country: Country) -> bool {
    MEMBERS.contains(&country.letters)
}

/// What a partner's records are asked for.
#[derive(Debug, Clone)]
pub(crate) struct PartnerAsked {
    pub product: String,
    pub partner: Option<Country>,
    pub flow: Flow,
    pub year: u16,
    pub month: Option<u8>,
}

impl PartnerAsked {
    /// Eurostat's address. What left Tunisia is an import there.
    pub(crate) fn at_eurostat(&self, site: &Url) -> Result<Url, CrawlError> {
        let mut url =
            site.join("eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409")?;
        let (from, to) = self.month.map_or((1, 12), |month| (month, month));
        url.query_pairs_mut()
            .append_pair("freq", "M")
            .append_pair(
                "reporter",
                self.partner.map_or("EU27_2020", Country::eurostat),
            )
            .append_pair("partner", "TN")
            .append_pair("product", &self.product)
            .append_pair(
                "flow",
                match self.flow {
                    Flow::FromTunisia => "1",
                    Flow::ToTunisia => "2",
                },
            )
            .append_pair("indicators", "VALUE_IN_EUROS")
            .append_pair("indicators", "QUANTITY_IN_100KG")
            .append_pair("sinceTimePeriod", &format!("{}-{from:02}", self.year))
            .append_pair("untilTimePeriod", &format!("{}-{to:02}", self.year));
        Ok(url)
    }

    /// UN Comtrade's address.
    pub(crate) fn at_comtrade(&self, site: &Url) -> Result<Url, CrawlError> {
        let often = if self.month.is_some() { "M" } else { "A" };
        let mut url = site.join(&format!("public/v1/preview/C/{often}/HS"))?;
        {
            let mut query = url.query_pairs_mut();
            if let Some(partner) = self.partner {
                query.append_pair("reporterCode", &partner.comtrade().to_string());
            }
            let period = self.month.map_or_else(
                || self.year.to_string(),
                |month| format!("{}{month:02}", self.year),
            );
            query
                .append_pair("period", &period)
                .append_pair("partnerCode", "788")
                .append_pair("cmdCode", &self.product)
                .append_pair(
                    "flowCode",
                    match self.flow {
                        Flow::FromTunisia => "M",
                        Flow::ToTunisia => "X",
                    },
                );
        }
        Ok(url)
    }
}

/// A product's name, when the source gives one, and the lines.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PartnerLines {
    pub product_name: Option<String>,
    pub lines: Vec<TradeLine>,
}

#[derive(Deserialize)]
struct Cube {
    value: BTreeMap<String, f64>,
    id: Vec<String>,
    size: Vec<usize>,
    dimension: BTreeMap<String, Dimension>,
}

#[derive(Deserialize)]
struct Dimension {
    category: Category,
}

#[derive(Deserialize)]
struct Category {
    index: BTreeMap<String, usize>,
    #[serde(default)]
    label: BTreeMap<String, String>,
}

/// Read Eurostat's answer: one list of values for every dimension, the last of which moves first.
pub(crate) fn read_eurostat(
    bytes: &[u8],
    partner: Option<Country>,
) -> Result<PartnerLines, CrawlError> {
    let cube: Cube = serde_json::from_slice(bytes)
        .map_err(|error| changed(EUROSTAT, format!("its statistics as JSON: {error}")))?;
    let known = [
        "freq",
        "reporter",
        "partner",
        "product",
        "flow",
        "indicators",
        "time",
    ];
    let one = |count: usize| cube.size.get(count).copied().unwrap_or(0);
    let single = (0..5).all(|place| one(place) <= 1);
    if cube.id != known || cube.size.len() != known.len() || !single {
        return Err(changed(
            EUROSTAT,
            "one country, one product and one direction".to_owned(),
        ));
    }
    let part = |name: &str| {
        cube.dimension
            .get(name)
            .map(|dimension| &dimension.category)
            .ok_or_else(|| changed(EUROSTAT, format!("the part `{name}`")))
    };
    let months = part("time")?;
    let place = |name: &str| {
        let found = part("indicators")?.index.get(name).copied();
        found.ok_or_else(|| changed(EUROSTAT, format!("the indicator `{name}`")))
    };
    let (value, quantity) = (place("VALUE_IN_EUROS")?, place("QUANTITY_IN_100KG")?);
    let at = |indicator: usize, month: usize| {
        let place = indicator * months.index.len() + month;
        cube.value.get(&place.to_string()).copied()
    };
    let (name, code) = partner.map_or(("European Union (27)", 0), |country| {
        (country.en, country.number)
    });
    // In the order of the text, which is that of time.
    let lines = months.index.iter().map(|(month, place)| TradeLine {
        partner: name.to_owned(),
        partner_code: code,
        period: month.clone(),
        quantity: at(quantity, *place),
        value: at(value, *place),
        quantity_estimated: false,
    });
    Ok(PartnerLines {
        product_name: part("product")?.label.values().next().cloned(),
        // A month that is not out yet has neither.
        lines: lines
            .filter(|line| line.quantity.is_some() || line.value.is_some())
            .collect(),
    })
}

#[derive(Deserialize)]
struct Preview {
    data: Vec<PreviewLine>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreviewLine {
    period: String,
    reporter_code: u16,
    partner_code: u16,
    partner2_code: Option<u16>,
    mot_code: Option<u32>,
    customs_code: Option<String>,
    net_wgt: Option<f64>,
    is_net_wgt_estimated: Option<bool>,
    primary_value: Option<f64>,
}

/// Read UN Comtrade's answer.
pub(crate) fn read_comtrade(bytes: &[u8]) -> Result<PartnerLines, CrawlError> {
    let preview: Preview = serde_json::from_slice(bytes)
        .map_err(|error| changed(COMTRADE, format!("its lines as JSON: {error}")))?;
    let lines = preview.data.into_iter().filter(|line| {
        // All ways of transport, all customs regimes, no second partner: the line of the whole.
        line.partner_code == 788
            && line.partner2_code.unwrap_or(0) == 0
            && line.mot_code.unwrap_or(0) == 0
            && line.customs_code.as_deref().unwrap_or("C00") == "C00"
    });
    let lines = lines.map(|line| {
        let country = of_comtrade(line.reporter_code);
        let period = match line.period.split_at_checked(4) {
            Some((year, month)) if month.len() == 2 => format!("{year}-{month}"),
            _ => line.period.clone(),
        };
        TradeLine {
            partner: country.map_or_else(
                || format!("code {}", line.reporter_code),
                |country| country.en.to_owned(),
            ),
            partner_code: country.map_or(line.reporter_code, |country| country.number),
            period,
            // Zero kilograms of something with a value is no weight.
            quantity: line.net_wgt.filter(|weight| *weight > 0.0),
            value: line.primary_value,
            quantity_estimated: line.is_net_wgt_estimated.unwrap_or(false),
        }
    });
    Ok(PartnerLines {
        product_name: None,
        lines: lines.collect(),
    })
}

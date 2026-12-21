//! The Ministry of the Interior's catalogue: CakePHP, no API, 210 datasets.
//!
//! # What this portal is
//!
//! `opendata.interieur.gov.tn` is a custom CakePHP application with
//! named-parameter routing (`/fr/datas/index/page:2/sort:Data.created`). There
//! is no API of any kind: `/api/3/action/status_show`, `/data.json` and
//! `/catalog.json` all 404, and the export link the listing advertises next to
//! every row — `/fr/catalog/export/<slug>?format=xml` — is dead in both the
//! query and the percent-encoded form the markup actually emits. Measured
//! 2026-08-15, eight probes, all returning the home page.
//!
//! So everything here is HTML parsing, and the shape of the HTML is the
//! contract.
//!
//! # Three things about this portal that will bite a parser
//!
//! **1. An unknown dataset slug answers HTTP 200 with the home page.** Not
//! 404 — 200, with a complete, well-formed Arabic listing carrying ten real
//! dataset links. Every heuristic that would normally catch a wrong URL passes
//! on it: the document is large, valid, full of content, and in one of the
//! site's two real languages. A crawler that trusts status codes records the
//! home page as the dataset it asked for.
//!
//! The portal is *inconsistent* about this, and the boundary is worth knowing
//! because it says where the hazard is. Measured 2026-08-15, statuses observed
//! rather than inferred:
//!
//! | Request | Status | Body |
//! |---|---|---|
//! | `/fr/datas/index` | 200 | the listing, 51,946 B |
//! | `/fr/catalog/<unknown-slug>` | **200** | the home page, 52,109 B |
//! | `/fr/datas/index/page:99` | 404 | an error page |
//! | `/fr/nonsense/route` | 404 | an error page |
//!
//! Re-measured 2026-08-17: the unknown slug now answers **302** to the home
//! page, which is **52,108 B** carrying **58** `/pages/` markers rather than 79.
//! The defence still holds — `reqwest` follows the redirect and [`is_soft_404`]
//! catches what it lands on — but the figures above are 2026-08-15's, and the
//! marker count is the one that would matter if it ever reached zero.
//!
//! So an unknown *controller* and an out-of-range *page* both fail honestly.
//! It is the unknown **slug on a valid controller** that lies, which is exactly
//! the request `get_interior_dataset` makes. [`is_soft_404`] is the defence and
//! it is applied to every response before anything else looks at it.
//!
//! **2. Every dataset has its own table schema.** 31 sampled datasets produced
//! **30 distinct header tuples**. There is nothing to normalise to, so
//! [`DataTable`] returns the header and the rows exactly as published — no
//! renaming, no type inference, no invented field names. This is the same
//! answer this project reached for agridata's 309 schemas across 360 resources,
//! and for the same reason.
//!
//! **3. The metadata strip is identified by icon, not by position.** A row's
//! second `<p>` is a `|`-joined run whose segments are told apart by the
//! `<i class="icon-…">` that opens them. Segment *count varies* — six when a
//! period is present, five when it is not — so indexing by position silently
//! reads the producer as the geographic coverage on every row that omits one.
//!
//! # What is not built, and why
//!
//! No tool over the two `/infographie:1` link variants: 142 of the 352 links on
//! the listing pages are a row's own slug with that suffix, and the response is
//! byte-identical to the plain slug's. Following them is 142 wasted requests
//! per crawl against a government website.
//!
//! No tool over the `#formatsouverts` tab. Every detail page offers CSV, JSON
//! and XML there, and an adversarial review of the reconnaissance claimed five
//! pages carry server-side CSV — including one that would have proved two
//! `datatable` elements are a single 7-column table split for display. It does
//! not reproduce: all **123** textareas in the recorded corpus (41 `csv`, 41
//! `json`, 41 `xml`) are **empty**. They are filled client-side by the page's
//! own `table2CSV`/`tableToJSON`, so there is nothing there to fetch and the
//! two-table reading stands. Recorded because it was nearly acted on.
//!
//! No `ajax_rating`. Every detail page carries
//! `$.get('…/fr/datas/ajax_rating', { id: N, note: … })`, a GET that records a
//! rating. It is a write. `tests/conformance/tests/read_only.rs` bans the
//! string from this repository.

use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

use crate::error::CrawlError;

/// The host, for the allowlist and the TLS profile.
pub const HOST: &str = "opendata.interieur.gov.tn";

/// The catalogue's French listing.
pub const LISTING_PAGE: &str = "https://opendata.interieur.gov.tn/fr/datas/index";

/// [`LISTING_PAGE`]'s path, which the client joins onto its root.
const LISTING_PATH: &str = "/fr/datas/index";

/// The listing's path in `locale`, which the client joins onto its root.
fn listing_path(locale: Locale) -> String {
    match locale {
        Locale::French => LISTING_PATH.to_owned(),
        Locale::Arabic => format!("/{}/datas/index", locale.path()),
    }
}

/// The catalogue's Arabic listing: the same 210 datasets under the same slugs, with
/// Arabic titles and labels (TOOL-18). Read on 2026-12-11: 21 pages of 10, the same
/// markup as the French listing.
pub const LISTING_PAGE_AR: &str = "https://opendata.interieur.gov.tn/ar/datas/index";

/// Datasets the portal publishes, as the portal itself states.
///
/// Measured 2026-08-15: the paginator says 210 on the first page, the last
/// page, the sorted listing and the root, in both locales. Issue #33 recorded
/// the same figure on 2026-08-01, so it has been stable for a fortnight.
///
/// Used as a floor, never as a target — a catalogue that grows is good news,
/// and one that collapses to zero is a markup change rather than a ministry
/// deleting its data.
pub const EXPECTED_DATASETS: usize = 210;

/// The date of the last passing live count of [`EXPECTED_DATASETS`], as `YYYY-MM-DD`.
///
/// The server instructions and the description of `search_interior_datasets` quote the total
/// "when counted on" this date, and the README row for the interior portal carries it.
/// `interieur_live` is the count; the unit test `the_catalogue_size_in_prose_is_the_one_the_code_uses`
/// and the conformance suite's `quoted_figures.rs` hold the prose to this value. The portal
/// held 210 on 2026-08-17 and again on 2026-12-21, so only this date moved.
pub const EXPECTED_DATASETS_COUNTED: &str = "2026-12-21";

/// Rows the portal puts on one listing page.
pub const ROWS_PER_PAGE: usize = 10;

/// Listing pages at [`ROWS_PER_PAGE`], measured: page 22 returns 404.
///
/// The **fallback**, not the plan. The crawl reads the portal's own stated total off page
/// one and pages to it; this is what it uses when that total cannot be read at all.
pub const LISTING_PAGES: usize = 21;

/// The most listing pages the crawl will read, whatever the portal claims.
///
/// # The cap used to be the frozen 21, and nothing compared the claim to the crawl
///
/// `stated_total` reads the paginator's *"affichage de 10 enregistrement(s) sur 210"*, and
/// the crawl compared it **only against zero**. So a portal that grew to 250 datasets was
/// read to 210 and every count in the answer — `total_in_catalogue`, the facet lists, the
/// tool description's own "210" — reported the first 210 as the whole catalogue, with the
/// page stating otherwise on every one of the 21 pages that were read.
///
/// Sized well past any plausible growth so the ordinary case never touches it, and low
/// enough that a portal reporting a nonsense total costs a bounded crawl rather than an
/// unbounded one.
pub const MAX_LISTING_PAGES: usize = 60;

/// Which of the portal's two locales a page was read in.
///
/// The catalogue is indexed in French and that is what
/// `search_interior_datasets` searches. This exists because **five of the 210
/// datasets publish their table only in Arabic** — their French page is a
/// [`FRENCH_PLACEHOLDER`] carrying neither a table nor a file — and reporting
/// those as datasets with no data is the failure this crate exists to avoid.
///
/// Measured 2026-08-17 across all 210 detail pages. Issue #63.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Locale {
    /// `/fr/`. The catalogue's indexed language and this server's default.
    French,
    /// `/ar/`. Read only when the French page says it is not written yet.
    Arabic,
}

impl Locale {
    /// The path segment the portal routes on.
    #[must_use]
    pub fn path(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::Arabic => "ar",
        }
    }

    /// The BCP-47 tag, for a caller deciding how to render what comes back.
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Self::French => "fr",
            Self::Arabic => "ar",
        }
    }
}

/// What a French page says when only the Arabic one has been filled in.
///
/// Matched on the accented sentence the portal actually emits. 25 of the 210
/// detail pages carry it, measured 2026-08-17 by fetching every one.
pub const FRENCH_PLACEHOLDER: &str = "La version française n'est pas encore disponible";

/// Does this response answer a route the portal did not recognise?
///
/// # Why a content predicate and not a status code
///
/// Because the status code is 200. Measured directly on 2026-08-15 rather than
/// inferred from behaviour: `/fr/catalog/<unknown-slug>` returns **HTTP 200**
/// with `content-length: 52109` — the home page — while `/fr/datas/index`
/// returns 200 with 51,946 B of listing. The portal reserves its 404s for
/// unknown controllers and out-of-range page numbers.
///
/// Measured across the recorded corpus, the same body comes back for
/// `root.html`, a nonexistent dataset slug, and six export-route probes.
///
/// # Why `/pages/`
///
/// CakePHP renders every self-referential link from the controller it actually
/// resolved. The home page resolves to the `pages` controller, so its own
/// navigation is rooted at `/pages/`; a real listing or detail page is rooted
/// at `/datas/` or `/catalog/` and never emits `/pages/` at all.
///
/// The separation is total rather than statistical — **79 anchors rooted at
/// `/pages/` on every soft-404 in the corpus, and exactly 0 on every real
/// page**, which is why this is a boolean and not a score. Body length, link
/// count, language and title were all measured first and all fail: the soft-404
/// is a legitimate Arabic listing by every one of them.
///
/// # Why anchors and not the string
///
/// The first version tested whether the page's text contained `/pages/`. A real
/// dataset description or listing cell that merely *mentions* the string then
/// became "the dataset does not exist" (#293). What identifies the home page is
/// its navigation: at least `SOFT_404_NAV_ANCHORS` (10) `<a href>` elements whose
/// path starts with `/pages/`. Text, a handful of links, or an `href` elsewhere
/// in the page do not qualify.
#[must_use]
pub fn is_soft_404(html: &str) -> bool {
    let Ok(anchors) = Selector::parse("a[href]") else {
        return false;
    };
    Html::parse_document(html)
        .select(&anchors)
        .filter(|a| {
            a.value()
                .attr("href")
                .is_some_and(|h| href_path(h).starts_with("/pages/"))
        })
        .take(SOFT_404_NAV_ANCHORS)
        .count()
        >= SOFT_404_NAV_ANCHORS
}

/// The path of an `href`, whether the portal wrote it relative (`/pages/..`) or absolute
/// (`https://host/pages/..`): the recorded home page uses both, 52 and 27 times.
fn href_path(href: &str) -> &str {
    let href = href.trim_start();
    let Some(rest) = href
        .strip_prefix("https://")
        .or_else(|| href.strip_prefix("http://"))
    else {
        return href;
    };
    rest.find('/').map_or("", |at| rest.get(at..).unwrap_or(""))
}

/// How many navigation anchors rooted at `/pages/` make a page the portal's
/// home page. The recorded home page has 79; no real page has one.
const SOFT_404_NAV_ANCHORS: usize = 10;

/// The total the portal states in its own paginator, if it says one.
///
/// Preferred over counting rows: the page size is capped at ten, so a row count
/// describes the page and this describes the catalogue.
#[must_use]
pub fn stated_total(html: &str) -> Option<usize> {
    // The paginator reads
    //   Page <strong>1</strong> sur <strong>21</strong>, affichage de
    //   <strong>10</strong> enregistrement(s) sur <strong>210</strong>
    // so the number is separated from its label by markup. Taking the digits
    // immediately after the label finds nothing at all — the first draft did
    // exactly that and returned `None` on a page that plainly says 210.
    // The Arabic listing reads `عرض <strong>10</strong> بيانات على <strong>210</strong>`.
    let at = html
        .find("enregistrement(s) sur")
        .or_else(|| html.find("بيانات على"))?;
    let window = html.get(at..)?.get(..80)?;
    let digits: String = window
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// A dataset as the listing describes it.
///
/// Serializable because the crawled index is cached: 21 requests per search
/// against a ministry CMS would be both slow and rude.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetSummary {
    /// The primary key, and locale-independent: `/fr/catalog/<slug>` and
    /// `/ar/catalog/<slug>` are the same dataset.
    pub slug: String,
    /// Title, entity-decoded, in the locale fetched.
    pub title: String,
    /// One of five values, and empty on exactly one of the 210 rows.
    pub dataset_type: Option<String>,
    /// Category. Empty on nine rows.
    pub category: Option<String>,
    /// The producing directorate. Empty on five rows.
    pub producer: Option<String>,
    /// `YYYY/MM/DD-YYYY/MM/DD` as published, unparsed.
    pub temporal_coverage: Option<String>,
    /// Always `Tunisie` where present, so it is kept as text rather than
    /// promoted to an enum with one variant.
    pub geographic_coverage: Option<String>,
    /// Publication date, `YYYY/MM/DD`.
    pub published: Option<String>,
}

/// Text of an element with entities decoded and whitespace collapsed.
fn text_of(element: &ElementRef<'_>) -> String {
    collapse(&element.text().collect::<String>())
}

/// Collapse runs of whitespace and trim, leaving the text otherwise untouched.
fn collapse(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The metadata strip, as `(icon class, value)` pairs in document order.
///
/// # Why this walks nodes rather than selecting elements
///
/// The strip is not a list of wrapped segments. It is one `<p>` holding a
/// mixture of `<i>` elements and **bare text nodes**:
///
/// ```text
/// <p>
///  <a href="#"><i class="icon-file-alt"></i> Documents</a>
/// | <i class="icon-file-alt"></i> Le Ministère    | <i class="icon-file-alt"></i>
/// | <i class="icon-group"></i> Ministère de l'Intérieur | …
/// ```
///
/// So a value belongs to the icon *preceding* it, and only the first segment is
/// inside an element at all. Selecting child elements finds the icons and none
/// of the text; the first draft of this function did that and read every field
/// as empty.
///
/// Segments are keyed by icon because the strip's *length varies* — six when a
/// temporal coverage exists, five when it does not — so reading by position
/// takes the producer for the geographic coverage on the 35 rows that omit one.
fn metadata_segments(strip: &ElementRef<'_>, icon: &Selector) -> Vec<(String, String)> {
    /// The separator belongs to the layout, not to any value.
    fn finish(out: &mut Vec<(String, String)>, icon: &mut Option<String>, buffer: &mut String) {
        if let Some(class) = icon.take() {
            out.push((class, collapse(&buffer.replace('|', " "))));
        }
        buffer.clear();
    }

    let mut out: Vec<(String, String)> = Vec::new();
    let mut pending: Option<String> = None;
    let mut buffer = String::new();

    for node in strip.children() {
        if let Some(element) = ElementRef::wrap(node) {
            match element.value().name() {
                // A bare icon: whatever text follows is its value.
                "i" => {
                    finish(&mut out, &mut pending, &mut buffer);
                    pending = element.value().attr("class").map(str::to_owned);
                }
                // An anchor carrying its own icon and its own text — how the
                // first segment, and only the first, is written.
                "a" => {
                    finish(&mut out, &mut pending, &mut buffer);
                    let class = element
                        .select(icon)
                        .next()
                        .and_then(|i| i.value().attr("class"))
                        .map(str::to_owned);
                    if let Some(class) = class {
                        out.push((class, text_of(&element)));
                    }
                }
                _ => {}
            }
        } else if let Some(text) = node.value().as_text() {
            buffer.push_str(text);
        }
    }
    finish(&mut out, &mut pending, &mut buffer);
    out
}

/// Whether `slug` has the shape of a dataset slug: lowercase ASCII letters, digits and
/// hyphen, not empty. The one definition shared by the listing parser, the client and the
/// tools, so a search never returns a slug that a get then refuses (#341).
pub(crate) fn is_dataset_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Parse one listing page into its rows.
///
/// # Errors
///
/// - [`CrawlError::SoftNotFound`] when the portal answered 200 with its home
///   page, which it does for every route it does not recognise.
/// - [`CrawlError::BadSelector`] if a selector stops parsing — a bug here.
/// - [`CrawlError::ShapeChanged`] when a page yields no rows at all. A listing
///   page has ten; zero means the markup changed, not that the ministry
///   withdrew its catalogue.
pub fn parse_listing(html: &str) -> Result<Vec<DatasetSummary>, CrawlError> {
    if is_soft_404(html) {
        return Err(CrawlError::SoftNotFound {
            describing: "a listing page",
        });
    }

    let selector = |s: &'static str| {
        Selector::parse(s).map_err(|e| CrawlError::BadSelector {
            selector: s.to_owned(),
            detail: e.to_string(),
        })
    };
    let document = Html::parse_document(html);
    let row = selector("table.table tr")?;
    let title_link = selector("td p a[href^='/fr/catalog/'], td p a[href^='/ar/catalog/']")?;
    let paragraph = selector("td > p")?;
    // The **anchor**, not the `<li>`. Each item is
    // `<li><a>2022/08/19</a> <span class="divider">|</span></li>`, so taking the item's
    // text collected the divider too and `published` came back as `2022/08/19 |` — from a
    // field whose own documentation says `YYYY/MM/DD`. A trailing pipe is not a parse
    // failure anywhere; it is a date that silently will not parse for whoever receives it.
    let breadcrumb_item = selector("ul.breadcrumb li a")?;
    let icon = selector("i")?;

    let mut out = Vec::new();
    let mut dropped = 0_usize;
    for element in document.select(&row) {
        // The title anchor is the first catalog link that is not the export
        // link beside it. `export/` is filtered rather than positionally
        // skipped: the export anchor carries no text, so a text-based rule
        // would already be doing two things at once.
        let Some(anchor) = element.select(&title_link).find(|a| {
            a.value()
                .attr("href")
                .is_some_and(|h| !h.contains("/catalog/export/"))
        }) else {
            continue;
        };
        let Some(href) = anchor.value().attr("href") else {
            continue;
        };
        let Some(slug) = href.rsplit("/catalog/").next() else {
            continue;
        };
        // `<slug>/infographie:1` is the same page as `<slug>`, byte for byte.
        // Discarding it here is what keeps a full crawl at 231 requests rather
        // than 373.
        if slug.contains("/infographie:") || slug.is_empty() {
            continue;
        }
        // A row whose slug is not one is dropped, so a search never returns an id that
        // `get_interior_dataset` and `fetch` then refuse (#341).
        if !is_dataset_slug(slug) {
            tracing::warn!(
                slug,
                "skipping a listing row whose slug is not a dataset slug"
            );
            dropped += 1;
            continue;
        }

        let mut summary = DatasetSummary {
            slug: slug.to_owned(),
            title: text_of(&anchor),
            dataset_type: None,
            category: None,
            producer: None,
            temporal_coverage: None,
            geographic_coverage: None,
            published: None,
        };

        // The metadata strip: the second `<p>` of the second cell. Its segments
        // are `|`-separated and identified by their icon.
        // The metadata strip is found by what it contains, not by its index.
        // A row holds three `<p>`s — the type glyph in cell one, the title, and
        // the strip — so `nth(1)` is the title, which is what the first draft
        // read every field out of. Only the strip carries `<i class="icon-…">`:
        // cell one's glyph is `odicon-…` and the title's is `fa fa-…`.
        let strip = element.select(&paragraph).find(|p| {
            p.select(&icon).any(|i| {
                i.value()
                    .attr("class")
                    .is_some_and(|c| c.starts_with("icon-"))
            })
        });
        if let Some(strip) = strip {
            let mut file_alt_seen = 0;
            for (class, value) in metadata_segments(&strip, &icon) {
                let value = (!value.is_empty()).then_some(value);
                if class.contains("icon-file-alt") {
                    // Three segments share this icon: type, category, and a
                    // third that is empty on 209 of the 210 rows. Counting
                    // them is the only way to tell them apart — they are
                    // indistinguishable by class.
                    match file_alt_seen {
                        0 => summary.dataset_type = value,
                        1 => summary.category = value,
                        _ => {}
                    }
                    file_alt_seen += 1;
                } else if class.contains("icon-group") {
                    summary.producer = value;
                } else if class.contains("icon-calendar") {
                    summary.temporal_coverage = value;
                } else if class.contains("icon-globe") {
                    summary.geographic_coverage = value;
                }
            }
        }

        // The breadcrumb carries published / modified / views / likes. Only the
        // first is trustworthy: the modified date moves on read and the view
        // counter ticks on every fetch, including this crawler's own.
        if let Some(first) = element.select(&breadcrumb_item).next() {
            // Trailing separators stripped as well, so a portal that moves the divider
            // inside the anchor does not reintroduce the same defect.
            let value = text_of(&first)
                .trim_end_matches(['|', ' '])
                .trim()
                .to_owned();
            summary.published = (!value.is_empty()).then_some(value);
        }

        out.push(summary);
    }

    // A page whose every row was dropped for its slug is still a listing, not a redesign.
    if out.is_empty() && dropped == 0 {
        return Err(CrawlError::ShapeChanged {
            describing: "datasets on a listing page",
            selector: "table.table tr".to_owned(),
            found: 0,
            expected: 1,
        });
    }
    Ok(out)
}

/// One inline data table, exactly as published.
///
/// # Why nothing is normalised
///
/// 31 sampled datasets produced **30 distinct header tuples**. There is no
/// shared schema to map onto, so mapping would mean inventing one — and this
/// project's answer to that, reached twice before, is to hand back the real
/// column names and let the caller read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTable {
    /// Position on the page. Two sampled pages carry more than one table, under
    /// ids `datatable`, `datatable1` and `datatable2`, so tables are addressed
    /// by position and never selected by id.
    pub index: usize,
    /// Row zero, verbatim. Empty cells are preserved as empty strings.
    pub header: Vec<String>,
    /// Every remaining row, as strings.
    pub rows: Vec<Vec<String>>,
    /// Whether every row has the header's width, after spans are expanded.
    ///
    /// A `rowspan` in a label column used to make a row-by-row read mis-align
    /// every column after it (the Arabic delegation table: 250 of 274 rows lost
    /// their governorate). Spanning cells are now expanded into the positions
    /// they cover, repeating the text, and counted in `repeated_cells`. A table
    /// is still ragged when a span cannot be resolved (see `unresolved_rows`)
    /// or the markup is genuinely uneven; it is then reported, not repaired.
    pub rectangular: bool,
    /// How many cells of `rows` were not published in their own row but copied
    /// from a spanning cell above or beside them.
    pub repeated_cells: usize,
    /// Zero-based indices into `rows` whose spans could not be resolved: a
    /// declared span over the limit, `rowspan="0"`, or a span running past the
    /// last row. The span is clipped, so those rows may be short.
    pub unresolved_rows: Vec<usize>,
    /// Whether the table has a single row, so that nothing is left once row zero is taken as
    /// the header.
    ///
    /// That is the whole test: `rows.is_empty()`. It does not look at what row zero holds, so
    /// a table of two or more rows whose first row is data and which has no header row is
    /// reported as certain (#294). No recorded table has that shape.
    ///
    /// Two sampled tables are a single row whose row zero **is** the data —
    /// `['Différence', '-152', '-21', '-229']`. Emitting that as a header would
    /// publish `-152` as a column name and return no rows, so it is flagged and
    /// the caller is told.
    pub header_is_uncertain: bool,
}

/// A file a detail page offers for download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFile {
    /// Absolute URL.
    pub url: String,
    /// Lowercase extension, from the URL only.
    ///
    /// The path segment does **not** encode the format: two of the four files
    /// measured sit under `/content/pdf/` and one PDF sits under
    /// `/content/doc/`. Only the suffix is load-bearing.
    pub extension: Option<String>,
}

/// A dataset's own page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatasetDetail {
    /// The slug asked for.
    pub slug: String,
    /// Title as published.
    pub title: String,
    /// The eleven `#infodata` fields, keyed by the label the portal prints.
    ///
    /// A map rather than named fields because the row set is the portal's, and
    /// two of the eleven are worthless in a way worth showing rather than
    /// hiding: `Description` is byte-identical to the title on 22 of 25 sampled
    /// pages, and `Couverture géographique` is `Tunisie` on every page that has
    /// one.
    pub fields: Vec<(String, String)>,
    /// Inline tables, in page order.
    pub tables: Vec<DataTable>,
    /// Rows of the separate totals table about a third of pages print beside the data
    /// table (`Total | 8924 | 1208 | 12495`), as published, cell by cell. Empty when the
    /// page has none.
    ///
    /// Kept apart from [`Self::tables`] on purpose — see [`parse_detail_in`] — and kept
    /// at all because they are the ministry's own figures: until 2026-12-11 they were
    /// dropped without a word (#58's follow-up, ISS-12).
    pub totals: Vec<Vec<String>>,
    /// Downloadable files.
    pub files: Vec<DataFile>,
    /// Which locale this page was read in.
    ///
    /// [`Locale::Arabic`] only for the five datasets whose French page is a
    /// placeholder, and it changes what the caller receives: the column names
    /// in [`Self::tables`] are then Arabic, because they are the portal's own
    /// and nothing here renames them.
    pub locale: Locale,
    /// The French page says the French version does not exist yet.
    ///
    /// 25 of the 210 detail pages carry *"La version française n'est pas encore
    /// disponible. Veuillez consulter la version arabe."* in place of their
    /// data. 20 of those still offer a file, so a caller is served; **five
    /// offer neither a table nor a file in French while the Arabic page carries
    /// a real table** — **6, 1, 1, 1 and 274 data rows**. Re-measured
    /// 2026-08-17 by
    /// `the_documented_interior_census_and_its_arabic_row_counts_still_hold`.
    ///
    /// Flagged rather than resolved. Fetching `/ar/catalog/` instead would
    /// change the language of every column name this server returns, which is a
    /// decision about the whole surface rather than a repair to one page.
    pub french_only_placeholder: bool,
}

/// Parse a dataset's detail page.
///
/// # Errors
///
/// - [`CrawlError::SoftNotFound`] when the portal returned its home page, which
///   is what a nonexistent slug produces — with HTTP 200.
/// - [`CrawlError::BadSelector`] if a selector stops parsing.
pub fn parse_detail(html: &str, slug: &str, base: &Url) -> Result<DatasetDetail, CrawlError> {
    parse_detail_in(html, slug, base, Locale::French)
}

/// Parse a dataset's detail page, recording which locale it came from.
///
/// The parsing is locale-agnostic — the portal serves the same markup in both,
/// and [`is_soft_404`]'s `/pages/` marker is absent from the Arabic pages just
/// as it is from the French ones. What differs is the *content*: an Arabic page
/// returns Arabic column names, which is why the locale travels with the result
/// instead of being forgotten at the call site.
///
/// # Errors
///
/// As [`parse_detail`].
pub fn parse_detail_in(
    html: &str,
    slug: &str,
    base: &Url,
    locale: Locale,
) -> Result<DatasetDetail, CrawlError> {
    if is_soft_404(html) {
        return Err(CrawlError::SoftNotFound {
            describing: "a dataset page",
        });
    }

    let selector = |s: &'static str| {
        Selector::parse(s).map_err(|e| CrawlError::BadSelector {
            selector: s.to_owned(),
            detail: e.to_string(),
        })
    };
    let document = Html::parse_document(html);

    let title = document
        .select(&selector("title")?)
        .next()
        .map(|t| text_of(&t))
        .unwrap_or_default();

    // # Keyed by the label the portal prints, not by the icon beside it
    //
    // This took the icon's `class` attribute — `icon-calendar`, `icon-map-marker` — and
    // `MetadataField::label` then documented itself as *"The portal's own label for the
    // field"*, which it was not. `fetch` renders those pairs into the document text, so a
    // reader was handed `icon-map-marker: Tunisie` where the page says `Couverture
    // géographique: Tunisie`.
    //
    // The justification given was that the label text is unusable — *"one cell carries a
    // stray `</span>`, another a trailing space"*. Both are true and both are what
    // `collapse` and `trim` are for. Read from the fixture, the eleven labels are `Titre`,
    // `Description`, `Type`, `Catégorie`, `Nombre de Vues`, `Notes`, `Date de création`,
    // `Date de modification`, `Producteur de données`, `Couverture Temporelle` and
    // `Couverture géographique` — every one of them the word a reader wants.
    //
    // The icon class remains the fallback for a row whose label cell is empty, which is
    // the case the original worry was really about. The selector stays scoped to
    // `#infodata` for the other reason given, which does hold: two of these icon classes
    // appear elsewhere on the page.
    let mut fields = Vec::new();
    for row in document.select(&selector("#infodata tr")?) {
        let cells: Vec<ElementRef<'_>> = row.select(&selector("td")?).collect();
        let (Some(label), Some(value)) = (cells.first(), cells.get(1)) else {
            continue;
        };
        let printed = collapse(&text_of(label));
        let key = if printed.is_empty() {
            label
                .select(&selector("i")?)
                .next()
                .and_then(|i| i.value().attr("class"))
                .unwrap_or("")
                .to_owned()
        } else {
            printed
        };
        if key.is_empty() {
            continue;
        }
        let value = text_of(value);
        if !value.is_empty() {
            fields.push((key, value));
        }
    }

    // Tables are taken by position. Selecting `#datatable` would miss the
    // `datatable1` and `datatable2` siblings that two sampled pages carry.
    //
    // # The fallback, and why it is a fallback rather than a wider selector
    //
    // **Four of the 210 detail pages publish a real data table in a `<table>`
    // that carries no `id` at all**, so the selector above found none and this
    // function reported the page as metadata-only. Two of them are the portal's
    // best reference data: the 262-row directory of every Tunisian municipality
    // and the 140-row list of municipal arrondissements. Measured 2026-08-17;
    // the server was telling a model, with confidence, that data it publishes
    // does not exist.
    //
    // The obvious repair — select every `<table>` under `div.datas` — is wrong,
    // and the measurement says so. About **a third** of these pages carry a
    // separate one-row totals table (`Total | 8924 | 1208 | 12495`) inside the
    // same container. Widening the primary selector would add it to 8 of 26
    // sampled pages as a second table whose "header" is the totals row —
    // changing what 206 working pages return in order to fix 4.
    //
    // So `.datas` is consulted **only when the id selector finds nothing**. A
    // page that works today returns exactly what it returned before.
    let by_id: Vec<ElementRef<'_>> = document
        .select(&selector("table[id^='datatable']")?)
        .collect();
    // The tables in `.datas` the id selector did not take: the totals table, where a
    // page has one. Read separately below rather than as a dataset table.
    let beside: Vec<ElementRef<'_>> = if by_id.is_empty() {
        Vec::new()
    } else {
        document
            .select(&selector("div.datas table")?)
            .filter(|table| !by_id.iter().any(|taken| taken.id() == table.id()))
            .collect()
    };
    let found: Vec<ElementRef<'_>> = if by_id.is_empty() {
        document.select(&selector("div.datas table")?).collect()
    } else {
        by_id
    };
    let mut totals = Vec::new();
    for table in beside {
        for row in table.select(&selector("tr")?) {
            let cells: Vec<String> = row
                .select(&selector("td, th")?)
                .map(|c| text_of(&c))
                .collect();
            if !cells.is_empty() {
                totals.push(cells);
            }
        }
    }

    // `td, th` rather than `td`. Some of these tables put their column names in
    // a `<thead>` of `<th>` cells; selecting only `td` skipped that row
    // entirely, so the **first row of data became the column names** and one
    // row went missing. `delegations-par-gouvernorats-de-la-republique` was
    // reporting its columns as
    // `["Carthage – La Médina – …", "21", "Tunis"]` instead of
    // `["Délégations", "Nbre", "Gouvernorat"]`, with Tunis dropped from the
    // rows. `header_is_uncertain` did not catch it: that flag fires when no
    // rows are left, and here 23 remained.
    //
    // No sampled page puts a `<th>` inside `<tbody>`, so nothing that parsed
    // correctly before gains a cell — measured across the catalogue, 2026-08-17.
    let mut tables = Vec::new();
    for (index, element) in found.into_iter().enumerate() {
        let mut raw: Vec<Vec<RawCell>> = Vec::new();
        for row in element.select(&selector("tr")?) {
            let cells: Vec<RawCell> = row
                .select(&selector("td, th")?)
                .map(|c| RawCell {
                    text: text_of(&c),
                    rowspan: c.value().attr("rowspan").map(str::to_owned),
                    colspan: c.value().attr("colspan").map(str::to_owned),
                })
                .collect();
            if !cells.is_empty() {
                raw.push(cells);
            }
        }
        if raw.is_empty() {
            continue;
        }
        let expanded = expand_spans(&raw);
        let mut grid = expanded.grid.into_iter();
        let Some(header) = grid.next() else {
            continue;
        };
        let rows: Vec<Vec<String>> = grid.collect();
        let repeated_cells = expanded.repeated_cells;
        // Row zero is the header, so data row `n` is grid row `n + 1`.
        let unresolved_rows: Vec<usize> = expanded
            .unresolved
            .into_iter()
            .filter_map(|r| r.checked_sub(1))
            .collect();
        let rectangular = rows.iter().all(|r| r.len() == header.len());
        // A one-row table has no rows left once row zero is taken as a header,
        // which is the shape where row zero was never a header.
        let header_is_uncertain = rows.is_empty();
        tables.push(DataTable {
            index,
            header,
            rows,
            rectangular,
            repeated_cells,
            unresolved_rows,
            header_is_uncertain,
        });
    }

    let mut files = Vec::new();
    for anchor in document.select(&selector("a[href^='/content/']")?) {
        let Some(href) = anchor.value().attr("href") else {
            continue;
        };
        let Ok(url) = base.join(href) else {
            continue;
        };
        let extension = url
            .path()
            .rsplit('.')
            .next()
            .filter(|e| e.len() <= 5 && !e.contains('/'))
            .map(str::to_ascii_lowercase);
        files.push(DataFile {
            url: url.to_string(),
            extension,
        });
    }

    Ok(DatasetDetail {
        slug: slug.to_owned(),
        title,
        fields,
        tables,
        totals,
        files,
        locale,
        french_only_placeholder: html.contains(FRENCH_PLACEHOLDER),
    })
}

/// The largest `rowspan` taken at face value. A larger declared span is
/// treated as unresolvable, so a hostile value cannot make the grid grow.
const MAX_ROWSPAN: usize = 1000;
/// The largest `colspan` taken at face value.
const MAX_COLSPAN: usize = 64;

/// One cell as read from the markup, before spans are expanded.
struct RawCell {
    text: String,
    rowspan: Option<String>,
    colspan: Option<String>,
}

/// The result of expanding spans into a rectangular grid.
struct Expanded {
    grid: Vec<Vec<String>>,
    repeated_cells: usize,
    /// Grid row indices (header included) whose spans were not resolved.
    unresolved: Vec<usize>,
}

/// Read a span attribute: `Ok(n)` for a usable value, `Err(())` when it is
/// zero, not a number or over `max`, in which case the span counts as 1.
fn span_value(raw: Option<&str>, max: usize) -> Result<usize, ()> {
    match raw {
        None => Ok(1),
        Some(text) => match text.trim().parse::<usize>() {
            Ok(n) if (1..=max).contains(&n) => Ok(n),
            _ => Err(()),
        },
    }
}

/// Append, to `out`, the carried cells that cover the next columns.
fn take_pending(out: &mut Vec<String>, pending: &mut [Option<(String, usize)>]) -> usize {
    let mut taken = 0;
    while let Some(slot) = pending.get_mut(out.len()) {
        let Some((text, left)) = slot.as_mut() else {
            break;
        };
        out.push(text.clone());
        taken += 1;
        *left -= 1;
        if *left == 0 {
            *slot = None;
        }
    }
    taken
}

/// Expand `rowspan` and `colspan` so each row lists the cell that covers each
/// column, repeating the spanning cell's text. Never allocates more than
/// `MAX_COLSPAN` columns per cell nor carries a span for more than
/// `MAX_ROWSPAN` rows.
fn expand_spans(raw: &[Vec<RawCell>]) -> Expanded {
    let total_rows = raw.len();
    // Per column: the text still to repeat and how many more rows to repeat it.
    let mut pending: Vec<Option<(String, usize)>> = Vec::new();
    let mut grid = Vec::with_capacity(total_rows);
    let mut repeated_cells = 0;
    let mut unresolved = Vec::new();
    for (row_index, row) in raw.iter().enumerate() {
        let mut out: Vec<String> = Vec::new();
        let mut bad = false;
        for cell in row {
            repeated_cells += take_pending(&mut out, &mut pending);
            let col = out.len();
            let rowspan = span_value(cell.rowspan.as_deref(), MAX_ROWSPAN).unwrap_or_else(|()| {
                bad = true;
                1
            });
            let colspan = span_value(cell.colspan.as_deref(), MAX_COLSPAN).unwrap_or_else(|()| {
                bad = true;
                1
            });
            // A span running past the last row is clipped, and reported.
            let rows_left = total_rows - row_index;
            let rowspan = if rowspan > rows_left {
                bad = true;
                rows_left
            } else {
                rowspan
            };
            if pending.len() < col + colspan {
                pending.resize(col + colspan, None);
            }
            for offset in 0..colspan {
                out.push(cell.text.clone());
                if offset > 0 {
                    repeated_cells += 1;
                }
                if rowspan > 1
                    && let Some(slot) = pending.get_mut(col + offset)
                {
                    *slot = Some((cell.text.clone(), rowspan - 1));
                }
            }
        }
        repeated_cells += take_pending(&mut out, &mut pending);
        if bad {
            unresolved.push(row_index);
        }
        grid.push(out);
    }
    Expanded {
        grid,
        repeated_cells,
        unresolved,
    }
}

/// The portal client: one listing page or one dataset page at a time.
///
/// # Why the crawl is not here
///
/// A full catalogue crawl is 231 requests and roughly 10.6 MiB against a
/// ministry website. That belongs to the server, which caches it, rather than
/// to a client method any caller could invoke in a loop.
#[derive(Debug)]
pub struct InterieurClient {
    http: PortalClient,
    /// Where listing and dataset pages are fetched from: the portal's root, or a test's
    /// local copy of it.
    root: Url,
}

impl InterieurClient {
    /// The HTTP client underneath, for tests that check what it reports to.
    #[cfg(test)]
    pub(crate) fn portal_client(&self) -> &PortalClient {
        &self.http
    }

    /// Build a client for the interior ministry's host.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`] if the client cannot be built.
    pub fn new() -> Result<Self, CrawlError> {
        // The default 5 rps stands: this portal has never been characterised, so
        // the guessed rate is the honest one. It is also a small government CMS,
        // and the crawl below is the heaviest thing this family does to any host.
        Self::with_config(PortalClientConfig::default())
    }

    /// Build a client with explicit transport settings — in practice, the default
    /// ones with the server's observer attached, so its retries are counted.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_config(config: PortalClientConfig) -> Result<Self, CrawlError> {
        Ok(Self {
            http: PortalClient::for_host(HOST, HostAllowlist::portal_family(), config)?,
            root: Self::base()?,
        })
    }

    /// Build a client over an HTTP client and root the caller chose.
    ///
    /// For a test that serves the ministry's pages from a local socket in plain HTTP, as
    /// `CkanClient::over` is for the CKAN servers. Listing and dataset pages are fetched
    /// from the same paths under `root` as under the portal's. File links are still
    /// resolved against [`Self::base`], the portal's own host: they are returned, never
    /// fetched.
    #[must_use]
    pub fn over(http: PortalClient, root: Url) -> Self {
        Self { http, root }
    }

    /// Fetch one listing page, one-based.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Http`], [`CrawlError::NotText`], or
    /// [`CrawlError::SoftNotFound`] when the page number is past the end — the
    /// portal answers 200 with its home page rather than 404 for some
    /// out-of-range routes.
    pub async fn listing_page(&self, page: usize) -> Result<String, CrawlError> {
        self.listing_page_in(Locale::French, page).await
    }

    /// Fetch one listing page in one locale, one-based.
    ///
    /// # Errors
    ///
    /// As [`listing_page`](Self::listing_page).
    pub async fn listing_page_in(&self, locale: Locale, page: usize) -> Result<String, CrawlError> {
        // GET, never HEAD: this server resets HEAD requests. Recorded in
        // issue #33 and unchanged since.
        // Path-absolute, so they replace the root's path: a relative `page:2` would
        // parse as a URL with the scheme `page`.
        let path = listing_path(locale);
        let url = if page <= 1 {
            self.root.join(&path)?
        } else {
            self.root.join(&format!("{path}/page:{page}"))?
        };
        self.text(&url).await
    }

    /// Fetch one dataset's page.
    ///
    /// # Errors
    ///
    /// As [`listing_page`](Self::listing_page). A slug the portal does not know
    /// yields [`CrawlError::SoftNotFound`] rather than a 404.
    pub async fn dataset_page(&self, slug: &str) -> Result<String, CrawlError> {
        self.dataset_page_in(Locale::French, slug).await
    }

    /// Fetch one dataset's page in a chosen locale.
    ///
    /// The slug is checked against `is_dataset_slug` before any request, so `../x` or
    /// `a/b` cannot reshape the path.
    ///
    /// Only reached for the datasets whose French page is a
    /// [`FRENCH_PLACEHOLDER`]; the catalogue this server indexes is the French
    /// one and that is not changed by this method existing.
    ///
    /// # Errors
    ///
    /// As [`dataset_page`](Self::dataset_page).
    pub async fn dataset_page_in(&self, locale: Locale, slug: &str) -> Result<String, CrawlError> {
        if !is_dataset_slug(slug) {
            return Err(CrawlError::InvalidArgument {
                what: format!(
                    "`{slug}` is not a dataset slug; they are lowercase letters, digits and hyphens"
                ),
            });
        }
        let url = self
            .root
            .join(&format!("/{}/catalog/{slug}", locale.path()))?;
        self.text(&url).await
    }

    /// The base every relative link on this portal resolves against.
    ///
    /// # Errors
    ///
    /// [`CrawlError::Url`] if the constant stops being a URL, which would be a
    /// bug here rather than upstream.
    pub fn base() -> Result<Url, CrawlError> {
        Ok(Url::parse(&format!("https://{HOST}/"))?)
    }

    async fn text(&self, url: &Url) -> Result<String, CrawlError> {
        let bytes = self.http.get_bytes(url).await?;
        String::from_utf8(bytes).map_err(|_| CrawlError::NotText {
            host: HOST.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// The client builds listing URLs from its root and [`LISTING_PATH`]; against the
    /// portal's root that must be exactly the published [`LISTING_PAGE`].
    #[test]
    fn the_listing_path_is_the_listing_pages_path() {
        let joined = InterieurClient::base().unwrap().join(LISTING_PATH).unwrap();
        assert_eq!(joined.as_str(), LISTING_PAGE);
        let second = InterieurClient::base()
            .unwrap()
            .join(&format!("{LISTING_PATH}/page:2"))
            .unwrap();
        assert_eq!(second.as_str(), format!("{LISTING_PAGE}/page:2"));
        let arabic = InterieurClient::base()
            .unwrap()
            .join(&listing_path(Locale::Arabic))
            .unwrap();
        assert_eq!(arabic.as_str(), LISTING_PAGE_AR);
        assert_eq!(listing_path(Locale::French), LISTING_PATH);
    }

    /// The Arabic listing, recorded on 2026-12-11, parses with the French listing's
    /// parser: the same markup, Arabic titles, the same slugs, and a total its own
    /// paginator states in Arabic (TOOL-18).
    #[test]
    fn the_arabic_listing_parses_like_the_french_one() {
        let html = include_str!("../fixtures/interieur-listing-ar-2026-12-11.html");
        let rows = parse_listing(html).expect("the Arabic listing parses");
        assert_eq!(rows.len(), ROWS_PER_PAGE);
        assert!(
            rows.iter().all(|row| row
                .title
                .chars()
                .any(|c| ('\u{600}'..='\u{6FF}').contains(&c))),
            "{rows:?}"
        );
        assert!(
            rows.iter()
                .any(|row| row.slug
                    == "rapport-du-second-trimestre-2022-sur-l-acces-a-l-information")
        );
        assert_eq!(stated_total(html), Some(EXPECTED_DATASETS));
    }

    const LISTING: &str = include_str!("../fixtures/interieur-listing-2026-08-15.html");
    const DETAIL: &str = include_str!("../fixtures/interieur-detail-2026-08-15.html");
    const SOFT_404: &str = include_str!("../fixtures/interieur-soft-404-2026-08-15.html");
    /// A detail page whose data table carries no `id`.
    ///
    /// `annuaire-des-municipalites`, the directory of every Tunisian
    /// municipality, recorded 2026-08-17. Four of the portal's 210 pages look
    /// like this and every one of them was reported as metadata-only.
    const UNTAGGED: &str = include_str!("../fixtures/interieur-untagged-table-2026-08-17.html");
    /// A detail page that carries a separate one-row **totals** table.
    ///
    /// `nombre-d-accidents-victimes-par-gouvernorat-2010`, recorded 2026-08-17.
    /// Its marked table holds 24 governorate rows; a second, unmarked table in
    /// the same container holds only `Total | 8924 | 1208 | 12495`. About a
    /// third of the portal's pages look like this, and they are why the
    /// `div.datas` fallback must not become the primary selector.
    const TOTALS: &str = include_str!("../fixtures/interieur-totals-table-2026-08-17.html");
    /// A detail page whose column names live in a `<thead>` of `<th>` cells.
    ///
    /// `delegations-par-gouvernorats-de-la-republique`, recorded 2026-08-17.
    const THEAD: &str = include_str!("../fixtures/interieur-delegations-listed-2026-08-17.html");
    /// A detail page whose French version has not been written yet.
    ///
    /// `secteurs-territoriaux-par-gouvernorat-et-delegation`, recorded
    /// 2026-08-17. Its Arabic page carries 274 rows, one per delegation; this
    /// one carries a sentence saying the translation is not written yet.
    const PLACEHOLDER: &str =
        include_str!("../fixtures/interieur-french-placeholder-2026-08-17.html");
    /// The Arabic page of the same dataset, which does carry the data.
    const ARABIC: &str = include_str!("../fixtures/interieur-arabic-imadas-2026-08-17.html");

    fn base() -> Url {
        Url::parse("https://opendata.interieur.gov.tn/").unwrap()
    }

    #[test]
    fn a_listing_page_yields_ten_datasets() {
        let rows = parse_listing(LISTING).expect("the recorded listing parses");
        assert_eq!(rows.len(), ROWS_PER_PAGE);
    }

    #[test]
    fn a_row_whose_slug_is_not_a_slug_is_dropped_from_the_listing() {
        // The first row's title anchor now points at a path that is not a slug.
        let bad = LISTING.replacen(
            "href=\"/fr/catalog/rapport-du-second-trimestre-2022-sur-l-acces-a-l-information\"",
            "href=\"/fr/catalog/Not_A_Slug\"",
            1,
        );
        assert_ne!(bad, LISTING, "the fixture row to corrupt is present");
        let rows = parse_listing(&bad).expect("the rest of the page parses");
        assert_eq!(rows.len(), ROWS_PER_PAGE - 1);
        assert!(rows.iter().all(|r| is_dataset_slug(&r.slug)));
    }

    #[test]
    fn a_page_whose_every_slug_is_refused_is_empty_not_a_changed_shape() {
        let bad = LISTING.replace("href=\"/fr/catalog/", "href=\"/fr/catalog/Not_A_Slug/");
        let rows = parse_listing(&bad).expect("a listing whose rows were all dropped");
        assert!(rows.is_empty());
    }

    #[test]
    fn the_slug_rule_refuses_what_could_reshape_a_path() {
        for bad in ["", "../x", "a/b", "A", "a b", "a%2Fb", "a?x=1", "é"] {
            assert!(!is_dataset_slug(bad), "`{bad}`");
        }
        assert!(is_dataset_slug("rapport-2022-a"));
    }

    #[tokio::test]
    async fn dataset_page_in_refuses_a_bad_slug_without_a_request() {
        // A client pointed at nothing reachable: were a request made, the failure would be
        // `Http`, not `InvalidArgument`.
        let client = InterieurClient::new().expect("client builds");
        for bad in ["../x", "a/b", ""] {
            let err = client
                .dataset_page_in(Locale::French, bad)
                .await
                .expect_err("refused");
            assert!(
                matches!(err, CrawlError::InvalidArgument { .. }),
                "`{bad}`: {err}"
            );
        }
    }

    #[test]
    fn the_portal_states_its_own_total_and_it_is_the_one_recorded() {
        // Preferred over counting rows: the page caps at ten, so a row count
        // describes the page rather than the catalogue.
        assert_eq!(stated_total(LISTING), Some(EXPECTED_DATASETS));
    }

    #[test]
    fn metadata_segments_are_read_by_icon_and_not_by_position() {
        // The strip carries six segments when a temporal coverage exists and
        // five when it does not. Indexing by position reads the producer as the
        // geographic coverage on every row that omits one, which is 35 of 210.
        let rows = parse_listing(LISTING).expect("parses");
        let first = rows.first().expect("a first row");
        assert_eq!(first.dataset_type.as_deref(), Some("Documents"));
        assert_eq!(first.producer.as_deref(), Some("Ministère de l'Intérieur"));
        assert_eq!(first.geographic_coverage.as_deref(), Some("Tunisie"));
        assert!(
            first
                .temporal_coverage
                .as_deref()
                .is_some_and(|t| t.contains("2022")),
            "{:?}",
            first.temporal_coverage
        );
    }

    #[test]
    fn the_export_link_beside_every_title_is_not_mistaken_for_the_dataset() {
        // Each row carries two `/fr/catalog/` anchors: the title and a dead
        // export link. Taking the first anchor blindly would work; taking any
        // anchor would produce `export/<slug>%3Fformat%3Dxml` as a slug.
        let rows = parse_listing(LISTING).expect("parses");
        for row in &rows {
            assert!(!row.slug.contains("export"), "{}", row.slug);
            assert!(!row.slug.contains('%'), "{}", row.slug);
        }
    }

    #[test]
    fn infographie_variants_are_discarded_rather_than_crawled() {
        // 142 of the 352 links on the listing pages are a row's own slug with
        // `/infographie:1` appended, and the response is the same page. Keeping
        // them would add 142 requests per crawl and 142 duplicate datasets.
        let rows = parse_listing(LISTING).expect("parses");
        assert!(rows.iter().all(|r| !r.slug.contains("infographie")));
        let unique: std::collections::BTreeSet<&String> = rows.iter().map(|r| &r.slug).collect();
        assert_eq!(unique.len(), rows.len(), "slugs must not repeat");
    }

    #[test]
    fn the_home_page_returned_for_an_unknown_route_is_refused() {
        // The portal answers HTTP 200 for routes it does not recognise, with a
        // complete Arabic listing. Every size, language and link-count
        // heuristic passes on it; only the route echo does not.
        assert!(is_soft_404(SOFT_404));
        assert!(!is_soft_404(LISTING));
        assert!(!is_soft_404(DETAIL));

        let refused = parse_listing(SOFT_404).expect_err("the home page is not a listing");
        assert!(
            matches!(refused, CrawlError::SoftNotFound { .. }),
            "{refused:?}"
        );

        let refused = parse_detail(SOFT_404, "anything", &base())
            .expect_err("the home page is not a dataset");
        assert!(
            matches!(refused, CrawlError::SoftNotFound { .. }),
            "{refused:?}"
        );
    }

    /// #293: the home page is identified by its navigation anchors, so a real
    /// page that merely quotes `/pages/` is not refused.
    #[test]
    fn a_real_detail_page_that_quotes_the_marker_is_still_a_dataset() {
        let quoted = DETAIL.replacen("</td>", " voir /pages/categorie:1 </td>", 1);
        assert!(quoted.contains("/pages/"));
        assert!(!is_soft_404(&quoted));
        let detail = parse_detail(&quoted, "recorded", &base()).expect("still a dataset");
        assert!(!detail.title.is_empty());
    }

    #[test]
    fn a_real_listing_page_with_the_marker_in_a_cell_still_parses() {
        let quoted = LISTING.replacen("</td>", " /pages/categorie:1 </td>", 1);
        assert!(quoted.contains("/pages/"));
        let rows = parse_listing(&quoted).expect("still a listing");
        assert_eq!(rows.len(), ROWS_PER_PAGE);
    }

    /// The home page is still recognised if the portal writes its navigation links as absolute
    /// addresses, and a real page with a few such links is not taken for it.
    #[test]
    fn absolute_navigation_links_count_like_relative_ones() {
        let nav = |n: usize| {
            let links: String = (0..n)
                .map(|i| {
                    format!("<a href=\"https://opendata.interieur.gov.tn/pages/type:{i}\">x</a>")
                })
                .collect();
            format!("<html><body>{links}</body></html>")
        };
        assert!(is_soft_404(&nav(SOFT_404_NAV_ANCHORS)));
        assert!(!is_soft_404(&nav(SOFT_404_NAV_ANCHORS - 1)));
        assert!(!is_soft_404(
            "<a href=\"https://x.example/other/pages/a\">x</a>"
        ));
    }

    /// The structural check is true for the recorded home page and false for
    /// every other recorded interior fixture.
    #[test]
    fn the_soft_404_check_separates_every_recorded_fixture() {
        let fixtures: [(&str, &str, bool); 12] = [
            ("soft-404", SOFT_404, true),
            ("listing", LISTING, false),
            (
                "listing-ar",
                include_str!("../fixtures/interieur-listing-ar-2026-12-11.html"),
                false,
            ),
            ("detail", DETAIL, false),
            ("untagged", UNTAGGED, false),
            ("totals", TOTALS, false),
            ("thead", THEAD, false),
            ("placeholder", PLACEHOLDER, false),
            ("arabic", ARABIC, false),
            (
                "capitals",
                include_str!("../fixtures/interieur-capitals-2026-08-17.html"),
                false,
            ),
            (
                "counted",
                include_str!("../fixtures/interieur-delegations-counted-2026-08-17.html"),
                false,
            ),
            (
                "imadas",
                include_str!("../fixtures/interieur-imadas-counted-2026-08-17.html"),
                false,
            ),
        ];
        for (name, html, expected) in fixtures {
            assert_eq!(is_soft_404(html), expected, "{name}");
        }
    }

    #[test]
    fn a_detail_page_yields_its_metadata_keyed_by_icon() {
        let detail = parse_detail(DETAIL, "recorded", &base()).expect("the detail page parses");
        assert!(!detail.title.is_empty());
        assert!(
            detail.fields.len() >= 5,
            "expected the #infodata rows, got {:?}",
            detail.fields
        );
        assert!(
            detail.fields.iter().all(|(k, _)| !k.is_empty()),
            "every field needs a key"
        );
    }

    /// A page whose data table carries no `id` still yields its rows.
    ///
    /// The regression this exists for shipped: `parse_detail` selected
    /// `table[id^='datatable']`, four of the portal's 210 pages publish a real
    /// table with no `id`, and `get_interior_dataset` told callers *"this
    /// dataset's page publishes neither a table nor a file; the portal holds
    /// only its metadata"* — for the directory of every Tunisian municipality.
    ///
    /// Telling a model, with confidence, that published data does not exist is
    /// the failure this whole crate is written to avoid, so the assertion is on
    /// the row count rather than on "a table was found": a fallback that
    /// returned the *metadata* table would satisfy the weaker form.
    #[test]
    fn a_data_table_with_no_id_is_still_found() {
        let detail = parse_detail(UNTAGGED, "annuaire-des-municipalites", &base())
            .expect("the recorded page parses");

        let table = detail.tables.first().unwrap_or_else(|| {
            panic!(
                "no table found on a page that publishes 262 rows of them — this is the \
                 defect, and the server reports it to a model as `the portal holds only \
                 its metadata`"
            )
        });

        assert!(
            table.rows.len() > 200,
            "found a table with {} rows; the municipality directory has 262, so this is \
             probably the two-column metadata strip rather than the data",
            table.rows.len()
        );
        assert!(
            table.header.len() >= 4,
            "the data table is five columns wide; {:?} looks like the metadata strip",
            table.header
        );
    }

    /// And the fallback does not fire on a page that already worked.
    ///
    /// The tempting repair was to select every `<table>` under `div.datas`.
    /// Measured across 26 real pages, that adds the separate one-row totals
    /// table — `Total | 8924 | 1208 | 12495` — to about a third of them, as a
    /// second table whose header is the totals row. Fixing four pages by
    /// changing what two hundred working ones return is the same defect facing
    /// the other way.
    #[test]
    fn the_fallback_is_only_reached_when_the_marked_selector_finds_nothing() {
        // `DETAIL` alone cannot prove this — it carries no totals table, so the
        // wrong fix passes against it. The first version of this guard did
        // exactly that and caught nothing. `TOTALS` is a page that exhibits the
        // hazard.
        let detail = parse_detail(TOTALS, "recorded", &base()).expect("parses");
        assert_eq!(
            detail.tables.len(),
            1,
            "expected only the marked table; the fallback fired alongside the primary \
             selector and picked up the one-row totals table as a second dataset. \
             Found: {:?}",
            detail
                .tables
                .iter()
                .map(|t| (t.header.clone(), t.rows.len()))
                .collect::<Vec<_>>()
        );

        let table = detail.tables.first().expect("the marked table");
        assert!(
            table.rows.len() > 20,
            "the marked table covers 24 governorates; {} rows means the totals table \
             was taken instead of it",
            table.rows.len()
        );
    }

    /// ISS-12: the totals table is not a dataset table, and it is not dropped either.
    #[test]
    fn the_totals_table_beside_the_data_is_returned_as_published() {
        let detail = parse_detail(TOTALS, "recorded", &base()).expect("parses");
        assert_eq!(
            detail.tables.len(),
            1,
            "the totals are not a second dataset table"
        );
        assert_eq!(detail.totals.len(), 1, "{:?}", detail.totals);
        let row = detail.totals.first().expect("the totals row");
        assert!(
            row.first()
                .is_some_and(|label| label.to_lowercase().contains("total")),
            "{row:?}"
        );
        assert!(row.iter().skip(1).all(|cell| !cell.is_empty()), "{row:?}");
        // A page with no totals table has none, and the fallback page takes every
        // table as data, as before.
        assert!(
            parse_detail(DETAIL, "recorded", &base())
                .expect("parses")
                .totals
                .is_empty()
        );
    }

    #[test]
    fn a_tables_header_and_rows_come_back_exactly_as_published() {
        let detail = parse_detail(DETAIL, "recorded", &base()).expect("parses");
        let table = detail
            .tables
            .first()
            .expect("the recorded page has a table");
        assert!(!table.header.is_empty());
        assert!(!table.rows.is_empty());
        // Nothing is renamed, so a header cell that is empty upstream stays
        // empty here rather than becoming `column_3`.
        assert!(table.rectangular, "the recorded table is rectangular");
        assert!(!table.header_is_uncertain);
    }

    /// What `header_is_uncertain` tests is a single row, and nothing else (#294): the same
    /// first row is flagged alone and not flagged once a second row follows it.
    #[test]
    fn header_uncertainty_is_exactly_the_single_row_condition() {
        let page = |body: &str| {
            format!(
                "<html><body><div class=\"datas\"><table id=\"datatable1\">{body}</table>\
                 </div></body></html>"
            )
        };
        let one = "<tr><td>Différence</td><td>-152</td><td>-21</td></tr>";
        let single = parse_detail(&page(one), "synthetic", &base()).expect("parses");
        let table = single.tables.first().expect("a table");
        assert!(table.rows.is_empty() && table.header_is_uncertain);

        let two = format!("{one}<tr><td>Total</td><td>-5</td><td>-6</td></tr>");
        let multi = parse_detail(&page(&two), "synthetic", &base()).expect("parses");
        let table = multi.tables.first().expect("a table");
        assert_eq!(table.rows.len(), 1);
        assert!(
            !table.header_is_uncertain,
            "a headerless two-row table is outside the check, as the field's documentation says"
        );
    }

    /// Column names in a `<thead>` are column names, not the first row of data.
    ///
    /// Selecting only `td` skipped the `<th>` header row, so this page reported
    /// its columns as `["Carthage – La Médina – …", "21", "Tunis"]` — a whole
    /// delegation list published as a column name — and lost Tunis from the
    /// rows. `header_is_uncertain` cannot catch it: that flag fires when no
    /// rows are left, and 23 remained.
    #[test]
    fn column_names_in_a_thead_are_read_as_column_names() {
        let detail = parse_detail(THEAD, "recorded", &base()).expect("parses");
        let table = detail.tables.first().expect("a data table");

        assert_eq!(
            table.header,
            vec!["Délégations", "Nbre", "Gouvernorat"],
            "the `<thead>` row is the header"
        );
        assert_eq!(
            table.rows.len(),
            24,
            "all 24 governorates are rows, including the one that used to be eaten as a header"
        );
        assert_eq!(
            table
                .rows
                .first()
                .and_then(|r| r.get(2))
                .map(String::as_str),
            Some("Tunis")
        );
    }

    /// "No data" and "no French data" are different answers.
    ///
    /// Five of the 210 pages publish neither a table nor a file in French while
    /// their Arabic page carries a real table. Reporting those as a dataset the
    /// ministry holds no data for is the same failure as the missing-`id`
    /// tables, one layer up.
    #[test]
    fn a_page_that_says_its_french_version_is_missing_is_not_a_page_without_data() {
        let placeholder = parse_detail(PLACEHOLDER, "recorded", &base()).expect("parses");
        assert!(placeholder.tables.is_empty() && placeholder.files.is_empty());
        assert!(
            placeholder.french_only_placeholder,
            "the page says its French version is not available yet, and that has to reach \
             the caller — otherwise it is indistinguishable from a dataset with no data"
        );

        for (name, html) in [("detail", DETAIL), ("untagged", UNTAGGED), ("thead", THEAD)] {
            assert!(
                !parse_detail(html, "recorded", &base())
                    .expect("parses")
                    .french_only_placeholder,
                "{name} carries real French data and must not be flagged"
            );
        }
    }

    /// The Arabic page of a French placeholder carries the data.
    ///
    /// This is the pair the whole locale fallback exists for: the French page
    /// says the translation is not written, and the Arabic one holds 274
    /// delegation rows. If the Arabic page ever stopped parsing, the fallback
    /// would silently return the French emptiness again.
    #[test]
    fn the_arabic_page_of_a_placeholder_dataset_carries_the_table() {
        let arabic = parse_detail_in(ARABIC, "recorded", &base(), Locale::Arabic).expect("parses");

        assert_eq!(arabic.locale, Locale::Arabic);
        let table = arabic
            .tables
            .first()
            .expect("the Arabic page publishes a data table");
        assert_eq!(
            table.rows.len(),
            274,
            "one row per delegation — the figure that corroborates 274 over 264"
        );
        assert!(
            table.header.iter().any(|c| c.chars().any(is_arabic_letter)),
            "the column names are the portal's own and are Arabic: {:?}",
            table.header
        );

        // Read in Arabic, so it must not also be flagged as a placeholder —
        // that flag is about the *French* page and would produce two
        // contradictory caveats on one result.
        assert!(
            !arabic.french_only_placeholder,
            "the Arabic page carries no French-placeholder sentence"
        );
    }

    /// Named for #292: the governorate column survives a `rowspan`.
    #[test]
    #[allow(clippy::indexing_slicing)]
    fn delegation_rows_inside_a_governorate_group_carry_the_governorate() {
        let arabic = parse_detail_in(ARABIC, "recorded", &base(), Locale::Arabic).expect("parses");
        let table = arabic.tables.first().expect("a table");
        assert!(table.rectangular, "every row has the header's width");
        assert!(table.rows.iter().all(|r| r.len() == table.header.len()));
        assert!(table.unresolved_rows.is_empty());
        // 24 governorate groups: each group's first row is published in full,
        // every other cell of the first column is repeated.
        assert_eq!(table.repeated_cells, 250);
        // The second row of the first group repeats the first row's governorate.
        assert_eq!(table.rows[1][0], table.rows[0][0]);
        assert_eq!(table.rows[1].len(), 4);
        let first_group = 21;
        assert_eq!(table.rows[first_group - 1][0], table.rows[0][0]);
        assert_ne!(
            table.rows[first_group][0], table.rows[0][0],
            "the next group"
        );
    }

    #[test]
    fn tables_without_spans_parse_as_before() {
        for html in [
            DETAIL,
            TOTALS,
            THEAD,
            include_str!("../fixtures/interieur-capitals-2026-08-17.html"),
            include_str!("../fixtures/interieur-delegations-counted-2026-08-17.html"),
            include_str!("../fixtures/interieur-imadas-counted-2026-08-17.html"),
        ] {
            let detail = parse_detail_in(html, "x", &base(), Locale::French).expect("parses");
            for table in &detail.tables {
                assert_eq!(table.repeated_cells, 0);
                assert!(table.unresolved_rows.is_empty());
                assert!(table.rectangular);
            }
        }
    }

    fn one_table(rows: &str) -> DataTable {
        let html = format!(
            "<html><body><div class=\"datas\"><table id=\"datatable\">{rows}</table></div></body></html>"
        );
        let detail = parse_detail_in(&html, "x", &base(), Locale::French).expect("parses");
        detail.tables.into_iter().next().expect("a table")
    }

    #[test]
    #[allow(clippy::indexing_slicing)]
    fn a_span_past_the_last_row_is_reported_and_clipped() {
        let table = one_table(
            "<tr><th>a</th><th>b</th></tr>\
             <tr><td rowspan=\"5\">g</td><td>1</td></tr>\
             <tr><td>2</td></tr>",
        );
        assert_eq!(table.unresolved_rows, vec![0]);
        assert_eq!(table.rows[1], vec!["g".to_owned(), "2".to_owned()]);
    }

    #[test]
    fn an_unfittable_span_leaves_the_table_ragged() {
        let table = one_table(
            "<tr><th>a</th><th>b</th></tr>\
             <tr><td>x</td><td>1</td><td>extra</td></tr>",
        );
        assert!(!table.rectangular);
    }

    #[test]
    #[allow(clippy::indexing_slicing)]
    fn an_extreme_rowspan_is_not_expanded() {
        let table = one_table(
            "<tr><th>a</th><th>b</th></tr>\
             <tr><td rowspan=\"999999999999\">g</td><td colspan=\"4000000000\">1</td></tr>\
             <tr><td>2</td></tr>",
        );
        assert_eq!(table.unresolved_rows, vec![0]);
        assert!(table.rows.len() == 2 && table.rows[0].len() <= 2);
        assert_eq!(table.rows[1], vec!["2".to_owned()]);
        assert!(!table.rectangular);
    }

    fn is_arabic_letter(c: char) -> bool {
        ('\u{600}'..='\u{6FF}').contains(&c)
    }

    /// The `<th>` fix must not add a cell to a page that already parsed.
    ///
    /// No sampled page puts a `<th>` inside `<tbody>`, so this is what that
    /// measurement is worth in the tree: the three pages recorded before the
    /// fix still parse to the same widths.
    #[test]
    fn including_th_cells_changes_nothing_on_a_page_that_uses_only_td() {
        for (name, html) in [
            ("detail", DETAIL),
            ("untagged", UNTAGGED),
            ("totals", TOTALS),
        ] {
            let detail = parse_detail(html, "recorded", &base()).expect("parses");
            for table in &detail.tables {
                assert!(
                    table.rows.iter().all(|r| r.len() <= table.header.len()),
                    "{name}: a row grew wider than its header, so a `<th>` was picked up \
                     inside the body"
                );
            }
        }
    }

    #[test]
    fn a_files_format_comes_from_its_suffix_and_never_from_its_directory() {
        // Four files exist across the whole recorded corpus and they falsify two
        // tempting rules at once:
        //
        //   /content/pdf/2014/budget-2014.pdf
        //   /content/pdf/2021/rapport-acces-information.pdf
        //   /content/doc/2021/rapport-acces-information-t2.pdf   <- PDF under /doc/
        //   /content/doc/unités-spécialisées.pdf                 <- no year, raw UTF-8
        //
        // So the directory does not encode the format, and the path is not
        // `/content/<segment>/<year>/`. Only the suffix is load-bearing.
        let page = r#"<html><body>
            <a href="/content/doc/unités-spécialisées.pdf">Télécharger</a>
            <a href="/content/doc/2021/rapport-acces-information-t2.pdf">Télécharger</a>
        </body></html>"#;
        let detail = parse_detail(page, "recorded", &base()).expect("parses");

        assert_eq!(detail.files.len(), 2);
        let first = detail.files.first().expect("two files were parsed");
        for file in &detail.files {
            assert_eq!(
                file.extension.as_deref(),
                Some("pdf"),
                "a PDF under /content/doc/ is still a PDF: {}",
                file.url
            );
        }
        // The un-percent-encoded accents in the href must survive as a URL that
        // can actually be fetched, rather than as a string that looks right.
        assert!(
            first.url.contains("unit%C3%A9s-sp%C3%A9cialis%C3%A9es"),
            "the raw UTF-8 href must be encoded, got {}",
            first.url
        );
    }

    #[test]
    fn an_empty_document_is_a_shape_change_rather_than_an_empty_catalogue() {
        // The cardinal rule of this crate. Zero rows means the markup changed;
        // it does not mean the ministry withdrew 210 datasets.
        let err = parse_listing("<html><body><table class='table'></table></body></html>")
            .expect_err("no rows must not be success");
        assert!(matches!(err, CrawlError::ShapeChanged { .. }), "{err:?}");
    }

    /// The published date must be a date, not a date and a separator.
    ///
    /// Each breadcrumb item is
    /// `<li><a>2022/08/19</a> <span class="divider">|</span></li>`, and the selector took
    /// the `<li>` — so `published` carried a trailing `|` on every dataset the portal
    /// lists. `DatasetSummary::published` documents itself as `YYYY/MM/DD` and nothing
    /// parses it here, so the pipe travelled all the way to the caller, where it is not a
    /// parse failure but a date that will not parse.
    #[test]
    fn the_published_date_does_not_carry_the_breadcrumb_separator() {
        let rows = parse_listing(LISTING).expect("the listing parses");
        let dated: Vec<&str> = rows.iter().filter_map(|r| r.published.as_deref()).collect();
        assert!(!dated.is_empty(), "no dataset carried a published date");

        for published in &dated {
            assert!(
                !published.contains('|'),
                "`published` carried the breadcrumb divider: {published:?}"
            );
            assert!(
                published
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '/' || c == '-'),
                "`published` is documented as YYYY/MM/DD and holds {published:?}"
            );
        }
    }

    /// The metadata label must be what the page prints, not the icon beside it.
    ///
    /// `MetadataField::label` documents itself as *"The portal's own label for the
    /// field"* and held a CSS class — `icon-map-marker`, `icon-calendar`. `fetch` renders
    /// those pairs into the document a model reads, so `Couverture géographique: Tunisie`
    /// arrived as `icon-map-marker: Tunisie`.
    #[test]
    fn metadata_rows_are_keyed_by_the_label_the_portal_prints() {
        let base = url::Url::parse("https://opendata.interieur.gov.tn/").expect("base");
        let detail = parse_detail(DETAIL, "a-slug", &base).expect("the detail page parses");

        let keys: Vec<&str> = detail.fields.iter().map(|(k, _)| k.as_str()).collect();
        assert!(
            !keys.iter().any(|k| k.starts_with("icon-")),
            "a metadata row is still keyed by its icon class: {keys:?}"
        );
        // The words the page actually prints, read out of the committed fixture.
        for expected in [
            "Titre",
            "Type",
            "Catégorie",
            "Producteur de données",
            "Couverture géographique",
        ] {
            assert!(
                keys.iter().any(|k| k == &expected),
                "`{expected}` is on the page and not in the parsed fields: {keys:?}"
            );
        }
    }
}

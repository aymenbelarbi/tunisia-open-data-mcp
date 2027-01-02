//! Which hosts do resource URLs actually point at, and does the allowlist cover them?
//!
//! `tn_http::allowlist` opens with a host distribution and the sentence *"which
//! is where the list below comes from"*. That sampling was real, and it had
//! never been re-run. Nothing in the tree noticed when the catalog started
//! serving files from a host the allowlist has never heard of.
//!
//! The consequence is not subtle. A resource whose host is outside the
//! allowlist is refused by [`tn_http::HostAllowlist`] before a request is made,
//! so every download path fails on that dataset — correctly, by design, and
//! invisibly, because nothing aggregated it. The user saw one dataset that did
//! not work.
//!
//! This is the same blind spot that hid `www.marchespublics.gov.tn` behind a
//! wrong TLS profile until 2026-08-16: resource-download hosts get far less
//! attention than portal APIs, and they are where the surprises live.
//!
//! # What the first run found, 2026-08-16
//!
//! 4,495 datasets across the four CKAN portals, and **35 hosts outside the
//! allowlist carrying 221 resources**. None of them was worth adding, which is
//! a conclusion rather than an assumption — the two that looked most like real
//! data were probed directly:
//!
//! - `41.231.38.254`, 122 resources, all CKAN download URLs behind a bare IP
//!   address. It answers **HTTP 503**. Allowlisting it would buy nothing today,
//!   and an IP host cannot be verified by hostname at all — the TunTrust anchor
//!   explicitly excludes every IP address for exactly this reason. On 2026-12-11 the
//!   three catalogues that answered no longer listed it; transport's could not be
//!   checked, so it stays in `KNOWN_OUTSIDE`.
//! - `catalog.industrie.gov.tn`, 20 resources, also CKAN download URLs.
//!   nginx/1.4.6 answers **301 to the identical URL**, an infinite redirect
//!   loop. Related to issue #39, which records `data.industrie.gov.tn` as down;
//!   this host is not down so much as broken in a way that hangs naive clients.
//!
//! The other 33 divide cleanly into upstream URL corruption (a filename with a
//! scheme glued on, giving `http://guide.pdf`) and links that were never data
//! in the first place — web pages, 3D-tour embeds, a Facebook page, a My Maps
//! link, a `bit.ly` shortener, a OneDrive share and a free-webhosting domain.
//!
//! # What it asserts
//!
//! Only that no **new** host has appeared. Every host already known to be
//! outside is listed below with the reason, and the point of the list is that
//! it forces a decision rather than letting one accumulate silently. A genuinely
//! new host fails the run and has to be classified: allowlisted with evidence,
//! or recorded here with why not.
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests \
//!     --test resource_host_survey_live -- --ignored --nocapture
//! ```

#![cfg(feature = "live-tests")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use std::collections::BTreeMap;

use tn_ckan_client::{CkanClient, SearchQuery};
use tn_ckan_server::{PortalId, PortalProfile};
use tn_http::HostAllowlist;
use url::Url;

/// Page size. CKAN caps this server-side; the loop below trusts the count it
/// gets back rather than this number.
const ROWS: u32 = 1000;

/// Stop after this many pages per portal.
///
/// A backstop against a portal that reports a `count` it never satisfies, which
/// would otherwise page forever against a live public service. Ten pages at
/// `ROWS` covers every portal several times over; if one ever legitimately
/// exceeds it, the run says so rather than silently truncating.
const MAX_PAGES: u32 = 10;

/// Why a host serving resources is not in the allowlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outside {
    /// The URL is corrupt upstream: a bare filename with a scheme glued on, so
    /// `guide.pdf` became `http://guide.pdf` and the filename parses as a host.
    /// There is no host here to allowlist.
    MalformedUrl,
    /// A real host, but the link is a web page, an embed or a redirector rather
    /// than a file. Allowlisting it would not produce anything to read, and for
    /// the shorteners it would mean fetching an unknown destination.
    NotData,
    /// A file the Humanitarian Data Exchange lists and its contributor keeps. The answer gives
    /// the file's address and does not open it
    /// (`docs/02-server-specs/MCP-19-humanitarian-data-exchange-19.md`, section 12).
    KeptByContributor,
    /// A real host serving what look like real data files, which does not
    /// currently serve them. Worth re-checking; not worth allowlisting while it
    /// cannot answer.
    Unreachable,
}

/// Hosts serving resources from outside the allowlist, measured 2026-08-16, and for the
/// Humanitarian Data Exchange on 2027-01-02.
///
/// This list may shrink when upstream fixes a URL, and may grow only with a
/// reason. Nothing here is a TODO: each entry is a decision that the host
/// should not be contacted, and the reason is what a future reader needs in
/// order to overturn it.
const KNOWN_OUTSIDE: &[(&str, Outside, &str)] = &[
    (
        "41.231.38.254",
        Outside::Unreachable,
        "CKAN download URLs behind a bare IP; measured 2026-08-16, HTTP 503. Gone from \
         the three catalogues that answered on 2026-12-11; kept until transport's, which \
         held about half of its 122, can be surveyed (review CODE-13)",
    ),
    (
        "c-jemmel.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "catalog.industrie.gov.tn",
        Outside::Unreachable,
        "CKAN download URLs; measured 2026-08-16, nginx/1.4.6 returns 301 to the identical URL, an infinite redirect loop",
    ),
    (
        "my.matterport.com",
        Outside::NotData,
        "3D tour viewer, not a file",
    ),
    (
        "www.commune-enfidha.gov.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    ("www.google.com", Outside::NotData, "a My Maps viewer page"),
    (
        "www.oaca.nat.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "41.231.36.199",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "www.tunisieindustrie.gov.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    ("mpembed.com", Outside::NotData, "3D tour embed, not a file"),
    (
        "www.commune-agareb.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "www.isie.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "-.docx",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "-01.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "-02.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    ("1drv.ms", Outside::NotData, "OneDrive share link"),
    (
        "bibliotheque-cite-riadh.geojson",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "bit.ly",
        Outside::NotData,
        "link shortener; following it would fetch an unknown destination",
    ),
    (
        "commune-zriba.com.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "diagnostique.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "glycolytic-shower.000webhostapp.com",
        Outside::NotData,
        "free web hosting; not a government host",
    ),
    (
        "guide.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "monographieindustries-du-textile-et-de-lhabillement.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "monographieindustries-electriques-electroniques-et-de-lelectromenager.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "pai.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "perimetre-communal_image-copie-2.jpg",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "plaintes.csv",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "proce-verbal-beni-khiar.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "technique.pdf",
        Outside::MalformedUrl,
        "a bare filename with a scheme glued on",
    ),
    (
        "www.cnam.nat.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    ("www.facebook.com", Outside::NotData, "a Facebook page"),
    (
        "www.iort.gov.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "www.legislation.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "www.mapillary.com",
        Outside::NotData,
        "a street-imagery viewer page",
    ),
    (
        "www.ordre-medecins.org.tn",
        Outside::NotData,
        "an HTML page rather than a downloadable file",
    ),
    (
        "data.worldpop.org",
        Outside::KeptByContributor,
        "population images, 300 files on 2027-01-02",
    ),
    (
        "production-raw-data-api.s3.amazonaws.com",
        Outside::KeptByContributor,
        "map data of the Humanitarian OpenStreetMap Team, 92 files on 2027-01-02",
    ),
    (
        "www.geoboundaries.org",
        Outside::KeptByContributor,
        "boundaries as map files",
    ),
    (
        "unosat.org",
        Outside::KeptByContributor,
        "flood maps as map files",
    ),
    (
        "unosat-maps.web.cern.ch",
        Outside::KeptByContributor,
        "flood maps as map files",
    ),
    (
        "geodata-eu-central-1-kontur-public.s3.amazonaws.com",
        Outside::KeptByContributor,
        "population and boundaries as GeoPackage",
    ),
    (
        "geodata-eu-central-1-kontur-public.s3.eu-central-1.amazonaws.com",
        Outside::KeptByContributor,
        "boundaries as GeoPackage",
    ),
    (
        "hub.arcgis.com",
        Outside::KeptByContributor,
        "boundaries exported as map files",
    ),
    (
        "services5.arcgis.com",
        Outside::KeptByContributor,
        "a map layer of protected areas; the same host is open to one other organisation's path only",
    ),
    (
        "downloads.ohsome.org",
        Outside::KeptByContributor,
        "road surfaces as map files",
    ),
    (
        "s3.eidf.ac.uk",
        Outside::KeptByContributor,
        "travel times as images",
    ),
    (
        "data.geocode.earth",
        Outside::KeptByContributor,
        "boundaries as a shapefile",
    ),
    (
        "ourairports.com",
        Outside::KeptByContributor,
        "a list of airports as CSV, two files",
    ),
    (
        "covid.ourworldindata.org",
        Outside::KeptByContributor,
        "one workbook of a closed COVID-19 series",
    ),
    (
        "cerfgms-webapi.unocha.org",
        Outside::KeptByContributor,
        "one JSON list of projects for every country",
    ),
    (
        "docs.google.com",
        Outside::KeptByContributor,
        "one shared spreadsheet, whose owner the address does not name",
    ),
    (
        "drive.google.com",
        Outside::KeptByContributor,
        "shared files, whose owner the address does not name",
    ),
    (
        "cmu-delphi.github.io",
        Outside::NotData,
        "the manual of an interface, not a file",
    ),
    (
        "covidmap.umd.edu",
        Outside::NotData,
        "the manual of an interface, not a file",
    ),
    ("github.com", Outside::NotData, "a wiki page"),
    (
        "microdata.unhcr.org",
        Outside::NotData,
        "a sign-in page for records of households",
    ),
];

/// Hosts excluded by `tn_http::allowlist` itself, so seeing them is
/// confirmation rather than a finding.
///
/// The two `openbaladiati` names came off the allowlist in #209 and `www.cmam.tn` in #384;
/// `tn_http::allowlist` records why. The catalogue still links to them (900, 294 and 2
/// resources on 2026-12-21), so the survey names them here instead of reporting hosts
/// nobody has classified.
const DENIED_ON_PURPOSE: &[&str] = &[
    "www.agridata.tn",
    "agridata.tn",
    "openbaladiati.tn",
    "app.openbaladiati.tn",
    "www.cmam.tn",
];

#[tokio::test]
#[ignore = "live: pages the resource metadata of five portals"]
async fn no_new_host_has_started_serving_resources() {
    let allowlist = HostAllowlist::portal_family();
    // host -> (resource count, one example URL)
    let mut tally: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut unparseable = 0usize;
    let mut truncated = Vec::new();
    // Portals whose resources were not all read. Their hosts are missing from the tally.
    let mut unread = Vec::new();

    for portal in PortalId::ALL {
        let profile = PortalProfile::of(portal);
        let Ok(client) = CkanClient::connect(
            profile
                .client_config()
                .expect("every profile has a usable base URL"),
        )
        .await
        else {
            // A portal being down is not what this test is about. Say so and
            // carry on, rather than losing the other portals' answers.
            println!("== {portal}: could not connect, skipped");
            unread.push(portal.to_string());
            continue;
        };

        let mut seen = 0usize;
        let mut pages = 0u32;
        loop {
            let query = SearchQuery {
                rows: ROWS,
                start: u32::try_from(seen).unwrap_or(u32::MAX),
                ..SearchQuery::default()
            };
            let Ok(page) = client.package_search(&query).await else {
                println!("== {portal}: search failed at start={seen}, stopping this portal");
                unread.push(portal.to_string());
                break;
            };
            if page.results.is_empty() {
                break;
            }
            for package in &page.results {
                for resource in &package.resources {
                    if resource.url.trim().is_empty() {
                        continue;
                    }
                    match Url::parse(&resource.url)
                        .ok()
                        .and_then(|u| u.host_str().map(|h| h.trim_end_matches('.').to_lowercase()))
                    {
                        Some(host) => {
                            let entry = tally
                                .entry(host)
                                .or_insert_with(|| (0, resource.url.clone()));
                            entry.0 += 1;
                        }
                        // Relative paths and outright junk. Counted, not
                        // itemised: this test is about hosts, and a URL with no
                        // host cannot contribute one.
                        None => unparseable += 1,
                    }
                }
            }
            seen += page.results.len();
            pages += 1;
            if seen >= page.count as usize {
                break;
            }
            if pages >= MAX_PAGES {
                truncated.push(format!("{portal} (stopped at {seen} of {})", page.count));
                break;
            }
        }
        println!("== {portal}: {seen} datasets");
    }

    if unread.len() == PortalId::ALL.len() {
        println!("no portal is answering; skipping rather than failing");
        return;
    }
    assert!(
        !tally.is_empty(),
        "a portal answered and no host was found: the survey is not working, and a survey that \
         scans nothing passes silently"
    );

    println!("\n-- resource hosts --");
    let mut unclassified = Vec::new();
    for (host, (count, example)) in &tally {
        let status = if DENIED_ON_PURPOSE.contains(&host.as_str()) {
            "denied on purpose".to_owned()
        } else if allowlist.permits(host) {
            "allowed".to_owned()
        } else if let Some((_, kind, _)) = KNOWN_OUTSIDE.iter().find(|(h, _, _)| h == host) {
            format!("outside, {kind:?}")
        } else {
            unclassified.push(format!("{host} ({count} resources, e.g. {example})"));
            "UNCLASSIFIED".to_owned()
        };
        println!("  {count:>6}  {host}  [{status}]");
    }
    if unparseable > 0 {
        println!("  {unparseable:>6}  (resource URLs with no parseable host)");
    }
    // A silent cap would read as full coverage. It never should.
    for note in &truncated {
        println!("  TRUNCATED: {note}");
    }

    // Informational, never a failure: upstream fixing a URL or retiring a
    // dataset is good news, and a list that cannot shrink stops being read.
    // Only a run that read every portal can say that a host is gone.
    let gone: Vec<&str> = KNOWN_OUTSIDE
        .iter()
        .map(|(h, _, _)| *h)
        .filter(|h| unread.is_empty() && !tally.contains_key(*h))
        .collect();
    if !gone.is_empty() {
        println!("\n-- no longer seen, safe to delete from KNOWN_OUTSIDE --");
        for host in gone {
            println!("  {host}");
        }
    }

    assert!(
        unclassified.is_empty(),
        "these hosts serve resources, are outside the allowlist, and have never been \
         classified:\n  {}\n\nDecide, do not just widen. Add the host to \
         `tn_http::allowlist` with evidence in RECON, or add it to KNOWN_OUTSIDE with the \
         reason it stays out. If you do allowlist one, check its certificate too — \
         `www.marchespublics.gov.tn` needed a TLS profile as well as an allowlist entry.",
        unclassified.join("\n  ")
    );
}

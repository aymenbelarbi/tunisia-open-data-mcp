//! Do the resource URLs the national catalog publishes still return anything?
//!
//! ```sh
//! cargo test -p tn-ckan-server --features live-tests \
//!     --test resource_liveness_live -- --ignored --nocapture
//! ```
//!
//! # The gap this fills
//!
//! `resource_host_survey_live.rs` measures which **hosts** appear in resource
//! URLs and whether the allowlist covers them. It never asks whether those
//! hosts still serve the files. Both questions look like "are the downloads
//! fine"; only the second one is.
//!
//! Issue #59 recorded 1,194 dead resources on the openbaladiati host family and
//! asked whether the orphaning was general. **It is.** Measured 2026-08-17
//! across every resource URL on `catalog.data.gov.tn` — **5,137** of them, 47 hosts
//! — with a random sample of 20 per host:
//!
//! | Host | Resources | Live in sample | What it answers |
//! |---|---|---|---|
//! | `catalog.agridata.tn` | 1,627 | 18/20 | one 403, one no answer — weather |
//! | `catalog.data.gov.tn` | 1,073 | 20/20 | — |
//! | `www.openculture.gov.tn` | 710 | 20/20 | — |
//! | **`openbaladiati.tn`** | 900 | **0/20** | 404 |
//! | **`app.openbaladiati.tn`** | 294 | **0/20** | no connection — NXDOMAIN |
//! | **`data.transport.tn`** | 276 | **0/20** | 404, though its root answers 200 |
//! | **`41.231.38.254`** | 61 | **0/20** | 503 |
//! | **`agridata.tn`** | 53 | **0/20** | 404; the host itself does not answer |
//! | **`www.marchespublics.gov.tn`** | 43 | **0/20** | 404 |
//! | **`catalog.industrie.gov.tn`** | 20 | **0/20** | 301 to the identical URL |
//! | **`c-jemmel.tn`** | 20 | **0/20** | 404 |
//!
//! **1,667 of 5,137 — 32% — of this catalog's resource URLs return nothing**,
//! across eight hosts rather than one family.
//!
//! The denominator drifts by a handful between runs an hour apart — the portal is
//! live and publishing. **5,137** is the figure this file and `catalog.rs` both
//! quote; an earlier draft carried 5,131 from the first pass and the two were
//! never reconciled, which is precisely the defect this repository keeps writing
//! about, committed inside the commit that writes about it.
//!
//! # Three kinds of dead, which are not the same finding
//!
//! Lumping them together would produce a number that overstates what was lost:
//!
//! 1. **The host is gone.** `app.openbaladiati.tn` is NXDOMAIN from its own
//!    authoritative nameservers; `agridata.tn` does not answer at all;
//!    `41.231.38.254` answers 503 on everything. Data that was published and is
//!    now unreachable.
//! 2. **The host is up and the paths are not.** `data.transport.tn` returns 200
//!    at its root and 404 on all 276 of its download URLs — RECON already
//!    recorded it as "a front-end that 404s every API path", and it 404s the
//!    files too. `catalog.industrie.gov.tn` redirects each URL to itself.
//! 3. **They were never files.** `www.marchespublics.gov.tn`'s 43 are
//!    `liste-prgannuel.php?lang=ar&…` query-string pages and `c-jemmel.tn`'s 20
//!    are `index.php/ar/…` CMS pages. Calling those 63 "orphaned data" would be
//!    counting web pages as datasets.
//!
//! # One of them is recoverable, and is deliberately not recovered here
//!
//! **5 of 8 sampled `agridata.tn` URLs answer 200 when the host is corrected to
//! `catalog.agridata.tn`** — same path, same UUIDs. Roughly two thirds of those
//! 53 are alive behind a hostname the catalogue got wrong.
//!
//! This code does not rewrite them. A client that silently substitutes a host
//! the publisher did not write is inventing provenance, and the whole point of
//! `ResultEnvelope::source` is that a caller can check where a value came from.
//! The finding belongs in a caveat and in a note to the portal, not in a URL
//! rewriter.
//!
//! # What this asserts
//!
//! That the classification above still holds — in **both** directions. A host
//! recorded as serving that stops is drift worth knowing. A host recorded as
//! dead that starts answering is *better* news and equally worth knowing: it
//! would mean the fallback #59 is about has come back, and the caveats written
//! for it should come out.
//!
//! # Skipping is not passing
//!
//! The catalogue enumeration skips green if the portal does not answer, per
//! `common/mod.rs`. **A skip is not evidence the downloads work.**

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::collections::BTreeMap;

use tn_ckan_client::SearchQuery;
use tn_ckan_server::PortalId;
use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use url::Url;

mod common;

/// Hosts small enough that a sample says nothing. 20 is the smallest host in
/// the recorded table above.
const WORTH_SAMPLING: usize = 20;

/// URLs probed per host. Twelve rather than twenty: the recorded run used 20
/// and every host was unanimous, so twelve is enough to catch a flip and costs
/// a third less against government websites.
const SAMPLE: usize = 12;

/// What a host was measured to do on 2026-08-17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// **At least one** sampled URL returned a body.
    ///
    /// Not "every": these are ministry websites and a single 403 or timeout in
    /// a sample of twelve is weather. The classification this file makes is
    /// *dead or not dead*, and one body is enough to answer it. A host degrading
    /// from twelve-of-twelve to one-of-twelve is real drift that this does not
    /// catch, and the printed counts are there so a reader can see it.
    Serves,
    /// No sampled URL returned a body, from either client.
    Dead,
}

/// Hosts this test expects to serve. The dead ones are **not** listed here —
/// they are read from `tn_ckan_server::ORPHANED_HOSTS`, the list that ships.
///
/// Two hand-typed lists with nothing binding them is the defect this repository
/// exists to catch, and the first version of this file had exactly that: a
/// `RECORDED` here and an `ORPHANED_HOSTS` in `catalog.rs`, each a copy of the
/// same measurement. Deleting a host from the shipped list would have left this
/// guard still checking it and still passing, while callers stopped being warned.
const SERVING: &[&str] = &[
    "catalog.agridata.tn",
    "catalog.data.gov.tn",
    "www.openculture.gov.tn",
];

/// The full classification: the serving hosts above, plus every host the shipped
/// `ORPHANED_HOSTS` warns about.
fn recorded() -> BTreeMap<&'static str, Verdict> {
    let mut all: BTreeMap<&'static str, Verdict> =
        SERVING.iter().map(|h| (*h, Verdict::Serves)).collect();
    for (host, _) in tn_ckan_server::ORPHANED_HOSTS {
        all.insert(host, Verdict::Dead);
    }
    all
}

#[allow(
    dead_code,
    reason = "kept as the dated record the list above derives from"
)]
const RECORDED_2026_08_17: &[(&str, Verdict)] = &[
    ("catalog.agridata.tn", Verdict::Serves),
    ("catalog.data.gov.tn", Verdict::Serves),
    ("www.openculture.gov.tn", Verdict::Serves),
    ("openbaladiati.tn", Verdict::Dead),
    ("app.openbaladiati.tn", Verdict::Dead),
    ("data.transport.tn", Verdict::Dead),
    ("41.231.38.254", Verdict::Dead),
    ("agridata.tn", Verdict::Dead),
    ("www.marchespublics.gov.tn", Verdict::Dead),
    ("catalog.industrie.gov.tn", Verdict::Dead),
    ("c-jemmel.tn", Verdict::Dead),
];

/// Every resource URL the national catalog publishes, grouped by host.
async fn resource_urls_by_host(
    client: &tn_ckan_client::CkanClient,
) -> Option<BTreeMap<String, Vec<String>>> {
    let mut by_host: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut start = 0_u32;
    loop {
        let query = SearchQuery {
            rows: 200,
            start,
            ..SearchQuery::default()
        };
        let page = match client.package_search(&query).await {
            Ok(page) => page,
            Err(e) => {
                // **Not a partial answer.** Returning what had been collected so
                // far let the guard run on a prefix and then print a total as
                // though it were the catalogue — and every host past the cut-off
                // would be missing rather than reported missing. A truncated
                // enumeration is a skip.
                println!(
                    "the national catalog stopped answering at start={start} ({e}); \
                     skipping rather than classifying hosts from a partial crawl"
                );
                return None;
            }
        };
        if page.results.is_empty() {
            break;
        }
        for package in &page.results {
            for resource in &package.resources {
                if let Ok(url) = Url::parse(&resource.url)
                    && let Some(host) = url.host_str()
                {
                    by_host
                        .entry(host.to_lowercase())
                        .or_default()
                        .push(resource.url.clone());
                }
            }
        }
        start += 200;
        if u64::from(start) >= page.count {
            break;
        }
    }
    Some(by_host)
}

/// A sample of a host's URLs. Every N-th rather than the first N: the catalogue
/// is ordered by dataset, so a prefix samples one publisher. The first pass of
/// this measurement took a prefix and had to be re-run.
fn sample(urls: &[String]) -> Vec<&String> {
    // Below `SAMPLE * 2` the stride is 1 and this *is* a prefix — but it is then
    // a prefix of a list short enough that it is also most of it: 20 URLs give
    // 12 of 20. The bias the comment above is about needs a long list, and the
    // shortest host here has 20.
    let stride = (urls.len() / SAMPLE).max(1);
    urls.iter().step_by(stride).take(SAMPLE).collect()
}

/// The roots this family vendors, so a probe trusts what the family trusts.
///
/// Two portals need them: `catalog.data.gov.tn` ships an incomplete chain that
/// only the Sectigo intermediate completes, and `catalog.agridata.tn` is issued
/// under TunTrust, which no system store carries.
const SECTIGO: &[u8] =
    include_bytes!("../../tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem");
const TUNTRUST: &[u8] = include_bytes!("../../tn-http/assets/tuntrust-services-ca.pem");

/// **Does the host serve these files?** No allowlist, no scheme rule — but the
/// same trust anchors.
///
/// This is the question issue #59 asks, and answering it needs a client without
/// this family's *access policy*. It does **not** mean a client without its
/// *trust store*, and getting that wrong is how this function was written twice:
///
/// - The first version used [`PortalClient`] and reported eight hosts as
///   serving nothing, when four of those were `plaintext HTTP is not permitted`
///   and three `not in the portal allowlist` — the client refused before
///   sending a request.
/// - The second dropped to a bare `reqwest::Client` and reported
///   `catalog.data.gov.tn` and `catalog.agridata.tn` as dead, because the
///   system trust store carries neither the pinned Sectigo intermediate nor the
///   TunTrust anchor. **2,700 live resources measured as unreachable.**
/// - The third added both vendored PEMs, which fixed `catalog.data.gov.tn` and
///   **not** `catalog.agridata.tn`: its chain carries a `directoryName` name
///   constraint rustls-webpki refuses to evaluate, and `tn_http` reaches it only
///   by rebuilding the anchor's constraint set. That workaround cannot be
///   reproduced outside `tn_http`, so **no client assembled here can measure a
///   TunTrust host.**
///
/// Every one is the same mistake, and `REVERIFY-2026-08-17.md` § 0 states the
/// rule being violated: a probe that does not carry what the client carries
/// measures the prober.
///
/// The resolution is that neither instrument sees everything and their blind
/// spots do not overlap — see [`serves`].
async fn answers_at_all(urls: &[String]) -> (usize, usize) {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(25));
    for pem in [SECTIGO, TUNTRUST] {
        match reqwest::Certificate::from_pem(pem) {
            Ok(certificate) => builder = builder.add_root_certificate(certificate),
            Err(e) => panic!("a vendored root stopped parsing: {e}"),
        }
    }
    let Ok(client) = builder.build() else {
        return (0, 0);
    };
    let mut live = 0;
    let mut tried = 0;
    for url in sample(urls) {
        tried += 1;
        if let Ok(response) = client.get(url).send().await
            && response.status().is_success()
        {
            live += 1;
        }
    }
    (live, tried)
}

/// Ask both clients, and let either one settle it.
///
/// Their blind spots are disjoint, which is the only reason this works:
///
/// | | plain `http://` | a TunTrust host | allowlisted, ordinary TLS |
/// |---|---|---|---|
/// | the probe | reaches it | **cannot** — see [`answers_at_all`] | reaches it |
/// | this family | refuses: plaintext | reaches it | reaches it |
///
/// So a host counts as dead only when **both** come back empty. Taking whichever
/// answered is not a fudge: a body is a body, and the question is whether the
/// host served one, not which client asked. Both numbers are printed so a reader
/// can see which instrument answered — and where they disagree is exactly where
/// an allowlist entry or a TLS rule is doing the refusing rather than the portal.
async fn serves(host: &str, urls: &[String]) -> (usize, usize, usize, Option<String>) {
    let (live, tried) = answers_at_all(urls).await;
    let (ours, _, error) = this_family_would_fetch(host, urls).await;
    (live, tried, ours, error)
}

/// **Would this family fetch these files?** All the policy, deliberately.
///
/// The gap between this and [`answers_at_all`] is itself a finding: four of the
/// dead hosts are in the allowlist *and* would be refused before a request
/// anyway, because every one of their URLs is `http://` and only openculture
/// and INS are permitted plaintext. Those allowlist entries protect access to
/// nothing twice over.
async fn this_family_would_fetch(host: &str, urls: &[String]) -> (usize, usize, Option<String>) {
    let Ok(client) = PortalClient::for_host(
        host,
        HostAllowlist::portal_family(),
        PortalClientConfig::default(),
    ) else {
        return (
            0,
            0,
            Some("no client could be built for this host".to_owned()),
        );
    };

    let mut live = 0;
    let mut tried = 0;
    let mut first_error = None;
    for url in sample(urls) {
        let Ok(parsed) = Url::parse(url) else {
            continue;
        };
        tried += 1;
        match client.get_bytes(&parsed).await {
            Ok(bytes) if !bytes.is_empty() => live += 1,
            Ok(_) => {}
            Err(e) => {
                if first_error.is_none() {
                    first_error = Some(e.to_string());
                }
            }
        }
    }
    (live, tried, first_error)
}

/// The classification, re-run.
#[tokio::test]
#[ignore = "enumerates and samples every resource host on catalog.data.gov.tn"]
async fn every_resource_host_still_does_what_it_was_recorded_doing() {
    let Some(client) = common::connect(PortalId::DataGovTn).await else {
        return;
    };
    let Some(by_host) = resource_urls_by_host(&client).await else {
        println!("the catalogue could not be enumerated; skipping");
        return;
    };

    let total: usize = by_host.values().map(Vec::len).sum();
    println!("{total} resource URLs across {} hosts\n", by_host.len());

    let recorded = recorded();
    let mut changed = Vec::new();
    let mut unclassified = Vec::new();
    let mut dead_resources = 0;

    for (host, urls) in &by_host {
        if urls.len() < WORTH_SAMPLING {
            continue;
        }
        let (live, tried, ours, error) = serves(host, urls).await;
        let verdict = if live > 0 || ours > 0 {
            Verdict::Serves
        } else {
            Verdict::Dead
        };
        if verdict == Verdict::Dead {
            dead_resources += urls.len();
        }
        println!(
            "  probe {live:>2}/{tried:<2} · this family {ours:>2}/{tried:<2}   {:>5} resources   \
             {host:<28} {}",
            urls.len(),
            error.as_deref().unwrap_or("")
        );

        match recorded.get(host.as_str()) {
            Some(was) if *was != verdict => changed.push((host.clone(), *was, verdict, urls.len())),
            Some(_) => {}
            None => unclassified.push((host.clone(), urls.len(), verdict)),
        }
    }

    println!("\n  {dead_resources} of {total} resource URLs are on hosts serving nothing");

    assert!(
        changed.is_empty(),
        "\nA resource host changed what it does. This is a finding either way:\n\n{}\n\n\
         A host that stopped serving means more of the catalogue is now unreachable than \
         this file records. A host that *started* is better news and still needs acting on \
         — issue #59's caveats and the allowlist notes were written for a host that served \
         nothing, and they should come out rather than sit there being wrong.\n",
        changed
            .iter()
            .map(|(host, was, now, n)| format!(
                "  {host} ({n} resources): recorded {was:?}, measured {now:?}"
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );

    assert!(
        unclassified.is_empty(),
        "\nA host is carrying {WORTH_SAMPLING} or more resources and is not in RECORDED:\n\n{}\n\n\
         Classify it here with what it answers. The point of the list is that a new large \
         host forces a decision rather than accumulating silently — the same reasoning \
         `resource_host_survey_live.rs` applies to hosts the allowlist has not heard of.\n",
        unclassified
            .iter()
            .map(|(host, n, verdict)| format!("  {host} — {n} resources, measured {verdict:?}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// The `agridata.tn` resources are alive under the right hostname.
///
/// Asserted because it is the one recoverable slice, and because the recovery
/// is deliberately **not** performed by any code here — see the module note. A
/// finding that lives only in prose is the thing this repository keeps
/// discovering it cannot rely on.
#[tokio::test]
#[ignore = "samples catalog.agridata.tn with paths the catalogue published under agridata.tn"]
async fn the_agridata_apex_resources_still_answer_under_the_catalog_hostname() {
    let Some(client) = common::connect(PortalId::DataGovTn).await else {
        return;
    };
    let Some(by_host) = resource_urls_by_host(&client).await else {
        return;
    };
    let Some(urls) = by_host.get("agridata.tn") else {
        println!(
            "no resource points at the bare `agridata.tn` any more — the catalogue has \
             corrected them, and this test and its caveat can go"
        );
        return;
    };

    // `https://`, not just a host swap. The published URLs are `http://`, and
    // the first version of this test kept the scheme — which the family's own
    // client refuses for that host, so it measured 0 of 12 and blamed the
    // portal. `catalog.agridata.tn` serves TLS; that is why this family reads
    // it at all.
    let corrected: Vec<String> = urls
        .iter()
        .map(|u| {
            u.replace("http://agridata.tn/", "https://catalog.agridata.tn/")
                .replace("https://agridata.tn/", "https://catalog.agridata.tn/")
        })
        .collect();
    let (live, tried, _) = this_family_would_fetch("catalog.agridata.tn", &corrected).await;
    println!(
        "  {live}/{tried} of {} answer once the host is corrected",
        urls.len()
    );

    assert!(
        live * 2 > tried,
        "only {live} of {tried} `agridata.tn` resources answer under `catalog.agridata.tn`. \
         Recorded 2026-08-17: 5 of 8. The claim that most of this slice is recoverable is \
         what justifies naming it in a caveat rather than treating it as lost, so if it no \
         longer holds the caveat should say something else."
    );
}

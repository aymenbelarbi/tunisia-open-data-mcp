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
//!    at its root and 404 on every one of its download URLs sampled — 20 of
//!    276, the per-host probe size — RECON already
//!    recorded it as "a front-end that 404s every API path", and it 404s the
//!    files too. `catalog.industrie.gov.tn` redirects each URL to itself.
//! 3. **They were never files.** `www.marchespublics.gov.tn`'s 43 are
//!    `liste-prgannuel.php?lang=ar&…` query-string pages and `c-jemmel.tn`'s 20
//!    are `index.php/ar/…` CMS pages. Calling those 63 "orphaned data" would be
//!    counting web pages as datasets.
//!
//! # One of them is recoverable, and is deliberately not recovered here
//!
//! **24 of the 53 `agridata.tn` URLs answer 200 when the host is corrected to
//! `catalog.agridata.tn`** — same path, same UUIDs. That is **45%, counted in
//! full rather than sampled.**
//!
//! It was recorded as *"5 of 8 sampled … roughly two thirds"*, and the guard
//! written for it asserted more than half. Both came from a sample of eight.
//! Enumerating all 53 gives 24 — fewer than half, so the guard's own threshold
//! was one the population never met, and it had been passing on the luck of
//! which twelve were drawn. There are only 53; this now checks every one of
//! them and the sampling question does not arise.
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
//! Three things it did not assert until #64, each a way for it to pass while
//! the thing it names had changed:
//!
//! 1. **A serving host had only to serve one URL in twelve.** `Serves` meant
//!    *at least one body*. `catalog.agridata.tn` holds 1,627 resources, a third
//!    of this catalogue; at one-of-twelve it kept its recorded verdict and
//!    passed green with roughly 1,500 files unreachable. A host must now clear
//!    **the ratio it was itself recorded at** ([`SERVING`]), and anything
//!    between that and zero is [`Verdict::Degraded`], which matches no recorded
//!    value and therefore always fails.
//!
//!    The first version of this fix used a constant — nine of twelve — and the
//!    honest note on it was that nine was a **judgement with no evidence
//!    behind it**. It is gone. The bar is each host's own measurement, the only
//!    remaining judgement is a one-URL tolerance, and a host short of the bar is
//!    **re-sampled** before it is condemned: one bad five minutes at a ministry
//!    website is not data loss, and two independent shortfalls are.
//! 2. **A host below 20 resources was skipped, recorded or not.** Two of the
//!    hosts above sit at exactly 20, so one dropped resource stopped them being
//!    checked while `ORPHANED_HOSTS` went on warning callers about them.
//!    `WORTH_SAMPLING` now gates only hosts nobody has classified.
//! 3. **A host that left the catalogue could not be reported.** The loop walks
//!    the hosts the catalogue names, so a recorded host with nothing left is
//!    never iterated — the one flip this file promised to catch that it
//!    structurally could not see.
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
use tn_http::{HostAllowlist, HttpError, PortalClient, PortalClientConfig};
use url::Url;

mod common;

/// How many resources an **unrecorded** host needs before it has to be
/// classified. 20 is the smallest host in the recorded table above.
///
/// It gates new hosts only. Applying it to a host already in [`recorded`] is
/// the defect #64 O-3 names: a host shrinking from 20 resources to 19 stopped
/// being sampled entirely, while `ORPHANED_HOSTS` went on telling every caller
/// its files are not retrievable, with nothing left to notice if that stopped
/// being true. Two of the recorded hosts sit at exactly 20.
const WORTH_SAMPLING: usize = 20;

/// URLs probed per host. Twelve rather than twenty: the recorded run used 20
/// and every host was unanimous, so twelve is enough to catch a flip and costs
/// a third less against government websites.
const SAMPLE: usize = 12;

/// What a host was measured to do on 2026-08-17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The host served at least as much of its sample as it was recorded
    /// serving, less the one-URL tolerance in [`required_of`].
    Serves,
    /// Some of the sample answered, but materially less than recorded.
    ///
    /// **This variant is the whole of #64 O-2.** `Serves` used to mean *at
    /// least one* body, on the reasoning that the question was "dead or not
    /// dead". `catalog.agridata.tn` carries **1,627** resources — a third of
    /// this catalogue — and at one-of-twelve it would have kept a `Serves`
    /// verdict and passed green while roughly 1,500 files had become
    /// unreachable. The counts were printed for a reader to notice; nothing
    /// asserted them, and a guard that cannot fail reads as coverage.
    ///
    /// Nothing is ever *recorded* as `Degraded`. It exists to match no recorded
    /// value, so measuring it is always a failure that names both samples.
    Degraded,
    /// No sampled URL returned a body, from either client, in either sample.
    Dead,
}

/// Hosts this test expects to serve, **with the ratio each was measured at**.
///
/// The dead ones are not listed here — they are read from
/// `tn_ckan_server::ORPHANED_HOSTS`, the list that ships. Two hand-typed lists
/// with nothing binding them is the defect this repository exists to catch, and
/// the first version of this file had exactly that.
///
/// # Why a ratio and not a global floor
///
/// The first fix for #64 O-2 replaced *"at least one body"* with a constant —
/// nine of twelve — and the honest note on it was that **nine was a judgement
/// with no evidence behind it.** Two measurements existed (12/12 today, 18/20
/// on the earlier twenty-URL pass) and the constant was neither.
///
/// So the bar is each host's own measurement, and the only judgement left is
/// the one-URL tolerance in [`required_of`] — which is small enough to state in
/// a sentence and defend: *one 403 in twelve is weather*. Everything else about
/// the threshold is now data.
const SERVING: &[(&str, usize, usize)] = &[
    // Reached only by the family's client: TunTrust, which the bare probe
    // cannot evaluate. See `answers_at_all`.
    ("catalog.agridata.tn", 12, 12),
    ("catalog.data.gov.tn", 12, 12),
    ("www.openculture.gov.tn", 12, 12),
];

/// How many of `tried` a host must serve to still count as serving.
///
/// Its recorded ratio, scaled to this sample, **less one URL**. That tolerance
/// is the whole of the judgement: a single 403 or timeout against a ministry
/// website is weather, and two consecutive samples both short of the bar is
/// not — see [`serves`], which takes the second sample rather than failing on
/// the first.
///
/// Never zero: a host recorded as serving that answers nothing is `Dead`, and
/// that transition is reported by the `changed` list rather than tolerated
/// here.
fn required_of(recorded_live: usize, recorded_tried: usize, tried: usize) -> usize {
    if recorded_tried == 0 || tried == 0 {
        return 0;
    }
    // Round up before subtracting, so a recorded 18/20 asks for 11 of 12 rather
    // than 10: the rounding must not quietly widen the tolerance past one URL.
    let scaled = (recorded_live * tried).div_ceil(recorded_tried);
    scaled.saturating_sub(1).max(1)
}

/// The full classification: the serving hosts above, plus every host the shipped
/// `ORPHANED_HOSTS` warns about.
fn recorded() -> BTreeMap<&'static str, Verdict> {
    let mut all: BTreeMap<&'static str, Verdict> = SERVING
        .iter()
        .map(|(host, _, _)| (*host, Verdict::Serves))
        .collect();
    for (host, _) in tn_ckan_server::ORPHANED_HOSTS {
        let verdict = if WITHHELD_BUT_ANSWERING.contains(host) {
            Verdict::Serves
        } else {
            Verdict::Dead
        };
        all.insert(host, verdict);
    }
    all
}

/// The ratio a host was recorded serving, if it was recorded serving at all.
fn recorded_ratio(host: &str) -> Option<(usize, usize)> {
    SERVING
        .iter()
        .find(|(name, _, _)| *name == host)
        .map(|(_, live, tried)| (*live, *tried))
}

/// Recorded hosts gone from this catalogue that are still recorded, with the reason.
///
/// `41.231.38.254` left the national catalogue between 2026-12-07 and 2026-12-11. In
/// August about half its 122 resources were listed elsewhere, most likely on transport's
/// own catalogue, which has not answered since 2026-10-12. Taking it out of
/// `ORPHANED_HOSTS` on this catalogue's evidence alone would stop `access_hint` warning
/// about those URLs the day transport answers again (review CODE-13).
const LEFT_THIS_CATALOGUE: &[(&str, &str)] = &[
    (
        "41.231.38.254",
        "gone from the national catalogue by 2026-12-11; transport's, which held the rest, \
         could not be checked",
    ),
    // Kept out of the download list for want of a recorded owner (#384), not because it is
    // dead. The catalogue listed no URL on it on 2026-12-13 and one on 2026-12-21, so it may
    // be absent again; `WITHHELD_BUT_ANSWERING` records what it does when it is listed.
    (
        "www.cmam.tn",
        "withheld for ownership, not liveness; absent on 2026-12-13, one URL on 2026-12-21 (#384)",
    ),
];

/// Hosts in `ORPHANED_HOSTS` that are withheld for a reason other than liveness.
///
/// For these, a probe that answers is the recorded state and not a change. `www.cmam.tn` is
/// kept off the download list because nothing on record says who owns it (#384). On
/// 2026-12-21 the national catalogue listed one resource on it and that URL answered, which
/// this test reported as a host that had come back. It had never been recorded as down.
const WITHHELD_BUT_ANSWERING: &[&str] = &["www.cmam.tn"];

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

/// A sample spread across a host's URLs, never a prefix of them.
///
/// The catalogue is ordered by dataset, so the first N URLs of a host are one
/// publisher's. The first pass of this measurement took a prefix and had to be
/// re-run.
///
/// **Spread by index rather than by stride**, which the previous version got
/// wrong in a narrow band: `step_by(len / SAMPLE)` degenerates to a stride of 1
/// for every length below `SAMPLE * 2`, so a host with 23 URLs was sampled as
/// its first 12 — the exact bias the function exists to avoid, at exactly the
/// sizes O-3 makes newly reachable. See [`sampled_indices`] for where the
/// replacement was wrong in turn.
fn sample(urls: &[String]) -> Vec<&String> {
    sampled_indices(urls.len())
        .filter_map(|i| urls.get(i))
        .collect()
}

/// The **midpoint** of each of `take` equal buckets.
///
/// `i * len / take` — what this was first written as — starts every bucket at
/// its left edge, so index 0 is always sampled and **the last `len / take` URLs
/// never are**: for a 1,200-URL host the final hundred were structurally
/// unreachable, which is a blind spot rather than a spread. `(2i+1) * len /
/// (2 * take)` lands inside each bucket instead, so the first and last URLs are
/// as likely to be looked at as any other.
fn sampled_indices(len: usize) -> impl Iterator<Item = usize> {
    let take = SAMPLE.min(len);
    (0..take).map(move |i| (2 * i + 1) * len / (2 * take))
}

/// A second sample, taking the URLs the first one did not.
///
/// Used only when a host falls short of what it was recorded serving. Failing
/// on one twelve-URL sample would turn a ministry website's bad five minutes
/// into a red suite; failing twice will not, and a host that really has
/// degraded fails both. That is what lets [`required_of`]'s tolerance stay at a
/// single URL instead of an invented band.
///
/// # What "independent" is worth here, exactly
///
/// The first version shifted the spread by half a stride —
/// `len / (take * 2)`, which is **zero for every host under 24 URLs**. It
/// returned the identical twelve URLs, so the two samples the verdict rests on
/// were one sample run twice, and the doc calling them near-disjoint described
/// something that only happened on the large hosts. Two of the recorded hosts
/// hold exactly 20.
///
/// So this takes unsampled URLs first, and falls back to sampled ones only when
/// there are not enough left. When a host holds `SAMPLE` URLs or fewer the two
/// passes are necessarily the same URLs, and the second is then a **retry in
/// time** rather than a different selection: still a real test of weather, and
/// not a test of which URLs were picked. That is the whole of what it claims.
fn resample(urls: &[String]) -> Vec<&String> {
    let take = SAMPLE.min(urls.len());
    if take == 0 {
        return Vec::new();
    }
    let first: std::collections::BTreeSet<usize> = sampled_indices(urls.len()).collect();
    let unsampled: Vec<usize> = (0..urls.len()).filter(|i| !first.contains(i)).collect();

    let mut chosen: Vec<usize> = Vec::with_capacity(take);
    if !unsampled.is_empty() {
        let want = take.min(unsampled.len());
        for i in 0..want {
            if let Some(index) = unsampled.get((2 * i + 1) * unsampled.len() / (2 * want)) {
                chosen.push(*index);
            }
        }
    }
    chosen.sort_unstable();
    chosen.dedup();

    // Short lists: top up from the first sample rather than return fewer URLs,
    // so the two readings share a denominator and `required_of` compares like
    // with like.
    for index in sampled_indices(urls.len()) {
        if chosen.len() >= take {
            break;
        }
        if !chosen.contains(&index) {
            chosen.push(index);
        }
    }
    chosen.iter().filter_map(|i| urls.get(*i)).collect()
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
/// spots do not overlap — see [`read_sample`].
fn probe_client() -> Option<reqwest::Client> {
    let mut builder = reqwest::Client::builder().timeout(std::time::Duration::from_secs(25));
    for pem in [SECTIGO, TUNTRUST] {
        match reqwest::Certificate::from_pem(pem) {
            Ok(certificate) => builder = builder.add_root_certificate(certificate),
            Err(e) => panic!("a vendored root stopped parsing: {e}"),
        }
    }
    builder.build().ok()
}

/// One sample of one host, through both instruments.
#[derive(Debug, Clone, Copy)]
struct Reading {
    /// URLs where **either** instrument returned a body.
    ///
    /// Counted per URL, not as `max(probe, family)`. The two instruments are
    /// asked about the same twelve URLs and can succeed on different ones — a
    /// host publishing a mix of `http://` and `https://` splits them by
    /// construction, since the family refuses plaintext per host while the probe
    /// does not. `max` then reports the larger half and calls a host that served
    /// every URL degraded. A union cannot do that, and is the honest answer to
    /// "did the host serve this file".
    live: usize,
    /// What the bare probe got.
    probe: usize,
    /// What this family's client got.
    family: usize,
    /// How many URLs were attempted.
    tried: usize,
    /// Whether the host let its certificate run out. Its files are then neither served nor
    /// gone, and the test judges nothing.
    ran_out: bool,
}

impl Reading {
    fn live(self) -> usize {
        self.live
    }
}

/// Ask both clients, and let either one settle it — twice, if the first is bad.
///
/// Their blind spots are disjoint, which is the only reason this works:
///
/// | | plain `http://` | a TunTrust host | allowlisted, ordinary TLS |
/// |---|---|---|---|
/// | the probe | reaches it | **cannot** — see [`probe_client`] | reaches it |
/// | this family | refuses: plaintext | reaches it | reaches it |
///
/// So a host counts as dead only when **both** come back empty. Taking whichever
/// answered is not a fudge: a body is a body, and the question is whether the
/// host served one, not which client asked. Both numbers are printed so a reader
/// can see which instrument answered — and where they disagree is exactly where
/// an allowlist entry or a TLS rule is doing the refusing rather than the portal.
///
/// # The second sample
///
/// Taken **only** when a host recorded as serving comes back short of
/// [`required_of`], and only when it came back with something. Two reasons:
///
/// - A host that answers nothing on twelve URLs from both instruments is not
///   having a bad five minutes, and twelve more requests at it is twelve more
///   timeouts.
/// - A host that is merely short might be. Failing the suite on one sample
///   would make a ministry website's bad five minutes look like data loss;
///   requiring two independent shortfalls is what lets the tolerance in
///   `required_of` stay at a single URL rather than a made-up band.
async fn serves(
    host: &str,
    urls: &[String],
    recorded: Option<(usize, usize)>,
) -> (Reading, Option<Reading>, Option<String>) {
    let chosen = sample(urls);
    let (first, error) = read_sample(host, &chosen).await;

    let short_of_record = recorded.is_some_and(|(live, tried)| {
        first.live() > 0 && first.live() < required_of(live, tried, first.tried)
    });
    let second = if short_of_record {
        Some(read_sample(host, &resample(urls)).await.0)
    } else {
        None
    };
    (first, second, error)
}

/// Ask both instruments about **each URL**, and union per URL.
///
/// The two used to run as separate loops returning separate totals, combined
/// afterwards with `max`. That is wrong whenever they succeed on different
/// members of the same sample — which a host with mixed `http://` and
/// `https://` URLs produces by construction, because the family refuses
/// plaintext for a host while the probe does not. Six-and-six on disjoint
/// halves is a host that served all twelve, and `max` called it six.
///
/// One loop, one denominator, and the per-instrument counts kept for the
/// report: where they disagree is exactly where an allowlist entry or a TLS
/// rule is doing the refusing rather than the portal.
async fn read_sample(host: &str, chosen: &[&String]) -> (Reading, Option<String>) {
    let probe = probe_client();
    let family = family_client(host);
    let mut first_error = family
        .is_none()
        .then(|| "no client could be built for this host".to_owned());

    let mut reading = Reading {
        live: 0,
        probe: 0,
        family: 0,
        tried: 0,
        ran_out: false,
    };

    for url in chosen {
        let Ok(parsed) = Url::parse(url) else {
            continue;
        };
        reading.tried += 1;
        let mut answered = false;

        if let Some(client) = probe.as_ref()
            && let Ok(response) = client.get(parsed.clone()).send().await
            && response.status().is_success()
        {
            reading.probe += 1;
            answered = true;
        }

        if let Some(client) = family.as_ref() {
            match client.get_bytes(&parsed).await {
                Ok(bytes) if !bytes.is_empty() => {
                    reading.family += 1;
                    answered = true;
                }
                Ok(_) => {}
                Err(e) => {
                    reading.ran_out |= matches!(e, HttpError::CertificateExpired { .. });
                    if first_error.is_none() {
                        first_error = Some(e.to_string());
                    }
                }
            }
        }

        if answered {
            reading.live += 1;
        }
    }

    (reading, first_error)
}

/// Classify a host from its readings and what it was recorded doing.
///
/// A host with no recorded serving ratio — every host in `ORPHANED_HOSTS`, and
/// any host new to the catalogue — is [`Verdict::Serves`] the moment it returns
/// one body. That is deliberate: the only question asked of a dead host is
/// *has it come back*, and one body answers it. The ratio bar exists to catch a
/// **serving** host rotting, which is a different question.
fn verdict_for(
    first: Reading,
    second: Option<Reading>,
    recorded: Option<(usize, usize)>,
) -> Verdict {
    let readings: Vec<Reading> = std::iter::once(first).chain(second).collect();
    if readings.iter().all(|r| r.live() == 0) {
        return Verdict::Dead;
    }
    let Some((recorded_live, recorded_tried)) = recorded else {
        return Verdict::Serves;
    };
    if readings
        .iter()
        .any(|r| r.live() >= required_of(recorded_live, recorded_tried, r.tried))
    {
        Verdict::Serves
    } else {
        Verdict::Degraded
    }
}

/// **Would this family fetch these files?** All the policy, deliberately.
///
/// The gap between this and [`answers_at_all`] is itself a finding: four of the
/// dead hosts are in the allowlist *and* would be refused before a request
/// anyway, because every one of their URLs is `http://` and only openculture
/// and INS are permitted plaintext. Those allowlist entries protect access to
/// nothing twice over.
fn family_client(host: &str) -> Option<PortalClient> {
    PortalClient::for_host(
        host,
        HostAllowlist::portal_family(),
        PortalClientConfig::default(),
    )
    .ok()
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
    let mut small_and_unrecorded = 0_usize;

    for (host, urls) in &by_host {
        let was = recorded.get(host.as_str()).copied();

        // `WORTH_SAMPLING` gates hosts nobody has classified, and only those.
        // It exists so a *new* host has to be large enough to be worth a
        // decision. Applied to a recorded host — as it was until #64 O-3 — a
        // host dropping below 20 resources silently stopped being checked,
        // while `ORPHANED_HOSTS` went on telling callers its files are gone.
        // Two recorded hosts sit at exactly 20.
        if was.is_none() && urls.len() < WORTH_SAMPLING {
            small_and_unrecorded += 1;
            continue;
        }

        let bar = recorded_ratio(host);
        let (first, second, error) = serves(host, urls, bar).await;
        let verdict = verdict_for(first, second, bar);
        if verdict == Verdict::Dead {
            dead_resources += urls.len();
        }

        // The bar this host had to clear, printed beside what it did — so a
        // reader can see the threshold rather than infer it, and so a `Serves`
        // that only just cleared is visible before it becomes a `Degraded`.
        let expected = bar.map_or_else(
            || "any".to_owned(),
            |(live, tried)| format!("{}+", required_of(live, tried, first.tried)),
        );
        println!(
            "  probe {:>2}/{:<2} · family {:>2}/{:<2} · need {expected:<4} {:>5} resources   \
             {host:<28} {verdict:?} {}{}",
            first.probe,
            first.tried,
            first.family,
            first.tried,
            urls.len(),
            error.as_deref().unwrap_or(""),
            second.map_or_else(String::new, |r| format!(
                " [resampled: probe {}/{}, family {}/{}]",
                r.probe, r.tried, r.family, r.tried
            )),
        );

        if verdict == Verdict::Dead && first.ran_out {
            println!(
                "{host} did not answer ({}); skipping rather than failing",
                error.as_deref().unwrap_or("")
            );
            continue;
        }

        match was {
            Some(was) if was != verdict => {
                changed.push((host.clone(), was, verdict, urls.len(), first, second));
            }
            Some(_) => {}
            None => unclassified.push((host.clone(), urls.len(), verdict)),
        }
    }

    // **Hosts that left the catalogue entirely.** The loop above walks
    // `by_host`, so a recorded host with no resources left is not iterated and
    // could never be reported — while this file's own module note promises to
    // fail "if any of these classifications flips, in either direction". A
    // recorded host that has gone is exactly such a flip: `ORPHANED_HOSTS`
    // still makes `access_hint` warn about a host the catalogue no longer
    // publishes anything for.
    let departed: Vec<(&str, Verdict)> = recorded
        .iter()
        .filter(|(host, _)| !by_host.contains_key(**host))
        .filter(|(host, _)| !LEFT_THIS_CATALOGUE.iter().any(|(left, _)| left == *host))
        .map(|(host, verdict)| (*host, *verdict))
        .collect();

    println!("\n  {dead_resources} of {total} resource URLs are on hosts serving nothing");
    println!(
        "  {small_and_unrecorded} hosts hold fewer than {WORTH_SAMPLING} resources and are not \
         classified"
    );

    assert!(
        changed.is_empty(),
        "\nA resource host changed what it does. This is a finding either way:\n\n{}\n\n\
         A host that stopped serving means more of the catalogue is now unreachable than \
         this file records. A host that *started* is better news and still needs acting on \
         — issue #59's caveats and the allowlist notes were written for a host that served \
         nothing, and they should come out rather than sit there being wrong.\n\
         `Degraded` is neither: the host still answers, but on less than the ratio `SERVING` \
         records for it, **on two independent samples**. One short sample is weather and is \
         not reported here at all. Nothing is ever recorded as `Degraded`, so measuring it \
         always lands in this list — the figures below are what it served both times.\n",
        changed
            .iter()
            .map(|(host, was, now, n, first, second)| format!(
                "  {host} ({n} resources): recorded {was:?}, measured {now:?}\n    \
                 first  probe {}/{}, family {}/{}{}",
                first.probe,
                first.tried,
                first.family,
                first.tried,
                second.map_or_else(String::new, |r| format!(
                    "\n    second probe {}/{}, family {}/{}",
                    r.probe, r.tried, r.family, r.tried
                )),
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );

    assert!(
        departed.is_empty(),
        "\nA recorded host publishes no resources in this catalogue any more:\n\n{}\n\n\
         Nothing above can see this — the loop walks the hosts the catalogue names, so a \
         host that leaves it is never sampled and never reported. If it was recorded dead, \
         `ORPHANED_HOSTS` is still making `access_hint` warn about URLs that no longer \
         exist, and the entry should come out. If it was recorded as serving, `SERVING` is \
         stale.\n",
        departed
            .iter()
            .map(|(host, was)| format!("  {host} — recorded {was:?}, now absent"))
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
    //
    // **Parsed, not string-replaced.** A literal `u.replace("http://agridata.tn/", …)`
    // silently leaves alone any URL it does not match — an uppercase scheme, a
    // port, a host with a trailing dot — and that URL is then fetched
    // unrewritten, refused by the family for being plaintext, and counted
    // against the recovery ratio as though the portal had failed. A URL this
    // cannot rewrite is not evidence either way, so it is dropped and said out
    // loud.
    let mut unrewritable = 0_usize;
    let corrected: Vec<String> = urls
        .iter()
        .filter_map(|u| {
            let mut parsed = Url::parse(u).ok()?;
            if parsed.set_scheme("https").is_err() {
                unrewritable += 1;
                return None;
            }
            if parsed.set_host(Some("catalog.agridata.tn")).is_err() {
                unrewritable += 1;
                return None;
            }
            let _ = parsed.set_port(None);
            Some(parsed.to_string())
        })
        .collect();
    if unrewritable > 0 {
        println!("  {unrewritable} URLs could not be rewritten and are not counted either way");
    }
    if corrected.is_empty() {
        println!("no `agridata.tn` URL could be rewritten; skipping rather than concluding");
        return;
    }

    // **Every one, not a sample.** 53 URLs is a population, and sampling it
    // was how this check came to assert a threshold the population does not
    // meet: two draws of twelve gave 7/12 and 4/12 around a true 24/53.
    let all: Vec<&String> = corrected.iter().collect();
    let (reading, error) = read_sample("catalog.agridata.tn", &all).await;
    let (live, tried) = (reading.live, reading.tried);
    if live == 0 && reading.ran_out {
        println!(
            "catalog.agridata.tn did not answer ({}); skipping rather than failing",
            error.as_deref().unwrap_or("")
        );
        return;
    }
    println!(
        "  {live}/{tried} of {} answer once the host is corrected",
        urls.len()
    );

    // Recorded 24 of 53. A quarter of that either way is drift worth reading;
    // anything less is the portal being a portal. **Not "more than half"** —
    // that was the old bar, it was never met by the population, and it survived
    // only because twelve URLs were drawn instead of fifty-three.
    let recorded_live = 24_usize;
    let recorded_of = 53_usize;
    let expected = recorded_live * tried / recorded_of.max(1);
    let allowed = expected / 4 + 2;
    assert!(
        live.abs_diff(expected) <= allowed,
        "{live} of {tried} `agridata.tn` resources answer under `catalog.agridata.tn`; \
         {expected} ± {allowed} was expected from the recorded 24 of 53 (45%, counted in \
         full on 2026-08-17). This slice being *partly* recoverable is what justifies \
         naming it in a caveat rather than treating it as lost — if the share has moved, \
         the caveat in `catalog.rs` should say what it says now, and this figure with it."
    );
}

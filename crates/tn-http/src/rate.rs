//! How fast this project may talk to each portal, and on what evidence.
//!
//! # The problem this type exists to make visible
//!
//! Until 2026-08-06 every portal in this family was throttled at the same
//! **5 requests per second**, from [`PortalClientConfig::default`], whose doc
//! comment recorded its own provenance honestly: *"the default the per-MCP
//! specs settled on"* — a number written before a single portal had been
//! probed. `connect_timeout` and `request_timeout` came from the same place.
//!
//! Two numbers in this project's client configuration were measured, and both
//! carry their reasoning at the point of definition: [`RetryPolicy::for_host`]
//! (registre's own budget, from the ten attempts it was seen to need) and INS's
//! 2 rps / 180s. The rest
//! were a shrug that six very different services — a CKAN 2.9.7 with 2,897
//! datasets, a Prognoz WCF box, a TYPO3 file host — were all told to obey.
//!
//! # Why a type rather than six constants
//!
//! Because the interesting property is not the number, it is **whether anyone
//! measured it**. A bare `requests_per_second: 12` in a profile is
//! indistinguishable from a bare `requests_per_second: 5`; a year later nobody
//! can tell which was evidence and which was a guess that got rounded up.
//!
//! So every host's rate carries a [`RateEvidence`], and the rule that follows
//! is the one that makes this worth having:
//!
//! > **An unmeasured host may not be given a rate above the conservative
//! > default.** Raising a limit requires evidence, and the evidence is named.
//!
//! `unmeasured_hosts_never_exceed_the_conservative_default` enforces exactly
//! that. Loosening a limit without measuring it first stops being a diff nobody
//! questions and becomes a failing test.
//!
//! # Where the evidence comes from
//!
//! `crates/tn-http/tests/portal_characterisation.rs`, run by
//! `.github/workflows/portal-characterisation.yml` on a GitHub runner. It
//! climbs a concurrency ladder per portal and halts at the first refusal or
//! latency knee, so what it produces is a floor — *this portal was demonstrably
//! comfortable at N* — rather than a ceiling. A floor is the right input for a
//! limiter, which should sit below a portal's capacity and not at it.
//!
//! # What the first measurement actually changed
//!
//! Two runs on 2026-08-06 (`fixtures/portals/characterisation-2026-08-06.json`).
//! Four of six portals answered; all four climbed the whole ladder to 24
//! concurrent requests without refusing.
//!
//! **One rate rose.** `catalog.data.gov.tn` went from 5 to 10. The other three
//! measured hosts stayed where they were, and the reasons are written beside
//! them: openculture has a 503 history that two good days do not overturn, INS
//! was measured on a **no-work GET** while its real workload is minutes-long
//! POSTs, and environnement is the one host that visibly bends — the two runs
//! disagreed about where.
//!
//! That is a smaller change than "we measured six portals" suggests, and it is
//! the honest one. The value here is not that anything got faster; it is that
//! every number now carries either evidence or an explicit absence of it, and
//! the three decisions *not* to act on evidence are recorded where the next
//! person will find them.
//!
//! # The two portals that could not be measured, and now are
//!
//! `find_taxi_lines` issues 21 requests to transport and
//! `find_crop_production_data` up to 26 to agridata — the two tools the limiter
//! slows most, and the two portals with no evidence at all. The 2026-08-06 run
//! recorded both as having *refused the connection at concurrency 1*, and that
//! was this project's own claim about someone else's infrastructure, made
//! wrongly: **this client was rejecting their certificates**, on any network.
//! See `KNOWN-LIMITATIONS.md` and `crates/tn-http/tests/tuntrust_chain.rs`.
//!
//! With the trust decision fixed, both were measured on 2026-08-15
//! (`fixtures/portals/characterisation-2026-08-15.json`). Both climbed the
//! whole ladder to 24 concurrent requests, flat — agridata p50 174ms at
//! concurrency 1 and 172ms at 24, transport 175ms and 204ms — and **neither
//! refused a single request**.
//!
//! **Neither rate rose.** That is the point of recording it. The run was one
//! run, from a sandboxed container behind an HTTPS proxy, and the bar this
//! project set for raising a limit was two independent runs from a runner —
//! which is what `catalog.data.gov.tn` had when it went to 10. What changed is
//! not the number but what stands behind it: 5 rps was a guess and is now a
//! floor, chosen well below a demonstrated 24.
//!
//! The same run carried `catalog.data.gov.tn` as a **control**, since a knee at
//! low concurrency would have been the sandbox's path rather than a portal's.
//! It found none — and the control's own result is written into its profile
//! below, because it is the one thing in this run that disagreed with 2026-08-06.

use std::time::Duration;

use crate::client::PortalClientConfig;
use crate::retry::RetryPolicy;

/// What is known about a host's tolerance for traffic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RateEvidence {
    /// Nobody has measured this host.
    ///
    /// The conservative default applies, and
    /// [`RateProfile::is_within_unmeasured_ceiling`] refuses anything faster.
    Unmeasured,

    /// Measured by the characterisation harness.
    Measured {
        /// The date of the run, `YYYY-MM-DD`.
        surveyed: &'static str,
        /// The highest concurrency the portal served without refusing or
        /// bending — a floor, not a ceiling. See the module documentation.
        tolerated_concurrency: u32,
        /// Why the climb stopped, verbatim from the fixture. Kept because
        /// "tolerated the whole ladder" and "HTTP 503 at concurrency 5" are
        /// very different grounds for the same number.
        halted_because: &'static str,
    },
}

impl RateEvidence {
    /// Whether a rate above the conservative default is justified.
    #[must_use]
    pub fn permits_faster(&self) -> bool {
        matches!(self, Self::Measured { .. })
    }
}

/// The rate at which one host may be addressed, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateProfile {
    /// Sustained requests per second.
    pub requests_per_second: u32,
    /// Burst allowance above the sustained rate.
    pub burst: u32,
    /// Whole-request timeout.
    pub request_timeout: Duration,
    /// What backs those numbers.
    pub evidence: RateEvidence,
}

/// The rate every unmeasured host gets, and the floor most measured ones kept.
///
/// Identical to [`PortalClientConfig::default`], because this type changes where
/// a number is *justified* rather than what it is. Across two characterisation
/// runs and all six portals, **one** rate moved: `catalog.data.gov.tn`, to 10.
/// The other five were measured and left here on purpose, each for a reason
/// recorded beside it in [`RateProfile::for_host`].
pub const CONSERVATIVE_RPS: u32 = 5;
/// Burst for an unmeasured host.
pub const CONSERVATIVE_BURST: u32 = 10;

impl RateProfile {
    /// The profile for a host, from measured behaviour where it exists.
    ///
    /// Mirrors [`TlsProfile::for_host`](crate::TlsProfile::for_host), which
    /// already encodes per-host measured facts in this crate rather than in a
    /// config file, and for the same reason: the quirk stays visible at the
    /// call site.
    #[must_use]
    pub fn for_host(host: &str) -> Self {
        let host = host.trim_end_matches('.').to_ascii_lowercase();

        match host.as_str() {
            // **The one rate this measurement raised.**
            //
            // Two independent runs on 2026-08-06 climbed the whole ladder to 24
            // concurrent requests with no refusal and no latency knee — p50
            // steady around 150ms throughout. Ten is well under that and double
            // what the guess allowed.
            //
            // Not twenty-four. `highest_good_concurrency` is a floor, not a
            // ceiling: the ladder ran out before the portal did, so 24 is the
            // limit of the evidence rather than of the portal. A limiter
            // belongs below a floor you are comfortable with, and the rungs
            // were 20-request bursts — sustained load was never measured.
            //
            // **2026-08-15 disagreed, and it is recorded here rather than
            // filed away.** Re-run as the control for the agridata/transport
            // measurement, this portal was flat to concurrency 16 and then
            // stalled hard at 24: p50 15,189ms, with all twenty requests still
            // answered. It was not the network — agridata and transport
            // climbed to 24 flat through the same proxy minutes later — so it
            // is this portal, on that day, at that concurrency.
            //
            // The rate does not move. Ten sits below the 16 it held even
            // then, which is what a floor chosen with room to spare is for.
            // The evidence still cites 2026-08-06 because that is the run the
            // 10 was derived from, and a citation should name the document it
            // was read from rather than the most recent one.
            "catalog.data.gov.tn" => Self {
                requests_per_second: 10,
                burst: 20,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-06",
                    tolerated_concurrency: 24,
                    halted_because: "tolerated the whole ladder to concurrency 24 without \
                                     refusing or bending, on two independent runs",
                },
            },

            // Measured, and deliberately **not** raised.
            //
            // It climbed the ladder to 24 on both runs. It has also been
            // recorded 503ing in earlier work, it ran CKAN 2.5.3 from 2016 when measured (2.11.7 by
            // 2026-12-11), and
            // it serves no HTTPS at all. Two good days do not overturn that,
            // and this project has repeatedly caught itself setting a threshold
            // from one sample — four times, by the changelog's own count.
            //
            // The evidence is recorded because it is real. The decision not to
            // act on it is the judgement, and it belongs next to the evidence
            // rather than in a commit message nobody will find.
            "www.openculture.gov.tn" | "openculture.gov.tn" => Self {
                requests_per_second: CONSERVATIVE_RPS,
                burst: CONSERVATIVE_BURST,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-06",
                    tolerated_concurrency: 24,
                    halted_because: "tolerated the whole ladder to concurrency 24, but has \
                                     503ed in earlier work; left at the conservative rate",
                },
            },

            // Measured, and the measurement does not mean what it looks like.
            //
            // INS tolerated concurrency 24 — on a **GET that does no work**.
            // The probe is deliberately the cheapest thing the portal answers:
            // a GET on an operation that only accepts POST, which returns
            // `Method not allowed` with HTTP 200 and touches no data. That was
            // the right choice for a capacity probe and it is the wrong basis
            // for a rate limit here, because INS's actual workload is the
            // opposite: `GetData` POSTs that take minutes and return up to
            // 29 MB.
            //
            // So the 2 rps and 180-second timeout stand, from
            // `InsClient::portal_config`'s original reasoning about those
            // expensive calls. Recording the ladder result as evidence while
            // declining to act on it is the honest shape: a future reader
            // should see that it was measured *and* why the number did not move.
            "dataportal.ins.tn" => Self {
                requests_per_second: 2,
                burst: 3,
                request_timeout: Duration::from_secs(180),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-06",
                    tolerated_concurrency: 24,
                    halted_because: "tolerated the whole ladder on a no-work GET; the real \
                                     workload is minutes-long POSTs, so the rate is unchanged",
                },
            },

            // Measured, and the only portal that visibly bends under load.
            //
            // Run 1 halted on a latency knee at concurrency 16 — p95 2,603ms
            // against a 656ms baseline. Run 2 climbed the whole ladder, but its
            // p50 still walked from 204ms at concurrency 1 to 654ms at 24,
            // which is the same story more quietly. Two runs disagreeing about
            // where the knee is, on the only host that has one, is not a basis
            // for going faster.
            //
            // Its baseline is also the one this harness measures worst: 472ms
            // p50 against a 204ms first rung, because the listing page is heavy
            // and warms a server-side cache. That inflates the knee threshold,
            // which means run 2's "no knee" is a lenient verdict rather than a
            // clean one. See `KNOWN-LIMITATIONS.md`.
            //
            // The figures above are unrecorded: they were read from the output of
            // the two runs of 2026-08-06, which was not committed as a fixture.
            // They are quoted here, in `tests/portal_characterisation.rs` and in
            // the changelog, and nothing in the repository can reproduce them.
            "www.environnement.gov.tn" => Self {
                requests_per_second: CONSERVATIVE_RPS,
                burst: CONSERVATIVE_BURST,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-06",
                    tolerated_concurrency: 24,
                    halted_because: "two runs disagreed — a latency knee at 16 on one, the \
                                     whole ladder on the other; left at the conservative rate",
                },
            },

            // Measured at last, and deliberately **not** raised.
            //
            // These two carried a guessed 5 rps for nine days under a false
            // record: that they had "refused the connection at concurrency 1"
            // from a GitHub runner. They had not. This client refused their
            // certificates — a chain through `TunTrust Services CA`, whose
            // critical name-constraints extension carries a `directoryName`
            // subtree rustls-webpki will not evaluate — and nothing in the
            // stack could tell a trust decision from a portal saying no.
            //
            // On 2026-08-15, with `TlsProfile::TunTrust` in place, agridata
            // climbed the whole ladder to 24 without bending: p50 174ms at
            // concurrency 1, 172ms at 24, and not one request refused.
            //
            // # Why 5 and not 10
            //
            // Because the evidence is one run from a sandboxed container
            // behind an HTTPS proxy, and the only rate this project has ever
            // raised took two independent runs from a GitHub runner to justify.
            // Lowering that bar for the two portals whose limiter cost is most
            // annoying would be letting the inconvenience pick the threshold —
            // and this project has caught itself setting a threshold from one
            // sample four times by the changelog's own count.
            //
            // The value of the measurement is not a faster number. It is that
            // `find_crop_production_data`'s 26 requests now run against a limit
            // known to sit far below what the portal serves, instead of against
            // a number nobody had checked.
            "catalog.agridata.tn" => Self {
                requests_per_second: CONSERVATIVE_RPS,
                burst: CONSERVATIVE_BURST,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-15",
                    tolerated_concurrency: 24,
                    halted_because: "tolerated the whole ladder to concurrency 24 without \
                                     refusing or bending; one run, from a proxied sandbox \
                                     rather than a runner, so the rate stays conservative",
                },
            },

            // The same story, same run, same decision. Transport is the host
            // `find_taxi_lines` hits 21 times, and it too climbed the ladder to
            // 24 — p50 175ms at concurrency 1, 204ms at 24, nothing refused.
            //
            // Its baseline is the tightest of the three measured that day
            // (p50 173ms, p95 180ms), which makes its knee threshold the
            // strictest, and it still did not trip. See `catalog.agridata.tn`
            // above for why that is recorded rather than acted on.
            "catalogue-data.transport.tn" => Self {
                requests_per_second: CONSERVATIVE_RPS,
                burst: CONSERVATIVE_BURST,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Measured {
                    surveyed: "2026-08-15",
                    tolerated_concurrency: 24,
                    halted_because: "tolerated the whole ladder to concurrency 24 against the \
                                     tightest baseline of the run; one run, from a proxied \
                                     sandbox, so the rate stays conservative",
                },
            },

            // Public bodies' own websites, read for yearly, monthly and daily files and tables.
            // Nobody measured what they tolerate, and nothing here needs more: a question
            // costs two to twenty requests. So they are slower than the conservative rate,
            // which needs no evidence.
            //
            // The energy ministry's reports weigh up to 5 MB and its speed varies: four of
            // nine were not complete after 14 seconds on 2026-12-27, and three arrived in
            // under 3 seconds a day later (RECON-2026-12-27.md § 2). Hence its longer limit.
            "www.finances.gov.tn"
            | "www.energiemines.gov.tn"
            | "www.onagri.nat.tn"
            | "www.bct.gov.tn"
            | "www.marchespublics.gov.tn"
            | "www.ins.tn"
            | "ec.europa.eu"
            | "comtradeapi.un.org"
            | "www.watchwater.tn"
            // Map services. A layer is read whole and kept for a day, or an hour for events, so
            // there is nothing to hurry for. The burst lets two layers of one host come together.
            | "services-eu1.arcgis.com"
            | "services5.arcgis.com"
            | "earthquake.usgs.gov"
            | "geo.vliz.be"
            | "ggis.un-igrac.org"
            | "services.seismofaults.eu"
            | "maps.effis.emergency.copernicus.eu"
            // Grids on a publisher's own site. A value takes one or two requests.
            | "data.worldpop.org"
            | "rest.emodnet-bathymetry.eu"
            | "gis.ngdc.noaa.gov" => Self {
                requests_per_second: 1,
                burst: 2,
                request_timeout: Duration::from_secs(
                    if matches!(host.as_str(), "www.energiemines.gov.tn" | "www.ins.tn") {
                        120
                    } else {
                        60
                    },
                ),
                evidence: RateEvidence::Unmeasured,
            },

            // The Humanitarian Data Exchange answers HTTP 429 to more than 60 calls a minute
            // without an account, as its documentation says (RECON-2027-01-01.md § 2). One
            // request a second stays at that; the burst lets one question, two to four
            // requests, go without waiting.
            "data.humdata.org" => Self {
                requests_per_second: 1,
                burst: 4,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Unmeasured,
            },

            // Everything else. The national catalog harvests the sector
            // portals, so a resource URL can name a host no profile knows —
            // and the unknown host must not get the fast path.
            _ => Self {
                requests_per_second: CONSERVATIVE_RPS,
                burst: CONSERVATIVE_BURST,
                request_timeout: Duration::from_secs(60),
                evidence: RateEvidence::Unmeasured,
            },
        }
    }

    /// Whether this profile respects the rule that unmeasured means slow.
    ///
    /// A measured host may be as fast as its evidence supports. An unmeasured
    /// one may be *slower* than the default — that needs no justification —
    /// but never faster.
    #[must_use]
    pub fn is_within_unmeasured_ceiling(&self) -> bool {
        self.evidence.permits_faster()
            || (self.requests_per_second <= CONSERVATIVE_RPS && self.burst <= CONSERVATIVE_BURST)
    }

    /// Apply this profile to a client configuration.
    ///
    /// Everything not about rate — the response cap, the user agent, the
    /// connect timeout, the retry policy — is left to
    /// [`PortalClientConfig::default`], because none of it is per-portal.
    #[must_use]
    pub fn apply(&self, base: PortalClientConfig) -> PortalClientConfig {
        PortalClientConfig {
            requests_per_second: self.requests_per_second,
            burst: self.burst,
            request_timeout: self.request_timeout,
            ..base
        }
    }

    /// A client configuration for `host` — rate **and** retry.
    ///
    /// This applied [`RetryPolicy::default`] rather than [`RetryPolicy::for_host`], which
    /// was **latent rather than live**: the one caller passes `dataportal.ins.tn`, which has
    /// no per-host budget, so the two were identical and no behaviour changed when this was
    /// corrected. It would have gone live the moment a second host earned a budget — the
    /// caller would have got the default while [`crate::PortalClient::for_host`], twenty
    /// lines away in `client.rs`, gave everyone else the right one. Saying so is better than
    /// claiming a fix nobody could observe.
    #[must_use]
    pub fn config_for_host(host: &str) -> PortalClientConfig {
        Self::for_host(host).apply(PortalClientConfig {
            retry: RetryPolicy::for_host(host),
            ..PortalClientConfig::default()
        })
    }
}

/// API hosts deliberately left unmeasured, each with the reason.
///
/// This list may shrink freely. It may only *grow* with a reason written next to
/// the host, which is the point: adding a portal forces a decision about
/// measuring it instead of letting it default into silence.
///
/// # Why this is not `#[cfg(test)]`
///
/// It was, and that was the bug. The characterisation harness
/// (`tn-http/tests/portal_characterisation.rs`) is an integration test — a
/// separate compilation unit — so it could not see this table, and the two
/// disagreed without either being able to notice. A commit added
/// `opendata.interieur.gov.tn` to the ladder's target list while this table said
/// in as many words that the ladder must not be pointed at it, and nothing
/// failed. `a_host_excused_from_evidence_is_never_a_ladder_target` in that file
/// now reads this through [`why_unmeasured`], so the contradiction cannot recur.
///
/// It is also worth having as API. `RateEvidence::Unmeasured` is a unit variant
/// carrying no reason, so "why is this host on the conservative default?" had no
/// answer an operator could reach.
const UNMEASURED_ON_PURPOSE: &[(&str, &str)] = &[
    (
        "data.humdata.org",
        "its documentation states the limit, 60 calls a minute without an account, so a ladder \
         would only break a rule that is already known. The rate is set from that statement.",
    ),
    // The endpoint that makes this more than a politeness argument is named in
    // exactly one place — the FORBIDDEN list in
    // `tests/conformance/tests/read_only.rs` — and this reason points there
    // rather than repeating it. Writing it out again here put the literal into a
    // string rather than a comment, which is precisely what that guard scans
    // for, and it failed this file on the first run. It was right to: a needle
    // in a string literal is reachable code, and the exemption for comments is
    // the difference between explaining the thing and doing it.
    (
        "opendata.interieur.gov.tn",
        "the concurrency ladder must not be pointed at it. It is a CakePHP site rather \
         than an API, it resets TCP connections while round-robining three IPs, and at \
         least one of its GET paths records a dataset rating — a crawler that follows \
         that link writes to a government portal, which is why the read-only conformance \
         guard names it. Twenty-four concurrent requests at a ministry website, to \
         produce a number that would not move the conservative rate, is not a \
         measurement worth taking.",
    ),
    (
        "registre.data.gov.tn",
        "observed returning 502 on ~10 consecutive attempts. A ladder against a host \
         already failing would halt on the first rung and record this project's retry \
         behaviour rather than the portal's capacity.",
    ),
    ("www.finances.gov.tn", PUBLISHER_REASON),
    ("www.energiemines.gov.tn", PUBLISHER_REASON),
    ("www.onagri.nat.tn", PUBLISHER_REASON),
    ("www.bct.gov.tn", PUBLISHER_REASON),
    ("www.marchespublics.gov.tn", PUBLISHER_REASON),
    ("www.ins.tn", PUBLISHER_REASON),
    (
        "www.watchwater.tn",
        "an association's own site. A post is read at a time, and its list of 29 pages for a year \
         long past, so one request a second is enough and nothing was tried above it.",
    ),
    (
        "ec.europa.eu",
        "a public statistics service with an interface for programs. One request a second is \
         enough for a question, so nothing was tried above it.",
    ),
    (
        "comtradeapi.un.org",
        "without a key it refuses after a few questions and says when it takes more \
         (RECON-2027-01-01.md). A ladder would spend what everyone at the address shares.",
    ),
    ("services-eu1.arcgis.com", MAP_REASON),
    ("services5.arcgis.com", MAP_REASON),
    ("earthquake.usgs.gov", MAP_REASON),
    ("geo.vliz.be", MAP_REASON),
    ("ggis.un-igrac.org", MAP_REASON),
    ("services.seismofaults.eu", MAP_REASON),
    ("maps.effis.emergency.copernicus.eu", MAP_REASON),
    (
        "copernicus-dem-30m.s3.eu-central-1.amazonaws.com",
        STORE_REASON,
    ),
    (
        "deafrica-input-datasets.s3.af-south-1.amazonaws.com",
        STORE_REASON,
    ),
    (
        "deafrica-services.s3.af-south-1.amazonaws.com",
        STORE_REASON,
    ),
    ("opentopography.s3.sdsc.edu", STORE_REASON),
    ("esa-worldcover.s3.eu-central-1.amazonaws.com", STORE_REASON),
    ("io-10m-annual-lulc.s3.amazonaws.com", STORE_REASON),
    ("isdasoil.s3.amazonaws.com", STORE_REASON),
    ("storage.googleapis.com", STORE_REASON),
    ("s3.waw4-1.cloudferro.com", STORE_REASON),
    ("cdn.proj.org", STORE_REASON),
    ("dmsdata.cr.usgs.gov", STORE_REASON),
    ("data.worldpop.org", GRID_REASON),
    ("rest.emodnet-bathymetry.eu", GRID_REASON),
    ("gis.ngdc.noaa.gov", GRID_REASON),
];

/// Why no store of files was put under load.
const STORE_REASON: &str = "a store that serves parts of files to many at once. A question \
                            takes a few requests, and the shared default is enough for them.";

/// Why no publisher of grids was put under load.
const GRID_REASON: &str = "a publisher's own site, asked for a value with one or two requests. \
                           One a second is enough, so nothing was tried above it.";

/// Why no map service was put under load.
const MAP_REASON: &str = "a layer is read whole with one request, or a few, and then kept. One \
                          request a second is enough, so nothing was tried above it.";

/// Why no publisher of files was put under load.
const PUBLISHER_REASON: &str = "a ministry's or an observatory's own website, not a data \
    service, asked once a second for a few files. A load test there would produce a number \
    nobody needs.";

/// Why this host has no measured rate, when the absence is a decision.
///
/// `None` means either that the host *does* carry evidence, or that nobody has
/// decided anything — and `every_api_host_has_evidence_or_a_reason` refuses the
/// second case for API hosts.
#[must_use]
pub fn why_unmeasured(host: &str) -> Option<&'static str> {
    UNMEASURED_ON_PURPOSE
        .iter()
        .find(|(candidate, _)| *candidate == host)
        .map(|(_, reason)| *reason)
}

/// Every host deliberately left unmeasured.
///
/// Exposed so the characterisation harness can check itself against this list
/// rather than keeping a second one; see [`why_unmeasured`].
pub fn unmeasured_on_purpose() -> impl Iterator<Item = &'static str> {
    UNMEASURED_ON_PURPOSE.iter().map(|(host, _)| *host)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// Every host this process may contact, taken from the allowlist itself.
    ///
    /// This used to be a hand-written list of six, introduced with a comment
    /// saying it existed "so the rule below is checked against all of them
    /// rather than the ones someone remembered". It was, of course, exactly the
    /// ones someone remembered: `opendata.interieur.gov.tn` shipped a whole
    /// server against it and never appeared here, so a guard that claimed to
    /// cover every portal quietly covered six of nine.
    ///
    /// Deriving it from [`crate::allowlist`] is the fix. A list maintained in
    /// parallel with the thing it describes drifts the first time somebody adds
    /// a portal without thinking about rate limiting — which is the exact
    /// moment these rules need to hold.
    fn every_host_we_may_contact() -> impl Iterator<Item = &'static str> {
        crate::allowlist::every_host()
    }

    #[test]
    fn unmeasured_hosts_never_exceed_the_conservative_default() {
        // The rule this module exists for. A future change that raises a rate
        // without adding the evidence fails here, naming the host.
        //
        // Note this covers the resource-download hosts too, not just the API
        // ones. `find_taxi_lines` fetches from `s3-data.transport.tn` and the
        // commune sites, and a rate raised there is as much traffic at someone
        // else's server as a rate raised at a catalog.
        for host in every_host_we_may_contact() {
            let profile = RateProfile::for_host(host);
            assert!(
                profile.is_within_unmeasured_ceiling(),
                "{host} is configured at {} rps / burst {} with evidence {:?}. \
                 Raising a limit above {CONSERVATIVE_RPS} requires a measurement — run \
                 the portal-characterisation workflow and record what it found.",
                profile.requests_per_second,
                profile.burst,
                profile.evidence
            );
        }
    }

    #[test]
    fn every_api_host_either_carries_evidence_or_says_why_not() {
        // This test has been rewritten three times, and the rewrites are the
        // point.
        //
        // It first asserted that *nothing* was measured, and failed the moment
        // the first characterisation landed. It then pinned four measured and
        // two not, because agridata and transport were believed unreachable —
        // they were not, this client was refusing their certificates. Rewritten
        // again when both were measured, it claimed every portal now carried
        // evidence, and was wrong the day it was written: it iterated six hosts
        // from a hand-copied list while the allowlist held nine.
        //
        // So the shape changed, not just the contents. A list of *members* goes
        // stale silently — nobody notices the guard shrinking. A list of
        // *exceptions* checked against the real registry fails loudly when a
        // portal is added, and the only way to quiet it is to measure the host
        // or write down why you did not.
        for host in crate::allowlist::API_HOSTS
            .iter()
            .chain(crate::allowlist::PUBLISHER_HOSTS)
            .chain(crate::allowlist::GEO_HOSTS)
        {
            let has_evidence = RateProfile::for_host(host).evidence.permits_faster();
            let excused = why_unmeasured(host).is_some();
            assert!(
                has_evidence || excused,
                "{host} is an API host with no rate evidence and no reason recorded. \
                 Characterise it (see the portal-characterisation workflow), or add it to \
                 UNMEASURED_ON_PURPOSE with the reason it should not be measured."
            );
        }
    }

    #[test]
    fn the_excuse_list_cannot_outlive_the_excuses() {
        // An exceptions list is only honest if it shrinks when the exceptions
        // stop applying. Two ways it rots: an entry for a host that has since
        // been measured (the excuse is stale), and an entry for a host that is
        // no longer in the allowlist at all (the excuse is fiction). Both would
        // otherwise sit there reading like current knowledge.
        for (host, why) in UNMEASURED_ON_PURPOSE {
            assert!(
                crate::allowlist::API_HOSTS.contains(host)
                    || crate::allowlist::PUBLISHER_HOSTS.contains(host)
                    || crate::allowlist::GEO_HOSTS.contains(host),
                "{host} is excused from rate evidence but is neither an API host nor a \
                 publisher of files or maps — delete the entry"
            );
            assert!(
                !RateProfile::for_host(host).evidence.permits_faster(),
                "{host} now carries measured evidence; remove it from UNMEASURED_ON_PURPOSE"
            );
            assert!(
                why.len() > 40,
                "{host}'s reason is too short to be one: {why:?}"
            );
        }
    }

    #[test]
    fn the_two_late_measurements_cite_the_run_that_actually_reached_them() {
        // The property the previous version of this test protected, updated
        // rather than deleted. A workflow that ran is not the same as a portal
        // that was measured: the 2026-08-06 run *executed* against these two
        // hosts and produced nothing but this client's own trust failure.
        //
        // So it is not enough that they now say `Measured` — they have to cite
        // 2026-08-15, the run that reached them. Citing the earlier one would
        // be exactly the confusion that put "the portal did not answer" into a
        // fixture about two portals that were up the whole time.
        for host in ["catalog.agridata.tn", "catalogue-data.transport.tn"] {
            let profile = RateProfile::for_host(host);
            let RateEvidence::Measured { surveyed, .. } = profile.evidence else {
                panic!("{host} was measured on 2026-08-15");
            };
            assert_eq!(
                surveyed, "2026-08-15",
                "{host} cites {surveyed}; the 2026-08-06 run never reached it"
            );
            // And measuring them did not become a licence to speed them up.
            assert_eq!(profile.requests_per_second, CONSERVATIVE_RPS);
        }
    }

    #[test]
    fn only_one_rate_actually_rose() {
        // Two characterisation runs, six portals measured, **one** limit
        // raised. Five hosts were measured and deliberately left alone —
        // openculture for its 503 history, INS because the probe was a no-work
        // GET and its real workload is not, environnement because it is the one
        // host that visibly bends, and agridata and transport because one run
        // from a proxied sandbox is not the two runner runs that justified the
        // only increase this project has made.
        //
        // Worth pinning: "measured" reads like "raised", and a future reader
        // skimming for which numbers moved should find that answer here rather
        // than diffing six comment blocks.
        let raised: Vec<&str> = every_host_we_may_contact()
            .filter(|h| RateProfile::for_host(h).requests_per_second > CONSERVATIVE_RPS)
            .collect();

        assert_eq!(
            raised,
            vec!["catalog.data.gov.tn"],
            "a different set of hosts is now faster than the conservative default"
        );
    }

    #[test]
    fn ins_stays_slower_than_everyone_else() {
        // The exception that predates this type. It is slower than the default,
        // so the ceiling rule does not apply to it, and the reasoning lives at
        // `InsClient::portal_config`.
        let ins = RateProfile::for_host("dataportal.ins.tn");
        assert_eq!(ins.requests_per_second, 2);
        assert_eq!(ins.request_timeout, Duration::from_secs(180));
        assert!(
            ins.requests_per_second < CONSERVATIVE_RPS,
            "INS being slower is the point; if it ever became faster it would need evidence"
        );
    }

    /// #564: one request a second, because three ministries' websites were never measured and
    /// a reader of yearly and monthly files has no reason to hurry. The energy site gets
    /// longer: on 2026-12-27 four of nine reports were not complete after 14 seconds.
    #[test]
    fn publishers_of_files_are_asked_once_a_second() {
        for (host, seconds) in [
            ("www.finances.gov.tn", 60),
            ("www.energiemines.gov.tn", 120),
            ("www.onagri.nat.tn", 60),
            ("www.bct.gov.tn", 60),
            ("www.marchespublics.gov.tn", 60),
            // Its file of a year weighs 10 MB.
            ("www.ins.tn", 120),
            ("ec.europa.eu", 60),
            ("comtradeapi.un.org", 60),
            ("www.watchwater.tn", 60),
        ] {
            let profile = RateProfile::for_host(host);
            assert_eq!(profile.requests_per_second, 1, "{host}");
            assert_eq!(profile.burst, 2, "{host}");
            assert_eq!(
                profile.request_timeout,
                Duration::from_secs(seconds),
                "{host}"
            );
            assert_eq!(profile.evidence, RateEvidence::Unmeasured, "{host}");
        }
    }

    #[test]
    fn a_host_nobody_has_heard_of_gets_the_conservative_rate() {
        // The national catalog harvests the sector portals, so a resource URL
        // can point at a host no profile names. It must not be the fast path.
        let unknown = RateProfile::for_host("openbaladiati.tn");
        assert_eq!(unknown.requests_per_second, CONSERVATIVE_RPS);
        assert_eq!(unknown.evidence, RateEvidence::Unmeasured);
    }

    #[test]
    fn host_matching_ignores_case_and_a_trailing_dot() {
        // Both reachable from portal metadata, which is untrusted input, and
        // both would otherwise fall through to the default arm — silently
        // giving the fully-qualified form of a slow host the faster rate.
        for spelling in ["DataPortal.INS.tn", "dataportal.ins.tn."] {
            assert_eq!(
                RateProfile::for_host(spelling).requests_per_second,
                2,
                "{spelling} should resolve to the INS profile"
            );
        }
    }

    #[test]
    fn applying_a_profile_changes_the_rate_and_nothing_else() {
        let base = PortalClientConfig::default();
        let applied = RateProfile::for_host("dataportal.ins.tn").apply(base.clone());

        assert_eq!(applied.requests_per_second, 2);
        // The properties that are not per-portal must survive untouched.
        assert_eq!(applied.max_response_bytes, base.max_response_bytes);
        assert_eq!(applied.connect_timeout, base.connect_timeout);
        assert_eq!(applied.user_agent, base.user_agent);
        // `RetryPolicy` is not `PartialEq`, and adding that derive to satisfy
        // a test would be the test shaping the library. Compare the fields.
        assert_eq!(applied.retry.max_attempts, base.retry.max_attempts);
        assert_eq!(applied.retry.initial_backoff, base.retry.initial_backoff);
    }

    #[test]
    fn the_conservative_default_still_matches_the_client_default() {
        // This module claims to change where a number is justified, not what it
        // is. If `PortalClientConfig::default` ever moves, that claim silently
        // stops being true.
        let base = PortalClientConfig::default();
        assert_eq!(base.requests_per_second, CONSERVATIVE_RPS);
        assert_eq!(base.burst, CONSERVATIVE_BURST);
    }
}

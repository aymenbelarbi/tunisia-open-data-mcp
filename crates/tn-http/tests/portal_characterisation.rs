//! What can each portal actually take?
//!
//! # The number this exists to replace
//!
//! `PortalClientConfig::default()` throttles every CKAN portal and the
//! environment file host at **5 requests per second**, and its own doc comment
//! says where that came from: *"the default the per-MCP specs settled on"* — a
//! number written before a single portal had been probed. `connect_timeout`
//! (10s) and `request_timeout` (60s) have the same provenance.
//!
//! Two of this project's configuration numbers were measured rather than
//! guessed, and both have their reasoning written next to them:
//! `RetryPolicy::for_host()` (registre's own budget, from the ten attempts it
//! was seen to need) and `InsClient::portal_config()` (2 rps, 180s). Everything
//! else is the guess.
//!
//! It is not free. `find_taxi_lines` issues 21 requests, `list_climate_stations`
//! one per station, `find_crop_production_data` up to 26. At 5 rps those are
//! seconds of pure limiter wait which may be protecting nothing — or may be too
//! aggressive for openculture, which already 503s. `KNOWN-LIMITATIONS.md` says
//! it plainly: rate limits are **"not probed"**.
//!
//! # What is measured, and what is deliberately not
//!
//! A latency-versus-concurrency curve per portal: a sequential baseline, then a
//! ladder of concurrency levels, recording what each level costs.
//!
//! **The ladder halts at the first refusal rather than pushing through it.**
//! These are public services with citizens on the other end, and two portals in
//! this family have fallen over without being pushed at all. It is also the
//! better engineering answer: a limiter belongs below the *latency knee*, which
//! appears well before refusal, and never at the ceiling — a client configured
//! at a portal's breaking point spends its life at that portal's breaking point.
//!
//! So the result is not "portal X refuses above N". It is "portal X served
//! concurrency N with latency L, and here is where that stopped being true" —
//! which is what a limiter is set from. Where a portal climbs the whole ladder
//! without bending, that is recorded as *tolerates at least the ladder's top*,
//! with the ladder named as the limit of the evidence rather than the portal's.
//!
//! # Why the logic here is testable without a network
//!
//! [`climb`] takes a closure that runs one rung and returns its outcomes. The
//! live tests hand it a real [`PortalClient`]; the unit tests at the bottom of
//! this file hand it synthetic outcomes and check that the halting, the budget
//! and the percentile arithmetic are right. A measurement harness that is only
//! exercised by the thing it measures is a harness nobody has checked.
//!
//! # Running it
//!
//! ```sh
//! cargo test -p tn-http --features live-tests --test portal_characterisation \
//!     -- --ignored --nocapture
//! ```
//!
//! **Latency measured from a sandboxed environment is the proxy's, not the
//! portal's**, so `.github/workflows/portal-characterisation.yml` runs this on
//! a GitHub runner and the fixture records where it ran.
//!
//! An earlier version of this note gave a stronger reason — *"the client
//! reaches no portal at all; every chain is re-issued by the egress gateway"* —
//! and it was wrong, which is worth keeping written down because it stopped
//! anyone re-checking for nine days. Re-measured 2026-08-15 from the sandbox
//! this project is developed in: `live_tls.rs` passes in full, including the
//! pinned `catalog.data.gov.tn` chain, so the client reaches portals from here
//! and the certificates it receives are the portals' own. Re-issued chains
//! appear only on connections that bypass the proxy. The reason to prefer a
//! runner is the latency, and only the latency.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;
use std::time::Duration;

// ---------------------------------------------------------------- the shape

/// One request's outcome, reduced to what the ladder decides on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The portal answered, and how long it took.
    Answered(Duration),
    /// HTTP 429. The portal is telling us the rate is too high.
    RateLimited,
    /// HTTP 5xx. The portal is unwell, whether or not we caused it.
    ServerError(u16),
    /// HTTP 4xx other than 429 — a broken probe, not a loaded portal.
    ClientError(u16),
    /// The portal answered the handshake and we refused its certificate.
    ///
    /// Kept apart from [`Self::Transport`] because collapsing the two wrote a
    /// false claim into a fixture. On 2026-08-06 `agridata` and `transport`
    /// were recorded as having *"refused the connection at concurrency 1"* and
    /// filed as unreachable in issue #47. Both were up. Their certificates
    /// chain through `TunTrust Services CA`, whose critical name-constraints
    /// extension carries a `directoryName` subtree `rustls-webpki` will not
    /// evaluate, so it fails closed. That is this client's decision, made
    /// before a single byte of HTTP, and it says nothing about the portal's
    /// capacity — which is the only thing this harness exists to measure.
    CertificateRejected,
    /// No response at all: DNS, connect, reset or timeout.
    Transport,
}

impl Outcome {
    /// The label this outcome is counted under in the fixture.
    fn kind(self) -> &'static str {
        match self {
            Self::Answered(_) => "answered",
            Self::RateLimited => "rate_limited",
            Self::ServerError(_) => "server_error",
            Self::ClientError(_) => "client_error",
            Self::CertificateRejected => "certificate_rejected",
            Self::Transport => "transport",
        }
    }

    /// Whether this outcome ends the climb.
    ///
    /// A 4xx does not. It says nothing about capacity: at scale it means the
    /// probe URL is wrong, which is a bug in this harness, and in ones and twos
    /// it is ordinary noise from a WAF or a load balancer on a public portal.
    /// Either way it is counted in the rung outcomes, and
    /// [`Characterisation::is_credible`] decides on the **proportion** — see
    /// [`CLIENT_ERROR_TOLERANCE_PERCENT`] for why that distinction cost a real
    /// measurement before it was drawn.
    fn is_refusal(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::ServerError(_) | Self::Transport
        )
    }

    /// Whether this outcome ends the climb *without* being the portal's doing.
    ///
    /// A rejected certificate halts — there is nothing to measure through it —
    /// but it must never be counted as the portal refusing. Separating the two
    /// questions is the whole point of the variant.
    fn is_local_refusal(self) -> bool {
        matches!(self, Self::CertificateRejected)
    }
}

/// Why the climb stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Halt {
    /// HTTP 429 — the portal named the limit itself, which is the best case.
    RateLimited {
        /// The rung that provoked it.
        concurrency: u32,
    },
    /// HTTP 5xx.
    ServerError {
        /// The rung that provoked it.
        concurrency: u32,
        /// The 5xx actually returned.
        status: u16,
    },
    /// The connection failed rather than the request.
    Transport {
        /// The rung at which the connection stopped completing.
        concurrency: u32,
    },
    /// **We** stopped, not the portal: its certificate was refused.
    ///
    /// A halt that is a finding about this client's trust configuration. It is
    /// reported as such so that no reader — and no future fixture — mistakes it
    /// for a portal that would not talk to us.
    CertificateRejected {
        /// The rung reached before this client refused the chain.
        concurrency: u32,
    },
    /// Latency crossed the knee: p95 above [`KNEE_MULTIPLE`] × the baseline.
    ///
    /// The portal never said no. It got slow, which is the signal that arrives
    /// first and the one a limiter should actually respect.
    LatencyKnee {
        /// The rung whose p95 crossed the threshold.
        concurrency: u32,
        /// That rung's 95th percentile.
        p95_ms: u64,
        /// The sequential p95 it is measured against — the knee is a ratio, not a
        /// wall-clock figure, because portals differ by an order of magnitude at rest.
        baseline_p95_ms: u64,
    },
    /// The ladder ran out before the portal did.
    ///
    /// **This is a statement about the ladder, not the portal.** It means the
    /// portal tolerated everything asked of it; the ceiling is unknown and
    /// deliberately stays that way.
    LadderComplete {
        /// The last rung, which the portal served without complaint.
        top: u32,
    },
    /// The request budget ran out. Should not happen — the budget is sized for
    /// the whole ladder — so reaching it means the arithmetic drifted.
    BudgetExhausted {
        /// Requests issued before the budget ran out — compare [`REQUEST_BUDGET`].
        spent: usize,
    },
}

impl Halt {
    /// One line for the fixture and the log.
    fn describe(&self) -> String {
        match self {
            Self::RateLimited { concurrency } => {
                format!("HTTP 429 at concurrency {concurrency}; the portal named its own limit")
            }
            Self::ServerError {
                concurrency,
                status,
            } => format!("HTTP {status} at concurrency {concurrency}"),
            Self::Transport { concurrency } => {
                format!("connection failed at concurrency {concurrency}")
            }
            Self::CertificateRejected { concurrency } => format!(
                "this client refused the portal's certificate at concurrency {concurrency}. \
                 The portal answered the handshake; nothing here measures its capacity, and \
                 nothing here is evidence that it is down"
            ),
            Self::LatencyKnee {
                concurrency,
                p95_ms,
                baseline_p95_ms,
            } => format!(
                "latency knee at concurrency {concurrency}: p95 {p95_ms}ms against a \
                 {baseline_p95_ms}ms baseline"
            ),
            Self::LadderComplete { top } => format!(
                "tolerated the whole ladder to concurrency {top} without refusing or bending; \
                 the ceiling is above this and was not sought"
            ),
            Self::BudgetExhausted { spent } => {
                format!("request budget exhausted after {spent}; the ladder arithmetic is wrong")
            }
        }
    }
}

/// One rung of the ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rung {
    /// Requests issued at once.
    pub concurrency: u32,
    /// How many requests this rung issued.
    pub requests: usize,
    /// Median latency of the answered requests.
    pub p50_ms: u64,
    /// 95th percentile, nearest-rank.
    pub p95_ms: u64,
    /// Slowest answered request.
    pub max_ms: u64,
    /// Outcomes by kind, including `answered`.
    pub outcomes: BTreeMap<&'static str, usize>,
}

/// A portal's measured behaviour.
#[derive(Debug, Clone)]
pub struct Characterisation {
    /// Portal id as this project names it.
    pub portal: &'static str,
    /// Sequential p50, measured before any concurrency.
    pub baseline_p50_ms: u64,
    /// Sequential p95 — the reference [`Halt::LatencyKnee`] is measured against.
    pub baseline_p95_ms: u64,
    /// Every rung that ran, in order.
    pub rungs: Vec<Rung>,
    /// Why it stopped.
    pub halt: Halt,
    /// Every request this harness issued against the portal, baseline included.
    pub total_requests: usize,
    /// Rate-limit headers the portal volunteered, if any.
    ///
    /// A free finding: several CKAN deployments declare their limits in
    /// `RateLimit-*` or `X-RateLimit-*` and nobody in this project had looked.
    pub declared_limits: BTreeMap<String, String>,
}

impl Characterisation {
    /// The highest concurrency the portal served without refusing or bending.
    ///
    /// `None` when even the first rung failed, which is a portal being down
    /// rather than a portal being measured.
    #[must_use]
    pub fn highest_good_concurrency(&self) -> Option<u32> {
        self.rungs.last().and_then(|last| {
            let bad = matches!(
                self.halt,
                Halt::RateLimited { .. }
                    | Halt::ServerError { .. }
                    | Halt::Transport { .. }
                    | Halt::CertificateRejected { .. }
                    | Halt::LatencyKnee { .. }
            );
            if bad {
                // The last rung is the one that failed; the answer is the one before.
                self.rungs
                    .len()
                    .checked_sub(2)
                    .and_then(|i| self.rungs.get(i))
                    .map(|r| r.concurrency)
            } else {
                Some(last.concurrency)
            }
        })
    }

    /// Whether this measurement is worth deriving a configuration from.
    ///
    /// The `pdf_survey` lesson, which failed exactly this way on its first run
    /// and was right to: a verdict from three requests is not a verdict. A
    /// characterisation that halted on the first rung, or that is mostly 4xx,
    /// describes a broken probe or an unreachable portal — and either way the
    /// honest output is "could not measure", not a number.
    pub fn is_credible(&self) -> Result<(), String> {
        // Before the rung count, because the generic message below would call
        // this a reachability finding — and that is the exact sentence that
        // went into the 2026-08-06 fixture about two portals that were up.
        if let Halt::CertificateRejected { .. } = self.halt {
            return Err(format!(
                "{}: this client refused the portal's certificate, so nothing about the \
                 portal was measured. Not a reachability finding — the portal completed a \
                 TLS handshake. Fix or record the trust decision, then measure.",
                self.portal
            ));
        }
        if self.rungs.len() < 2 {
            return Err(format!(
                "{}: only {} rung(s) completed — the portal did not answer long enough to \
                 characterise. This is a reachability finding, not a capacity one.",
                self.portal,
                self.rungs.len()
            ));
        }
        // The 4xx check comes first because it is the more specific diagnosis.
        // An all-4xx run also trips the answered-ratio check below, and the
        // first version of this function reported it that way — "the portal did
        // not answer enough" — which sends a reader to look at a portal that is
        // perfectly healthy and answering every request with a 404.
        //
        // # Why a proportion and not "any"
        //
        // The first version rejected on a **single** 4xx, and the first real
        // run showed why that is wrong. `environnement` climbed seven rungs,
        // answered 160 of 161 requests, and produced a genuine latency knee at
        // concurrency 16 — p95 2,603ms against a 656ms baseline, the exact
        // signal this harness exists to find. It was discarded, and the reason
        // printed was *"the latency numbers describe error pages"*, which was
        // false: 160 of them described real responses.
        //
        // The check is meant to catch a **wrong probe URL**, and a wrong URL
        // does not return one 4xx — it returns them for everything. So the test
        // is prevalence. One transient 4xx from a WAF or a load balancer is
        // noise on a public portal and is recorded in the rung outcomes for
        // anyone reading; it is not grounds to throw away the measurement.
        let client_errors: usize = self
            .rungs
            .iter()
            .filter_map(|r| r.outcomes.get("client_error"))
            .sum();
        if client_errors * 100 > self.total_requests * CLIENT_ERROR_TOLERANCE_PERCENT {
            return Err(format!(
                "{}: {client_errors} of {} requests returned 4xx, over the \
                 {CLIENT_ERROR_TOLERANCE_PERCENT}% tolerance. At that rate the probe URL is \
                 wrong rather than the portal unhappy, so the latency numbers describe error \
                 pages.",
                self.portal, self.total_requests
            ));
        }
        let answered: usize = self
            .rungs
            .iter()
            .filter_map(|r| r.outcomes.get("answered"))
            .sum();
        if answered * 2 < self.total_requests {
            return Err(format!(
                "{}: only {answered} of {} requests were answered; the portal refused most \
                 of what was asked and the rungs describe failure, not capacity",
                self.portal, self.total_requests
            ));
        }
        Ok(())
    }
}

// ------------------------------------------------------------- the constants

/// Concurrency levels, in order.
///
/// Geometric-ish rather than linear: the interesting region for a small CKAN
/// box is between 1 and 10, and doubling past that finds the knee without
/// spending the budget on rungs that differ by one request in flight.
pub const LADDER: &[u32] = &[1, 2, 3, 5, 8, 12, 16, 24];

/// Requests per rung.
///
/// Twenty rather than fifteen for one reason: at fifteen samples the 95th
/// percentile *is* the largest observation, and reporting a maximum under the
/// name p95 would dress up a number this whole file exists to stop dressing up.
pub const REQUESTS_PER_RUNG: usize = 20;

/// Requests in the sequential baseline.
pub const BASELINE_REQUESTS: usize = 20;

/// Requests issued before the baseline and thrown away.
///
/// # The 2026-08-06 run measured a cold cache and called it a baseline
///
/// `environnement` recorded a **472ms baseline p50 against a 204ms first
/// rung** — the portal appearing to get 2.3× faster the moment it was put
/// under concurrent load. It did not. Its listing page is heavy and warms a
/// server-side cache, so the first few sequential requests paid for a fill that
/// every later request rode for free, and the baseline was an average of the
/// two states. The other three measured portals showed no gap at all
/// (143/143, 136/135, 142/141), which is what a portal with nothing to warm
/// looks like.
///
/// That matters in one specific direction. The knee is [`KNEE_MULTIPLE`] × the
/// baseline p95, so an **inflated baseline raises the bar for calling
/// degradation** — the harness under-reports a portal bending, which is exactly
/// the error a rate limiter must not be built on. It is part of why the second
/// run saw no knee where the first saw one at concurrency 16.
///
/// Three: the first request pays for the fill, and two more confirm the warmed
/// state has stuck rather than being one lucky response. Discarded by
/// [`climb`], and still counted against [`REQUEST_BUDGET`] — they were issued
/// at the portal whether or not they are reported.
pub const WARM_UP_REQUESTS: usize = 3;

/// Requests spent outside the ladder, on the header probe.
///
/// One: `response_headers` answers the declared-rate-limit question and the
/// CORS question from the same response, because both are headers on an
/// ordinary GET.
pub const HEADER_PROBE_REQUESTS: usize = 1;

/// The share of 4xx responses above which a measurement is refused.
///
/// Five per cent. A wrong probe URL 4xxes on everything, so anything near that
/// rate is the harness asking wrongly; a stray one from a WAF on a public
/// portal is noise. The value is deliberately low — it exists to catch a broken
/// probe, not to tolerate a portal that is half-refusing — and the exact counts
/// stay in the rung outcomes either way.
pub const CLIENT_ERROR_TOLERANCE_PERCENT: usize = 5;

/// How far above the baseline p95 counts as the knee.
///
/// Three, not two: portal latency at low concurrency is noisy enough that a
/// doubling is within the noise on a shared ministry host, and halting on noise
/// would understate every portal.
pub const KNEE_MULTIPLE: u64 = 3;

/// The hard ceiling on requests per portal.
///
/// Asserted in [`climb`] rather than trusted, so a loop bug cannot turn a
/// survey into a flood. `the_budget_covers_the_whole_ladder_with_room_to_spare`
/// checks it against the ladder arithmetic.
pub const REQUEST_BUDGET: usize = 250;

/// The longest any single portal may take.
///
/// The happy path is about two minutes — a 3-request warm-up and a 20-request
/// baseline at one per second, eight rungs, seven ten-second cooldowns.
///
/// What this bounds is the *unhappy* path, and specifically the one that is not
/// otherwise bounded at all: a portal that answers **slowly without failing**.
/// Every failure mode halts the climb; latency does not. Twenty sequential
/// requests at 25 seconds each — inside the 30-second per-request timeout, so
/// nothing else objects — is eight minutes for a single rung, and nothing
/// stopped one portal consuming the entire job and the other five with it.
///
/// Five minutes is roughly 2.5× the happy path.
/// `the_per_portal_deadline_leaves_room_for_every_portal` checks it against
/// [`JOB_TIMEOUT_MINUTES`]; the first value tried was six, and that test caught
/// it overrunning the job by a minute.
pub const PER_PORTAL_DEADLINE: Duration = Duration::from_secs(5 * 60);

/// One portal, and the cheapest thing it will answer.
struct Target {
    portal: &'static str,
    host: &'static str,
    probe: &'static str,
}

/// Every portal a concurrency ladder may be pointed at.
///
/// Not "every portal this family talks to" — that sentence was here, over six of
/// nine hosts, and reading it as a defect is what produced one. Two allowlisted
/// API hosts are deliberately never measured, with the reasons recorded in
/// `tn_http::why_unmeasured`; the interior ministry's is that pointing a
/// twenty-four-request ladder at a CakePHP ministry site would produce a number
/// that could not move the conservative rate.
/// `every_portal_a_ladder_may_address_is_a_target_or_excused` holds this list to
/// that one, in both directions.
///
/// The probe URLs are chosen to cost the portal as little as possible:
/// `status_show` is CKAN's version banner and touches no dataset. INS is a
/// **GET** on an operation that only answers POST — it returns
/// `Method not allowed` with HTTP 200 and does no work, which is exactly
/// what a capacity probe wants (see `ENDPOINT-REFERENCE.md`, the existence
/// oracle). environnement has no API, so its listing page is the honest
/// target: it is the page the crawler actually fetches.
const TARGETS: &[Target] = &[
    Target {
        portal: "data-gov-tn",
        host: "catalog.data.gov.tn",
        probe: "https://catalog.data.gov.tn/api/3/action/status_show",
    },
    Target {
        portal: "agridata",
        host: "catalog.agridata.tn",
        probe: "https://catalog.agridata.tn/api/3/action/status_show",
    },
    Target {
        portal: "transport",
        host: "catalogue-data.transport.tn",
        probe: "https://catalogue-data.transport.tn/api/3/action/status_show",
    },
    Target {
        portal: "openculture",
        host: "www.openculture.gov.tn",
        // Its robots file closes `/api/` (ADR-0040), so the probe is that file.
        probe: "http://www.openculture.gov.tn/robots.txt",
    },
    Target {
        portal: "ins",
        host: "dataportal.ins.tn",
        probe: "http://dataportal.ins.tn/WebApi/GetStructure",
    },
    Target {
        portal: "environnement",
        host: "www.environnement.gov.tn",
        probe: "https://www.environnement.gov.tn/open-data",
    },
];

/// How many portals the live run measures.
///
/// Asserted against `TARGETS` in the live module, so this cannot drift from the
/// list it describes while still being visible to the arithmetic test, which
/// compiles without the `live-tests` feature.
pub const PORTAL_COUNT: usize = 6;

/// The environment variable that narrows a run to some of the portals.
///
/// See [`is_selected`].
pub const PORTAL_FILTER_VAR: &str = "TN_CHARACTERISE_PORTALS";

/// Whether `portal` runs, given the comma-separated `filter`.
///
/// # Why a re-run should be allowed to be partial
///
/// Evidence arrives unevenly. The 2026-08-06 run measured four of six portals
/// and left `agridata` and `transport` with no evidence at all; when the reason
/// was found and fixed, the useful next run was **those two and a control**, not
/// six. Re-measuring the four that already carry runner-based evidence would
/// spend real traffic on public services to produce numbers with worse
/// provenance than the ones they would replace.
///
/// Unset means every portal, which is what the workflow does and what the
/// measurement of record is.
///
/// # An empty filter is no filter, on purpose
///
/// `std::env::var` cannot distinguish *unset* from *set to the empty string*,
/// and the workflow's optional input arrives as `""` whenever nobody fills it
/// in. Read literally, `""` names no portals and would measure none — a run
/// that spends a runner, exits zero and produces an empty fixture. So a list
/// with no names in it falls open to every portal rather than closed to none.
/// This is the safe direction: measuring six portals when one was meant is a
/// wasted afternoon, measuring none when six were meant is a silent hole in
/// the evidence.
#[must_use]
pub fn is_selected(portal: &str, filter: Option<&str>) -> bool {
    let Some(list) = filter else { return true };
    let mut names = list
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .peekable();
    if names.peek().is_none() {
        return true;
    }
    names.any(|name| name.eq_ignore_ascii_case(portal))
}

/// `timeout-minutes` in `.github/workflows/portal-characterisation.yml`.
///
/// Duplicated from the workflow because Rust cannot read YAML at compile time,
/// and a deadline that does not fit its job is a deadline that never fires —
/// the job dies first, and takes every portal's result with it.
pub const JOB_TIMEOUT_MINUTES: u64 = 45;

/// Pause between rungs, so a rung's queue drains before the next one starts.
///
/// Without it the ladder measures its own backlog: requests still in flight
/// from concurrency 8 would be counted against concurrency 12.
pub const RUNG_COOLDOWN: Duration = Duration::from_secs(10);

// ------------------------------------------------------------ the arithmetic

/// Nearest-rank percentile over already-sorted durations, in milliseconds.
///
/// Nearest-rank rather than interpolated: with twenty samples an interpolated
/// percentile invents a latency no request actually had, and every number in
/// the fixture should be one the portal really produced.
fn percentile_ms(sorted: &[Duration], p: u64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let n = sorted.len() as u64;
    // ceil(p/100 * n), 1-based, then clamped into the slice.
    let rank = p.saturating_mul(n).div_ceil(100).max(1);
    let index = (rank as usize - 1).min(sorted.len() - 1);
    sorted
        .get(index)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Summarise one rung's outcomes.
fn summarise(concurrency: u32, outcomes: &[Outcome]) -> Rung {
    let mut latencies: Vec<Duration> = outcomes
        .iter()
        .filter_map(|o| match o {
            Outcome::Answered(d) => Some(*d),
            _ => None,
        })
        .collect();
    latencies.sort_unstable();

    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for outcome in outcomes {
        *counts.entry(outcome.kind()).or_insert(0) += 1;
    }

    Rung {
        concurrency,
        requests: outcomes.len(),
        p50_ms: percentile_ms(&latencies, 50),
        p95_ms: percentile_ms(&latencies, 95),
        max_ms: latencies
            .last()
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        outcomes: counts,
    }
}

/// The first refusal in a rung, if there is one.
fn refusal(outcomes: &[Outcome], concurrency: u32) -> Option<Halt> {
    // Our own refusal is looked for first. If a rung holds both, the honest
    // report is the one that names us: a portal cannot be judged on requests
    // that never left this process.
    if outcomes.iter().any(|o| o.is_local_refusal()) {
        return Some(Halt::CertificateRejected { concurrency });
    }
    outcomes.iter().find(|o| o.is_refusal()).map(|o| match o {
        Outcome::RateLimited => Halt::RateLimited { concurrency },
        Outcome::ServerError(status) => Halt::ServerError {
            concurrency,
            status: *status,
        },
        _ => Halt::Transport { concurrency },
    })
}

// ---------------------------------------------------------------- the driver

/// Climb the ladder against one portal, stopping at the first refusal or knee.
///
/// `run_rung` is handed a concurrency level and returns that rung's outcomes.
/// Everything network-shaped lives in the caller's closure, which is what lets
/// the tests below drive this with no portal and no sockets.
///
/// `reference` is the sequential measurement, already taken: its first
/// [`WARM_UP_REQUESTS`] outcomes are the warm-up and are discarded from the
/// summary, the rest are the baseline. Discarding happens here rather than in
/// the caller so that the one number the knee is measured against, and the
/// request count the budget is measured against, are decided in the same place
/// — and so that the discard is exercised by the tests below, which never touch
/// a portal.
pub async fn climb<F, Fut>(
    portal: &'static str,
    reference: &[Outcome],
    mut run_rung: F,
    cooldown: Duration,
) -> Characterisation
where
    F: FnMut(u32) -> Fut,
    Fut: std::future::Future<Output = Vec<Outcome>>,
{
    let base = summarise(0, reference.get(WARM_UP_REQUESTS..).unwrap_or_default());
    // Every request counts, including the discarded ones: the budget bounds
    // what the portal was asked, not what the fixture reports.
    let mut total = reference.len();
    let mut rungs = Vec::new();
    let mut halt = Halt::LadderComplete {
        top: LADDER.last().copied().unwrap_or(0),
    };

    for &concurrency in LADDER {
        if total + REQUESTS_PER_RUNG > REQUEST_BUDGET {
            halt = Halt::BudgetExhausted { spent: total };
            break;
        }

        let outcomes = run_rung(concurrency).await;
        total += outcomes.len();
        let rung = summarise(concurrency, &outcomes);
        let p95 = rung.p95_ms;
        rungs.push(rung);

        if let Some(stop) = refusal(&outcomes, concurrency) {
            halt = stop;
            break;
        }

        // The knee. Guarded on a non-zero baseline: a portal that answered the
        // baseline in under a millisecond would otherwise trip on any latency
        // at all, and that is a fast portal, not a bending one.
        if base.p95_ms > 0 && p95 > base.p95_ms.saturating_mul(KNEE_MULTIPLE) {
            halt = Halt::LatencyKnee {
                concurrency,
                p95_ms: p95,
                baseline_p95_ms: base.p95_ms,
            };
            break;
        }

        if concurrency != *LADDER.last().unwrap_or(&concurrency) && !cooldown.is_zero() {
            tokio::time::sleep(cooldown).await;
        }
    }

    assert!(
        total <= REQUEST_BUDGET,
        "{portal}: the harness issued {total} requests against a {REQUEST_BUDGET} budget. \
         This assertion is the thing standing between a survey and a flood."
    );

    Characterisation {
        portal,
        baseline_p50_ms: base.p50_ms,
        baseline_p95_ms: base.p95_ms,
        rungs,
        halt,
        total_requests: total,
        declared_limits: BTreeMap::new(),
    }
}

// ------------------------------------------------------------------- the live
// half. Everything above is pure and runs in ordinary CI; everything below
// needs a portal and a clean network.

#[cfg(feature = "live-tests")]
mod live {
    use super::{
        BASELINE_REQUESTS, Characterisation, HEADER_PROBE_REQUESTS, Outcome, PER_PORTAL_DEADLINE,
        PORTAL_COUNT, PORTAL_FILTER_VAR, REQUESTS_PER_RUNG, RUNG_COOLDOWN, TARGETS, Target,
        WARM_UP_REQUESTS, climb, is_selected,
    };
    use std::collections::BTreeMap;
    use std::time::{Duration, Instant};
    use tn_http::{
        HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
    };
    use url::Url;

    /// A client that measures the portal rather than this project's own limiter.
    ///
    /// Two deliberate departures from how the servers are configured:
    ///
    /// - **The rate limiter is opened right up.** Leaving it at 5 rps would
    ///   make every rung above 5 measure `governor`'s queue instead of the
    ///   portal, and the whole point is to find out whether 5 was ever right.
    /// - **Retries are off.** A retry turns one 5xx into five requests, which
    ///   both blows the budget and hides the refusal the ladder halts on —
    ///   the retried success would look like capacity the portal does not have.
    fn measuring_client(host: &str) -> Result<PortalClient, HttpError> {
        // `with_profile`, not `for_host`: `for_host` applies the host's
        // configured rate, and this is the one caller that must not be bound by
        // it — it exists to find out what that rate should be. Deriving the TLS
        // profile by hand is the visible cost of opting out.
        PortalClient::with_profile(
            TlsProfile::for_host(host),
            HostAllowlist::portal_family(),
            PortalClientConfig {
                requests_per_second: 1_000,
                burst: 1_000,
                retry: RetryPolicy::none(),
                request_timeout: Duration::from_secs(30),
                ..PortalClientConfig::default()
            },
        )
    }

    /// Issue one request and classify what came back.
    ///
    /// `HttpError::RateLimited` is its own variant rather than a 429-shaped
    /// `UpstreamClientError` — the client lifts 429 out early so it can read
    /// `Retry-After`. Matching on `UpstreamClientError { status: 429 }` would
    /// silently never fire, and every 429 would have been counted as a
    /// transport failure: the ladder would still halt, but the fixture would
    /// blame the network for a portal politely naming its own limit.
    async fn probe(client: &PortalClient, url: &Url) -> Outcome {
        let started = Instant::now();
        match client.get_bytes(url).await {
            Ok(_) => Outcome::Answered(started.elapsed()),
            Err(HttpError::CertificateRejected { .. } | HttpError::CertificateExpired { .. }) => {
                Outcome::CertificateRejected
            }
            Err(HttpError::RateLimited { .. }) => Outcome::RateLimited,
            Err(HttpError::UpstreamClientError { status, .. }) => Outcome::ClientError(status),
            Err(HttpError::UpstreamServerError { status, .. }) => Outcome::ServerError(status),
            Err(_) => Outcome::Transport,
        }
    }

    /// The sequential reference, one request at a time.
    ///
    /// Warm-up and baseline in one run, because they are the same request at
    /// the same rate — only the first [`WARM_UP_REQUESTS`] of them are thrown
    /// away, and [`climb`] does the throwing. See [`WARM_UP_REQUESTS`] for the
    /// portal that made this necessary.
    async fn reference(client: &PortalClient, url: &Url) -> Vec<Outcome> {
        let total = WARM_UP_REQUESTS + BASELINE_REQUESTS;
        let mut outcomes = Vec::with_capacity(total);
        for _ in 0..total {
            outcomes.push(probe(client, url).await);
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        outcomes
    }

    /// Measure one portal end to end.
    async fn characterise(target: &Target) -> Result<Characterisation, String> {
        let client =
            measuring_client(target.host).map_err(|e| format!("{}: {e}", target.portal))?;
        let url = Url::parse(target.probe).map_err(|e| format!("{}: {e}", target.portal))?;

        eprintln!(
            "== {} — {WARM_UP_REQUESTS} warm-up then {BASELINE_REQUESTS} sequential",
            target.portal
        );
        let base = reference(&client, &url).await;

        let mut result = climb(
            target.portal,
            &base,
            |concurrency| {
                let client = client.clone();
                let url = url.clone();
                async move {
                    let mut issued = 0;
                    let mut outcomes = Vec::with_capacity(REQUESTS_PER_RUNG);
                    while issued < REQUESTS_PER_RUNG {
                        let batch = usize::try_from(concurrency)
                            .unwrap_or(1)
                            .min(REQUESTS_PER_RUNG - issued);
                        let mut handles = Vec::with_capacity(batch);
                        for _ in 0..batch {
                            let client = client.clone();
                            let url = url.clone();
                            handles.push(tokio::spawn(async move { probe(&client, &url).await }));
                        }
                        for handle in handles {
                            outcomes.push(handle.await.unwrap_or(Outcome::Transport));
                        }
                        issued += batch;
                    }
                    eprintln!("   concurrency {concurrency}: {} requests", outcomes.len());
                    outcomes
                }
            },
            RUNG_COOLDOWN,
        )
        .await;

        result.declared_limits = declared_limits(&client, &url).await;
        result.total_requests += HEADER_PROBE_REQUESTS;
        eprintln!("   halt: {}", result.halt.describe());
        Ok(result)
    }

    /// Whatever the portal says about its own limits, plus its CORS stance.
    ///
    /// One request. Recorded whether or not anything is found — "declares
    /// nothing" is the answer for most CKAN deployments, and it is worth
    /// writing down once rather than leaving the next person to re-check.
    ///
    /// `access-control-allow-origin` rides along because it comes from the same
    /// response, which is the whole reason `KNOWN-LIMITATIONS.md` could list
    /// CORS as unprobed for so long: nobody was going to make a separate trip
    /// for it.
    async fn declared_limits(client: &PortalClient, url: &Url) -> BTreeMap<String, String> {
        let Ok(headers) = client.response_headers(url).await else {
            return BTreeMap::new();
        };
        headers
            .into_iter()
            .filter(|(name, _)| {
                name.contains("ratelimit")
                    || name == "retry-after"
                    || name.starts_with("access-control-")
            })
            .collect()
    }

    /// The measurement of record.
    ///
    /// Ignored, feature-gated, and never part of required CI: it takes minutes
    /// and it touches every live government portal a ladder may be pointed at.
    ///
    /// # Every portal's verdict is printed the moment it is known
    ///
    /// Not collected and printed at the end. The workflow that runs this greps
    /// stdout and already handles a partial set — it counts what it finds and
    /// records the rest under `not_characterised` — so feeding it incrementally
    /// means a run that dies on the sixth portal still yields the five that
    /// answered. The first version accumulated everything and printed after the
    /// loop, which would have thrown away ten minutes of real requests to
    /// government infrastructure the first time anything hung.
    #[tokio::test]
    #[ignore = "climbs a ladder against live government portals; run deliberately, on a clean network"]
    async fn characterise_every_portal() {
        assert_eq!(
            TARGETS.len(),
            PORTAL_COUNT,
            "`PORTAL_COUNT` is what the deadline arithmetic is checked against, and it no \
             longer matches the target list"
        );

        // A filter that names nothing real would measure nothing and say so only
        // by the count, which reads exactly like six portals refusing.
        let filter = std::env::var(PORTAL_FILTER_VAR).ok();
        if let Some(list) = filter.as_deref() {
            for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                assert!(
                    TARGETS.iter().any(|t| t.portal.eq_ignore_ascii_case(name)),
                    "{PORTAL_FILTER_VAR} names `{name}`, which is not a portal this harness \
                     knows. Known: {}",
                    TARGETS
                        .iter()
                        .map(|t| t.portal)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            eprintln!("== filtered to: {list}");
        }

        let mut characterised = 0_usize;
        let mut failures = Vec::new();

        for target in TARGETS {
            if !is_selected(target.portal, filter.as_deref()) {
                continue;
            }
            let verdict =
                match tokio::time::timeout(PER_PORTAL_DEADLINE, characterise(target)).await {
                    Err(_elapsed) => Err(format!(
                        "{}: exceeded the {}-minute per-portal deadline. The portal was answering \
                     — a failure would have halted the climb — but too slowly to finish, which \
                     is a finding about the portal rather than about the harness.",
                        target.portal,
                        PER_PORTAL_DEADLINE.as_secs() / 60
                    )),
                    Ok(Err(why)) => Err(why),
                    Ok(Ok(result)) => result.is_credible().map(|()| result),
                };

            match verdict {
                Ok(result) => {
                    println!("{}", super::fixture_entry(&result));
                    characterised += 1;
                }
                Err(why) => {
                    println!("NOT CHARACTERISED — {why}");
                    failures.push(why);
                }
            }
        }

        assert!(
            characterised > 0,
            "no portal was characterised. Every one of {} failed:\n  {}\n\
             If this is a sandbox behind a TLS-intercepting proxy, that is the finding — \
             re-run on a clean network rather than recording these numbers.",
            TARGETS.len(),
            failures.join("\n  ")
        );
    }
}

/// One portal's row, as the fixture records it.
///
/// Emitted as JSON lines rather than assembled into the whole document here:
/// the workflow collects them, and a partial run should still yield the portals
/// that did answer.
#[must_use]
pub fn fixture_entry(result: &Characterisation) -> String {
    let rungs: Vec<String> = result
        .rungs
        .iter()
        .map(|r| {
            format!(
                r#"{{"concurrency":{},"requests":{},"p50_ms":{},"p95_ms":{},"max_ms":{},"outcomes":{}}}"#,
                r.concurrency,
                r.requests,
                r.p50_ms,
                r.p95_ms,
                r.max_ms,
                json_map(&r.outcomes.iter().map(|(k, v)| (*k, v.to_string())).collect())
            )
        })
        .collect();

    format!(
        r#"{{"portal":"{}","baseline_p50_ms":{},"baseline_p95_ms":{},"highest_good_concurrency":{},"halt":"{}","total_requests":{},"declared_limits":{},"rungs":[{}]}}"#,
        result.portal,
        result.baseline_p50_ms,
        result.baseline_p95_ms,
        result
            .highest_good_concurrency()
            .map_or("null".to_owned(), |c| c.to_string()),
        result.halt.describe().replace('"', "'"),
        result.total_requests,
        json_map(
            &result
                .declared_limits
                .iter()
                .map(|(k, v)| (k.as_str(), format!("\"{}\"", v.replace('"', "'"))))
                .collect()
        ),
        rungs.join(",")
    )
}

/// A tiny JSON object writer, so this file needs no serialiser.
fn json_map(entries: &BTreeMap<&str, String>) -> String {
    let body: Vec<String> = entries
        .iter()
        .map(|(k, v)| format!(r#""{k}":{v}"#))
        .collect();
    format!("{{{}}}", body.join(","))
}

// ------------------------------------------------------------------- the tests
// These need no network, run in ordinary CI, and are the reason the driver
// takes a closure.

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn answered(ms: u64) -> Outcome {
        Outcome::Answered(Duration::from_millis(ms))
    }

    /// A reference run that is uniformly `ms`, so the knee is predictable.
    ///
    /// Warm-up included at the same latency, which is the case where discarding
    /// changes nothing — the tests that care about the discard build their own.
    fn flat_baseline(ms: u64) -> Vec<Outcome> {
        vec![answered(ms); WARM_UP_REQUESTS + BASELINE_REQUESTS]
    }

    /// A reference run where the warm-up is slow and the baseline is not.
    ///
    /// `environnement` on 2026-08-06, in miniature.
    fn cold_then_warm(cold_ms: u64, warm_ms: u64) -> Vec<Outcome> {
        let mut outcomes = vec![answered(cold_ms); WARM_UP_REQUESTS];
        outcomes.extend(vec![answered(warm_ms); BASELINE_REQUESTS]);
        outcomes
    }

    /// Hosts `TARGETS` skips for a reason that is *not* about rate evidence.
    ///
    /// Exactly one, and it is a naming fact rather than a decision about load:
    /// the bare domain is an alias for the `www.` host that *is* characterised,
    /// so probing both would double the traffic to learn the same number twice.
    ///
    /// Every other exemption belongs in `tn_http::why_unmeasured`, because the
    /// question "may a ladder be pointed at this host" and the question "why does
    /// this host have no measured rate" have the same answer, and keeping two
    /// answers is what went wrong. This list previously held a second entry whose
    /// reason contradicted `rate.rs`'s on a matter of fact.
    const NOT_A_RATE_QUESTION: &[(&str, &str)] = &[(
        "openculture.gov.tn",
        "an alias for www.openculture.gov.tn, which is characterised; probing both \
         would double the load on one portal to learn the same number twice",
    )];

    /// `TARGETS` must cover the allowlist, minus written-down exceptions.
    ///
    /// Runs without the `live-tests` feature, which is the point: the coverage
    /// claim used to be checked only inside the `#[ignore]`d live test, where it
    /// could be false for months with nobody seeing it.
    #[test]
    fn every_portal_a_ladder_may_address_is_a_target_or_excused() {
        let measured: Vec<&str> = TARGETS.iter().map(|t| t.host).collect();
        let alias: Vec<&str> = NOT_A_RATE_QUESTION.iter().map(|(host, _)| *host).collect();

        let mut unaccounted = Vec::new();
        for host in tn_http::api_hosts() {
            if measured.contains(host)
                || alias.contains(host)
                || tn_http::why_unmeasured(host).is_some()
            {
                continue;
            }
            unaccounted.push(*host);
        }
        assert!(
            unaccounted.is_empty(),
            "these portals are on the allowlist and neither characterised nor excused: \
             {unaccounted:?}.\n\nEither add a `Target` with the cheapest thing the portal \
             will answer, or record in `tn_http::why_unmeasured` why a ladder must not be \
             pointed at it. Running with neither means the rate limit is a guess that \
             nobody decided."
        );

        // A target for a host nothing may contact would spend real traffic
        // outside the policy the allowlist states.
        for target in TARGETS {
            assert!(
                tn_http::api_hosts().contains(&target.host),
                "`{}` is characterised but not on the API allowlist, so the measurement \
                 would go somewhere this family is not permitted to send requests",
                target.host
            );
        }

        // An excuse for a host that is no longer allowlisted is an excuse for
        // nothing, and reads as coverage.
        for (host, _) in NOT_A_RATE_QUESTION {
            assert!(
                tn_http::api_hosts().contains(host),
                "`{host}` is excused from characterisation but is not on the allowlist \
                 at all; delete the excuse rather than leaving it to look like a decision"
            );
        }
    }

    /// The probe URL must address the host its measuring client is built for.
    ///
    /// `measure` builds a client from `target.host` — that host is the
    /// allowlist entry and the rate profile the ladder runs under — and then
    /// requests `target.probe`. Nothing held the two together. A probe pointed
    /// somewhere else is refused mid-run by the allowlist, or, if that other
    /// host happens to be allowlisted too, measures one portal and files the
    /// numbers under another portal's name.
    ///
    /// It also parses every probe, so a malformed URL is a failing test here
    /// rather than a portal reported as unreachable during a live run.
    ///
    /// This runs without `live-tests`, and that is the point. `portal` and
    /// `probe` had no reader outside that feature, so CI — which does not pass
    /// `--all-features` — compiled the readers out, found the fields dead and
    /// failed the build under `-D warnings`. An `allow` would have answered the
    /// compiler and left the table unchecked. The fields are worth reading, so
    /// they are read.
    #[test]
    fn every_probe_url_addresses_the_host_its_client_is_built_for() {
        for target in TARGETS {
            let url = Url::parse(target.probe).unwrap_or_else(|e| {
                panic!(
                    "{}: `{}` is not a URL ({e}), so the ladder would fail before \
                     reaching the portal",
                    target.portal, target.probe
                )
            });
            assert_eq!(
                url.host_str(),
                Some(target.host),
                "{}: the ladder builds its client for `{}` and then requests `{}`. \
                 The client carries that host's allowlist entry, rate profile and \
                 retry budget, so a probe addressing a different host measures \
                 something the policy was not written for — and the result would be \
                 filed under `{0}` regardless.",
                target.portal,
                target.host,
                target.probe
            );
        }
    }

    /// A portal name is the handle `TN_CHARACTERISE_PORTALS` uses, so naming one
    /// portal must select exactly one.
    ///
    /// Three ways the table can break that, all invisible until a live run:
    /// a duplicate name measures two portals and writes two fixture rows under
    /// one key; an empty name is a portal no filter can ever reach, because a
    /// filter with no names in it falls open to every portal rather than
    /// closed to none (see [`is_selected`]); and a name containing a comma is
    /// read by the filter as two names, neither of which is the portal.
    ///
    /// Asserting the selection itself catches all three, where checking the
    /// strings for each defect separately would catch only the ones thought of.
    #[test]
    fn naming_one_portal_in_the_filter_selects_exactly_that_portal() {
        for target in TARGETS {
            let selected: Vec<&str> = TARGETS
                .iter()
                .filter(|t| is_selected(t.portal, Some(target.portal)))
                .map(|t| t.portal)
                .collect();
            assert_eq!(
                selected,
                vec![target.portal],
                "{PORTAL_FILTER_VAR}=`{}` selects {:?}. A name in `TARGETS` is what a \
                 filter names and what the fixture is keyed by; it has to identify one \
                 portal and no other.",
                target.portal,
                selected
            );
        }
    }

    /// The check that was missing, and that a commit needed.
    ///
    /// `rate.rs` said, in a table, that the concurrency ladder must not be
    /// pointed at `opendata.interieur.gov.tn`. A commit added exactly that host
    /// to `TARGETS`. **Nothing failed** — because the table lived inside
    /// `#[cfg(test)] mod tests` in the library, and this file is a separate
    /// compilation unit that could not see it. Two lists, opposite intents, no
    /// way for either to read the other.
    ///
    /// The table is `tn_http::why_unmeasured` now, and this is the test that
    /// would have caught it. It runs in both directions: a host excused from
    /// evidence must not be a ladder target, and a ladder target must not be
    /// excused — because measuring a host while claiming it is unmeasurable is
    /// as incoherent as the reverse.
    #[test]
    fn a_host_excused_from_rate_evidence_is_never_a_ladder_target() {
        for target in TARGETS {
            assert!(
                tn_http::why_unmeasured(target.host).is_none(),
                "`{}` is a concurrency-ladder target, and `tn_http::why_unmeasured` says \
                 it must not be measured:\n\n  {}\n\nOne of the two is wrong. Changing \
                 this file is not the way to resolve it — the reason above was written \
                 from an observation about the host.",
                target.host,
                tn_http::why_unmeasured(target.host).unwrap_or_default()
            );
        }

        for host in tn_http::unmeasured_on_purpose() {
            assert!(
                !TARGETS.iter().any(|t| t.host == host),
                "`{host}` is excused from rate evidence but appears in TARGETS"
            );
        }

        // And the excuse list is not vacuous — if it empties, this test starts
        // passing for the wrong reason and the guard above is all that is left.
        assert!(
            tn_http::unmeasured_on_purpose().count() > 0,
            "no host is excused from rate evidence; either every portal is now measured \
             (delete this assertion and say so) or the lookup is broken"
        );
    }

    #[test]
    fn the_budget_covers_the_whole_ladder_with_room_to_spare() {
        // If this fails, either the ladder grew or the budget shrank, and the
        // assertion inside `climb` would start firing on a healthy portal.
        let ladder = LADDER.len() * REQUESTS_PER_RUNG;
        let total = ladder + WARM_UP_REQUESTS + BASELINE_REQUESTS + HEADER_PROBE_REQUESTS;
        assert!(
            total <= REQUEST_BUDGET,
            "the full ladder costs {total} requests against a {REQUEST_BUDGET} budget"
        );
        // And that the budget is not so slack it would never catch a loop bug.
        assert!(
            REQUEST_BUDGET < total * 2,
            "a budget of {REQUEST_BUDGET} against a {total}-request ladder would let a \
             runaway loop double the traffic before tripping"
        );
    }

    #[test]
    fn nearest_rank_never_invents_a_latency() {
        let sorted: Vec<Duration> = (1..=20).map(Duration::from_millis).collect();
        // Every percentile must be one of the observations.
        for p in [1, 25, 50, 75, 90, 95, 99, 100] {
            let value = percentile_ms(&sorted, p);
            assert!(
                (1..=20).contains(&value),
                "p{p} produced {value}ms, which no request took"
            );
        }
        assert_eq!(percentile_ms(&sorted, 50), 10);
        assert_eq!(percentile_ms(&sorted, 95), 19);
        assert_eq!(percentile_ms(&sorted, 100), 20);
    }

    #[test]
    fn a_percentile_of_nothing_is_zero_rather_than_a_panic() {
        // Reached when a rung is entirely refusals: there are no latencies to
        // take a percentile of, and panicking inside the measurement would
        // lose the rung that explains why.
        assert_eq!(percentile_ms(&[], 95), 0);
        assert_eq!(percentile_ms(&[Duration::from_millis(7)], 95), 7);
    }

    #[test]
    fn at_twenty_samples_p95_is_not_the_maximum() {
        // The reason REQUESTS_PER_RUNG is 20 and not 15. If this ever fails,
        // the fixture is reporting a maximum under the name p95.
        let sorted: Vec<Duration> = (1..=REQUESTS_PER_RUNG as u64)
            .map(Duration::from_millis)
            .collect();
        assert_ne!(
            percentile_ms(&sorted, 95),
            percentile_ms(&sorted, 100),
            "p95 and the maximum coincide at {REQUESTS_PER_RUNG} samples"
        );
    }

    #[tokio::test]
    async fn a_portal_that_never_bends_climbs_the_whole_ladder() {
        let result = climb(
            "steady",
            &flat_baseline(100),
            |_| async { vec![answered(100); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert_eq!(result.rungs.len(), LADDER.len());
        assert_eq!(
            result.halt,
            Halt::LadderComplete { top: 24 },
            "a portal that tolerates everything must be recorded as the ladder ending, \
             not as a ceiling we found"
        );
        assert_eq!(result.highest_good_concurrency(), Some(24));
    }

    #[tokio::test]
    async fn a_429_halts_the_climb_at_that_rung() {
        let mut rung = 0;
        let result = climb(
            "polite",
            &flat_baseline(100),
            |_| {
                rung += 1;
                let refuse = rung == 3;
                async move {
                    if refuse {
                        let mut out = vec![answered(100); REQUESTS_PER_RUNG - 1];
                        out.push(Outcome::RateLimited);
                        out
                    } else {
                        vec![answered(100); REQUESTS_PER_RUNG]
                    }
                }
            },
            Duration::ZERO,
        )
        .await;

        assert_eq!(
            result.rungs.len(),
            3,
            "the climb must not continue past a refusal"
        );
        assert_eq!(result.halt, Halt::RateLimited { concurrency: 3 });
        // The answer is the rung *before* the one that refused.
        assert_eq!(result.highest_good_concurrency(), Some(2));
    }

    #[tokio::test]
    async fn a_5xx_halts_the_climb_too() {
        let mut rung = 0;
        let result = climb(
            "unwell",
            &flat_baseline(50),
            |_| {
                rung += 1;
                let fail = rung == 2;
                async move {
                    if fail {
                        vec![Outcome::ServerError(503); REQUESTS_PER_RUNG]
                    } else {
                        vec![answered(50); REQUESTS_PER_RUNG]
                    }
                }
            },
            Duration::ZERO,
        )
        .await;

        assert_eq!(
            result.halt,
            Halt::ServerError {
                concurrency: 2,
                status: 503
            }
        );
    }

    #[tokio::test]
    async fn latency_bending_halts_before_the_portal_ever_refuses() {
        // The case the whole design turns on: the portal answers every request,
        // successfully, and is quietly falling over. A ladder that only watched
        // status codes would climb straight through this.
        let mut rung = 0;
        let result = climb(
            "bending",
            &flat_baseline(100),
            |_| {
                rung += 1;
                let slow = rung >= 4;
                async move {
                    if slow {
                        vec![answered(400); REQUESTS_PER_RUNG]
                    } else {
                        vec![answered(100); REQUESTS_PER_RUNG]
                    }
                }
            },
            Duration::ZERO,
        )
        .await;

        assert_eq!(
            result.halt,
            Halt::LatencyKnee {
                concurrency: 5,
                p95_ms: 400,
                baseline_p95_ms: 100
            },
            "400ms against a 100ms baseline is past {KNEE_MULTIPLE}×, so the climb stops"
        );
        assert_eq!(result.highest_good_concurrency(), Some(3));
    }

    #[tokio::test]
    async fn latency_within_the_knee_does_not_halt() {
        // The control. Without it, a knee test that fired on any increase at
        // all would pass the test above and make every portal look fragile.
        let result = climb(
            "slower-but-fine",
            &flat_baseline(100),
            |_| async { vec![answered(250); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert_eq!(
            result.halt,
            Halt::LadderComplete { top: 24 },
            "250ms against a 100ms baseline is inside {KNEE_MULTIPLE}× and is not a knee"
        );
    }

    #[tokio::test]
    async fn a_thin_measurement_is_refused_rather_than_reported() {
        // The `pdf_survey` shape. A portal that dies on the first rung has told
        // us it is down, not how much it can take.
        let result = climb(
            "down",
            &flat_baseline(100),
            |_| async { vec![Outcome::Transport; REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        let verdict = result.is_credible();
        assert!(
            verdict.is_err(),
            "one failed rung is not a characterisation"
        );
        assert!(
            verdict.unwrap_err().contains("reachability"),
            "the failure should say what kind of finding this actually is"
        );
    }

    #[tokio::test]
    async fn one_stray_4xx_does_not_discard_a_good_measurement() {
        // The defect the first live run exposed. `environnement` answered 160
        // of 161 requests and produced a real latency knee; a single 4xx threw
        // all of it away with a message saying the latency described error
        // pages, which was false for 160 of them.
        let mut rung = 0;
        let result = climb(
            "one-blip",
            &flat_baseline(100),
            |_| {
                rung += 1;
                let blip = rung == 4;
                async move {
                    let mut out = vec![answered(100); REQUESTS_PER_RUNG];
                    if blip && let Some(first) = out.first_mut() {
                        *first = Outcome::ClientError(403);
                    }
                    out
                }
            },
            Duration::ZERO,
        )
        .await;

        assert!(
            result.is_credible().is_ok(),
            "1 of {} requests returning 4xx must not void the measurement: {:?}",
            result.total_requests,
            result.is_credible()
        );
        // And the stray is still visible to a reader rather than swallowed.
        let recorded: usize = result
            .rungs
            .iter()
            .filter_map(|r| r.outcomes.get("client_error"))
            .sum();
        assert_eq!(
            recorded, 1,
            "the 4xx is counted even though it is tolerated"
        );
    }

    #[tokio::test]
    async fn a_wrong_probe_url_is_caught_rather_than_measured() {
        // 4xx everywhere means this harness is asking wrongly. Timing error
        // pages and calling it capacity is precisely the kind of confident
        // wrong number this file exists to prevent.
        let result = climb(
            "misprobed",
            &flat_baseline(100),
            |_| async { vec![Outcome::ClientError(404); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert!(
            !matches!(result.halt, Halt::RateLimited { .. }),
            "a 404 is not a refusal and must not halt the climb"
        );
        let verdict = result.is_credible();
        assert!(verdict.is_err());
        assert!(verdict.unwrap_err().contains("4xx"));
    }

    #[tokio::test]
    async fn the_request_budget_is_never_exceeded() {
        // The assertion inside `climb` is the real guard; this proves it counts
        // what it claims to count.
        let result = climb(
            "counted",
            &flat_baseline(10),
            |_| async { vec![answered(10); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        // The warm-up is in here because those requests were issued at the
        // portal. Discarding them from the *summary* must not discard them from
        // the count: a budget that bounded only what the fixture reports would
        // undercount the load this harness places on a public service.
        assert_eq!(
            result.total_requests,
            WARM_UP_REQUESTS + BASELINE_REQUESTS + LADDER.len() * REQUESTS_PER_RUNG
        );
        assert!(result.total_requests <= REQUEST_BUDGET);
    }

    #[tokio::test]
    async fn a_portal_that_hangs_does_not_discard_the_ones_that_answered() {
        // The defect this file shipped with, driven directly. `climb` is the
        // only network-shaped thing in the live path, so a rung that never
        // returns is a portal that never returns — and the loop around it must
        // still have emitted every earlier portal's line.
        //
        // Modelled rather than run against the live test, because the live test
        // needs six portals and a network. What is checked is the property that
        // matters: a timeout is a *value* the caller can print, not a hang that
        // takes the process with it.
        let hang = tokio::time::timeout(
            Duration::from_millis(50),
            climb(
                "hangs",
                &flat_baseline(100),
                |_| async {
                    // Longer than any deadline this harness would allow.
                    tokio::time::sleep(Duration::from_secs(3_600)).await;
                    Vec::new()
                },
                Duration::ZERO,
            ),
        )
        .await;

        assert!(
            hang.is_err(),
            "a rung that never returns must surface as a timeout the caller can record,              not as a climb that never ends"
        );

        // And the portal after it still measures normally — the loop is not
        // poisoned by its predecessor.
        let after = climb(
            "answers",
            &flat_baseline(100),
            |_| async { vec![answered(100); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;
        assert_eq!(after.halt, Halt::LadderComplete { top: 24 });
        assert!(after.is_credible().is_ok());
    }

    #[tokio::test]
    async fn the_warm_up_is_kept_out_of_the_baseline_it_would_have_inflated() {
        // `environnement` on 2026-08-06: a heavy listing page whose first
        // requests pay for a server-side cache fill. The baseline must describe
        // the warmed portal, which is the portal every rung then measures.
        let result = climb(
            "warming",
            &cold_then_warm(500, 100),
            |_| async { vec![answered(100); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert_eq!(
            result.baseline_p50_ms, 100,
            "the cache fill leaked into the baseline"
        );
        assert_eq!(result.baseline_p95_ms, 100);
    }

    #[tokio::test]
    async fn an_inflated_baseline_is_what_hides_a_knee() {
        // The reason this is a defect and not a cosmetic one. The knee is
        // `KNEE_MULTIPLE` × the baseline p95, so the same portal, measured with
        // and without the cache fill in its baseline, gives different verdicts:
        // a warm 100ms baseline finds the knee at 350ms, a cold 500ms one calls
        // the same rung healthy. Under-reporting degradation is the wrong
        // direction for a number a rate limiter is set from.
        let bending = |_| async { vec![answered(350); REQUESTS_PER_RUNG] };

        let warmed = climb("warmed", &cold_then_warm(500, 100), bending, Duration::ZERO).await;
        assert!(
            matches!(warmed.halt, Halt::LatencyKnee { .. }),
            "a 100ms baseline should call 350ms a knee, got {:?}",
            warmed.halt
        );

        // The same run with the fill left in, which is what the harness did
        // before `WARM_UP_REQUESTS` existed.
        let cold = climb(
            "cold",
            &vec![answered(500); WARM_UP_REQUESTS + BASELINE_REQUESTS],
            bending,
            Duration::ZERO,
        )
        .await;
        assert_eq!(
            cold.halt,
            Halt::LadderComplete { top: 24 },
            "the defect being fixed: the same degradation, not reported"
        );
    }

    #[tokio::test]
    async fn a_reference_run_shorter_than_the_warm_up_yields_no_baseline_rather_than_a_panic() {
        // Not reachable from `characterise`, which always issues the full run.
        // Reachable from any future caller, and slicing past the end of a
        // Vec inside the measurement would lose the whole portal.
        let result = climb(
            "truncated",
            &[answered(100)],
            |_| async { vec![answered(100); REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert_eq!(result.baseline_p95_ms, 0);
        // And a zero baseline must not make every rung a knee — the guard in
        // `climb` covers this, and it is what makes the empty case safe.
        assert_eq!(result.halt, Halt::LadderComplete { top: 24 });
    }

    #[tokio::test]
    async fn a_refused_certificate_is_never_reported_as_the_portal_refusing() {
        // The defect this variant exists for. Before it, this rung produced
        // `Halt::Transport` — "connection failed" — and the fixture said
        // agridata and transport had refused us at concurrency 1. They had not:
        // they answered the handshake and we declined their certificate.
        let result = climb(
            "agridata",
            &flat_baseline(100),
            |_| async { vec![Outcome::CertificateRejected; REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        assert_eq!(result.halt, Halt::CertificateRejected { concurrency: 1 });

        let described = result.halt.describe();
        assert!(
            described.contains("this client"),
            "the halt must name us as the one who stopped: {described}"
        );
        for blames_the_portal in ["connection failed", "did not answer", "unreachable"] {
            assert!(
                !described.contains(blames_the_portal),
                "the halt says `{blames_the_portal}`, which is the false claim this \
                 variant exists to prevent: {described}"
            );
        }
    }

    #[tokio::test]
    async fn a_certificate_rejection_is_not_a_measurement_of_anything() {
        // And it must not be described as a reachability finding, which is the
        // sentence the generic rung-count check would have produced.
        let result = climb(
            "agridata",
            &flat_baseline(100),
            |_| async { vec![Outcome::CertificateRejected; REQUESTS_PER_RUNG] },
            Duration::ZERO,
        )
        .await;

        let verdict = result.is_credible().expect_err("this measures nothing");
        assert!(verdict.contains("certificate"), "{verdict}");
        assert!(
            !verdict.contains("did not answer long enough"),
            "that is the generic rung-count sentence, and it is the one that went into the \
             2026-08-06 fixture about two portals that were up: {verdict}"
        );
        assert!(
            verdict.contains("Not a reachability finding"),
            "the verdict must say what this is not, because the previous one said the \
             opposite: {verdict}"
        );
        assert_eq!(
            result.highest_good_concurrency(),
            None,
            "no concurrency was demonstrated, because no request was sent"
        );
    }

    #[tokio::test]
    async fn our_refusal_is_reported_ahead_of_the_portals() {
        // A rung holding both. The portal cannot be judged on requests that
        // never left this process, so the halt that names us wins.
        let mut mixed = vec![Outcome::Transport; 4];
        mixed.push(Outcome::CertificateRejected);
        let result = climb(
            "mixed",
            &flat_baseline(100),
            move |_| {
                let mixed = mixed.clone();
                async move { mixed }
            },
            Duration::ZERO,
        )
        .await;

        assert_eq!(result.halt, Halt::CertificateRejected { concurrency: 1 });
    }

    #[test]
    fn an_absent_filter_measures_everything() {
        // The default, and the one the workflow relies on. A filter that
        // defaulted to *nothing* would turn the measurement of record into a
        // no-op that still exits zero.
        for portal in ["agridata", "ins", "environnement"] {
            assert!(is_selected(portal, None));
        }
    }

    #[test]
    fn a_filter_selects_exactly_what_it_names() {
        let filter = Some("agridata, transport ,data-gov-tn");
        for named in ["agridata", "transport", "data-gov-tn"] {
            assert!(is_selected(named, filter), "{named} was named");
        }
        for absent in ["ins", "openculture", "environnement"] {
            assert!(!is_selected(absent, filter), "{absent} was not named");
        }
        // Whitespace and case are the two ways a shell mangles a list, and both
        // would otherwise silently drop a portal from the run.
        assert!(is_selected("AgriData", Some(" agridata ")));
        // An empty entry is not a wildcard: `a,,b` names two portals.
        assert!(!is_selected("ins", Some("agridata,,transport")));
    }

    #[test]
    fn a_filter_that_names_nothing_measures_everything() {
        // The workflow's optional input arrives as `""` when nobody fills it
        // in, and `std::env::var` cannot tell that from unset. Read literally
        // it selects no portals, and the run would burn a runner to produce an
        // empty fixture while exiting zero.
        for empty in ["", " ", ",", " , , "] {
            assert!(
                is_selected("agridata", Some(empty)),
                "`{empty}` names no portal and must not mean `none`"
            );
        }
    }

    #[test]
    fn the_per_portal_deadline_leaves_room_for_every_portal() {
        // Arithmetic over the real constants rather than copies of them: every
        // portal at its deadline, plus the build the job also pays for, must
        // fit inside the workflow's timeout. Otherwise the deadline never
        // fires — the job dies first and takes every result with it.
        //
        // This failed on its first run, at a six-minute deadline, by one
        // minute. The first version of it also duplicated the constants it was
        // checking, which is why it kept passing against a value it was not
        // reading.
        const BUILD_ALLOWANCE_MINUTES: u64 = 10;
        let portals = PORTAL_COUNT as u64;
        let deadline = PER_PORTAL_DEADLINE.as_secs() / 60;
        assert!(
            portals * deadline + BUILD_ALLOWANCE_MINUTES <= JOB_TIMEOUT_MINUTES,
            "{portals} portals at {deadline} minutes plus a {BUILD_ALLOWANCE_MINUTES}-minute \
             build does not fit in {JOB_TIMEOUT_MINUTES}; either the deadline or the \
             workflow's timeout-minutes is wrong"
        );
    }

    #[test]
    fn the_fixture_entry_is_parseable_json() {
        let result = Characterisation {
            portal: "agridata",
            baseline_p50_ms: 120,
            baseline_p95_ms: 190,
            rungs: vec![summarise(1, &[answered(100), answered(120)])],
            halt: Halt::LadderComplete { top: 24 },
            total_requests: 182,
            declared_limits: BTreeMap::new(),
        };

        let json: serde_json::Value = serde_json::from_str(&fixture_entry(&result))
            .expect("the hand-written JSON writer must produce parseable output");
        let at = |path: &[&str]| -> serde_json::Value {
            let mut node = json.clone();
            for key in path {
                node = key.parse::<usize>().map_or_else(
                    |_| node.get(key).cloned().unwrap_or_default(),
                    |i| node.get(i).cloned().unwrap_or_default(),
                );
            }
            node
        };
        assert_eq!(at(&["portal"]), "agridata");
        assert_eq!(at(&["baseline_p95_ms"]), 190);
        assert_eq!(at(&["rungs", "0", "outcomes", "answered"]), 2);
    }
}

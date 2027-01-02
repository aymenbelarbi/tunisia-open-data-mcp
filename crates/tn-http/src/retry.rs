//! Retry policy.
//!
//! # Why retries are mandatory here, not a nicety
//!
//! Measured during reconnaissance, not hypothesised:
//!
//! - `registre.data.gov.tn` returned 502 on **~10 consecutive attempts** before recovering.
//! - `opendata.interieur.gov.tn` round-robins three IPs and resets TCP connections. It also
//!   rejects `HEAD`, so probes must use `GET`.
//! - `dataportal.ins.tn` returned a transient DNS failure that succeeded immediately after.
//!
//! A client without backoff reports these portals as down when they are merely flaky, which
//! is a wrong answer rather than a slow one.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Exponential backoff with full jitter.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Total attempts, including the first. `1` disables retrying.
    pub max_attempts: u32,
    /// Delay before the second attempt; doubles thereafter.
    pub initial_backoff: Duration,
    /// Ceiling for a single delay.
    pub max_backoff: Duration,
    /// Longest `Retry-After` we are willing to honour before giving up.
    pub max_retry_after: Duration,
    /// Overall time budget for one upstream request: every attempt, every backoff and
    /// every rate-limit wait together. [`TOTAL_BUDGET`] by default, for every host.
    ///
    /// Checked before each attempt and before each sleep, and it also cuts the timeout of
    /// the attempt in flight, so the total cannot pass it by more than scheduling noise.
    pub total_budget: Duration,
}

/// The overall time budget of one upstream request, retries included: 270 seconds.
///
/// ADR-0012. Derived from the 600-second tool deadline
/// (`tn_mcp_common::TOOL_DEADLINE`): a tool that makes two sequential requests must still
/// fit, and 2 x 270 s = 540 s leaves 60 s for parsing and shaping the answer. It is above
/// the INS host's 180-second per-attempt timeout, so one slow-but-answering INS attempt is
/// never cut by it. A tool with more than two sequential requests can still reach the tool
/// deadline; that deadline stays the backstop.
pub const TOTAL_BUDGET: Duration = Duration::from_secs(270);

impl Default for RetryPolicy {
    /// Five with backoff, without pinning a worker for minutes.
    ///
    /// Right for every host that answers. Five attempts spread over roughly eight seconds
    /// absorbs the transient DNS failure and the connection reset recorded above, and a
    /// tool an assistant is waiting on should not spend minutes before saying so.
    ///
    /// It is **not** right for a host that fails in long correlated bursts, and one such
    /// host is on the allowlist. That is what [`Self::for_host`] is for; this default no
    /// longer has to be a compromise between the two.
    fn default() -> Self {
        Self {
            max_attempts: 5,
            initial_backoff: Duration::from_millis(250),
            max_backoff: Duration::from_secs(8),
            max_retry_after: Duration::from_secs(30),
            total_budget: TOTAL_BUDGET,
        }
    }
}

/// Hosts whose measured failure mode the default does not fit, and the evidence.
///
/// Four entries. Another should be added only with a dated measurement, because a retry
/// budget chosen by guessing is a knob tuned by guessing — the objection this project
/// records against offering per-portal `_RPS` and `_CACHE_TTL_SECS` settings.
///
/// `PER_HOST` is checked against the allowlist by
/// `a_host_with_its_own_retry_budget_is_one_this_family_contacts`, so an entry for a host
/// nothing may contact fails the build rather than sitting here unread.
const PER_HOST: &[(&str, u32, Duration)] = &[
    // From abroad every request was answered with HTTP 500 and a page of maintenance, on
    // 2027-01-01 and in the days before, while the same address answered 200 in Tunis
    // (REVERIFY-2027-01-01.md). A second attempt is for a passing fault; more would make
    // everyone abroad wait for the same answer.
    ("www.bct.gov.tn", 2, Duration::from_secs(2)),
    // The same of these two, which reset the connection from abroad instead.
    ("www.marchespublics.gov.tn", 2, Duration::from_secs(2)),
    ("www.ins.tn", 2, Duration::from_secs(2)),
    (
        // Measured 502 on ~10 consecutive attempts during reconnaissance, and re-measured
        // 2026-08-17 at ~17% availability **in correlated bursts**. Correlation is the part
        // that matters: when failures cluster, more attempts inside one burst buy nothing and
        // a longer window buys everything. So this raises `max_backoff` as well as the count,
        // which is the change that actually spans a burst.
        //
        // Eight attempts with a 20s ceiling sleeps for at most ~32s before the last try, and
        // full jitter halves that in expectation. Bounded deliberately: this host holds six
        // records, three of them test data, so it is not worth minutes of an assistant's time.
        //
        // **Unvalidated against the live host.** Nothing in this workspace fetches
        // `registre.data.gov.tn` — it is an API host with no client, and the number below
        // follows from the recorded failure shape rather than from a run that got through.
        "registre.data.gov.tn",
        8,
        Duration::from_secs(20),
    ),
];

impl RetryPolicy {
    /// The policy for `host`.
    ///
    /// [`Self::default`] for everything except the hosts in `PER_HOST`.
    ///
    /// This exists because #62 recorded a contradiction and the obstacle to fixing it:
    /// the module note says registre needed roughly ten attempts, the default gives five,
    /// and *"raising it is not a one-line change because the ceiling is shared with every
    /// other portal."* The ceiling is no longer shared, so the objection is gone. The
    /// default is now the right number for the hosts that answer rather than a compromise
    /// between them and the one that does not.
    #[must_use]
    pub fn for_host(host: &str) -> Self {
        let base = Self::default();
        PER_HOST.iter().find(|(name, _, _)| *name == host).map_or(
            base.clone(),
            |(_, max_attempts, max_backoff)| Self {
                max_attempts: *max_attempts,
                max_backoff: *max_backoff,
                ..base
            },
        )
    }

    /// The hosts carrying a budget of their own, for the guard that checks them.
    pub fn hosts_with_their_own_budget() -> impl Iterator<Item = &'static str> {
        PER_HOST.iter().map(|(host, _, _)| *host)
    }

    /// A policy that never retries, for callers that want to fail fast.
    #[must_use]
    pub fn none() -> Self {
        Self {
            max_attempts: 1,
            ..Self::default()
        }
    }

    /// Whether another attempt is allowed after `attempt` (1-based) has failed.
    #[must_use]
    pub fn should_retry(&self, attempt: u32) -> bool {
        attempt < self.max_attempts
    }

    /// Delay before the attempt following `attempt` (1-based).
    ///
    /// Full jitter — a uniform draw from `[0, exponential)` — because synchronised retries
    /// against an already-struggling portal are how a flaky host becomes a dead one.
    #[must_use]
    pub fn backoff_for(&self, attempt: u32) -> Duration {
        let exponent = attempt.saturating_sub(1).min(16);
        let scaled = self
            .initial_backoff
            .saturating_mul(1_u32.checked_shl(exponent).unwrap_or(u32::MAX));
        let capped = scaled.min(self.max_backoff);
        jitter(capped)
    }
}

/// API hosts for which the shared default budget is the considered answer, with why.
///
/// # Why an exception list rather than nothing
///
/// [`PER_HOST`] answers "which host needs its own budget". Until now nothing answered the
/// question underneath it — **has anyone looked?** A host added to the allowlist inherited
/// the default silently, and a default nobody chose is indistinguishable from a default
/// somebody measured.
///
/// The rate side already solved this. `UNMEASURED_ON_PURPOSE` in [`crate::rate`] is a list
/// of *exceptions* checked against the real registry, and its own note says why that shape
/// wins: a list of members goes stale silently, while a list of exceptions fails loudly when
/// a portal is added, and the only way to quiet it is to decide. This is that list for
/// retry.
///
/// # What these reasons are, and are not
///
/// Mostly an absence of evidence, said plainly rather than dressed up. The default — five
/// attempts with full jitter — suits a host whose failures are *independent*, and the one
/// entry in [`PER_HOST`] is there because registre's are not: ~17% availability in
/// correlated bursts, where more attempts inside one burst buy nothing and a longer window
/// buys everything. For the hosts below, no failure shape has been recorded that the default
/// does not fit. That is a weaker claim than a measurement and it is the true one.
const DEFAULT_BUDGET_CONSIDERED: &[(&str, &str)] = &[
    (
        "data.humdata.org",
        "nothing has been observed failing. Its one documented refusal is HTTP 429, which the \
         default already waits out.",
    ),
    (
        "catalog.data.gov.tn",
        "the national catalog, and the only host with a pinned TLS intermediate. Reachable \
         throughout; its recorded failures are certificate-chain problems, which no number \
         of attempts fixes.",
    ),
    (
        "catalog.agridata.tn",
        "recorded as unreachable for a fortnight and found to be this client refusing its \
         certificate. A retry budget would have changed nothing, which is the argument for \
         leaving it at the default rather than raising it against a symptom.",
    ),
    (
        "catalogue-data.transport.tn",
        "as agridata: the same TunTrust chain, the same misdiagnosis, the same conclusion.",
    ),
    (
        "www.openculture.gov.tn",
        "serves no HTTPS at all, so there is no handshake to fail intermittently. What \
         fails here fails outright.",
    ),
    (
        "openculture.gov.tn",
        "the apex of the above, allowlisted because harvested resource URLs use it.",
    ),
    (
        "dataportal.ins.tn",
        "slow rather than flaky. Its lever is the 180s request timeout in the portal \
         profile, not the attempt count — retrying a request that has not finished is how a \
         slow host becomes an overloaded one.",
    ),
    (
        "opendata.interieur.gov.tn",
        "resets TCP connections while round-robining three IPs, which the default retries \
         through quickly because the next attempt usually lands on a different address. A \
         longer window would sit waiting on a failure mode that resolves immediately.",
    ),
    (
        "www.environnement.gov.tn",
        "seven static workbooks on a TYPO3 site. Nothing has been observed failing.",
    ),
    (
        "www.finances.gov.tn",
        "every request answered on 2026-12-27 and 2026-12-28. No failure has been recorded \
         that five attempts do not fit.",
    ),
    (
        "www.energiemines.gov.tn",
        "slow at times rather than failing: four of nine reports were not complete after 14 \
         seconds on 2026-12-27. Its lever is the 120s request timeout, not the attempt count.",
    ),
    (
        "www.onagri.nat.tn",
        "every request answered on 2026-12-27 and 2026-12-28. No failure has been recorded \
         that five attempts do not fit.",
    ),
    (
        "ec.europa.eu",
        "every request answered in under two seconds on 2027-01-01.",
    ),
    (
        "www.watchwater.tn",
        "every request of some 170 answered on 2027-01-01.",
    ),
    (
        "comtradeapi.un.org",
        "its one refusal is HTTP 403 when the questions of an address are used up, which is not \
         retried: its message says when to ask again.",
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
        MAP_REASON,
    ),
    (
        "deafrica-input-datasets.s3.af-south-1.amazonaws.com",
        MAP_REASON,
    ),
    ("deafrica-services.s3.af-south-1.amazonaws.com", MAP_REASON),
    ("opentopography.s3.sdsc.edu", MAP_REASON),
    ("esa-worldcover.s3.eu-central-1.amazonaws.com", MAP_REASON),
    ("io-10m-annual-lulc.s3.amazonaws.com", MAP_REASON),
    ("isdasoil.s3.amazonaws.com", MAP_REASON),
    ("storage.googleapis.com", MAP_REASON),
    ("s3.waw4-1.cloudferro.com", MAP_REASON),
    ("cdn.proj.org", MAP_REASON),
    ("dmsdata.cr.usgs.gov", MAP_REASON),
    ("data.worldpop.org", MAP_REASON),
    ("rest.emodnet-bathymetry.eu", MAP_REASON),
    ("gis.ngdc.noaa.gov", MAP_REASON),
];

/// Why the map services and the grids are on the default.
const MAP_REASON: &str = "every request answered on 2027-01-01 and 2027-01-02.";

impl RetryPolicy {
    /// Why this host is on the shared default budget, when that is a decision.
    ///
    /// `None` means either that the host carries its own budget, or that nobody has decided
    /// anything — and `every_api_host_has_a_budget_or_a_reason_for_the_default` refuses the
    /// second case.
    #[must_use]
    pub fn why_default_budget(host: &str) -> Option<&'static str> {
        DEFAULT_BUDGET_CONSIDERED
            .iter()
            .find(|(candidate, _)| *candidate == host)
            .map(|(_, reason)| *reason)
    }

    /// Every host for which the default was chosen deliberately.
    pub fn hosts_on_the_default_by_decision() -> impl Iterator<Item = &'static str> {
        DEFAULT_BUDGET_CONSIDERED.iter().map(|(host, _)| *host)
    }
}

/// Uniformly sample `[0, ceiling]`.
///
/// Seeded from the wall clock rather than a PRNG dependency: this is anti-synchronisation
/// jitter, not anything that needs statistical or cryptographic quality.
fn jitter(ceiling: Duration) -> Duration {
    let nanos = ceiling.as_nanos();
    if nanos == 0 {
        return Duration::ZERO;
    }
    let entropy = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_u128, |d| d.subsec_nanos().into());
    // Mix so that two calls inside the same nanosecond tick still diverge.
    let mixed = entropy
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let picked = mixed % nanos.saturating_add(1);
    Duration::from_nanos(u64::try_from(picked).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn default_allows_four_retries_after_the_first_attempt() {
        let p = RetryPolicy::default();
        assert!(p.should_retry(1));
        assert!(p.should_retry(4));
        assert!(!p.should_retry(5));
    }

    #[test]
    fn none_never_retries() {
        assert!(!RetryPolicy::none().should_retry(1));
    }

    #[test]
    fn backoff_never_exceeds_the_ceiling() {
        let p = RetryPolicy::default();
        for attempt in 1..=20 {
            assert!(
                p.backoff_for(attempt) <= p.max_backoff,
                "attempt {attempt} exceeded the cap"
            );
        }
    }

    #[test]
    fn backoff_grows_before_it_saturates() {
        // Full jitter makes any single draw unpredictable, so compare distributions:
        // late attempts should reach higher ceilings than the very first one.
        let p = RetryPolicy::default();
        let early: Duration = (0..64).map(|_| p.backoff_for(1)).max().unwrap_or_default();
        let late: Duration = (0..64).map(|_| p.backoff_for(6)).max().unwrap_or_default();
        assert!(
            late > early,
            "expected later attempts to back off further: early={early:?} late={late:?}"
        );
    }

    #[test]
    fn huge_attempt_counts_do_not_overflow() {
        let p = RetryPolicy::default();
        assert!(p.backoff_for(u32::MAX) <= p.max_backoff);
    }

    /// A budget for a host nothing may contact is a budget nobody reads.
    ///
    /// The same shape as `a_host_excused_from_rate_evidence_is_never_a_ladder_target`
    /// next door: two lists about the same hosts, and a check that keeps them from
    /// drifting. Without it, renaming a host in the allowlist leaves an entry here
    /// silently applying to nothing.
    #[test]
    fn a_host_with_its_own_retry_budget_is_one_this_family_contacts() {
        for host in RetryPolicy::hosts_with_their_own_budget() {
            assert!(
                crate::allowlist::every_host().any(|known| known == host),
                "`{host}` carries a retry budget of its own and is on neither host list, \
                 so nothing can ever reach it and the budget is unread. Remove the entry \
                 or add the host."
            );
        }
    }

    /// Every API host either carries its own budget or records why the default fits.
    ///
    /// The mirror of `a_host_with_its_own_retry_budget_is_one_this_family_contacts` above,
    /// and the direction that was missing. That one proves a budget is reachable; this one
    /// proves the question was **asked** for every host the family contacts. Without it a
    /// portal added to the allowlist inherits five attempts with nobody having considered
    /// whether five is right for it, and nothing anywhere would say so.
    ///
    /// Modelled on `every_api_host_either_carries_evidence_or_says_why_not` in `rate.rs`,
    /// deliberately: two knobs, the same question about coverage, and no reason for them to
    /// be checked differently.
    #[test]
    fn every_api_host_has_a_budget_or_a_reason_for_the_default() {
        let budgeted: Vec<&str> = RetryPolicy::hosts_with_their_own_budget().collect();
        for host in crate::allowlist::API_HOSTS
            .iter()
            .chain(crate::allowlist::PUBLISHER_HOSTS)
            .chain(crate::allowlist::GEO_HOSTS)
        {
            let has_own = budgeted.contains(host);
            let considered = RetryPolicy::why_default_budget(host).is_some();
            assert!(
                has_own || considered,
                "{host} is an API host on the default retry budget with no reason recorded. \
                 Give it an entry in PER_HOST, or add it to DEFAULT_BUDGET_CONSIDERED saying \
                 why five attempts suit its failure shape. \"Nothing has been observed \
                 failing\" is an acceptable reason; silence is not."
            );
        }
    }

    /// The reasons list cannot outlive the reasons.
    ///
    /// Two ways it rots, both borrowed from `the_excuse_list_cannot_outlive_the_excuses`:
    /// an entry for a host that has since been given its own budget, which now reads as
    /// current and is not; and an entry for a host no longer contacted at all, which is
    /// fiction sitting where a decision was.
    #[test]
    fn the_default_budget_reasons_cannot_outlive_their_hosts() {
        let budgeted: Vec<&str> = RetryPolicy::hosts_with_their_own_budget().collect();
        for host in RetryPolicy::hosts_on_the_default_by_decision() {
            assert!(
                crate::allowlist::API_HOSTS.contains(&host)
                    || crate::allowlist::PUBLISHER_HOSTS.contains(&host)
                    || crate::allowlist::GEO_HOSTS.contains(&host),
                "{host} has a recorded reason for taking the default retry budget and is \
                 neither an API host nor a publisher of files or maps — the reason describes a host \
                 nothing reaches."
            );
            assert!(
                !budgeted.contains(&host),
                "{host} is recorded as taking the default deliberately *and* carries its \
                 own budget in PER_HOST. One of the two is stale."
            );
        }
    }

    /// Every host that is *not* named falls back to the shared default.
    #[test]
    fn an_unnamed_host_gets_the_default_budget() {
        let default = RetryPolicy::default();
        for host in [
            "catalog.data.gov.tn",
            "catalog.agridata.tn",
            "example.invalid",
        ] {
            let policy = RetryPolicy::for_host(host);
            assert_eq!(
                policy.max_attempts, default.max_attempts,
                "{host} should be on the default budget"
            );
            assert_eq!(policy.max_backoff, default.max_backoff, "{host}");
        }
    }

    /// And the named one gets a window that actually spans a burst.
    ///
    /// The count alone would not: failures on this host cluster, so extra attempts inside
    /// one burst buy nothing. The ceiling is what widens the window, and asserting both
    /// is what stops a future edit from raising the count and calling it fixed.
    #[test]
    fn the_named_host_gets_both_more_attempts_and_a_longer_window() {
        let default = RetryPolicy::default();
        let policy = RetryPolicy::for_host("registre.data.gov.tn");

        assert!(
            policy.max_attempts > default.max_attempts,
            "the whole point is more attempts than the default's {}",
            default.max_attempts
        );
        assert!(
            policy.max_backoff > default.max_backoff,
            "more attempts at the default {:?} ceiling stays inside one burst; the window \
             has to widen too",
            default.max_backoff
        );

        // The window it actually buys, asserted rather than described: the sum of the
        // un-jittered delays before the final attempt.
        let window: Duration = (1..policy.max_attempts)
            .map(|attempt| {
                let exponent = attempt.saturating_sub(1).min(16);
                policy
                    .initial_backoff
                    .saturating_mul(1_u32.checked_shl(exponent).unwrap_or(u32::MAX))
                    .min(policy.max_backoff)
            })
            .sum();
        assert!(
            window >= Duration::from_secs(30),
            "the retry window is {window:?}; a host failing in bursts needs a window \
             longer than a burst, and under 30s is not that"
        );
        assert!(
            window <= Duration::from_secs(60),
            "the retry window is {window:?}, and an assistant is waiting on this call. \
             Bounded on purpose — this host holds six records, three of them test data."
        );
    }
}

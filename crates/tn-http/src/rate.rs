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
//! carry their reasoning at the point of definition: [`RetryPolicy::default`]
//! ("registre needed roughly ten attempts") and INS's 2 rps / 180s. The rest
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
//! **The two portals where the limiter costs most could not be measured at
//! all.** `find_taxi_lines` issues 21 requests to transport and
//! `find_crop_production_data` up to 26 to agridata; both hosts refused the
//! connection at concurrency 1 on both runs from a GitHub runner while
//! answering curl from elsewhere the same day. Their limits are still guesses.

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
/// a number is *justified* rather than what it is. Of the four hosts the
/// 2026-08-06 characterisation reached, **one** moved: `catalog.data.gov.tn`, to
/// 10. The other three were measured and left here on purpose, each for a reason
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
            // recorded 503ing in earlier work, it is CKAN 2.5.3 from 2016, and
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

            // Everything else, including `catalog.agridata.tn` and
            // `catalogue-data.transport.tn`, which **could not be measured**:
            // both refused the connection at concurrency 1 on two runs twenty
            // minutes apart, from a GitHub datacentre runner, while answering
            // curl from elsewhere the same day. That is a reachability finding
            // about the runner's network path and not a capacity finding, so
            // neither host has evidence and neither moves.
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

    /// A client configuration for `host`, rate included.
    #[must_use]
    pub fn config_for_host(host: &str) -> PortalClientConfig {
        Self::for_host(host).apply(PortalClientConfig {
            retry: RetryPolicy::default(),
            ..PortalClientConfig::default()
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// Every host this family addresses, so the rule below is checked against
    /// all of them rather than the ones someone remembered.
    const EVERY_PORTAL_HOST: &[&str] = &[
        "catalog.data.gov.tn",
        "catalog.agridata.tn",
        "catalogue-data.transport.tn",
        "www.openculture.gov.tn",
        "dataportal.ins.tn",
        "www.environnement.gov.tn",
    ];

    #[test]
    fn unmeasured_hosts_never_exceed_the_conservative_default() {
        // The rule this module exists for. A future change that raises a rate
        // without adding the evidence fails here, naming the host.
        for host in EVERY_PORTAL_HOST {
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
    fn exactly_the_four_reachable_hosts_carry_evidence() {
        // This test previously asserted that *nothing* was measured, and it
        // failed the moment the first characterisation landed — which is what
        // it was for. An "unmeasured" state that quietly becomes a measured one
        // leaves nobody able to tell which numbers were checked.
        //
        // It now pins the other direction. Four hosts answered the ladder on
        // 2026-08-06; two refused the connection from the runner entirely and
        // must stay evidence-free until something reaches them.
        let measured: Vec<&str> = EVERY_PORTAL_HOST
            .iter()
            .filter(|h| RateProfile::for_host(h).evidence.permits_faster())
            .copied()
            .collect();

        assert_eq!(
            measured,
            vec![
                "catalog.data.gov.tn",
                "www.openculture.gov.tn",
                "dataportal.ins.tn",
                "www.environnement.gov.tn",
            ],
            "the set of hosts carrying measured evidence has changed. Adding one means a \
             characterisation run reached it; removing one means evidence was dropped. \
             Either is worth a changelog line."
        );
    }

    #[test]
    fn the_two_unreachable_hosts_gained_nothing_from_a_run_that_could_not_reach_them() {
        // agridata and transport failed at concurrency 1 on both runs, from a
        // GitHub runner, while answering curl from another network the same
        // day. A workflow that ran is not the same as a portal that was
        // measured, and the difference has to survive in the type rather than
        // in someone's memory of the log.
        for host in ["catalog.agridata.tn", "catalogue-data.transport.tn"] {
            let profile = RateProfile::for_host(host);
            assert_eq!(
                profile.evidence,
                RateEvidence::Unmeasured,
                "{host} was never reached by a characterisation run"
            );
            assert_eq!(profile.requests_per_second, CONSERVATIVE_RPS);
        }
    }

    #[test]
    fn only_one_rate_actually_rose() {
        // The measurement raised exactly one limit. Three hosts were measured
        // and deliberately left alone — openculture for its 503 history, INS
        // because the probe was a no-work GET and its real workload is not,
        // environnement because it is the one host that visibly bends.
        //
        // Worth pinning: "measured" reads like "raised", and a future reader
        // skimming for which numbers moved should find that answer here rather
        // than diffing four comment blocks.
        let raised: Vec<&str> = EVERY_PORTAL_HOST
            .iter()
            .filter(|h| RateProfile::for_host(h).requests_per_second > CONSERVATIVE_RPS)
            .copied()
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

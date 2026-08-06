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

/// The rate every unmeasured host gets.
///
/// Deliberately identical to [`PortalClientConfig::default`]: this type changes
/// where the number is *justified*, not what it currently is. Nothing in this
/// commit speeds anything up, because nothing has been measured yet — and
/// shipping a faster default on the strength of a plan would be the same
/// mistake in a new place.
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
            // INS is the one host whose limit was measured before this type
            // existed, and its reasoning is recorded at
            // `InsClient::portal_config`: a Prognoz WCF box that takes minutes
            // to answer a large cube. Reproduced here so the exception is
            // visible alongside the others rather than hidden in another crate.
            //
            // Still `Unmeasured` by this type's standard: it was reasoned from
            // observed timeouts, not from a concurrency ladder. It is *slower*
            // than the conservative default, which needs no evidence — the rule
            // only guards going faster.
            "dataportal.ins.tn" => Self {
                requests_per_second: 2,
                burst: 3,
                request_timeout: Duration::from_secs(180),
                evidence: RateEvidence::Unmeasured,
            },

            // Every other host, pending the characterisation run.
            //
            // When the workflow produces a fixture, each host that answered
            // gets its own arm here with `RateEvidence::Measured` naming the
            // run — and `configured_rates_match_the_recorded_measurement` in
            // `tests/rate_evidence.rs` then holds the two together.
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
    fn nothing_is_measured_yet_and_that_is_recorded_rather_than_implied() {
        // Pinned deliberately. When the characterisation workflow runs and a
        // host gains `Measured` evidence, this test fails and forces the
        // changelog entry that says so. An "unmeasured" state that quietly
        // becomes a measured one leaves nobody able to tell which numbers were
        // checked.
        let measured: Vec<&str> = EVERY_PORTAL_HOST
            .iter()
            .filter(|h| RateProfile::for_host(h).evidence.permits_faster())
            .copied()
            .collect();

        assert!(
            measured.is_empty(),
            "these hosts now carry measured evidence: {measured:?}. That is the \
             intended direction — update this test, add them to \
             `tests/rate_evidence.rs`, and say so in the changelog."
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

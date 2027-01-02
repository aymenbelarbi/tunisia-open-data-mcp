//! Liveness and readiness.
//!
//! # Readiness does not depend on the portals
//!
//! The tempting design is `/readyz` → 503 when no portal answers. It is wrong
//! here, in a way that turns a partial outage into a total one.
//!
//! Under an orchestrator, failing readiness removes the pod from service. So
//! during a ministry outage a rolling deploy would bring up a new pod that
//! never becomes ready, the old pod would be drained anyway, and the result is
//! *nothing serving* — caused by a portal being down, which is a normal
//! Tuesday for this corpus.
//!
//! It also contradicts the rest of the design. The portal registry degrades
//! rather than failing, and the server keeps `list_portals` working precisely
//! so a model or an operator can ask **why** data is missing. Removing it from
//! rotation is removing the only thing that can answer.
//!
//! # Read when asked, not at startup
//!
//! Portals are checked in the background, after the server starts listening,
//! and a portal that is down is checked again every few minutes. So the probe
//! reads availability through a [`PortalReporter`] each time it is asked. Until
//! 2026-12-07 it reported a list taken once at startup, and a portal that came
//! back was reported down for the life of the process.
//!
//! So: readiness means *this process can serve MCP*, which it can as soon as it
//! is listening. Portal availability is reported in the body, where a dashboard
//! can alert on it without a load balancer acting on it.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use serde::Serialize;

/// One portal's line in a health response.
#[derive(Debug, Clone, Serialize)]
pub struct PortalHealth {
    /// Portal identifier.
    pub id: String,
    /// Whether it answered when last checked.
    pub available: bool,
    /// When it was last checked, in seconds since the Unix epoch. Absent while
    /// its first check is still running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<u64>,
}

/// Where the readiness probe reads portal availability from, each time it is
/// asked.
#[derive(Clone)]
pub struct PortalReporter(Option<Arc<dyn Fn() -> Vec<PortalHealth> + Send + Sync>>);

impl PortalReporter {
    /// For a server with no portal registry: reports no portals.
    ///
    /// The three single-portal servers use this. A one-element list would
    /// present liveness as if it were a choice between portals.
    #[must_use]
    pub fn none() -> Self {
        Self(None)
    }

    /// Reports whatever `read` returns at the moment the probe is asked.
    pub fn new(read: impl Fn() -> Vec<PortalHealth> + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(read)))
    }

    /// Reports `portals`, always. For tests, and for a caller whose portals
    /// never change.
    #[must_use]
    pub fn fixed(portals: Vec<PortalHealth>) -> Self {
        Self::new(move || portals.clone())
    }

    /// What it reports now.
    #[must_use]
    pub fn read(&self) -> Vec<PortalHealth> {
        self.0.as_ref().map_or_else(Vec::new, |read| read())
    }
}

impl fmt::Debug for PortalReporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PortalReporter")
            .field("portals", &self.read())
            .finish()
    }
}

/// What a probe gets back.
#[derive(Debug, Clone, Serialize)]
pub struct HealthReport {
    /// `"ok"`, always, when the process is answering at all.
    pub status: &'static str,
    /// Which server this is.
    pub server: String,
    /// Crate version.
    pub version: &'static str,
    /// How the server authenticates: `"bearer"` for static tokens, `"oauth"` for access
    /// tokens of an authorization server.
    ///
    /// Not a disclosure. This endpoint is unauthenticated, and a caller learns
    /// the same thing in one request to `/mcp`: either it answers or it returns
    /// `401`.
    pub auth: &'static str,
    /// Seconds since start.
    pub uptime_seconds: u64,
    /// Per-portal availability. Empty for servers with no portal registry.
    ///
    /// Reported, never acted on — see the module documentation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub portals: Vec<PortalHealth>,
    /// How many portals answered, of how many configured.
    pub portals_available: usize,
    /// Drift signals emitted since startup. Non-zero deserves a look.
    pub drift_signals: u64,
    /// Tool calls served, by outcome.
    pub calls: CallCounts,
    /// Portal requests retried, and failed for good, since startup.
    pub upstream: UpstreamCounts,
    /// Cache lookups since startup.
    pub cache: CacheCounts,
    /// Requests refused for want of a valid bearer token since startup. A rising count
    /// is someone presenting a wrong or removed token; the log says from which peer.
    pub auth_failures: u64,
    /// Of those, how many for each reason, by the name the log gives it.
    pub auth_refusals: BTreeMap<&'static str, u64>,
    /// Fetches of the authorization server's keys that failed since startup, in OAuth mode.
    /// The last good set stays in force; a rising count means a key rotation would be missed.
    pub oauth_key_refresh_failures: u64,
    /// Requests refused with `429` since startup, because a caller's or the whole
    /// server's rate limit was spent.
    pub rate_limited: u64,
    /// Requests refused with `403` since startup, because of their `Origin`.
    pub origin_refused: u64,
    /// HTTP sessions of clients of revisions before `2026-07-28`.
    pub sessions: SessionCounts,
    /// The parsing slots, right now.
    pub parsing: ParseCounts,
}

/// HTTP sessions (#542): one gauge, `open`, and six counts since startup. All zero with
/// `TN_MCP_LEGACY_SESSIONS=0`.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct SessionCounts {
    /// Open right now, of at most `TN_MCP_SESSION_MAX`.
    pub open: u64,
    /// Opened by an `initialize`.
    pub opened: u64,
    /// `initialize` requests refused with `503` because every slot was taken.
    pub refused_full: u64,
    /// Ended because they served nothing for `TN_MCP_SESSION_IDLE_SECS`.
    pub ended_idle: u64,
    /// Ended because `TN_MCP_PING_MISSES` pings in a row got no answer.
    pub ended_unanswered_pings: u64,
    /// Requests refused with `404` because another credential opened the session they named.
    pub refused_credential: u64,
    /// Pings that got no answer in time.
    pub pings_unanswered: u64,
}

/// The process's parsing slots (#321): gauges, so they fall as parses end.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ParseCounts {
    /// Slots held, of two.
    pub slots_held: u64,
    /// Of those, parses whose caller was answered at the deadline and which still run.
    pub abandoned: u64,
}

/// Portal-request totals.
///
/// Read from the same counters the shutdown snapshot logs. They were never fed
/// until 2026-12-08, which is why this report did not carry them (CODE-09).
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct UpstreamCounts {
    /// Retries: one per attempt that failed and was tried again, so a request answered
    /// on its fourth attempt adds three.
    pub retries: u64,
    /// Requests the portal did not serve, after their retries: unreachable, server
    /// errors, rate limiting, a refused certificate. Not a 4xx, which is an answer.
    pub failures: u64,
    /// Requests answered through the relay (`TN_RELAY_URL`), because the site did not answer
    /// this server. Always 0 without one.
    pub relayed: u64,
}

/// Cache totals.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct CacheCounts {
    /// Lookups answered from a fresh entry, without waiting on a portal.
    pub hits: u64,
    /// Lookups that needed a refresh.
    pub misses: u64,
    /// Answers served from an entry past its age because a refresh failed.
    pub stale_served: u64,
    /// Refreshes that came back partial and were discarded.
    pub incomplete_refreshes: u64,
}

/// Tool-call totals, flattened for a dashboard.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct CallCounts {
    /// Calls that answered.
    pub ok: u64,
    /// Calls that returned an error the model could read.
    pub tool_errors: u64,
    /// Calls rejected before dispatch.
    pub protocol_errors: u64,
    /// Calls the client withdrew before they were answered.
    pub cancelled: u64,
}

impl HealthReport {
    /// Build a report from the live counters.
    ///
    /// `auth` comes from the live [`Authenticator`](crate::Authenticator) that
    /// is actually deciding requests, rather than from the configuration that
    /// built it. A probe reporting the intent while the edge enforced something
    /// else would be worse than not reporting it.
    #[must_use]
    pub fn build(
        server: &str,
        auth: &'static str,
        metrics: &tn_observability::Metrics,
        portals: Vec<PortalHealth>,
    ) -> Self {
        let snapshot = metrics.snapshot();
        let mut calls = CallCounts::default();
        for stats in snapshot.tools.values() {
            calls.ok += stats.ok;
            calls.tool_errors += stats.tool_errors;
            calls.protocol_errors += stats.protocol_errors;
            calls.cancelled += stats.cancelled;
        }

        Self {
            status: "ok",
            server: server.to_owned(),
            version: env!("CARGO_PKG_VERSION"),
            auth,
            uptime_seconds: snapshot.uptime_seconds,
            portals_available: portals.iter().filter(|p| p.available).count(),
            portals,
            drift_signals: snapshot.drift_signals,
            calls,
            upstream: UpstreamCounts {
                retries: snapshot.upstream_retries,
                failures: snapshot.upstream_failures,
                relayed: snapshot.upstream_relayed,
            },
            cache: CacheCounts {
                hits: snapshot.cache_hits,
                misses: snapshot.cache_misses,
                stale_served: snapshot.cache_stale_served,
                incomplete_refreshes: snapshot.cache_incomplete_refreshes,
            },
            auth_failures: snapshot.auth_failures,
            auth_refusals: snapshot.auth_refusals,
            oauth_key_refresh_failures: snapshot.oauth_key_refresh_failures,
            rate_limited: snapshot.rate_limited,
            origin_refused: snapshot.origin_refused,
            sessions: SessionCounts {
                open: snapshot.sessions_open,
                opened: snapshot.sessions_opened,
                refused_full: snapshot.sessions_refused_full,
                ended_idle: snapshot.sessions_ended_idle,
                ended_unanswered_pings: snapshot.sessions_ended_unanswered_pings,
                refused_credential: snapshot.sessions_refused_credential,
                pings_unanswered: snapshot.session_pings_unanswered,
            },
            parsing: ParseCounts {
                slots_held: snapshot.parse_slots_held,
                abandoned: snapshot.parses_abandoned,
            },
        }
    }

    /// Serialise, falling back to a minimal object rather than failing a probe.
    ///
    /// A probe endpoint that can return 500 because of a serialisation bug is a
    /// probe endpoint that can restart-loop a healthy process.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"status":"ok"}"#.to_owned())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use std::time::Duration;

    use tn_observability::{Metrics, Outcome};

    use super::*;

    #[test]
    fn the_portal_and_cache_counters_are_in_the_report() {
        // CODE-09: these were counted for the shutdown snapshot only, and in remote
        // mode a process that runs for weeks never shuts down to log it.
        let metrics = Metrics::new();
        metrics.record_upstream_retry();
        metrics.record_upstream_failure();
        metrics.record_upstream_relayed();
        metrics.record_cache_hit();
        metrics.record_cache_miss();
        metrics.record_cache_stale_served();
        metrics.record_cache_incomplete_refresh();

        let json: serde_json::Value = serde_json::from_str(
            &HealthReport::build("tn-opendata-mcp", "bearer", &metrics, Vec::new()).to_json(),
        )
        .expect("JSON");
        for pointer in [
            "/upstream/retries",
            "/upstream/failures",
            "/upstream/relayed",
            "/cache/hits",
            "/cache/misses",
            "/cache/stale_served",
            "/cache/incomplete_refreshes",
        ] {
            assert_eq!(
                json.pointer(pointer),
                Some(&1.into()),
                "{pointer} in {json}"
            );
        }
    }

    #[test]
    fn the_session_counters_are_in_the_report() {
        let metrics = Metrics::new();
        for _ in 0..3 {
            metrics.session_slot_taken();
            metrics.record_session_opened();
        }
        metrics.session_slot_freed();
        metrics.record_session_ended_idle();
        for _ in 0..4 {
            metrics.record_session_refused_full();
        }
        for _ in 0..5 {
            metrics.record_session_refused_credential();
        }
        for _ in 0..6 {
            metrics.record_session_ping_unanswered();
        }
        for _ in 0..7 {
            metrics.record_session_ended_unanswered_pings();
        }
        let report = HealthReport::build("tn-opendata-mcp", "bearer", &metrics, Vec::new());
        let json: serde_json::Value = serde_json::from_str(&report.to_json()).expect("JSON");
        assert_eq!(
            json.get("sessions"),
            Some(&serde_json::json!({
                "open": 2, "opened": 3, "refused_full": 4, "ended_idle": 1,
                "ended_unanswered_pings": 7, "refused_credential": 5, "pings_unanswered": 6
            })),
            "{json}"
        );
    }

    fn portals() -> Vec<PortalHealth> {
        vec![
            PortalHealth {
                id: "datagovtn".to_owned(),
                available: true,
                checked_at: Some(1),
            },
            PortalHealth {
                id: "agridata".to_owned(),
                available: false,
                checked_at: Some(1),
            },
        ]
    }

    #[test]
    fn a_server_with_every_portal_down_is_still_ok() {
        // The rule this module exists for. Failing readiness during a ministry
        // outage would drain the only process that can explain the outage.
        let metrics = Metrics::new();
        let all_down = vec![PortalHealth {
            id: "datagovtn".to_owned(),
            available: false,
            checked_at: None,
        }];
        let report = HealthReport::build("tn-opendata-mcp", "bearer", &metrics, all_down);

        assert_eq!(report.status, "ok");
        assert_eq!(report.portals_available, 0);
    }

    #[test]
    fn availability_is_reported_even_though_it_is_not_acted_on() {
        // A dashboard needs the number even when the load balancer must not
        // use it.
        let report = HealthReport::build("tn-opendata-mcp", "bearer", &Metrics::new(), portals());
        assert_eq!(report.portals_available, 1);
        assert_eq!(report.portals.len(), 2);
    }

    #[test]
    fn call_counts_are_summed_across_every_tool() {
        let metrics = Metrics::new();
        metrics.record_call("list_portals", true, Outcome::Ok, Duration::from_millis(1));
        metrics.record_call("list_themes", true, Outcome::Ok, Duration::from_millis(1));
        metrics.record_call(
            "list_themes",
            true,
            Outcome::ToolError,
            Duration::from_millis(1),
        );
        metrics.record_call(
            "nope",
            false,
            Outcome::ProtocolError,
            Duration::from_millis(1),
        );

        let report = HealthReport::build("tn-opendata-mcp", "bearer", &metrics, vec![]);
        assert_eq!(report.calls.ok, 2);
        assert_eq!(report.calls.tool_errors, 1);
        assert_eq!(report.calls.protocol_errors, 1);
    }

    #[test]
    fn a_server_with_no_registry_omits_the_portal_list_entirely() {
        // tn-ins-mcp and tn-environnement-mcp have no portal registry, and an
        // empty array would read as "all portals are down".
        let report = HealthReport::build("tn-ins-mcp", "bearer", &Metrics::new(), vec![]);
        let json = report.to_json();
        assert!(!json.contains("\"portals\""), "{json}");
        assert!(json.contains("\"portals_available\":0"), "{json}");
    }

    #[test]
    fn the_report_serialises_to_the_keys_a_dashboard_would_query() {
        let report = HealthReport::build("tn-opendata-mcp", "bearer", &Metrics::new(), portals());
        let value: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();

        for key in [
            "status",
            "server",
            "version",
            "auth",
            "uptime_seconds",
            "portals",
            "portals_available",
            "drift_signals",
            "calls",
        ] {
            assert!(value.get(key).is_some(), "missing `{key}` in {value}");
        }
        assert_eq!(
            value.pointer("/status").and_then(|s| s.as_str()),
            Some("ok")
        );
    }

    #[test]
    fn the_auth_scheme_reaches_the_probe_body_verbatim() {
        let report = HealthReport::build("tn-opendata-mcp", "bearer", &Metrics::new(), vec![]);
        let json = report.to_json();
        assert!(json.contains("\"auth\":\"bearer\""), "{json}");
    }

    #[test]
    fn drift_reaches_the_probe_body() {
        // The one number worth paging on, so it must not need a log scrape.
        let metrics = Metrics::new();
        tn_observability::DriftSignal::DatastoreDeactivated {
            portal: "datagovtn".to_owned(),
            resource_id: "abc".to_owned(),
        }
        .emit(&metrics);

        let report = HealthReport::build("tn-opendata-mcp", "bearer", &metrics, vec![]);
        assert_eq!(report.drift_signals, 1);
    }
}

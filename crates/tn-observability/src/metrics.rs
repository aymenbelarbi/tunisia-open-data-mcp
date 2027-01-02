//! Per-tool counters and latency, held in the process and dumped on demand.
//!
//! # Why not the `metrics` crate
//!
//! `metrics` + `metrics-exporter-prometheus` is the reflex, and it would be the
//! wrong reflex here. Over stdio, the default transport, there is no socket to
//! mount a `/metrics` scrape endpoint on, so the exporter would be dead weight
//! and the facade indirection would buy nothing. What remains (counters and a
//! bucketed histogram) is the code below.
//!
//! Remote mode does have an HTTP surface. [`Metrics::snapshot`] is a plain
//! serialisable value, and `tn-mcp-remote` renders its process-wide counters
//! into the `/readyz` report without touching this module.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;

/// Bucket upper bounds in milliseconds, last one unbounded.
///
/// Chosen from measured portal behaviour rather than from a default: a cached
/// answer lands under 10 ms, a healthy CKAN `package_search` in the 250 ms
/// bucket, and the INS dictionary took 40 s to deliver 2.3 MB. Buckets that
/// stopped at one second would put "fine" and "about to time out" in the same
/// place, which is precisely the distinction an operator needs.
const LATENCY_BUCKETS_MS: [u64; 7] = [10, 50, 250, 1_000, 5_000, 30_000, u64::MAX];

/// How a tool call ended.
///
/// The split between the two error arms mirrors `tn_mcp_common::ToolErrorKind`:
/// a protocol error means *a tool name that does not exist, or this server is
/// broken*; a tool error means *the portal or the request was*, a refused
/// argument included. Counting them together would hide a client or server bug
/// behind portal flakiness, which is the more common noise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The tool answered.
    Ok,
    /// The model was told why it could not be answered.
    ToolError,
    /// A tool name that does not exist, or an invariant this server broke — a caught
    /// panic among them. A refused argument is a [`Outcome::ToolError`] (M11).
    ProtocolError,
    /// The client withdrew the call, or its connection closed, before an answer: the
    /// call's work was dropped and nothing was sent. Neither the client's fault nor the
    /// portal's, so counted apart from both.
    Cancelled,
}

impl Outcome {
    /// The value used in the `outcome` log field.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::ToolError => "tool_error",
            Self::ProtocolError => "protocol_error",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One bound of the latency histogram and the calls at or under it.
///
/// Cumulative, as a Prometheus `le` bucket is: a 5 ms call is counted in every bucket from
/// `10` up, so the last one (`+Inf`) holds every call and the list reads in numeric order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LatencyBucket {
    /// The bound in milliseconds, written `+Inf` for the last.
    pub le_ms: String,
    /// Calls that took this long or less.
    pub count: u64,
}

/// Ends a call's `in_flight` count if the call is dropped unrecorded. See
/// [`Metrics::begin_call`].
#[derive(Debug)]
pub struct InFlightGuard<'a> {
    metrics: &'a Metrics,
    key: String,
    armed: bool,
}

impl InFlightGuard<'_> {
    /// The call is about to be recorded, which ends its count itself.
    pub fn recorded(&mut self) {
        self.armed = false;
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        if self.armed
            && let Ok(mut tools) = self.metrics.tools.lock()
            && let Some(stats) = tools.get_mut(&self.key)
        {
            stats.in_flight = stats.in_flight.saturating_sub(1);
        }
    }
}

fn empty_buckets() -> Vec<LatencyBucket> {
    LATENCY_BUCKETS_MS
        .iter()
        .map(|&bound| LatencyBucket {
            le_ms: bucket_label(bound),
            count: 0,
        })
        .collect()
}

/// Cumulative statistics for one tool.
#[derive(Debug, Clone, Serialize)]
pub struct ToolStats {
    /// Calls that answered.
    pub ok: u64,
    /// Calls that returned a tool error the model can read.
    pub tool_errors: u64,
    /// Calls rejected before dispatch.
    pub protocol_errors: u64,
    /// Calls the client withdrew before they were answered.
    pub cancelled: u64,
    /// Sum of all call durations, for a mean.
    pub total_micros: u64,
    /// Slowest single call.
    pub max_micros: u64,
    /// Cumulative counts per `LATENCY_BUCKETS_MS`, in increasing bound order, every bound
    /// present. See [`ToolStats::latency_quantile_bound_ms`] for how a percentile is read
    /// from them.
    pub latency_buckets_ms: Vec<LatencyBucket>,
    /// Calls of this tool running right now: a gauge, from the start of dispatch to the
    /// answer.
    pub in_flight: u64,
    /// Bytes of every answer, serialised, summed. Divide by [`ToolStats::calls`] for a
    /// mean; a refused or failed call adds the size of its error answer.
    pub response_bytes_total: u64,
    /// The largest single answer, in bytes.
    pub response_bytes_max: u64,
}

impl Default for ToolStats {
    fn default() -> Self {
        Self {
            ok: 0,
            tool_errors: 0,
            protocol_errors: 0,
            cancelled: 0,
            total_micros: 0,
            max_micros: 0,
            latency_buckets_ms: empty_buckets(),
            in_flight: 0,
            response_bytes_total: 0,
            response_bytes_max: 0,
        }
    }
}

impl ToolStats {
    /// Every call recorded, whatever the outcome.
    #[must_use]
    pub const fn calls(&self) -> u64 {
        self.ok + self.tool_errors + self.protocol_errors + self.cancelled
    }

    /// Mean duration in milliseconds, or `None` before the first call.
    ///
    /// A mean, not a percentile: keeping enough samples for a true p99 costs
    /// memory that a long-lived stdio process should not spend, and the buckets
    /// below already answer the question a percentile is usually asked for.
    #[must_use]
    pub fn mean_ms(&self) -> Option<f64> {
        let calls = self.calls();
        (calls > 0).then(|| self.total_micros as f64 / calls as f64 / 1_000.0)
    }

    /// The smallest recorded bound that at least `quantile` of the calls fit under, in
    /// milliseconds: `Some(Some(250))` says the percentile is at most 250 ms and above the
    /// bound before it. `Some(None)` says it is past the last finite bound (30 s); `None`
    /// says nothing was recorded.
    ///
    /// An upper bound, not an estimate: the buckets do not say where in their width the
    /// calls fell, so P95 can be placed in a bucket and no closer (#170).
    #[must_use]
    pub fn latency_quantile_bound_ms(&self, quantile: f64) -> Option<Option<u64>> {
        let total = self.latency_buckets_ms.last().map_or(0, |b| b.count);
        if total == 0 {
            return None;
        }
        let wanted = (quantile.clamp(0.0, 1.0) * total as f64).ceil().max(1.0) as u64;
        let bucket = self.latency_buckets_ms.iter().find(|b| b.count >= wanted)?;
        Some(bucket.le_ms.parse().ok())
    }

    fn record(&mut self, outcome: Outcome, elapsed: Duration, response_bytes: u64) {
        self.in_flight = self.in_flight.saturating_sub(1);
        self.response_bytes_total = self.response_bytes_total.saturating_add(response_bytes);
        self.response_bytes_max = self.response_bytes_max.max(response_bytes);
        match outcome {
            Outcome::Ok => self.ok += 1,
            Outcome::ToolError => self.tool_errors += 1,
            Outcome::ProtocolError => self.protocol_errors += 1,
            Outcome::Cancelled => self.cancelled += 1,
        }

        let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        self.total_micros = self.total_micros.saturating_add(micros);
        self.max_micros = self.max_micros.max(micros);

        let millis = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        for (bucket, &bound) in self.latency_buckets_ms.iter_mut().zip(&LATENCY_BUCKETS_MS) {
            if millis <= bound {
                bucket.count += 1;
            }
        }
    }
}

fn bucket_label(bound: u64) -> String {
    if bound == u64::MAX {
        "+Inf".to_owned()
    } else {
        bound.to_string()
    }
}

/// A point-in-time copy of every counter, ready to serialise.
#[derive(Debug, Clone, Serialize)]
pub struct MetricsSnapshot {
    /// Seconds since the registry was created.
    pub uptime_seconds: u64,
    /// Per-tool statistics, keyed by tool name.
    pub tools: BTreeMap<String, ToolStats>,
    /// Retries of upstream requests by `tn-http`: one per attempt that failed and was
    /// tried again, so a request answered on its fourth attempt adds three.
    pub upstream_retries: u64,
    /// Upstream requests the portal did not serve, for good: unreachable, or still
    /// answering with a server error or "too many requests" after the retries, or
    /// presenting a certificate this client refuses. A 4xx is the portal answering, and
    /// is not counted.
    pub upstream_failures: u64,
    /// Upstream requests answered through the operator's relay, because the site did not
    /// answer this process (`TN_RELAY_URL`, ADR-0039). Zero without a relay.
    pub upstream_relayed: u64,
    /// Cache lookups answered from a fresh entry, without waiting on the portal.
    pub cache_hits: u64,
    /// Cache lookups that needed a refresh, whether or not it succeeded.
    pub cache_misses: u64,
    /// Answers served from an entry past its age because the refresh failed.
    /// Each carried a stale caveat; this is how often the portals made that
    /// necessary.
    pub cache_stale_served: u64,
    /// Refreshes that produced a partial result and were discarded, keeping the
    /// previous complete value. A rising count means a portal's shape is
    /// changing under a crawl.
    pub cache_incomplete_refreshes: u64,
    /// Distinct drift signals emitted since startup. Any non-zero value here
    /// deserves a look; see [`crate::drift`].
    pub drift_signals: u64,
    /// Successful tool results the dispatch-level backstop changed: a hidden-format or
    /// control character was still in one after the tool's own sanitising. Any non-zero
    /// value means a tool, or a path in one, relies on the backstop (#335).
    pub results_scrubbed: u64,
    /// Requests the remote edge refused for want of a valid bearer token. Always 0 in
    /// stdio mode, which has no edge.
    pub auth_failures: u64,
    /// Of those, how many for each reason, by the name the log's `reason` field has. A reason
    /// that never happened is absent.
    pub auth_refusals: BTreeMap<&'static str, u64>,
    /// Fetches of the authorization server's keys that failed after start-up, in the remote
    /// edge's OAuth mode. The last good set stays in force. Always 0 in every other mode.
    pub oauth_key_refresh_failures: u64,
    /// Requests the remote edge refused with `429` because a rate limit was spent.
    /// Always 0 in stdio mode.
    pub rate_limited: u64,
    /// Requests the remote edge refused with `403` for their `Origin`: not on the
    /// allowlist, not an origin, or sent more than once. Always 0 in stdio mode.
    pub origin_refused: u64,
    /// HTTP sessions open right now, each holding one of `TN_MCP_SESSION_MAX` slots. The
    /// session counters are always 0 in stdio mode, and with `TN_MCP_LEGACY_SESSIONS=0`.
    pub sessions_open: u64,
    /// HTTP sessions opened by an `initialize` since startup.
    pub sessions_opened: u64,
    /// `initialize` requests refused with `503` because every session slot was taken.
    pub sessions_refused_full: u64,
    /// HTTP sessions ended because they served nothing for `TN_MCP_SESSION_IDLE_SECS`.
    pub sessions_ended_idle: u64,
    /// HTTP sessions ended because `TN_MCP_PING_MISSES` pings in a row got no answer.
    pub sessions_ended_unanswered_pings: u64,
    /// Requests refused with `404` because the session they named was opened with another
    /// credential.
    pub sessions_refused_credential: u64,
    /// Pings sent in an HTTP session that got no answer in time.
    pub session_pings_unanswered: u64,
    /// Parsing slots held right now, of the two this process has. See
    /// [`crate::parse_slots`].
    pub parse_slots_held: u64,
    /// Of those, parses whose caller gave up at the deadline and which still run. When this
    /// reaches the slot count, spreadsheet and PDF reading is refused at once until one ends.
    pub parses_abandoned: u64,
    /// Tool calls admitted and not yet answered. See [`crate::admission`].
    pub tool_calls_in_flight: u64,
    /// Calls refused at once because the in-flight cap, or one portal's share of it, was
    /// reached (#161). Cumulative.
    pub tool_calls_refused_busy: u64,
    /// Bytes of downloaded files held in memory right now, from the end of a download
    /// until its parse ends.
    pub download_bytes_held: u64,
    /// The most `download_bytes_held` has been since startup.
    pub download_bytes_peak: u64,
}

impl MetricsSnapshot {
    /// Hits as a fraction of cache lookups, or `None` if nothing was looked up.
    ///
    /// The single most useful number for deciding whether a portal's rate limit
    /// is being respected by accident or by design.
    #[must_use]
    pub fn cache_hit_ratio(&self) -> Option<f64> {
        let total = self.cache_hits + self.cache_misses;
        (total > 0).then(|| self.cache_hits as f64 / total as f64)
    }
}

/// The process-wide metric registry.
///
/// Shared as an `Arc` by every server. Cheap counters are atomics; the per-tool
/// map is behind a `Mutex` because a tool call costs milliseconds of network
/// and a mutex costs nanoseconds — sharding it would be optimising the wrong
/// end by five orders of magnitude.
#[derive(Debug)]
pub struct Metrics {
    started: std::time::Instant,
    tools: Mutex<BTreeMap<String, ToolStats>>,
    upstream_retries: AtomicU64,
    upstream_failures: AtomicU64,
    upstream_relayed: AtomicU64,
    cache_hits: AtomicU64,
    cache_misses: AtomicU64,
    cache_stale_served: AtomicU64,
    cache_incomplete_refreshes: AtomicU64,
    drift_signals: AtomicU64,
    results_scrubbed: AtomicU64,
    auth_failures: AtomicU64,
    auth_refusals: Mutex<BTreeMap<&'static str, u64>>,
    oauth_key_refresh_failures: AtomicU64,
    rate_limited: AtomicU64,
    origin_refused: AtomicU64,
    sessions_open: AtomicU64,
    sessions_opened: AtomicU64,
    sessions_refused_full: AtomicU64,
    sessions_ended_idle: AtomicU64,
    sessions_ended_unanswered_pings: AtomicU64,
    sessions_refused_credential: AtomicU64,
    session_pings_unanswered: AtomicU64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Metrics {
    /// An empty registry, with uptime starting now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            started: std::time::Instant::now(),
            tools: Mutex::new(BTreeMap::new()),
            upstream_retries: AtomicU64::new(0),
            upstream_failures: AtomicU64::new(0),
            upstream_relayed: AtomicU64::new(0),
            cache_hits: AtomicU64::new(0),
            cache_misses: AtomicU64::new(0),
            cache_stale_served: AtomicU64::new(0),
            cache_incomplete_refreshes: AtomicU64::new(0),
            drift_signals: AtomicU64::new(0),
            results_scrubbed: AtomicU64::new(0),
            auth_failures: AtomicU64::new(0),
            auth_refusals: Mutex::new(BTreeMap::new()),
            oauth_key_refresh_failures: AtomicU64::new(0),
            rate_limited: AtomicU64::new(0),
            origin_refused: AtomicU64::new(0),
            sessions_open: AtomicU64::new(0),
            sessions_opened: AtomicU64::new(0),
            sessions_refused_full: AtomicU64::new(0),
            sessions_ended_idle: AtomicU64::new(0),
            sessions_ended_unanswered_pings: AtomicU64::new(0),
            sessions_refused_credential: AtomicU64::new(0),
            session_pings_unanswered: AtomicU64::new(0),
        }
    }

    /// Record one completed tool call.
    ///
    /// `tool` **must** be a name the server actually declares. An unrecognised
    /// name is folded into a single `<unknown>` bucket rather than inserted:
    /// tool names arrive from the wire, and a caller looping over random
    /// strings would otherwise grow this map without bound. That is a memory
    /// exhaustion vector in a long-lived process, not a hypothetical.
    pub fn record_call(&self, tool: &str, known: bool, outcome: Outcome, elapsed: Duration) {
        self.record_call_sized(tool, known, outcome, elapsed, 0);
    }

    /// A call of `tool` began. Paired with [`Self::record_call_sized`], which ends it, so
    /// the tool's `in_flight` gauge rises and falls with the call.
    pub fn call_started(&self, tool: &str, known: bool) {
        let key = if known { tool } else { UNKNOWN_TOOL };
        if let Ok(mut tools) = self.tools.lock() {
            tools.entry(key.to_owned()).or_default().in_flight += 1;
        }
    }

    /// [`Self::call_started`] as a guard: if the call's future is dropped before it was
    /// recorded (the task aborted, the runtime shut down), the gauge still falls, so a call
    /// that never reached [`Self::record_call_sized`] cannot leave `in_flight` raised.
    /// Call [`InFlightGuard::recorded`] just before recording the call.
    #[must_use]
    pub fn begin_call(&self, tool: &str, known: bool) -> InFlightGuard<'_> {
        self.call_started(tool, known);
        InFlightGuard {
            metrics: self,
            key: if known { tool } else { UNKNOWN_TOOL }.to_owned(),
            armed: true,
        }
    }

    /// [`Self::record_call`] with the size of the answer, in serialised bytes.
    pub fn record_call_sized(
        &self,
        tool: &str,
        known: bool,
        outcome: Outcome,
        elapsed: Duration,
        response_bytes: u64,
    ) {
        let key = if known { tool } else { UNKNOWN_TOOL };
        let Ok(mut tools) = self.tools.lock() else {
            // A poisoned mutex means a panic inside `record`, which cannot
            // happen — but losing telemetry must never take down a tool call.
            tracing::warn!("metrics mutex poisoned; dropping a sample");
            return;
        };
        tools
            .entry(key.to_owned())
            .or_default()
            .record(outcome, elapsed, response_bytes);
    }

    /// An attempt at an upstream request failed and is being retried. Called by
    /// `tn-http`'s transport observer.
    pub fn record_upstream_retry(&self) {
        self.upstream_retries.fetch_add(1, Ordering::Relaxed);
    }

    /// The portal did not serve an upstream request, for good. Called by `tn-http`'s
    /// transport observer, which leaves out the failures where the portal answered.
    pub fn record_upstream_failure(&self) {
        self.upstream_failures.fetch_add(1, Ordering::Relaxed);
    }

    /// An upstream request was answered through the relay. Called by `tn-http`'s transport
    /// observer.
    pub fn record_upstream_relayed(&self) {
        self.upstream_relayed.fetch_add(1, Ordering::Relaxed);
    }

    /// A cache lookup was answered from a fresh entry. Called by `tn-cache`.
    pub fn record_cache_hit(&self) {
        self.cache_hits.fetch_add(1, Ordering::Relaxed);
    }

    /// A cache lookup needed a refresh. Called by `tn-cache`.
    pub fn record_cache_miss(&self) {
        self.cache_misses.fetch_add(1, Ordering::Relaxed);
    }

    /// A stale entry was served because its refresh failed. Called by `tn-cache`.
    pub fn record_cache_stale_served(&self) {
        self.cache_stale_served.fetch_add(1, Ordering::Relaxed);
    }

    /// A refresh produced a partial result that was discarded. Called by
    /// `tn-cache`.
    pub fn record_cache_incomplete_refresh(&self) {
        self.cache_incomplete_refreshes
            .fetch_add(1, Ordering::Relaxed);
    }

    /// A drift signal was emitted. Called by [`crate::drift::DriftSignal::emit`].
    pub fn record_drift(&self) {
        self.drift_signals.fetch_add(1, Ordering::Relaxed);
    }

    /// The dispatch-level backstop changed a successful result. Called by
    /// `tn-mcp-common`.
    pub fn record_result_scrubbed(&self) {
        self.results_scrubbed.fetch_add(1, Ordering::Relaxed);
    }

    /// The remote edge refused a request for want of a valid bearer token. Called by
    /// `tn-mcp-remote`.
    pub fn record_auth_failure(&self) {
        self.auth_failures.fetch_add(1, Ordering::Relaxed);
    }

    /// The reason of a refusal counted by [`Self::record_auth_failure`]. `reason` is one of
    /// a fixed list, never a caller's text. Called by `tn-mcp-remote`.
    pub fn record_auth_refusal_reason(&self, reason: &'static str) {
        if let Ok(mut reasons) = self.auth_refusals.lock() {
            *reasons.entry(reason).or_default() += 1;
        }
    }

    /// The authorization server's keys could not be fetched again. Called by
    /// `tn-mcp-remote`.
    pub fn record_oauth_key_refresh_failure(&self) {
        self.oauth_key_refresh_failures
            .fetch_add(1, Ordering::Relaxed);
    }

    /// The remote edge refused a request with `429`. Called by `tn-mcp-remote`.
    pub fn record_rate_limited(&self) {
        self.rate_limited.fetch_add(1, Ordering::Relaxed);
    }

    /// The remote edge refused a request with `403` for its `Origin`. Called by
    /// `tn-mcp-remote`.
    pub fn record_origin_refused(&self) {
        self.origin_refused.fetch_add(1, Ordering::Relaxed);
    }

    /// An HTTP session slot was taken. Called by `tn-mcp-remote`, as are the five below.
    pub fn session_slot_taken(&self) {
        self.sessions_open.fetch_add(1, Ordering::Relaxed);
    }

    /// An HTTP session slot was given back. Called once for each slot taken.
    pub fn session_slot_freed(&self) {
        self.sessions_open.fetch_sub(1, Ordering::Relaxed);
    }

    /// An HTTP session was opened.
    pub fn record_session_opened(&self) {
        self.sessions_opened.fetch_add(1, Ordering::Relaxed);
    }

    /// An `initialize` was refused because every session slot was taken.
    pub fn record_session_refused_full(&self) {
        self.sessions_refused_full.fetch_add(1, Ordering::Relaxed);
    }

    /// An HTTP session was ended after its idle time.
    pub fn record_session_ended_idle(&self) {
        self.sessions_ended_idle.fetch_add(1, Ordering::Relaxed);
    }

    /// An HTTP session was ended because too many pings in a row got no answer.
    pub fn record_session_ended_unanswered_pings(&self) {
        self.sessions_ended_unanswered_pings
            .fetch_add(1, Ordering::Relaxed);
    }

    /// A request named a session that another credential opened.
    pub fn record_session_refused_credential(&self) {
        self.sessions_refused_credential
            .fetch_add(1, Ordering::Relaxed);
    }

    /// A ping sent in an HTTP session got no answer in time.
    pub fn record_session_ping_unanswered(&self) {
        self.session_pings_unanswered
            .fetch_add(1, Ordering::Relaxed);
    }

    /// Copy every counter.
    #[must_use]
    pub fn snapshot(&self) -> MetricsSnapshot {
        let tools = self
            .tools
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();
        MetricsSnapshot {
            uptime_seconds: self.started.elapsed().as_secs(),
            tools,
            upstream_retries: self.upstream_retries.load(Ordering::Relaxed),
            upstream_failures: self.upstream_failures.load(Ordering::Relaxed),
            upstream_relayed: self.upstream_relayed.load(Ordering::Relaxed),
            cache_hits: self.cache_hits.load(Ordering::Relaxed),
            cache_misses: self.cache_misses.load(Ordering::Relaxed),
            cache_stale_served: self.cache_stale_served.load(Ordering::Relaxed),
            cache_incomplete_refreshes: self.cache_incomplete_refreshes.load(Ordering::Relaxed),
            drift_signals: self.drift_signals.load(Ordering::Relaxed),
            results_scrubbed: self.results_scrubbed.load(Ordering::Relaxed),
            auth_failures: self.auth_failures.load(Ordering::Relaxed),
            auth_refusals: self
                .auth_refusals
                .lock()
                .map(|guard| guard.clone())
                .unwrap_or_default(),
            oauth_key_refresh_failures: self.oauth_key_refresh_failures.load(Ordering::Relaxed),
            rate_limited: self.rate_limited.load(Ordering::Relaxed),
            origin_refused: self.origin_refused.load(Ordering::Relaxed),
            sessions_open: self.sessions_open.load(Ordering::Relaxed),
            sessions_opened: self.sessions_opened.load(Ordering::Relaxed),
            sessions_refused_full: self.sessions_refused_full.load(Ordering::Relaxed),
            sessions_ended_idle: self.sessions_ended_idle.load(Ordering::Relaxed),
            sessions_ended_unanswered_pings: self
                .sessions_ended_unanswered_pings
                .load(Ordering::Relaxed),
            sessions_refused_credential: self.sessions_refused_credential.load(Ordering::Relaxed),
            session_pings_unanswered: self.session_pings_unanswered.load(Ordering::Relaxed),
            parse_slots_held: crate::PROCESS_PARSE_SLOTS.held(),
            parses_abandoned: crate::PROCESS_PARSE_SLOTS.abandoned(),
            tool_calls_in_flight: crate::PROCESS_ADMISSION.in_flight(),
            tool_calls_refused_busy: crate::PROCESS_ADMISSION.refused_busy(),
            download_bytes_held: crate::PROCESS_ADMISSION.download_bytes(),
            download_bytes_peak: crate::PROCESS_ADMISSION.download_bytes_peak(),
        }
    }

    /// Log the whole snapshot as one structured event.
    ///
    /// The export path for stdio mode, where there is no port to scrape. An
    /// operator collecting stderr gets the same numbers a scrape would give,
    /// just on the operator's schedule instead of the collector's.
    pub fn log_snapshot(&self) {
        let snapshot = self.snapshot();
        match serde_json::to_string(&snapshot) {
            Ok(json) => tracing::info!(
                metrics = %json,
                cache_hit_ratio = snapshot.cache_hit_ratio(),
                "metrics snapshot"
            ),
            Err(e) => tracing::warn!(error = %e, "could not serialise the metrics snapshot"),
        }
    }
}

/// The bucket unrecognised tool names are folded into.
pub const UNKNOWN_TOOL: &str = "<unknown>";

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;

    #[test]
    fn outcomes_are_counted_separately() {
        let metrics = Metrics::new();
        metrics.record_call("list_portals", true, Outcome::Ok, Duration::from_millis(5));
        metrics.record_call("list_portals", true, Outcome::Ok, Duration::from_millis(7));
        metrics.record_call(
            "list_portals",
            true,
            Outcome::ToolError,
            Duration::from_millis(9),
        );
        metrics.record_call(
            "list_portals",
            true,
            Outcome::ProtocolError,
            Duration::from_micros(80),
        );

        let snapshot = metrics.snapshot();
        let stats = snapshot.tools.get("list_portals").expect("recorded");
        assert_eq!(stats.ok, 2);
        assert_eq!(stats.tool_errors, 1);
        assert_eq!(stats.protocol_errors, 1);
        assert_eq!(stats.calls(), 4);
    }

    #[test]
    fn unknown_tool_names_cannot_grow_the_map() {
        // The reason `known` is a parameter at all. A caller looping over
        // random names would otherwise allocate a map entry per call, in a
        // process that runs for days.
        let metrics = Metrics::new();
        for i in 0..1_000 {
            metrics.record_call(
                &format!("attack_{i}"),
                false,
                Outcome::ProtocolError,
                Duration::from_micros(1),
            );
        }

        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.tools.len(), 1);
        let stats = snapshot.tools.get(UNKNOWN_TOOL).expect("folded");
        assert_eq!(stats.protocol_errors, 1_000);
    }

    #[test]
    fn latency_lands_in_the_bucket_that_distinguishes_fine_from_dying() {
        // A cached answer and a 40-second INS fetch must not share a bucket.
        let metrics = Metrics::new();
        metrics.record_call("fast", true, Outcome::Ok, Duration::from_millis(3));
        metrics.record_call("slow", true, Outcome::Ok, Duration::from_secs(40));

        let snapshot = metrics.snapshot();
        let counts = |name: &str| -> Vec<u64> {
            snapshot.tools[name]
                .latency_buckets_ms
                .iter()
                .map(|b| b.count)
                .collect()
        };
        assert_eq!(
            counts("fast"),
            vec![1; 7],
            "under 10 ms is under every bound"
        );
        assert_eq!(
            counts("slow"),
            vec![0, 0, 0, 0, 0, 0, 1],
            "only +Inf holds 40 s"
        );
    }

    #[test]
    fn buckets_are_listed_in_numeric_order_with_cumulative_counts() {
        let metrics = Metrics::new();
        for ms in [5, 20, 100, 100, 2_000, 60_000] {
            metrics.record_call("t", true, Outcome::Ok, Duration::from_millis(ms));
        }
        let snapshot = metrics.snapshot();
        let buckets = &snapshot.tools["t"].latency_buckets_ms;
        let bounds: Vec<&str> = buckets.iter().map(|b| b.le_ms.as_str()).collect();
        assert_eq!(bounds, ["10", "50", "250", "1000", "5000", "30000", "+Inf"]);
        let counts: Vec<u64> = buckets.iter().map(|b| b.count).collect();
        assert_eq!(counts, [1, 2, 4, 4, 5, 5, 6]);
        assert!(
            counts.windows(2).all(|pair| pair[0] <= pair[1]),
            "cumulative"
        );
        // The JSON keeps the order too: an array, not a map that sorts its keys.
        let json = serde_json::to_value(&snapshot.tools["t"]).unwrap();
        assert_eq!(json["latency_buckets_ms"][2]["le_ms"], "250");
    }

    #[test]
    fn a_percentile_is_the_bound_of_the_bucket_it_falls_in() {
        let metrics = Metrics::new();
        for ms in [5, 20, 100, 100, 2_000, 60_000] {
            metrics.record_call("t", true, Outcome::Ok, Duration::from_millis(ms));
        }
        let snapshot = metrics.snapshot();
        let stats = &snapshot.tools["t"];
        assert_eq!(stats.latency_quantile_bound_ms(0.5), Some(Some(250)));
        assert_eq!(stats.latency_quantile_bound_ms(0.83), Some(Some(5_000)));
        assert_eq!(
            stats.latency_quantile_bound_ms(0.99),
            Some(None),
            "past 30 s"
        );
        assert_eq!(ToolStats::default().latency_quantile_bound_ms(0.5), None);
    }

    #[test]
    fn a_call_dropped_before_it_was_recorded_does_not_leave_in_flight_raised() {
        let metrics = Metrics::new();
        let mut finished = metrics.begin_call("t", true);
        let abandoned = metrics.begin_call("t", true);
        assert_eq!(metrics.snapshot().tools["t"].in_flight, 2);
        drop(abandoned);
        assert_eq!(metrics.snapshot().tools["t"].in_flight, 1);
        finished.recorded();
        metrics.record_call_sized("t", true, Outcome::Ok, Duration::from_millis(1), 1);
        drop(finished);
        assert_eq!(metrics.snapshot().tools["t"].in_flight, 0);
    }

    #[test]
    fn response_bytes_and_in_flight_follow_a_call() {
        let metrics = Metrics::new();
        metrics.call_started("t", true);
        metrics.call_started("t", true);
        assert_eq!(metrics.snapshot().tools["t"].in_flight, 2);
        metrics.record_call_sized("t", true, Outcome::Ok, Duration::from_millis(1), 700);
        let stats = metrics.snapshot().tools["t"].clone();
        assert_eq!((stats.in_flight, stats.response_bytes_total), (1, 700));
        metrics.record_call_sized("t", true, Outcome::Ok, Duration::from_millis(1), 300);
        let stats = metrics.snapshot().tools["t"].clone();
        assert_eq!(
            (
                stats.in_flight,
                stats.response_bytes_total,
                stats.response_bytes_max
            ),
            (0, 1_000, 700)
        );
    }

    #[test]
    fn boundaries_are_inclusive_of_their_bound() {
        let metrics = Metrics::new();
        metrics.record_call("edge", true, Outcome::Ok, Duration::from_millis(10));
        metrics.record_call("edge", true, Outcome::Ok, Duration::from_millis(11));

        let snapshot = metrics.snapshot();
        let stats = snapshot.tools.get("edge").unwrap();
        assert_eq!(
            stats.latency_buckets_ms[0].count, 1,
            "10 ms is at the bound"
        );
        assert_eq!(stats.latency_buckets_ms[1].count, 2);
    }

    #[test]
    fn mean_and_max_track_the_samples() {
        let metrics = Metrics::new();
        metrics.record_call("t", true, Outcome::Ok, Duration::from_millis(10));
        metrics.record_call("t", true, Outcome::Ok, Duration::from_millis(30));

        let snapshot = metrics.snapshot();
        let stats = snapshot.tools.get("t").unwrap();
        assert!((stats.mean_ms().unwrap() - 20.0).abs() < 0.01);
        assert_eq!(stats.max_micros, 30_000);
    }

    #[test]
    fn an_empty_registry_reports_no_ratio_rather_than_zero() {
        // Zero would read as "the cache never helps", which is a different and
        // alarming claim from "nothing has been asked yet".
        let snapshot = Metrics::new().snapshot();
        assert_eq!(snapshot.cache_hit_ratio(), None);
        assert!(snapshot.tools.is_empty());
        assert_eq!(snapshot.drift_signals, 0);
    }

    #[test]
    fn cache_ratio_is_hits_over_lookups() {
        let metrics = Metrics::new();
        for _ in 0..3 {
            metrics.record_cache_hit();
        }
        metrics.record_cache_miss();
        let ratio = metrics.snapshot().cache_hit_ratio().unwrap();
        assert!((ratio - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn the_snapshot_is_serialisable_because_remote_mode_renders_it() {
        let metrics = Metrics::new();
        metrics.record_call("list_themes", true, Outcome::Ok, Duration::from_millis(12));
        metrics.record_upstream_retry();
        metrics.record_upstream_failure();
        metrics.record_upstream_relayed();
        metrics.record_cache_stale_served();
        metrics.record_cache_incomplete_refresh();

        let json = serde_json::to_value(metrics.snapshot()).expect("serialises");
        assert_eq!(json.pointer("/upstream_retries"), Some(&1.into()));
        assert_eq!(json.pointer("/upstream_failures"), Some(&1.into()));
        assert_eq!(json.pointer("/upstream_relayed"), Some(&1.into()));
        assert_eq!(json.pointer("/cache_stale_served"), Some(&1.into()));
        assert_eq!(json.pointer("/cache_incomplete_refreshes"), Some(&1.into()));
        assert_eq!(json.pointer("/tools/list_themes/ok"), Some(&1.into()));
    }

    #[test]
    fn the_edge_refusals_are_counted() {
        let metrics = Metrics::new();
        metrics.record_auth_failure();
        metrics.record_auth_failure();
        metrics.record_rate_limited();
        for _ in 0..3 {
            metrics.record_origin_refused();
        }
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.auth_failures, 2);
        assert_eq!(snapshot.rate_limited, 1);
        assert_eq!(snapshot.origin_refused, 3);
    }

    #[test]
    fn the_reasons_of_a_refusal_are_counted_apart() {
        let metrics = Metrics::new();
        metrics.record_auth_refusal_reason("token_expired");
        metrics.record_auth_refusal_reason("token_expired");
        metrics.record_auth_refusal_reason("token_malformed");
        metrics.record_oauth_key_refresh_failure();
        let snapshot = metrics.snapshot();
        assert_eq!(snapshot.auth_refusals.get("token_expired"), Some(&2));
        assert_eq!(snapshot.auth_refusals.get("token_malformed"), Some(&1));
        assert_eq!(snapshot.oauth_key_refresh_failures, 1);
    }
}

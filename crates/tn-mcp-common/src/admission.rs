//! How much work the process accepts at once (#161).
//!
//! # Why
//!
//! Parsing is limited to two slots ([`crate::blocking`]), but nothing limited what came
//! before it. The download of a spreadsheet finishes before the caller asks for a slot, so
//! ten callers asking for ten different 32 MiB files held ten buffers while two were
//! parsed, and nothing capped the tool calls themselves: a portal that never answered kept
//! one connection per caller until the ten-minute deadline.
//!
//! # What it limits
//!
//! - **Calls in flight**, process-wide ([`Limits::max_in_flight`], `TN_MCP_MAX_IN_FLIGHT`),
//!   and **per portal** ([`Limits::per_portal`], `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL`): the
//!   `portal` argument a call names, or the server's one portal when it names none. A call
//!   over either is refused at once, before the tool runs and before any request is made,
//!   with a retryable `budget_exceeded` that says which cap was reached. The share is why
//!   one portal that never answers cannot use the whole cap: its calls stop being admitted
//!   at the share, and the others go on. No class of call has priority over another
//!   (ADR-0012), so nothing here ranks them.
//! - **Files held**, process-wide ([`Limits::max_files_held`], `TN_MCP_MAX_FILES_HELD`): a
//!   permit taken before a spreadsheet is downloaded and kept until its parse ends, so the
//!   bytes resident for files that wait for a parse slot stay under that many times the
//!   32 MiB body limit. A caller waits up to [`FILE_WAIT`] for a permit, then is refused,
//!   retryable. The count of bytes held is in the metrics snapshot
//!   (`download_bytes_held`).
//! - **Calls a second, over stdio only** (#530): a token bucket holding
//!   [`CallRate::burst`] calls (`TN_MCP_STDIO_CALL_BURST`) that fills again at
//!   [`CallRate::per_second`] (`TN_MCP_STDIO_CALL_RPS`). It is off unless the process is
//!   marked as serving stdio ([`AdmissionGauges::serve_stdio`]), which the stdio start-up
//!   does and nothing else: over HTTP every request is already charged to the caller's own
//!   bucket at the edge. Both settings are read once, at the first call. A call over the
//!   rate is refused before the in-flight caps are looked at, with the same
//!   kind of answer. Only tool calls are charged, and only those that reach admission: a
//!   call refused before it, for an unknown name, an unknown argument or a value over a
//!   declared limit, runs nothing and is not charged.
//!
//! The defaults are the first measured guesses, not tuned values; the owner sets them
//! after measuring a real deployment.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use tn_observability::{AdmissionGauges, PROCESS_ADMISSION};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::error::{ToolErrorKind, ToolFailure};

/// Calls in flight at once, all portals together.
pub const DEFAULT_MAX_IN_FLIGHT: usize = 32;
/// Calls in flight at once for one portal: half the cap, so one portal that never answers
/// leaves room for the others.
pub const DEFAULT_PER_PORTAL: usize = 16;
/// Downloaded files held at once, from the end of the download to the end of the parse:
/// the two parsing slots and two more waiting, 128 MiB at the 32 MiB body limit.
pub const DEFAULT_MAX_FILES_HELD: usize = 4;
/// How long a caller waits for a file permit before it is refused.
pub const FILE_WAIT: Duration = Duration::from_secs(15);

/// Tool calls a second over stdio.
pub const DEFAULT_STDIO_CALL_RPS: u32 = 50;
/// Tool calls at once over stdio: the most the bucket holds.
pub const DEFAULT_STDIO_CALL_BURST: u32 = 100;

/// One call, in the bucket's units: a nanosecond of refill at one call a second adds one,
/// so the arithmetic is exact and in whole numbers.
const ONE_CALL: u128 = 1_000_000_000;

/// The rate of tool calls over stdio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallRate {
    /// Calls a second.
    pub per_second: u32,
    /// Calls at once.
    pub burst: u32,
}

impl CallRate {
    /// The rate the environment sets, the defaults where it sets none. A value that is not
    /// a positive whole number is ignored with a warning, as in [`Limits::from_lookup`].
    #[must_use]
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            per_second: positive(&get, "TN_MCP_STDIO_CALL_RPS", DEFAULT_STDIO_CALL_RPS),
            burst: positive(&get, "TN_MCP_STDIO_CALL_BURST", DEFAULT_STDIO_CALL_BURST),
        }
    }
}

/// The variable `name` as a positive whole number, or `default`.
fn positive<N>(get: &impl Fn(&str) -> Option<String>, name: &str, default: N) -> N
where
    N: std::str::FromStr + Default + PartialOrd + std::fmt::Display + Copy,
{
    match get(name) {
        None => default,
        Some(text) => match text.trim().parse::<N>() {
            Ok(n) if n > N::default() => n,
            _ => {
                tracing::warn!(
                    variable = name,
                    "not a positive whole number; using {default}"
                );
                default
            }
        },
    }
}

/// The token bucket of tool calls.
#[derive(Debug)]
struct Bucket {
    rate: CallRate,
    /// What is left, in [`ONE_CALL`] units.
    level: u128,
    refilled: Instant,
}

impl Bucket {
    fn full(rate: CallRate, now: Instant) -> Self {
        Self {
            rate,
            level: u128::from(rate.burst) * ONE_CALL,
            refilled: now,
        }
    }

    /// Take one call at `now`, or say how long until there is one to take.
    fn take(&mut self, now: Instant) -> Result<(), Duration> {
        // `now` may be a moment older than another caller's: that adds nothing.
        let passed = now.saturating_duration_since(self.refilled).as_nanos();
        let per_second = u128::from(self.rate.per_second);
        let full = u128::from(self.rate.burst) * ONE_CALL;
        self.level = self
            .level
            .saturating_add(passed.saturating_mul(per_second))
            .min(full);
        self.refilled = self.refilled.max(now);
        if let Some(left) = self.level.checked_sub(ONE_CALL) {
            self.level = left;
            return Ok(());
        }
        let nanos = (ONE_CALL - self.level).div_ceil(per_second.max(1));
        Err(Duration::from_nanos(
            u64::try_from(nanos).unwrap_or(u64::MAX),
        ))
    }
}

/// The limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Calls in flight at once, all portals together.
    pub max_in_flight: usize,
    /// Calls in flight at once for one portal.
    pub per_portal: usize,
    /// Downloaded files held at once.
    pub max_files_held: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_in_flight: DEFAULT_MAX_IN_FLIGHT,
            per_portal: DEFAULT_PER_PORTAL,
            max_files_held: DEFAULT_MAX_FILES_HELD,
        }
    }
}

impl Limits {
    /// The limits the environment sets, the defaults where it sets none.
    ///
    /// A value that is not a positive whole number is ignored with a warning rather than
    /// refusing to start: a typo must not take the server down, and the default is safe.
    #[must_use]
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            max_in_flight: positive(&get, "TN_MCP_MAX_IN_FLIGHT", DEFAULT_MAX_IN_FLIGHT),
            per_portal: positive(&get, "TN_MCP_MAX_IN_FLIGHT_PER_PORTAL", DEFAULT_PER_PORTAL),
            max_files_held: positive(&get, "TN_MCP_MAX_FILES_HELD", DEFAULT_MAX_FILES_HELD),
        }
    }
}

/// The admission controller: counts calls in flight, per portal, and hands out file permits.
#[derive(Debug)]
pub struct Admission {
    limits: Limits,
    gauges: &'static AdmissionGauges,
    calls: Mutex<BTreeMap<String, usize>>,
    files: Arc<Semaphore>,
    file_wait: Duration,
    /// `None` until the first call of a process that serves stdio.
    rate: Mutex<Option<Bucket>>,
}

/// The process's own controller, built from the environment on first use.
#[must_use]
pub fn process() -> &'static Admission {
    static PROCESS: OnceLock<Admission> = OnceLock::new();
    PROCESS.get_or_init(|| {
        Admission::new(
            Limits::from_lookup(|name| std::env::var(name).ok()),
            &PROCESS_ADMISSION,
        )
    })
}

/// The longest a portal name is kept as a key. The name is the caller's own word.
const KEY_CHARS: usize = 64;

impl Admission {
    /// A controller with `limits`, counting into `gauges`.
    #[must_use]
    pub fn new(limits: Limits, gauges: &'static AdmissionGauges) -> Self {
        Self {
            limits,
            gauges,
            calls: Mutex::new(BTreeMap::new()),
            files: Arc::new(Semaphore::new(limits.max_files_held)),
            file_wait: FILE_WAIT,
            rate: Mutex::new(None),
        }
    }

    /// The same with another file wait, for tests that cannot wait fifteen seconds.
    #[must_use]
    pub const fn with_file_wait(mut self, wait: Duration) -> Self {
        self.file_wait = wait;
        self
    }

    /// The limits in force.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Charge one call to the rate, over stdio only.
    fn charge(&self, now: Instant) -> Result<(), ToolFailure> {
        let mut rate = self.rate.lock().unwrap_or_else(PoisonError::into_inner);
        if rate.is_none() && self.gauges.over_stdio() {
            let settings = CallRate::from_lookup(|name| std::env::var(name).ok());
            *rate = Some(Bucket::full(settings, now));
        }
        let Some(bucket) = rate.as_mut() else {
            return Ok(());
        };
        let CallRate { per_second, burst } = bucket.rate;
        bucket.take(now).map_err(|wait| {
            // Whole seconds, rounded up: never sooner than there is a call to take.
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            ToolFailure::new(
                ToolErrorKind::BudgetExceeded,
                format!(
                    "this server is limiting tool calls: over stdio it answers {burst} at once \
                     (TN_MCP_STDIO_CALL_BURST) and then {per_second} a second \
                     (TN_MCP_STDIO_CALL_RPS). Wait {seconds} s before the next call. Nothing \
                     was run and no request was made."
                ),
            )
            .retryable()
            .suggesting(format!("Try again in {seconds} s."))
        })
    }

    /// Admit a call for `portal` (`None`: the server's own), or refuse it at once.
    ///
    /// # Errors
    ///
    /// A retryable [`ToolErrorKind::BudgetExceeded`] naming the limit that was reached: the
    /// call rate, where one is on, then the caps on calls in flight.
    pub fn try_enter(&self, portal: Option<&str>) -> Result<CallPermit<'_>, ToolFailure> {
        self.try_enter_at(portal, Instant::now())
    }

    /// [`Self::try_enter`] at a given instant, so the rate can be tested exactly.
    fn try_enter_at(
        &self,
        portal: Option<&str>,
        now: Instant,
    ) -> Result<CallPermit<'_>, ToolFailure> {
        self.charge(now)?;
        let key: String = portal
            .map(|p| p.trim().to_ascii_lowercase())
            .unwrap_or_default()
            .chars()
            .take(KEY_CHARS)
            .collect();
        let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        let total: usize = calls.values().sum();
        let mine = calls.get(&key).copied().unwrap_or(0);
        let reached = if total >= self.limits.max_in_flight {
            Some(format!(
                "this server is busy: it already has {} tool calls in flight, its limit \
                 (TN_MCP_MAX_IN_FLIGHT)",
                self.limits.max_in_flight
            ))
        } else if mine >= self.limits.per_portal {
            Some(format!(
                "this server is busy with {}: it already has {} calls in flight for that \
                 portal, its share of the limit (TN_MCP_MAX_IN_FLIGHT_PER_PORTAL)",
                if key.is_empty() {
                    "this portal"
                } else {
                    "that portal"
                },
                self.limits.per_portal
            ))
        } else {
            None
        };
        if let Some(message) = reached {
            drop(calls);
            self.gauges.call_refused();
            return Err(ToolFailure::new(
                ToolErrorKind::BudgetExceeded,
                format!("{message}. Nothing was run and no request was made."),
            )
            .retryable()
            .suggesting(
                "Try again in a few seconds; calls in flight end as their portals answer.",
            ));
        }
        *calls.entry(key.clone()).or_insert(0) += 1;
        drop(calls);
        self.gauges.call_admitted();
        Ok(CallPermit {
            admission: self,
            key,
        })
    }

    /// A permit to hold one downloaded file, taken before the download starts.
    ///
    /// # Errors
    ///
    /// A retryable [`ToolErrorKind::BudgetExceeded`] when no permit came free in time.
    pub async fn hold_file(&self) -> Result<FilePermit, ToolFailure> {
        let wait = tokio::time::timeout(self.file_wait, Arc::clone(&self.files).acquire_owned());
        match wait.await {
            Ok(Ok(permit)) => Ok(FilePermit {
                _permit: permit,
                gauges: self.gauges,
                bytes: 0,
            }),
            _ => Err(ToolFailure::new(
                ToolErrorKind::BudgetExceeded,
                format!(
                    "the file was not downloaded: this server already holds {} files waiting \
                     to be read (TN_MCP_MAX_FILES_HELD) and none came free within {} s",
                    self.limits.max_files_held,
                    self.file_wait.as_secs()
                ),
            )
            .retryable()
            .suggesting("Try again in a minute; the file itself may be fine.")),
        }
    }
}

/// A call admitted; dropped when it is answered.
#[derive(Debug)]
pub struct CallPermit<'a> {
    admission: &'a Admission,
    key: String,
}

impl Drop for CallPermit<'_> {
    fn drop(&mut self) {
        let mut calls = self
            .admission
            .calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = calls.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                calls.remove(&self.key);
            }
        }
        drop(calls);
        self.admission.gauges.call_finished();
    }
}

/// The right to hold one downloaded file in memory, and the count of its bytes.
///
/// Moved into the parse's closure, so it ends when the parse does.
#[derive(Debug)]
pub struct FilePermit {
    _permit: OwnedSemaphorePermit,
    gauges: &'static AdmissionGauges,
    bytes: u64,
}

impl FilePermit {
    /// Count `bytes` as held, once the download has produced them.
    pub fn holding(&mut self, bytes: usize) {
        self.gauges.bytes_released(self.bytes);
        self.bytes = bytes as u64;
        self.gauges.bytes_held(self.bytes);
    }
}

impl Drop for FilePermit {
    fn drop(&mut self) {
        self.gauges.bytes_released(self.bytes);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    macro_rules! admission {
        ($limits:expr) => {{
            static GAUGES: AdmissionGauges = AdmissionGauges::new();
            Admission::new($limits, &GAUGES).with_file_wait(Duration::from_millis(50))
        }};
    }

    fn limits(total: usize, portal: usize, files: usize) -> Limits {
        Limits {
            max_in_flight: total,
            per_portal: portal,
            max_files_held: files,
        }
    }

    #[test]
    fn the_burst_is_served_the_next_call_is_refused_and_tokens_come_back_at_the_rate() {
        let admission = admission!(limits(8, 8, 1));
        let start = Instant::now();
        let rate = CallRate {
            per_second: 2,
            burst: 3,
        };
        *admission.rate.lock().expect("unpoisoned") = Some(Bucket::full(rate, start));
        let at = |ms| start + Duration::from_millis(ms);
        for _ in 0..3 {
            admission.try_enter_at(None, start).expect("the burst");
        }
        let refused = admission
            .try_enter_at(None, start)
            .expect_err("the fourth is over the rate");
        assert!(refused.is_retryable());
        assert_eq!(refused.kind(), ToolErrorKind::BudgetExceeded);
        let message = refused.message();
        assert!(message.contains("TN_MCP_STDIO_CALL_RPS"), "{message}");
        assert!(message.contains("TN_MCP_STDIO_CALL_BURST"), "{message}");
        assert!(message.contains("Wait 1 s"), "{message}");

        // Two a second: one call is back after half a second and not before.
        admission
            .try_enter_at(None, at(499))
            .expect_err("not yet back");
        admission.try_enter_at(None, at(500)).expect("one is back");
        admission
            .try_enter_at(None, at(500))
            .expect_err("only one was");
        // A long rest fills the bucket to the burst and no further.
        for _ in 0..3 {
            admission.try_enter_at(None, at(60_000)).expect("refilled");
        }
        admission
            .try_enter_at(None, at(60_000))
            .expect_err("the burst is the most");
    }

    #[test]
    fn the_call_rate_is_off_unless_the_process_serves_stdio() {
        static GAUGES: AdmissionGauges = AdmissionGauges::new();
        let admission = Admission::new(limits(8, 8, 1), &GAUGES);
        let now = Instant::now();
        for _ in 0..1_000 {
            admission.try_enter_at(None, now).expect("no rate");
        }
        GAUGES.serve_stdio();
        // The suite runs with neither setting, so the defaults apply.
        for _ in 0..DEFAULT_STDIO_CALL_BURST {
            admission.try_enter_at(None, now).expect("the burst");
        }
        admission.try_enter_at(None, now).expect_err("over it");
    }

    #[test]
    fn the_call_rate_comes_from_the_environment_and_a_bad_value_falls_back() {
        let set = |name: &str| match name {
            "TN_MCP_STDIO_CALL_RPS" => Some(" 7 ".to_owned()),
            "TN_MCP_STDIO_CALL_BURST" => Some("0".to_owned()),
            _ => None,
        };
        assert_eq!(
            CallRate::from_lookup(set),
            CallRate {
                per_second: 7,
                burst: DEFAULT_STDIO_CALL_BURST,
            }
        );
        assert_eq!(
            CallRate::from_lookup(|_| None),
            CallRate {
                per_second: 50,
                burst: 100,
            }
        );
    }

    #[test]
    fn a_call_over_the_cap_is_refused_and_a_finished_one_frees_its_place() {
        let admission = admission!(limits(2, 2, 1));
        let a = admission.try_enter(Some("a")).expect("first");
        let _b = admission.try_enter(Some("b")).expect("second");
        let refused = admission
            .try_enter(Some("c"))
            .expect_err("third is over the cap");
        assert!(refused.is_retryable());
        assert!(
            refused.message().contains("TN_MCP_MAX_IN_FLIGHT"),
            "{}",
            refused.message()
        );
        drop(a);
        admission.try_enter(Some("c")).expect("a place came free");
    }

    #[test]
    fn one_portal_cannot_use_the_whole_cap() {
        let admission = admission!(limits(4, 2, 1));
        let _held: Vec<_> = (0..2)
            .map(|_| admission.try_enter(Some("slow")).expect("within the share"))
            .collect();
        let refused = admission.try_enter(Some("SLOW")).expect_err("share spent");
        assert!(
            refused
                .message()
                .contains("TN_MCP_MAX_IN_FLIGHT_PER_PORTAL")
        );
        admission
            .try_enter(Some("healthy"))
            .expect("another portal is still served");
        admission
            .try_enter(None)
            .expect("so is a call that names none");
    }

    #[test]
    fn limits_come_from_the_environment_and_a_bad_value_falls_back() {
        let set = |name: &str| match name {
            "TN_MCP_MAX_IN_FLIGHT" => Some("7".to_owned()),
            "TN_MCP_MAX_IN_FLIGHT_PER_PORTAL" => Some("zero".to_owned()),
            _ => None,
        };
        let got = Limits::from_lookup(set);
        assert_eq!(got.max_in_flight, 7);
        assert_eq!(got.per_portal, DEFAULT_PER_PORTAL);
        assert_eq!(got.max_files_held, DEFAULT_MAX_FILES_HELD);
    }

    /// More concurrent distinct large downloads than parse slots: the bytes held at once stay
    /// under the permits times the file size, not the number of callers times it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn resident_download_bytes_stay_under_the_ceiling() {
        const FILE: usize = 32 * 1024 * 1024;
        let admission =
            Arc::new(admission!(limits(32, 16, 4)).with_file_wait(Duration::from_secs(30)));
        let mut callers = Vec::new();
        for _ in 0..12 {
            let admission = Arc::clone(&admission);
            callers.push(tokio::spawn(async move {
                let mut permit = admission.hold_file().await.expect("a permit in time");
                // The download finishes, then the file waits for a parse slot.
                permit.holding(FILE);
                tokio::time::sleep(Duration::from_millis(20)).await;
                drop(permit);
            }));
        }
        for caller in callers {
            caller.await.expect("joined");
        }
        let peak = admission.gauges.download_bytes_peak();
        let ceiling = (4 * FILE) as u64;
        assert!(
            peak > 0 && peak <= ceiling,
            "peak {peak} over the ceiling {ceiling}"
        );
        assert_eq!(admission.gauges.download_bytes(), 0);
    }

    #[tokio::test]
    async fn a_file_permit_not_freed_in_time_is_a_retryable_refusal() {
        let admission = admission!(limits(2, 2, 1));
        let held = admission.hold_file().await.expect("the only permit");
        let refused = admission.hold_file().await.expect_err("none left");
        assert!(refused.is_retryable());
        assert!(refused.message().contains("TN_MCP_MAX_FILES_HELD"));
        drop(held);
        admission.hold_file().await.expect("freed");
    }
}

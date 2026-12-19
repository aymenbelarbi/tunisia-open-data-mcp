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
//!
//! The defaults are the first measured guesses, not tuned values; the owner sets them
//! after measuring a real deployment.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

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
        let number = |name: &str, default: usize| match get(name) {
            None => default,
            Some(text) => match text.trim().parse::<usize>() {
                Ok(n) if n > 0 => n,
                _ => {
                    tracing::warn!(
                        variable = name,
                        "not a positive whole number; using {default}"
                    );
                    default
                }
            },
        };
        Self {
            max_in_flight: number("TN_MCP_MAX_IN_FLIGHT", DEFAULT_MAX_IN_FLIGHT),
            per_portal: number("TN_MCP_MAX_IN_FLIGHT_PER_PORTAL", DEFAULT_PER_PORTAL),
            max_files_held: number("TN_MCP_MAX_FILES_HELD", DEFAULT_MAX_FILES_HELD),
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

    /// Admit a call for `portal` (`None`: the server's own), or refuse it at once.
    ///
    /// # Errors
    ///
    /// A retryable [`ToolErrorKind::BudgetExceeded`] naming the cap that was reached.
    pub fn try_enter(&self, portal: Option<&str>) -> Result<CallPermit<'_>, ToolFailure> {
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

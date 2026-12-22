//! How much work this process has accepted, and how much it has refused for being busy
//! (#161).
//!
//! `tn_mcp_common::admission` caps the tool calls in flight and the downloaded files held
//! before a parsing slot; these are its counts. Process-wide like the limits, carrying no
//! tool argument or file name, and read into every [`crate::MetricsSnapshot`].

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The counts of one admission controller, and whether its process serves stdio.
#[derive(Debug)]
pub struct AdmissionGauges {
    in_flight: AtomicU64,
    refused_busy: AtomicU64,
    download_bytes: AtomicU64,
    download_bytes_peak: AtomicU64,
    stdio: AtomicBool,
}

/// The process's own gauges, which every snapshot reports.
pub static PROCESS_ADMISSION: AdmissionGauges = AdmissionGauges::new();

impl AdmissionGauges {
    /// Everything at zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            in_flight: AtomicU64::new(0),
            refused_busy: AtomicU64::new(0),
            download_bytes: AtomicU64::new(0),
            download_bytes_peak: AtomicU64::new(0),
            stdio: AtomicBool::new(false),
        }
    }

    /// The process serves stdio, so `tn_mcp_common::admission` limits its tool calls a
    /// second (#530). The stdio start-up says so; over HTTP nothing does. It is here
    /// because the crate that starts the transport and the crate that admits calls both
    /// depend on this one.
    pub fn serve_stdio(&self) {
        self.stdio.store(true, Ordering::Relaxed);
    }

    /// Whether [`Self::serve_stdio`] was called.
    #[must_use]
    pub fn over_stdio(&self) -> bool {
        self.stdio.load(Ordering::Relaxed)
    }

    /// Tool calls admitted and not yet answered.
    #[must_use]
    pub fn in_flight(&self) -> u64 {
        self.in_flight.load(Ordering::Relaxed)
    }

    /// Calls refused at once because the in-flight cap, or one portal's share of it, was
    /// reached. Cumulative.
    #[must_use]
    pub fn refused_busy(&self) -> u64 {
        self.refused_busy.load(Ordering::Relaxed)
    }

    /// Bytes of downloaded files held in memory right now, from the end of a download
    /// until its parse ends.
    #[must_use]
    pub fn download_bytes(&self) -> u64 {
        self.download_bytes.load(Ordering::Relaxed)
    }

    /// The most [`Self::download_bytes`] has been since startup.
    #[must_use]
    pub fn download_bytes_peak(&self) -> u64 {
        self.download_bytes_peak.load(Ordering::Relaxed)
    }

    /// A call was admitted.
    pub fn call_admitted(&self) {
        self.in_flight.fetch_add(1, Ordering::Relaxed);
    }

    /// An admitted call was answered.
    pub fn call_finished(&self) {
        self.in_flight.fetch_sub(1, Ordering::Relaxed);
    }

    /// A call was refused as busy.
    pub fn call_refused(&self) {
        self.refused_busy.fetch_add(1, Ordering::Relaxed);
    }

    /// A downloaded file of `bytes` is now held.
    pub fn bytes_held(&self, bytes: u64) {
        let now = self
            .download_bytes
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes);
        self.download_bytes_peak.fetch_max(now, Ordering::Relaxed);
    }

    /// A held file of `bytes` was let go.
    pub fn bytes_released(&self, bytes: u64) {
        self.download_bytes.fetch_sub(bytes, Ordering::Relaxed);
    }
}

impl Default for AdmissionGauges {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn the_peak_keeps_the_most_bytes_held_at_once() {
        let gauges = AdmissionGauges::new();
        gauges.bytes_held(10);
        gauges.bytes_held(5);
        gauges.bytes_released(10);
        gauges.bytes_held(1);
        assert_eq!(
            (gauges.download_bytes(), gauges.download_bytes_peak()),
            (6, 15)
        );
    }

    #[test]
    fn every_snapshot_reports_the_admission_counts() {
        let json = serde_json::to_value(crate::Metrics::new().snapshot()).expect("serialises");
        for name in [
            "tool_calls_in_flight",
            "tool_calls_refused_busy",
            "download_bytes_held",
        ] {
            assert!(json.get(name).is_some(), "{name}");
        }
    }
}

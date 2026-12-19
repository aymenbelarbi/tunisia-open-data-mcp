//! How many parsing slots are held, and how many of those are held by a parse nobody is
//! waiting for any more (#321).
//!
//! `tn_mcp_common::off_the_workers` runs each spreadsheet or PDF parse on the blocking
//! pool behind two slots. A thread cannot be killed, so a parse whose caller gave up at
//! the deadline runs on and keeps its slot; two of them stop all parsing in the process
//! until they end. Nothing showed that. These two numbers do: they are process-wide
//! (the slots are), carry no file name or other value, and are read into every
//! [`crate::MetricsSnapshot`].

use std::sync::atomic::{AtomicU64, Ordering};

/// The counts for one set of slots.
#[derive(Debug)]
pub struct ParseSlotGauges {
    held: AtomicU64,
    abandoned: AtomicU64,
}

/// The process's own slots' gauges, which every snapshot reports.
pub static PROCESS_PARSE_SLOTS: ParseSlotGauges = ParseSlotGauges::new();

impl ParseSlotGauges {
    /// Both counts at zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            held: AtomicU64::new(0),
            abandoned: AtomicU64::new(0),
        }
    }

    /// Slots held right now, by parses their callers are waiting for and by abandoned ones.
    #[must_use]
    pub fn held(&self) -> u64 {
        self.held.load(Ordering::Relaxed)
    }

    /// Of [`Self::held`], the parses whose caller was answered at the deadline and which
    /// still run.
    #[must_use]
    pub fn abandoned(&self) -> u64 {
        self.abandoned.load(Ordering::Relaxed)
    }

    /// A parse took a slot.
    pub fn slot_taken(&self) {
        self.held.fetch_add(1, Ordering::Relaxed);
    }

    /// The caller of a parse holding a slot gave up; the parse runs on.
    pub fn parse_abandoned(&self) {
        self.abandoned.fetch_add(1, Ordering::Relaxed);
    }

    /// An abandonment counted ahead of the parse's end turned out not to be one: the parse had
    /// already ended.
    pub fn abandonment_withdrawn(&self) {
        self.abandoned.fetch_sub(1, Ordering::Relaxed);
    }

    /// A parse ended and gave its slot back; `was_abandoned` says its caller had gone.
    pub fn slot_released(&self, was_abandoned: bool) {
        self.held.fetch_sub(1, Ordering::Relaxed);
        if was_abandoned {
            self.abandoned.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Default for ParseSlotGauges {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn held_and_abandoned_rise_together_and_fall_together() {
        let gauges = ParseSlotGauges::new();
        gauges.slot_taken();
        gauges.slot_taken();
        gauges.parse_abandoned();
        assert_eq!((gauges.held(), gauges.abandoned()), (2, 1));
        gauges.slot_released(true);
        assert_eq!((gauges.held(), gauges.abandoned()), (1, 0));
        gauges.slot_released(false);
        assert_eq!((gauges.held(), gauges.abandoned()), (0, 0));
    }

    #[test]
    fn every_snapshot_reports_the_process_gauges() {
        let json = serde_json::to_value(crate::Metrics::new().snapshot()).expect("serialises");
        assert!(json.pointer("/parse_slots_held").is_some());
        assert!(json.pointer("/parses_abandoned").is_some());
    }
}

//! Child spans for the stages of a tool call, each logging how long it took (#170).
//!
//! A tool call's log lines used to carry one span, `tool_call`, so "which tool was slow"
//! was answerable and "what was slow in it" was not. A stage is a span named `stage` with
//! a `stage` field (`validate`, `upstream_fetch`, `parse`, `sanitise`, `serialise`,
//! `size_check`), a child of the span current when it starts. When it finishes it logs one
//! event, `stage finished`, inside that span with `duration_us`, so the line reads
//! `tool_call{...}:stage{stage="parse"}: stage finished duration_us=...`.
//!
//! Stages carry no argument or file name: `detail` is a host for `upstream_fetch` and
//! nothing else, so a log line cannot leak what the model asked for.
//!
//! The event is written from the code that ends the stage, not from a span-close hook, so
//! it does not depend on how the subscriber is configured. A duration under a microsecond
//! is written as 1.

use std::future::Future;
use std::time::Instant;

use tracing::{Instrument as _, Span};

/// A running stage. Finishing it, or dropping it, logs its duration once.
#[derive(Debug)]
pub struct Stage {
    span: Span,
    started: Instant,
    done: bool,
}

/// Start `name` now, as a child of the current span.
#[must_use]
pub fn stage(name: &'static str) -> Stage {
    stage_in(&Span::current(), name, None, Instant::now())
}

/// Start `name` as a child of `parent`, as if at `started`, for a stage that began before
/// its parent span existed (argument checks run before the call's span is made).
#[must_use]
pub fn stage_in(
    parent: &Span,
    name: &'static str,
    detail: Option<&str>,
    started: Instant,
) -> Stage {
    let span =
        tracing::debug_span!(parent: parent, "stage", stage = name, detail = detail.unwrap_or(""));
    Stage {
        span,
        started,
        done: false,
    }
}

impl Stage {
    /// End the stage and log its duration.
    pub fn finish(mut self) {
        self.log();
    }

    fn log(&mut self) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        let micros = u64::try_from(self.started.elapsed().as_micros()).unwrap_or(u64::MAX);
        tracing::debug!(parent: &self.span, duration_us = micros.max(1), "stage finished");
    }

    /// The stage's span, to instrument a future with.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span.clone()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.log();
    }
}

/// Run `work` as the stage `name`, with the stage's span current inside it.
pub async fn staged<F: Future>(name: &'static str, detail: Option<&str>, work: F) -> F::Output {
    let running = stage_in(&Span::current(), name, detail, Instant::now());
    let output = work.instrument(running.span()).await;
    running.finish();
    output
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_stage_logs_its_name_and_a_duration_inside_the_calls_span() {
        let sink = Sink::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            // Stages are written at `debug`, not at the default `info`.
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(move || writer.clone())
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        let call = tracing::info_span!("tool_call", tool = "t");
        call.in_scope(|| {
            stage("parse").finish();
            stage("sanitise").finish();
        });
        let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        for name in ["parse", "sanitise"] {
            let line = text
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .find(|l| l["span"]["stage"] == name)
                .unwrap_or_else(|| panic!("no `{name}` stage in {text}"));
            assert!(line["fields"]["duration_us"].as_u64().unwrap() >= 1);
            assert_eq!(line["spans"][0]["name"], "tool_call", "{line}");
        }
    }

    #[test]
    fn the_default_info_log_does_not_grow_by_stage_lines() {
        let sink = Sink::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        tracing::callsite::rebuild_interest_cache();
        tracing::info_span!("tool_call").in_scope(|| stage("parse").finish());
        let text = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        assert!(!text.contains("stage finished"), "{text}");
    }
}

//! What the harness reads off the process: CPU time, peak memory, and the stage timings the
//! servers already log.
//!
//! Everything here comes from `/proc/self` and a tracing subscriber. The workspace forbids
//! `unsafe` code, so there is no allocator wrapper and no `getrusage`; on a system without
//! `/proc` every probe answers `None` and the report says `n/a` instead of a number.

use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

use tracing_subscriber::EnvFilter;
use tracing_subscriber::reload;

/// Clock ticks per second in `/proc/self/stat`. 100 on every Linux target this repository
/// builds for; the report states it so a different value shows as a unit error.
pub(crate) const TICKS_PER_SECOND: u64 = 100;

/// CPU time the whole process has used, user plus system, in clock ticks.
pub(crate) fn cpu_ticks() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The command name is in parentheses and may hold spaces: count fields after the last `)`.
    let after = stat.get(stat.rfind(')')? + 1..)?;
    let mut fields = after.split_whitespace();
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(user + system)
}

/// Milliseconds of CPU time in `ticks`.
pub(crate) fn ticks_to_ms(ticks: u64) -> f64 {
    ticks as f64 * 1000.0 / TICKS_PER_SECOND as f64
}

fn status_kib(key: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|l| l.strip_prefix(key))?
        .trim_start_matches(':')
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Resident set now, in KiB.
pub(crate) fn rss_kib() -> Option<u64> {
    status_kib("VmRSS")
}

/// Peak resident set since the last [`reset_peak`], in KiB.
pub(crate) fn peak_kib() -> Option<u64> {
    status_kib("VmHWM")
}

/// Start a new peak: the kernel resets `VmHWM` to the current resident set when `5` is
/// written to `clear_refs`.
pub(crate) fn reset_peak() {
    let _ = std::fs::write("/proc/self/clear_refs", "5");
}

/// Peak resident growth, in KiB, over what the process held when [`MemoryWindow::start`]
/// ran. Resident memory the allocator hands back and takes again is not counted twice, and
/// memory already held by earlier measurements is not charged to this one.
#[derive(Debug)]
pub(crate) struct MemoryWindow {
    baseline: Option<u64>,
}

impl MemoryWindow {
    pub(crate) fn start() -> Self {
        reset_peak();
        Self {
            baseline: rss_kib(),
        }
    }

    pub(crate) fn growth_kib(&self) -> Option<u64> {
        Some(peak_kib()?.saturating_sub(self.baseline?))
    }
}

// ----------------------------------------------------------------------------- stage timings

#[derive(Clone)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut inner) = self.0.lock() {
            inner.extend_from_slice(buf);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Sink {
    type Writer = Sink;
    fn make_writer(&'a self) -> Sink {
        self.clone()
    }
}

struct Capture {
    sink: Sink,
    filter: reload::Handle<EnvFilter, tracing_subscriber::Registry>,
}

fn capture() -> &'static Capture {
    static CAPTURE: OnceLock<Capture> = OnceLock::new();
    CAPTURE.get_or_init(|| {
        use tracing_subscriber::layer::SubscriberExt as _;
        use tracing_subscriber::util::SubscriberInitExt as _;
        let sink = Sink(Arc::new(Mutex::new(Vec::new())));
        let (filter, handle) = reload::Layer::new(EnvFilter::new("off"));
        let fmt = tracing_subscriber::fmt::layer()
            .json()
            .with_current_span(true)
            .with_span_list(false)
            .with_writer(sink.clone());
        // `try_init` so a second initialiser in the same process is a no-op, not a panic.
        let _ = tracing_subscriber::registry()
            .with(filter)
            .with(fmt)
            .try_init();
        Capture {
            sink,
            filter: handle,
        }
    })
}

/// Microseconds spent per stage name (`parse`, `sanitise`, `serialise`, `size_check`) while
/// `work` ran. Stage events are the ones the servers already emit at debug level; nothing
/// else is switched on, so the cost of the capture is the cost of those few events.
pub(crate) async fn stage_micros<F: std::future::Future>(
    work: F,
) -> (F::Output, BTreeMap<String, u64>) {
    let capture = capture();
    if let Ok(mut buffer) = capture.sink.0.lock() {
        buffer.clear();
    }
    let _ = capture
        .filter
        .modify(|f| *f = EnvFilter::new("off,tn_observability=debug"));
    let out = work.await;
    let _ = capture.filter.modify(|f| *f = EnvFilter::new("off"));
    let text = capture
        .sink
        .0
        .lock()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let mut totals = BTreeMap::new();
    for line in text.lines() {
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let micros = event
            .pointer("/fields/duration_us")
            .and_then(|v| v.as_u64());
        let stage = event.pointer("/span/stage").and_then(|v| v.as_str());
        if let (Some(micros), Some(stage)) = (micros, stage) {
            *totals.entry(stage.to_owned()).or_insert(0) += micros;
        }
    }
    (out, totals)
}

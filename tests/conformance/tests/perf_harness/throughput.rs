//! Parse throughput of the file readers, and a guard on how it scales (#457).
//!
//! The readers are called directly (`tn_tabular::parse_sheet`, `tn_tabular::extract_pdf_pages`)
//! on the largest recorded fixture of each format and on inputs built in memory by the
//! generators in `worst.rs`, the same ones the heaviest-call cases use.
//!
//! - `parse_time_grows_in_proportion_to_the_input` runs in the default suite: each reader
//!   parses an input and one ten times larger, in one process, and the larger must take less
//!   than `SCALING_LIMIT` times the smaller. A ratio of two timings taken together holds on a
//!   slow or busy machine where an absolute time would not; a reader that went quadratic
//!   would read about 100.
//! - `reader_throughput` is ignored and prints the table in `PERFORMANCE.md`:
//!   `cargo test -p tn-conformance --release --test perf_harness -- --ignored reader_throughput --nocapture`
//!   (`PERF_RUNS` runs per input, default 21).

use std::time::Instant;

use tn_tabular::{IngestLimits, TabularFormat};

use crate::{cases, worst};

/// Ten times the input may take at most this many times the time. Linear is about 10; the
/// margin covers allocator and cache effects measured at up to about 13 on a shared machine.
pub(crate) const SCALING_LIMIT: f64 = 25.0;

#[derive(Clone, Copy)]
enum Reader {
    Csv,
    Xlsx,
    Xls,
    Pdf,
}

impl Reader {
    fn name(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Xlsx => "XLSX",
            Self::Xls => "XLS",
            Self::Pdf => "PDF",
        }
    }

    /// Parse `bytes`; `Ok` with the rows or pages read, `Err` with the refusal.
    fn parse(self, bytes: &[u8]) -> Result<usize, String> {
        let limits = IngestLimits::default();
        let sheet = |format| {
            tn_tabular::parse_sheet(bytes, format, &limits, None)
                .map(|t| t.row_count())
                .map_err(|e| e.to_string())
        };
        match self {
            Self::Csv => sheet(TabularFormat::Csv),
            Self::Xlsx => sheet(TabularFormat::Xlsx),
            Self::Xls => sheet(TabularFormat::Xls),
            Self::Pdf => tn_tabular::extract_pdf_pages(bytes, &limits, 1)
                .map(|t| t.pages_parsed)
                .map_err(|e| e.to_string()),
        }
    }
}

fn millis(reader: Reader, bytes: &[u8]) -> f64 {
    let started = Instant::now();
    let _ = std::hint::black_box(reader.parse(bytes));
    started.elapsed().as_secs_f64() * 1000.0
}

/// The fastest of `runs`: the run least disturbed by other load.
fn fastest(reader: Reader, bytes: &[u8], runs: usize) -> f64 {
    (0..runs)
        .map(|_| millis(reader, bytes))
        .fold(f64::INFINITY, f64::min)
}

/// A small and a ten times larger input per reader. XLS has no generator (nothing in the
/// workspace writes the format), so it is not in the scaling guard.
fn scaling_pairs() -> Vec<(Reader, Vec<u8>, Vec<u8>)> {
    vec![
        (Reader::Csv, worst::csv(1_000, 10), worst::csv(10_000, 10)),
        (
            Reader::Xlsx,
            worst::xlsx(1_000, 10),
            worst::xlsx(10_000, 10),
        ),
        (Reader::Pdf, worst::pdf(5), worst::pdf(50)),
    ]
}

#[test]
fn parse_time_grows_in_proportion_to_the_input() {
    // The measuring tests of this binary share one process; timing alongside them would
    // measure them too.
    let _one = crate::ONE_AT_A_TIME.blocking_lock();
    let mut over = Vec::new();
    for (reader, small, large) in scaling_pairs() {
        // One unmeasured run each: the first touches cold pages.
        let _ = reader.parse(&small).expect("the small input parses");
        let _ = reader.parse(&large).expect("the large input parses");
        // The two are timed in turn, again and again, until both have had an undisturbed run. A
        // reader that went quadratic reads about 100 in every one of the rounds.
        let (mut t_small, mut t_large) = (f64::INFINITY, f64::INFINITY);
        let mut ratio = f64::INFINITY;
        for _ in 0..8 {
            t_small = t_small.min(fastest(reader, &small, 5));
            t_large = t_large.min(fastest(reader, &large, 3));
            ratio = t_large / t_small.max(1e-6);
            if ratio < SCALING_LIMIT {
                break;
            }
        }
        if ratio >= SCALING_LIMIT {
            over.push(format!(
                "{}: {} bytes in {t_small:.2} ms, {} bytes in {t_large:.2} ms ({ratio:.1} times)",
                reader.name(),
                small.len(),
                large.len()
            ));
        }
    }
    assert!(
        over.is_empty(),
        "ten times the input took {SCALING_LIMIT} times the time or more:\n  {}",
        over.join("\n  ")
    );
}

/// The figures of `PERFORMANCE.md`, section "Parse throughput".
#[test]
#[ignore = "prints the figures; see docs/04-ops-reference/PERFORMANCE.md"]
fn reader_throughput() {
    let _one = crate::ONE_AT_A_TIME.blocking_lock();
    let runs: usize = std::env::var("PERF_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(21);
    let inputs: Vec<(&str, Reader, Vec<u8>)> = vec![
        (
            "fixtures/csv/agridata_sample.csv (largest recorded CSV)",
            Reader::Csv,
            cases::bytes("fixtures/csv/agridata_sample.csv"),
        ),
        (
            "CSV, 10,000 rows x 49 columns",
            Reader::Csv,
            worst::csv(10_000, 49),
        ),
        (
            "CSV, 100,000 rows x 49 columns (the cell cap)",
            Reader::Csv,
            worst::csv(100_000, 49),
        ),
        (
            "fixtures/xlsx/inventaire_ANGED.xlsx (largest recorded XLSX)",
            Reader::Xlsx,
            cases::bytes("fixtures/xlsx/inventaire_ANGED.xlsx"),
        ),
        (
            "XLSX, 10,000 rows x 10 columns",
            Reader::Xlsx,
            worst::xlsx(10_000, 10),
        ),
        (
            "XLSX, 100,000 rows x 10 columns (the row cap)",
            Reader::Xlsx,
            worst::xlsx(100_000, 10),
        ),
        (
            "fixtures/publications/finances/service-dette-2026-07-31.xls (largest recorded XLS)",
            Reader::Xls,
            cases::bytes("fixtures/publications/finances/service-dette-2026-07-31.xls"),
        ),
        (
            "crates/tn-tabular/fixtures/far-cell.xls (a hostile file; refused)",
            Reader::Xls,
            cases::bytes("crates/tn-tabular/fixtures/far-cell.xls"),
        ),
        (
            "fixtures/pdf/rapport_minimal_2026-12-18.pdf (one line of text)",
            Reader::Pdf,
            cases::bytes("fixtures/pdf/rapport_minimal_2026-12-18.pdf"),
        ),
        ("PDF, 20 text pages", Reader::Pdf, worst::pdf(20)),
        ("PDF, 200 text pages", Reader::Pdf, worst::pdf(200)),
    ];
    println!(
        "profile: {}; runs per input: {runs}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!(
        "| Input | Reader | Bytes | Rows or pages | min / median / max ms | MB/s at the median |"
    );
    println!("|---|---|---|---|---|---|");
    for (label, reader, bytes) in &inputs {
        let outcome = match reader.parse(bytes) {
            Ok(n) => n.to_string(),
            Err(_) => "refused".to_owned(),
        };
        let mut samples: Vec<f64> = (0..runs).map(|_| millis(*reader, bytes)).collect();
        samples.sort_by(f64::total_cmp);
        let median = samples[runs / 2];
        #[allow(clippy::cast_precision_loss)]
        let rate = bytes.len() as f64 / 1_000_000.0 / (median / 1000.0);
        println!(
            "| {label} | {} | {} | {outcome} | {:.3} / {:.3} / {:.3} | {rate:.1} |",
            reader.name(),
            bytes.len(),
            samples[0],
            median,
            samples[runs - 1]
        );
    }
}

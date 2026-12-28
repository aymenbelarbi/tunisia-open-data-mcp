//! Legacy XLS and PDF files read in a worker process (#369), and what that costs (#370).
//!
//! This test has its own `main` (`harness = false`): the test executable is also the worker it
//! starts, which is what a server binary does, so no path to a binary is guessed. When it is
//! started with the hidden worker argument it answers one request and exits; some requests
//! carry a `test_behaviour` that makes it stand in for a worker that hangs, grows, floods or
//! aborts. Otherwise it runs every case below in order and prints the measurement table.
//!
//! Peak memory comes from the supervisor's own reading, which on Linux is the kernel's
//! high-water mark of the worker; on other systems the numbers are the polled resident size.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines
)]

#[path = "../../tn-tabular/tests/common/mod.rs"]
mod common;
#[path = "../../tn-tabular/tests/common/xls_gen.rs"]
mod xls_gen;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use tn_mcp_common::ToolErrorKind;
use tn_tabular::isolation::{
    self, MEMORY_CEILING_BYTES, Stopped, Supervision, WORKER_ARG, run_worker_bytes,
};
use tn_tabular::{IngestLimits, TabularFormat};

/// What the cases that go through `parse_sheet_isolated` run under: a ceiling an 80 MB
/// workbook passes and a plain valid file does not come near.
const CASE_CEILING: u64 = 128 << 20;

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(WORKER_ARG)) {
        stand_in();
        return;
    }
    let exe = std::env::current_exe().unwrap();
    isolation::enable_worker_isolation_with(
        exe,
        Supervision {
            run_limit: Duration::from_secs(60),
            memory_ceiling: CASE_CEILING,
        },
    );
    let cases: &[(&str, fn())] = &[
        (
            "an_xls_in_a_worker_reads_as_it_does_in_process",
            an_xls_in_a_worker_reads_as_it_does_in_process,
        ),
        (
            "a_known_workbook_in_a_worker_keeps_every_cell_in_its_place",
            a_known_workbook_in_a_worker_keeps_every_cell_in_its_place,
        ),
        (
            "a_pdf_in_a_worker_reads_as_it_does_in_process",
            a_pdf_in_a_worker_reads_as_it_does_in_process,
        ),
        (
            "a_page_with_places_reads_in_a_worker_as_it_does_in_process",
            a_page_with_places_reads_in_a_worker_as_it_does_in_process,
        ),
        (
            "a_refusal_keeps_its_kind_and_its_words",
            a_refusal_keeps_its_kind_and_its_words,
        ),
        (
            "an_unreadable_pdf_says_where_the_file_is",
            an_unreadable_pdf_says_where_the_file_is,
        ),
        (
            "a_csv_is_not_sent_to_a_worker",
            a_csv_is_not_sent_to_a_worker,
        ),
        (
            "a_worker_that_hangs_is_killed_at_the_run_limit",
            a_worker_that_hangs_is_killed_at_the_run_limit,
        ),
        (
            "a_worker_past_the_memory_ceiling_is_killed",
            a_worker_past_the_memory_ceiling_is_killed,
        ),
        (
            "a_worker_that_aborts_is_a_failed_call",
            a_worker_that_aborts_is_a_failed_call,
        ),
        (
            "a_worker_that_floods_its_output_is_killed",
            a_worker_that_floods_its_output_is_killed,
        ),
        (
            "a_missing_worker_executable_is_a_failed_call",
            a_missing_worker_executable_is_a_failed_call,
        ),
        (
            "a_workbook_that_outgrows_the_ceiling_fails_the_call_and_frees_the_slot",
            a_workbook_that_outgrows_the_ceiling_fails_the_call_and_frees_the_slot,
        ),
        (
            "what_the_crafted_files_cost_under_the_current_guards",
            what_the_crafted_files_cost_under_the_current_guards,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("case {name} ... ok");
    }
}

/// The worker the parent starts: the real one, unless the request asks for a stand-in.
fn stand_in() {
    let mut input = Vec::new();
    std::io::stdin().lock().read_to_end(&mut input).unwrap();
    let header = input
        .get(4..)
        .and_then(|rest| {
            let len = u32::from_le_bytes(input[..4].try_into().ok()?) as usize;
            rest.get(..len)
        })
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok());
    let behaviour = header
        .as_ref()
        .and_then(|h| h.get("test_behaviour"))
        .and_then(|b| b.as_str())
        .map(str::to_owned);
    let mut out = std::io::stdout().lock();
    match behaviour.as_deref() {
        Some("hang") => std::thread::sleep(Duration::from_secs(600)),
        Some("hog") => {
            let mib = header.unwrap()["mib"].as_u64().unwrap() as usize;
            let mut held = vec![1_u8; mib << 20];
            held[mib << 19] = 2;
            std::thread::sleep(Duration::from_secs(600));
            drop(held);
        }
        Some("idle") => std::thread::sleep(Duration::from_millis(400)),
        Some("abort") => std::process::abort(),
        Some("flood") => {
            let chunk = vec![b'x'; 1 << 20];
            for _ in 0..64 {
                if out.write_all(&chunk).is_err() {
                    break;
                }
            }
        }
        _ => {
            out.write_all(&isolation::answer_request(&input)).unwrap();
            out.flush().unwrap();
        }
    }
}

fn stand_in_request(behaviour: &str, mib: u64) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({ "test_behaviour": behaviour, "mib": mib })).unwrap()
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap()
}

fn supervision(run_limit_ms: u64, ceiling: u64) -> Supervision {
    Supervision {
        run_limit: Duration::from_millis(run_limit_ms),
        memory_ceiling: ceiling,
    }
}

fn two_row_xls() -> Vec<u8> {
    xls_gen::xls(
        &["header".to_owned(), "value".to_owned()],
        &[0, 0, 1, 1, 1, 1],
    )
}

fn fixture_pdf() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/pdf/rapport_minimal_2026-12-18.pdf");
    std::fs::read(path).unwrap()
}

fn an_xls_in_a_worker_reads_as_it_does_in_process() {
    let bytes = two_row_xls();
    let limits = IngestLimits::default();
    let in_process = tn_tabular::parse_sheet(&bytes, TabularFormat::Xls, &limits, None).unwrap();
    let in_worker =
        isolation::parse_sheet_isolated(&bytes, TabularFormat::Xls, &limits, None).unwrap();
    assert_eq!(
        serde_json::to_value(&in_process).unwrap(),
        serde_json::to_value(&in_worker).unwrap()
    );
}

/// The finance ministry's workbooks, whose cells are quoted by address (#576). The answer
/// crosses a pipe as text, so this also holds every number to its last bit.
fn a_known_workbook_in_a_worker_keeps_every_cell_in_its_place() {
    let folder =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/publications/finances");
    let limits = IngestLimits::default();
    let mut read = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "xls") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let here = tn_tabular::read_grid(&bytes, TabularFormat::Xls, &limits, None).unwrap();
        let there =
            isolation::read_grid_isolated(&bytes, TabularFormat::Xls, &limits, None).unwrap();
        assert_eq!(here.rows, there.rows, "{}", path.display());
        assert_eq!(
            (here.first_row, here.first_column, here.sheet_name),
            (there.first_row, there.first_column, there.sheet_name),
        );
        read += 1;
    }
    assert_eq!(read, 6);
}

fn a_pdf_in_a_worker_reads_as_it_does_in_process() {
    let bytes = fixture_pdf();
    let limits = IngestLimits::default();
    let in_process = tn_tabular::extract_pdf_pages(&bytes, &limits, 1).unwrap();
    let in_worker =
        isolation::extract_pdf_pages_isolated(&bytes, &limits, 1, "https://example.test/f.pdf")
            .unwrap();
    assert_eq!(in_process, in_worker);
    assert!(!in_worker.pages.is_empty());
}

fn a_page_with_places_reads_in_a_worker_as_it_does_in_process() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/publications/finances/bulletin-2025-12-page-6.pdf"
    );
    let bytes = std::fs::read(path).unwrap();
    let limits = IngestLimits::default();
    let in_process = tn_tabular::extract_placed_text(&bytes, &limits, &[1]).unwrap();
    let in_worker = isolation::extract_placed_text_isolated(
        &bytes,
        &limits,
        &[1],
        "https://example.test/f.pdf",
    )
    .unwrap();
    assert_eq!(in_process, in_worker);
    assert!(in_worker.pages[0].pieces.len() > 200);

    let failure = isolation::extract_placed_text_isolated(
        b"this is not a PDF",
        &limits,
        &[1],
        "https://example.test/f.pdf",
    )
    .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    assert!(
        failure
            .suggestion()
            .is_some_and(|s| s.contains("https://example.test/f.pdf"))
    );
}

/// A file the guards refuse is refused with the same kind and the same words whether it was
/// read in a worker or not: the model reads one failure either way.
fn a_refusal_keeps_its_kind_and_its_words() {
    let bytes = xls_gen::xls(&["x".repeat(8_000)], &vec![0; 60_000]);
    let limits = IngestLimits::default();
    let in_process = tn_tabular::parse_sheet(&bytes, TabularFormat::Xls, &limits, None)
        .map(|_| ())
        .map_err(tn_mcp_common::ToolFailure::from)
        .unwrap_err();
    let in_worker = isolation::parse_sheet_isolated(&bytes, TabularFormat::Xls, &limits, None)
        .map(|_| ())
        .unwrap_err();
    assert_eq!(in_worker.kind(), ToolErrorKind::BudgetExceeded);
    assert_eq!(in_worker.kind(), in_process.kind());
    assert_eq!(in_worker.message(), in_process.message());
    assert_eq!(in_worker.suggestion(), in_process.suggestion());
}

fn an_unreadable_pdf_says_where_the_file_is() {
    let failure = isolation::extract_pdf_pages_isolated(
        b"this is not a PDF",
        &IngestLimits::default(),
        1,
        "https://example.test/f.pdf",
    )
    .map(|_| ())
    .unwrap_err();
    assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
    assert!(
        failure
            .suggestion()
            .is_some_and(|s| s.contains("https://example.test/f.pdf")),
        "{:?}",
        failure.suggestion()
    );
}

/// Only legacy XLS and PDF go to a worker; the other formats stay in this process.
fn a_csv_is_not_sent_to_a_worker() {
    let table = isolation::parse_sheet_isolated(
        b"a,b\n1,2\n",
        TabularFormat::Csv,
        &IngestLimits::default(),
        None,
    )
    .unwrap();
    assert_eq!(table.rows.len(), 1);
}

fn a_worker_that_hangs_is_killed_at_the_run_limit() {
    let seen = run_worker_bytes(
        &exe(),
        &supervision(300, u64::MAX),
        &stand_in_request("hang", 0),
        b"",
        1 << 20,
    );
    assert!(matches!(seen.result, Err(Stopped::TimedOut)), "{seen:?}");
    assert!(seen.elapsed < Duration::from_secs(5), "{:?}", seen.elapsed);
}

fn a_worker_past_the_memory_ceiling_is_killed() {
    let seen = run_worker_bytes(
        &exe(),
        &supervision(30_000, 100 << 20),
        &stand_in_request("hog", 400),
        b"",
        1 << 20,
    );
    match seen.result {
        Err(Stopped::OverMemory(rss)) => assert!(rss > 100 << 20),
        other => panic!("expected OverMemory, got {other:?}"),
    }
    assert!(
        seen.elapsed < Duration::from_secs(10),
        "killed after {:?}",
        seen.elapsed
    );
}

fn a_worker_that_aborts_is_a_failed_call() {
    let seen = run_worker_bytes(
        &exe(),
        &supervision(30_000, u64::MAX),
        &stand_in_request("abort", 0),
        b"",
        1 << 20,
    );
    assert!(matches!(seen.result, Err(Stopped::Died(_))), "{seen:?}");
}

fn a_worker_that_floods_its_output_is_killed() {
    let seen = run_worker_bytes(
        &exe(),
        &supervision(30_000, u64::MAX),
        &stand_in_request("flood", 0),
        b"",
        1 << 20,
    );
    assert!(
        matches!(seen.result, Err(Stopped::OutputTooLarge)),
        "{seen:?}"
    );
}

fn a_missing_worker_executable_is_a_failed_call() {
    let seen = run_worker_bytes(
        &PathBuf::from("/nonexistent/tn-worker"),
        &Supervision::standard(),
        b"{}",
        b"",
        1 << 20,
    );
    assert!(matches!(seen.result, Err(Stopped::Start(_))), "{seen:?}");
}

/// The acceptance case: a workbook that outgrows the ceiling ends in a failed call, the
/// parsing slot is free again, and the next file is read.
fn a_workbook_that_outgrows_the_ceiling_fails_the_call_and_frees_the_slot() {
    // 10,000 cells of 8,000 characters: 80 MB of text. The guards charge a shared string three
    // times (calamine's copy at open, the range, the kept cell), 240 MB of the 256 MiB budget,
    // so they pass it; the worker then holds several times the file's text.
    let big = xls_gen::xls(
        &["Ministry report. ".repeat(500)[..8_000].to_owned()],
        &vec![0; 10_000],
    );
    let small = two_row_xls();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let failure = tn_mcp_common::off_the_workers("parsing the spreadsheet", move || {
            isolation::parse_sheet_isolated(
                &big,
                TabularFormat::Xls,
                &IngestLimits::default(),
                None,
            )
        })
        .await
        .map(|_| ())
        .unwrap_err();
        assert_eq!(failure.kind(), ToolErrorKind::BudgetExceeded, "{failure}");
        assert!(failure.message().contains("memory"), "{failure}");
        assert_eq!(
            tn_observability::PROCESS_PARSE_SLOTS.held(),
            0,
            "the slot came back"
        );
        assert_eq!(tn_observability::PROCESS_PARSE_SLOTS.abandoned(), 0);

        let table = tn_mcp_common::off_the_workers("parsing the spreadsheet", move || {
            isolation::parse_sheet_isolated(
                &small,
                TabularFormat::Xls,
                &IngestLimits::default(),
                None,
            )
        })
        .await
        .unwrap();
        assert!(!table.columns.is_empty(), "the next file is read");
    });
}

fn mib(bytes: u64) -> u64 {
    bytes >> 20
}

/// Memory and time of the crafted inputs of CR-006, CR-007 and CR-010 under the guards as they
/// are, each in a worker of its own (#370). The numbers are written to the document
/// `docs/05-architecture/WORKER-MEASUREMENT.md`; the assertions are what that document relies
/// on: no case passes the ceiling the servers use, and every hostile case ends as a refusal or
/// a bounded read.
fn what_the_crafted_files_cost_under_the_current_guards() {
    let limits = IngestLimits::default();
    let xls_request = isolation::table_request_json(&limits);
    let pdf_request = isolation::pdf_request_json(&limits);
    let long = "Ministry of Agriculture report. ".repeat(1_100)[..32_767].to_owned();
    let shared = "Ministry of Agriculture report. ".repeat(300)[..8_000].to_owned();

    // CR-010: one font whose ToUnicode maps <41> to 20,000 UTF-16 'A's, and 100,000 glyphs.
    let amplifying_pdf = {
        let mut cmap = b"1 beginbfchar\n<41> <".to_vec();
        for _ in 0..20_000 {
            cmap.extend_from_slice(b"0041");
        }
        cmap.extend_from_slice(b">\nendbfchar");
        let mut pdf = common::Builder::new();
        pdf.font_with_to_unicode("F1", cmap);
        pdf.page(common::show("F1", vec![b'A'; 100_000], false));
        pdf.bytes()
    };

    // The most operations one page may hold: 640 bytes each against a page budget of 256 MiB.
    let heavy_pdf = {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&b"T*\n".repeat(300_000)).unwrap();
        let content = z.finish().unwrap();
        let mut pdf = common::Builder::new();
        let id = pdf.stream(common::flate(), content);
        pdf.page_with_contents(lopdf::Object::Reference(id));
        pdf.bytes()
    };

    // name, request, payload
    let cases: Vec<(&str, &[u8], Vec<u8>)> = vec![
        ("XLS, 2 rows (start-up cost)", &xls_request, two_row_xls()),
        (
            "XLS, CR-007 shape: one 32,767-character string, 80,000 cells",
            &xls_request,
            xls_gen::xls(&[long], &vec![0; 80_000]),
        ),
        (
            "XLS, 8,000-character string, 60,000 cells (480 MB of text)",
            &xls_request,
            xls_gen::xls(std::slice::from_ref(&shared), &vec![0; 60_000]),
        ),
        (
            "XLS, 8,000-character string, 5,000 cells (40 MB of text)",
            &xls_request,
            xls_gen::xls(std::slice::from_ref(&shared), &vec![0; 5_000]),
        ),
        (
            "XLS, 8,000-character string, 11,000 cells (88 MB of text, the most the text budget lets through)",
            &xls_request,
            xls_gen::xls(std::slice::from_ref(&shared), &vec![0; 11_000]),
        ),
        (
            "PDF, recorded fixture (start-up cost)",
            &pdf_request,
            fixture_pdf(),
        ),
        (
            "PDF, one page of 300,000 drawing operations (about 190 MB parsed, under the page budget)",
            &pdf_request,
            heavy_pdf,
        ),
        (
            "PDF, CR-010 shape: ToUnicode of 20,000 characters, 100,000 glyphs",
            &pdf_request,
            amplifying_pdf,
        ),
    ];

    let idle = run_worker_bytes(
        &exe(),
        &supervision(30_000, u64::MAX),
        &stand_in_request("idle", 0),
        b"",
        1 << 20,
    );
    println!(
        "\nworker at rest (this test executable, 400 ms idle): {} MiB resident",
        mib(idle.peak_memory)
    );
    let started = std::time::Instant::now();
    let repeats = 20;
    for _ in 0..repeats {
        let seen = run_worker_bytes(
            &exe(),
            &Supervision::standard(),
            &pdf_request,
            &fixture_pdf(),
            1 << 20,
        );
        assert!(seen.result.is_ok(), "{seen:?}");
    }
    println!(
        "start-up and parse of the 779-byte PDF in a fresh worker: {:.1} ms on average over {repeats}",
        started.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats)
    );

    println!("\n| input | file bytes | outcome | peak resident MiB | seconds |");
    println!("|---|---|---|---|---|");
    for (name, request, payload) in cases {
        let seen = run_worker_bytes(
            &exe(),
            &supervision(120_000, u64::MAX),
            request,
            &payload,
            limits.max_uncompressed_bytes * 2,
        );
        let outcome = match &seen.result {
            Ok(out) => {
                let text = String::from_utf8_lossy(out);
                if text.starts_with("{\"Refused\"") {
                    let said = serde_json::from_slice::<serde_json::Value>(out).unwrap()["Refused"]
                        ["message"]
                        .as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(70)
                        .collect::<String>();
                    format!("refused: {said}")
                } else {
                    format!("read, {} MiB of JSON", mib(out.len() as u64))
                }
            }
            Err(stopped) => format!("stopped: {stopped:?}"),
        };
        println!(
            "| {name} | {} | {outcome} | {} | {:.2} |",
            payload.len(),
            mib(seen.peak_memory),
            seen.elapsed.as_secs_f64()
        );
        assert!(
            seen.peak_memory <= MEMORY_CEILING_BYTES,
            "{name}: peak {} MiB passes the ceiling of {} MiB",
            mib(seen.peak_memory),
            mib(MEMORY_CEILING_BYTES)
        );
    }
}

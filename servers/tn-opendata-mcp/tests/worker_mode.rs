//! The shipped binary, started with the hidden worker argument, parses one file and exits
//! (#369). The cases that kill a worker are in `tn-ckan-server`'s `worker_isolation` test; this
//! one proves the real binary answers as a worker, through the same supervisor a server uses.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;

use tn_tabular::IngestLimits;
use tn_tabular::isolation::{Supervision, pdf_request_json, run_worker_bytes};

fn fixture() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/pdf/rapport_minimal_2026-12-18.pdf");
    std::fs::read(path).unwrap()
}

#[test]
fn the_binary_reads_a_pdf_as_a_worker() {
    let seen = run_worker_bytes(
        std::path::Path::new(env!("CARGO_BIN_EXE_tn-opendata-mcp")),
        &Supervision::standard(),
        &pdf_request_json(&IngestLimits::default()),
        &fixture(),
        1 << 20,
    );
    let out = seen.result.expect("the worker answered");
    let answer: serde_json::Value = serde_json::from_slice(&out).unwrap();
    let pages = answer["Pdf"]["pages"].as_array().expect("a Pdf answer");
    assert!(
        pages[0].as_str().unwrap().contains("Rapport annuel"),
        "{answer}"
    );
}

#[test]
fn the_binary_refuses_bytes_that_are_not_a_pdf_as_a_worker() {
    let seen = run_worker_bytes(
        std::path::Path::new(env!("CARGO_BIN_EXE_tn-opendata-mcp")),
        &Supervision::standard(),
        &pdf_request_json(&IngestLimits::default()),
        b"not a pdf",
        1 << 20,
    );
    let out = seen.result.expect("the worker answered");
    let answer: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert!(answer["Refused"]["message"].is_string(), "{answer}");
}

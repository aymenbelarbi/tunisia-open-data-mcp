//! What the crafted INS dimension bodies cost under the nesting and element caps (#370, CR-006).
//!
//! The statistics XML is parsed in-process (ADR-0009), so its cost is measured in-process: each
//! case runs in a copy of this test executable of its own, so its peak is its own. The test has
//! its own `main` (`harness = false`). Peak memory is the kernel's high-water mark on Linux and
//! is not measured elsewhere; the outcome is asserted everywhere.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::process::Command;
use std::time::Instant;

use tn_ins_client::parse_dimension_elements;

const CASES: &[(&str, &str)] = &[
    ("nesting-32", "32 levels of nesting, the deepest accepted"),
    (
        "nesting-100000",
        "100,000 levels of nesting (CR-006 shape, 3.5 MB)",
    ),
    ("flat-100000", "100,000 flat elements, the most accepted"),
    (
        "flat-32mib",
        "flat elements to the 32 MiB response cap (about 1.2 million)",
    ),
];

const HEAD: &str = r#"<Dimension Id="X" Status="Success">"#;

fn body(case: &str) -> String {
    let nested = |depth: usize| {
        let mut body = String::from(HEAD);
        body.push_str(&r#"<Element KEY="1" NAME="n">"#.repeat(depth));
        body.push_str(&"</Element>".repeat(depth));
        body.push_str("</Dimension>");
        body
    };
    let flat = |bytes: usize| {
        let element = r#"<Element KEY="1" NAME="n"/>"#;
        let mut body = String::from(HEAD);
        body.push_str(&element.repeat(bytes / element.len()));
        body.push_str("</Dimension>");
        body
    };
    match case {
        "nesting-32" => nested(32),
        "nesting-100000" => nested(100_000),
        "flat-100000" => flat(100_000 * 27),
        "flat-32mib" => flat(32 << 20),
        other => panic!("no case {other}"),
    }
}

fn peak_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|digits| digits.parse().ok())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(case) = args
        .get(1)
        .filter(|_| args.get(2).map(String::as_str) == Some("--run"))
    {
        let body = body(case);
        let started = Instant::now();
        let outcome = match parse_dimension_elements(&body) {
            Ok(parsed) => format!("read, {} elements", parsed.len()),
            Err(_) => "refused".to_owned(),
        };
        println!(
            "{outcome}|{}|{:.2}|{}",
            body.len(),
            started.elapsed().as_secs_f64(),
            peak_kib().map_or(0, |k| k / 1024)
        );
        return;
    }
    let exe = std::env::current_exe().unwrap();
    println!("\n| input | body bytes | outcome | peak resident MiB (with the body) | seconds |");
    println!("|---|---|---|---|---|");
    for (case, label) in CASES {
        let out = Command::new(&exe).args([case, "--run"]).output().unwrap();
        assert!(out.status.success(), "{case}: {out:?}");
        let line = String::from_utf8(out.stdout).unwrap();
        let fields: Vec<&str> = line.trim().split('|').collect();
        println!(
            "| {label} | {} | {} | {} | {} |",
            fields[1], fields[0], fields[3], fields[2]
        );
        let expected = if case.contains("32mib") || *case == "nesting-100000" {
            "refused"
        } else {
            "read"
        };
        assert!(
            fields[0].starts_with(expected),
            "{case}: expected {expected}, got {}",
            fields[0]
        );
        #[cfg(target_os = "linux")]
        assert!(
            fields[3].parse::<u64>().unwrap() < 512,
            "{case}: peak {} MiB",
            fields[3]
        );
    }
}

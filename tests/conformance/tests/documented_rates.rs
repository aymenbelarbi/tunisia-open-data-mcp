//! The per-portal request rates the documents state are the rates the code applies (#251).
//!
//! `docs/04-ops-reference/DEPLOYMENT.md` said the HTTP client held each portal to "2–4
//! requests per second" long after `tn_http::RateProfile::for_host` had settled on 5, with
//! one host at 10 and one at 2. Nothing compared the two, so an operator sizing
//! `TN_MCP_RPS` read a number no code path used. This guard reads the rate table in
//! `ENDPOINT-REFERENCE.md` and the sentence in `DEPLOYMENT.md` and compares both with the
//! profile each host really gets.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use tn_conformance::root;
use tn_http::{CONSERVATIVE_RPS, RateProfile};

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The rows of the rate table: the text of the first cell and the rate in the second.
fn rate_rows(doc: &str) -> Vec<(String, u32)> {
    let table = doc
        .split("| Portal | rps | Evidence |")
        .nth(1)
        .expect("ENDPOINT-REFERENCE.md has the `| Portal | rps | Evidence |` table");
    table
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let mut cells = line.split('|').map(str::trim).skip(1);
            let (Some(portal), Some(rate)) = (cells.next(), cells.next()) else {
                panic!("a row of the rate table has fewer than two cells: `{line}`");
            };
            let rate = rate
                .trim_matches('*')
                .parse()
                .unwrap_or_else(|_| panic!("the rate cell of `{line}` is not a number"));
            (portal.to_owned(), rate)
        })
        .collect()
}

#[test]
fn the_rate_table_states_the_rate_each_host_gets() {
    let rows = rate_rows(&read("docs/04-ops-reference/ENDPOINT-REFERENCE.md"));
    assert!(
        rows.len() >= 7,
        "the rate table lost rows: {} found, six portals and the default expected",
        rows.len()
    );
    let mut wrong = Vec::new();
    let mut default_row = false;
    for (cell, documented) in &rows {
        if cell.starts_with("any other host") {
            default_row = true;
            if *documented != CONSERVATIVE_RPS {
                wrong.push(format!(
                    "the default row says {documented}, the code's default is {CONSERVATIVE_RPS}"
                ));
            }
            // The row names one host as an example of the default: check it too.
            for host in cell.split('`').skip(1).step_by(2) {
                let actual = RateProfile::for_host(host).requests_per_second;
                if actual != *documented {
                    wrong.push(format!(
                        "{host}: the default row says {documented}, the code says {actual}"
                    ));
                }
            }
            continue;
        }
        let host = cell.trim_matches('`');
        let actual = RateProfile::for_host(host).requests_per_second;
        if actual != *documented {
            wrong.push(format!(
                "{host}: the table says {documented}, the code says {actual}"
            ));
        }
    }
    assert!(default_row, "the rate table has no `any other host` row");
    assert!(
        wrong.is_empty(),
        "docs/04-ops-reference/ENDPOINT-REFERENCE.md states rates the code does not apply:\n  {}\n\
         Correct the table, or the profile in crates/tn-http/src/rate.rs with its evidence.",
        wrong.join("\n  ")
    );
}

#[test]
fn the_deployment_guide_states_the_same_rates() {
    let doc = read("docs/04-ops-reference/DEPLOYMENT.md");
    let flat = doc.split_whitespace().collect::<Vec<_>>().join(" ");
    let catalog = RateProfile::for_host("catalog.data.gov.tn").requests_per_second;
    let ins = RateProfile::for_host("dataportal.ins.tn").requests_per_second;
    let sentence = format!(
        "holds each portal host to {CONSERVATIVE_RPS} requests a second, except \
         `catalog.data.gov.tn` at {catalog} and `dataportal.ins.tn` at {ins}"
    );
    assert!(
        flat.contains(&sentence),
        "docs/04-ops-reference/DEPLOYMENT.md must say, in these words: \"{sentence}\".\n\
         That sentence is built from tn_http::RateProfile::for_host, so it changes when a rate does."
    );
    assert!(
        !flat.contains("2–4 requests per second") && !flat.contains("2-4 requests per second"),
        "docs/04-ops-reference/DEPLOYMENT.md still gives the old \"2–4 requests per second\""
    );
    // Every host that departs from the default must be named in that sentence, so a third
    // exception cannot be added to the code without the guide saying so.
    let departing: Vec<String> = rate_rows(&read("docs/04-ops-reference/ENDPOINT-REFERENCE.md"))
        .into_iter()
        .filter(|(cell, rate)| !cell.starts_with("any other host") && *rate != CONSERVATIVE_RPS)
        .map(|(cell, _)| cell)
        .collect();
    let named = ["catalog.data.gov.tn", "dataportal.ins.tn"];
    // The stores of files among the hosts of maps are on the default like any other store.
    let (stores, own_sites): (Vec<&str>, Vec<&str>) = tn_http::geo_hosts()
        .iter()
        .partition(|host| tn_http::grid_stores().contains(host));
    let expected: Vec<String> = named
        .iter()
        .chain(&own_sites)
        .map(|host| format!("`{host}`"))
        .collect();
    assert_eq!(
        departing, expected,
        "a host other than these two and the hosts of maps now departs from the default rate: \
         name it in the DEPLOYMENT.md sentence and in this test"
    );
    for host in own_sites {
        assert_eq!(RateProfile::for_host(host).requests_per_second, 1, "{host}");
    }
    let rows = rate_rows(&read("docs/04-ops-reference/ENDPOINT-REFERENCE.md"));
    for host in stores {
        assert_eq!(
            RateProfile::for_host(host).requests_per_second,
            CONSERVATIVE_RPS,
            "{host}"
        );
        assert!(
            rows.contains(&(format!("`{host}`"), CONSERVATIVE_RPS)),
            "the rate table has no row for the store {host}"
        );
    }
    assert!(
        flat.contains("The hosts of maps, such as `services5.arcgis.com`,")
            && flat.contains("get 1 a second"),
        "docs/04-ops-reference/DEPLOYMENT.md must say that the hosts of maps get 1 a second"
    );
}

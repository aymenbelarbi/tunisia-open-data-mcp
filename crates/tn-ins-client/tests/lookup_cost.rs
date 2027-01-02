//! What INS indicator search and key lookup cost on the largest dimension (#198).
//!
//! Two parts. The default test is a guard that holds on any machine because it compares two
//! timings taken in the same process: naming the coordinates of an answer must not cost more
//! on a ten times larger dimension. The ignored test `report` prints the figures recorded in
//! `docs/04-ops-reference/PERFORMANCE.md`:
//!
//! ```text
//! cargo test -p tn-ins-client --release --test lookup_cost -- --ignored report --nocapture
//! ```
//!
//! No network is used. The trees are the recorded region dimension
//! (`fixtures/ins/dimension_regions.xml`, 2,374 elements, the recorded dimension with the most
//! elements) and a synthetic tree of 7,361 elements built here, the size of the live indicator
//! dimension, which no recorded fixture reaches.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use tn_ins_client::{DimensionElements, parse_dimension_elements};

/// The recorded dimension with the most elements.
fn regions() -> DimensionElements {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/ins/dimension_regions.xml"
    );
    let xml = std::fs::read_to_string(path).expect("the recorded region dimension");
    parse_dimension_elements(&xml).expect("it parses")
}

/// A synthetic indicator dimension of `total` elements, shaped like the live one: 21
/// top-level themes, six headings under each, then headings and leaves, with French names
/// that carry accents. About one element in six is a heading, as in the live dimension
/// (1,266 of 7,361). Four levels deep where the live tree goes to seven; depth does not
/// change the cost of a lookup by key, and it changes the cost of a search only through the
/// length of the path it joins for each hit.
fn synthetic(total: usize) -> DimensionElements {
    let themes = 21;
    let groups_per_theme = 6;
    let headings = (total * 1_266 / 7_361).max(themes + themes * groups_per_theme + 1);
    let third_level = headings - themes - themes * groups_per_theme;
    let leaves = total - headings;
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><Dimension Status="Success" Id="SYNTH" Name="Indicateurs"><Elements>"#,
    );
    let mut key = 1_000_000_u64;
    let mut next_key = || {
        key += 1;
        key
    };
    let mut third = 0;
    let mut leaf = 0;
    let groups = themes * groups_per_theme;
    for t in 0..themes {
        let _ = write!(
            xml,
            r#"<Element KEY="{}" NAME="Thème {t} économie" FULLNAME="Thème {t} : économie et société">"#,
            next_key()
        );
        for g in 0..groups_per_theme {
            let group = t * groups_per_theme + g;
            let _ = write!(
                xml,
                r#"<Element KEY="{}" NAME="Données structurelles {group}" FULLNAME="Les données structurelles du groupe {group}">"#,
                next_key()
            );
            let my_third = (third_level * (group + 1)) / groups - third;
            for _ in 0..my_third {
                let _ = write!(
                    xml,
                    r#"<Element KEY="{}" NAME="Région côtière {third}" FULLNAME="Région côtière numéro {third}">"#,
                    next_key()
                );
                third += 1;
                let my_leaves = (leaves * third) / third_level - leaf;
                for _ in 0..my_leaves {
                    let _ = write!(
                        xml,
                        r#"<Element KEY="{}" NAME="Superficie agricole utilisée {leaf}" FULLNAME="Superficie agricole utilisée {leaf} (ha)" UNIT="Hectare" SOURCES="Ministère de l'Agriculture"/>"#,
                        next_key()
                    );
                    leaf += 1;
                }
                xml.push_str("</Element>");
            }
            xml.push_str("</Element>");
        }
        xml.push_str("</Element>");
    }
    xml.push_str("</Elements></Dimension>");
    let parsed = parse_dimension_elements(&xml).expect("the synthetic dimension parses");
    assert_eq!(
        parsed.len(),
        total,
        "the synthetic tree has the size asked for"
    );
    parsed
}

/// Every key of `dimension`, in walk order.
fn keys(dimension: &DimensionElements) -> Vec<String> {
    dimension
        .roots
        .iter()
        .flat_map(tn_ins_client::Element::nodes)
        .map(|e| e.key.clone())
        .collect()
}

/// `count` observation coordinates drawn from `dimension`'s keys, spread over the whole tree
/// so a lookup that scans meets early and late keys alike.
fn coordinates(dimension: &DimensionElements, count: usize) -> Vec<String> {
    let all = keys(dimension);
    (0..count)
        .map(|i| all[(i * 7_919) % all.len()].clone())
        .collect()
}

/// What the observation handler does to name one dimension's coordinates: one name per
/// observation, looked up by key.
fn name_coordinates(dimension: &DimensionElements, coordinates: &[String]) -> usize {
    let index = dimension.key_index();
    coordinates
        .iter()
        .filter(|key| index.contains_key(key.as_str()))
        .count()
}

/// The same with one tree walk per observation, as the handler did before #198: the body of
/// `by_key` as it was, which listed every node of the tree before looking at the first.
fn name_coordinates_by_walking(dimension: &DimensionElements, coordinates: &[String]) -> usize {
    coordinates
        .iter()
        .filter(|key| {
            dimension
                .roots
                .iter()
                .flat_map(tn_ins_client::Element::nodes)
                .find(|e| e.key == **key)
                .is_some()
        })
        .count()
}

fn timed<T>(work: impl Fn() -> T) -> Duration {
    let started = Instant::now();
    std::hint::black_box(work());
    started.elapsed()
}

/// The fastest of `runs` runs: the least disturbed by other load on a shared machine.
fn fastest<T>(runs: usize, work: impl Fn() -> T) -> Duration {
    (0..runs).map(|_| timed(&work)).min().unwrap_or_default()
}

/// Naming the coordinates of an answer costs about the same on a dimension ten times larger.
///
/// The handler named each coordinate with a walk of the whole tree, so the cost grew with
/// the size of the dimension times the number of observations: about 630 ms for 9,774
/// coordinates on the region dimension in the audit's measurement. With an index built once
/// per dimension it grows with the dimension plus the observations. The ratio of two timings
/// taken in one process is what is asserted, so the guard holds on a slow or busy machine:
/// linear in the dimension alone would read about 10, the index reads about 1.3.
#[test]
fn naming_coordinates_does_not_grow_with_the_dimension() {
    let small = synthetic(736);
    let large = synthetic(7_360);
    let observations = 20_000;
    let on_small = coordinates(&small, observations);
    let on_large = coordinates(&large, observations);
    assert_eq!(name_coordinates(&small, &on_small), observations);
    assert_eq!(name_coordinates(&large, &on_large), observations);

    // The two are timed in turn, each time again, until both have had an undisturbed run. A
    // lookup that grows reads about 10 in every one of the rounds.
    let (mut t_small, mut t_large) = (Duration::MAX, Duration::MAX);
    let mut ratio = f64::INFINITY;
    for _ in 0..40 {
        t_small = t_small.min(fastest(5, || name_coordinates(&small, &on_small)));
        t_large = t_large.min(fastest(5, || name_coordinates(&large, &on_large)));
        ratio = t_large.as_secs_f64() / t_small.as_secs_f64().max(1e-9);
        if ratio < 4.0 {
            break;
        }
    }
    assert!(
        ratio < 4.0,
        "naming {observations} coordinates took {t_small:?} on 736 elements and {t_large:?} on \
         7,360 ({ratio:.1} times): the lookup grows with the dimension again"
    );
}

/// The index answers what a walk answers, for every key, including a key that is absent.
#[test]
fn the_index_agrees_with_a_walk() {
    for dimension in [regions(), synthetic(1_000)] {
        let index = dimension.key_index();
        for key in keys(&dimension) {
            let walked = dimension.by_key(&key).expect("a key of the tree");
            let indexed = index.get(key.as_str()).expect("indexed");
            assert!(std::ptr::eq(walked, *indexed), "key {key}");
        }
        assert!(!index.contains_key("no such key"));
        assert!(dimension.by_key("no such key").is_none());
    }
}

/// A key that occurs twice maps to the first element in walk order, as `by_key` finds it.
#[test]
fn a_repeated_key_names_the_first_element_in_walk_order() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?><Dimension Status="Success" Id="D" Name="D"><Elements>
        <Element KEY="1" NAME="first root"><Element KEY="7" NAME="deep first"/></Element>
        <Element KEY="7" NAME="later root"/>
        <Element KEY="8" NAME="eight"/></Elements></Dimension>"#;
    let dimension = parse_dimension_elements(xml).expect("it parses");
    let index = dimension.key_index();
    for key in ["1", "7", "8"] {
        let walked = dimension.by_key(key).expect("present");
        assert!(std::ptr::eq(walked, index[key]), "key {key}");
    }
    assert_eq!(dimension.by_key("7").expect("present").name, "deep first");
}

/// min, median and max over `runs` runs, in milliseconds.
fn spread<T>(runs: usize, work: impl Fn() -> T) -> String {
    let mut samples: Vec<f64> = (0..runs)
        .map(|_| timed(&work).as_secs_f64() * 1000.0)
        .collect();
    samples.sort_by(f64::total_cmp);
    format!(
        "{:.3} / {:.3} / {:.3}",
        samples[0],
        samples[runs / 2],
        samples[runs - 1]
    )
}

/// The figures of `PERFORMANCE.md`, section "INS indicator search and key lookup".
#[test]
#[ignore = "prints the figures; see docs/04-ops-reference/PERFORMANCE.md"]
fn report() {
    const RUNS: usize = 21;
    let dimensions = [
        (
            "regions, recorded (2,374 elements)",
            regions(),
            ["Tunis", "Sfax", "nord", "Médenine"],
        ),
        (
            "synthetic (7,361 elements)",
            synthetic(7_361),
            [
                "Superficie agricole utilisée 4000",
                "Superficie agricole",
                "agricole",
                "utilisée",
            ],
        ),
    ];
    println!(
        "profile: {}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!("runs per figure: {RUNS}; figures are min / median / max in ms\n");
    println!("| dimension | operation | min / median / max ms | matches or names |");
    println!("|---|---|---|---|");
    for (label, dimension, queries) in &dimensions {
        for (shape, query) in ["exact", "prefix", "contains", "accented"]
            .iter()
            .zip(queries)
        {
            let total = dimension.search(query, 20).total_matched;
            println!(
                "| {label} | search, {shape} (`{query}`) | {} | {total} |",
                spread(RUNS, || dimension.search(query, 20))
            );
        }
        for (shape, count) in [("realistic answer", 360), ("large answer", 14_400)] {
            let coords = coordinates(dimension, count);
            println!(
                "| {label} | name {count} coordinates, {shape}, one walk per key | {} | {count} |",
                spread(RUNS, || name_coordinates_by_walking(dimension, &coords))
            );
            println!(
                "| {label} | name {count} coordinates, {shape}, index built once | {} | {count} |",
                spread(RUNS, || name_coordinates(dimension, &coords))
            );
        }
    }
}

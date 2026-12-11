//! A figure the model reads about a portal carries the date it was measured (TOOL-10).
//!
//! The servers' instructions and tool descriptions quote measurements: "only 3.7% of the
//! national catalog", "10,902 stops", "78 statistical cubes". Four months after they were
//! taken, a model could not tell any of them from a live figure, and would state them as
//! current. `list_portals` did the same with its dataset counts, although the profile
//! behind it held each count's date.
//!
//! So every sentence a server shows the model — instructions, tool descriptions, and the
//! descriptions inside input and output schemas — that states a measurement must also
//! state a date, `YYYY-MM` or `YYYY-MM-DD`. A measurement is a percentage, a sample
//! (`N of M`), or a number counting something a portal publishes: rows, stops, datasets,
//! cubes and the like. Limits and defaults (`1–500`, `Defaults to 25`) are not
//! measurements, nor is geography (`24 governorates`).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;
use tn_conformance::surfaces;

/// What a portal publishes, counted. A number before one of these is a measurement.
const COUNTED: [&str; 16] = [
    "rows",
    "stops",
    "datasets",
    "cubes",
    "resources",
    "schemas",
    "tables",
    "observations",
    "indicators",
    "records",
    "organisations",
    "organizations",
    "names",
    "requests",
    "pdfs",
    "files",
];

/// Every string under a `description` key, anywhere in a schema.
fn descriptions(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if key == "description"
                    && let Some(text) = inner.as_str()
                {
                    out.push(text.to_owned());
                }
                descriptions(inner, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| descriptions(item, out)),
        _ => {}
    }
}

/// The sentences of `text`, its line breaks undone.
fn sentences(text: &str) -> Vec<String> {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut rest = joined.as_str();
    while let Some(end) = [". ", "? ", "! "]
        .iter()
        .filter_map(|stop| rest.find(stop))
        .min()
    {
        out.push(rest[..=end].to_owned());
        rest = &rest[end + 2..];
    }
    if !rest.is_empty() {
        out.push(rest.to_owned());
    }
    out
}

/// A token without the markdown and punctuation around it.
fn bare(token: &str) -> &str {
    token.trim_matches(|c: char| "*`()[]{}—–:;,.\"'".contains(c))
}

/// `9,774`, `3.7`, `~62`: digits, with separators, and nothing else.
fn is_number(token: &str) -> bool {
    let token = token.strip_prefix('~').unwrap_or(token);
    token.starts_with(|c: char| c.is_ascii_digit())
        && token
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// The measurements `sentence` states.
fn measurements(sentence: &str) -> Vec<String> {
    let tokens: Vec<&str> = sentence.split_whitespace().map(bare).collect();
    let mut found = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if let Some(number) = token.strip_suffix('%')
            && is_number(number)
        {
            found.push((*token).to_owned());
            continue;
        }
        if !is_number(token) {
            continue;
        }
        // `28 of 29`, `13 of Tunisia's 24`.
        let next = tokens.get(i + 1).copied().unwrap_or_default();
        if next == "of"
            && let Some(of) = tokens.iter().skip(i + 2).take(2).find(|t| is_number(t))
        {
            found.push(format!("{token} of {of}"));
            continue;
        }
        // `10,902 stops`, `309 distinct schemas`.
        if let Some(noun) = tokens
            .iter()
            .skip(i + 1)
            .take(2)
            .find(|t| COUNTED.contains(&t.to_lowercase().as_str()))
        {
            found.push(format!("{token} {noun}"));
        }
    }
    found
}

/// Whether `sentence` names a month: `20YY-MM`, with or without a day.
fn is_dated(sentence: &str) -> bool {
    let bytes = sentence.as_bytes();
    bytes.windows(7).any(|w| {
        w.starts_with(b"20")
            && w[2..4].iter().all(u8::is_ascii_digit)
            && w[4] == b'-'
            && w[5..7].iter().all(u8::is_ascii_digit)
    })
}

#[tokio::test]
async fn every_figure_a_server_states_says_when_it_was_measured() {
    let mut undated = Vec::new();
    let mut checked = 0;
    for surface in surfaces().await {
        let server = surface.info.server_info.name.clone();
        let mut texts: Vec<(String, String)> = Vec::new();
        if let Some(instructions) = surface.info.instructions.as_deref() {
            texts.push(("instructions".to_owned(), instructions.to_owned()));
        }
        for tool in &surface.tools {
            let mut found = Vec::new();
            if let Some(description) = tool.description.as_deref() {
                found.push(description.to_owned());
            }
            descriptions(&Value::Object((*tool.input_schema).clone()), &mut found);
            if let Some(output) = &tool.output_schema {
                descriptions(&Value::Object((**output).clone()), &mut found);
            }
            texts.extend(found.into_iter().map(|text| (tool.name.to_string(), text)));
        }
        for (place, text) in texts {
            for sentence in sentences(&text) {
                let figures = measurements(&sentence);
                if figures.is_empty() {
                    continue;
                }
                checked += 1;
                if !is_dated(&sentence) {
                    undated.push(format!("{server} {place}: {figures:?} in \"{sentence}\""));
                }
            }
        }
    }
    undated.sort();
    undated.dedup();
    assert!(
        undated.is_empty(),
        "a figure the model reads has no date beside it, so it reads as current:\n{}",
        undated.join("\n")
    );
    // Thirteen on 2026-12-11. Far fewer means the scanner stopped seeing them, which
    // would pass every sentence.
    assert!(checked >= 10, "only {checked} sentences state a figure");
}

/// `list_portals` reports each count with its date (TOOL-10). The field is not optional,
/// so every portal in the answer carries one.
#[tokio::test]
async fn list_portals_dates_every_dataset_count() {
    let mut seen = 0;
    for surface in surfaces().await {
        let Some(tool) = surface.tools.iter().find(|t| t.name == "list_portals") else {
            continue;
        };
        seen += 1;
        let schema = serde_json::to_string(tool.output_schema.as_ref().expect("an output schema"))
            .expect("JSON");
        assert!(
            schema.contains("\"dataset_count_measured\""),
            "{}'s list_portals reports dataset_count without its date",
            surface.info.server_info.name
        );
    }
    assert!(seen > 0, "no server serves list_portals");
}

/// The scanner finds what it is for, and nothing that is a limit or a fact of geography.
#[test]
fn the_scanner_tells_a_measurement_from_a_limit() {
    for (sentence, expected) in [
        ("Only 3.7% of the national catalog.", vec!["3.7%"]),
        ("— 10,902 stops covering the network.", vec!["10,902 stops"]),
        ("a real text layer — 28 of 29 sampled —", vec!["28 of 29"]),
        (
            "**9,774 observations across 31 years**",
            vec!["9,774 observations"],
        ),
        ("Present on ~21.7% of the datasets.", vec!["~21.7%"]),
        ("Rows to return, 1–500. Defaults to 50.", vec![]),
        ("all 24 governorates with their counts", vec![]),
        ("At most 10.", vec![]),
        ("a survey found 309 distinct schemas", vec!["309 schemas"]),
        (
            "13 of Tunisia's 24 governorates publish one",
            vec!["13 of 24"],
        ),
    ] {
        assert_eq!(measurements(sentence), expected, "{sentence}");
    }
    assert!(is_dated("measured on 2026-08-17, 3.7%"));
    assert!(is_dated("a 2026-08 sample"));
    assert!(!is_dated("between 2013 and 2015"));
    assert_eq!(
        sentences("One. Two\nlines? Three"),
        ["One.", "Two lines?", "Three"]
    );
}

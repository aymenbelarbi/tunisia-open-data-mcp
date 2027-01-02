//! A figure the model reads about a portal carries the date it was measured (TOOL-10).
//!
//! The servers' instructions and tool descriptions quote measurements: "only 4.1% of the
//! national catalog", "10,902 stops", "78 statistical cubes". Four months after they were
//! taken, a model could not tell any of them from a live figure, and would state them as
//! current. `list_portals` did the same with its dataset counts, although the profile
//! behind it held each count's date.
//!
//! So every sentence a server shows the model — instructions, tool descriptions, and the
//! descriptions inside input and output schemas — that states a measurement must also
//! state a date, `YYYY-MM` or `YYYY-MM-DD`.
//!
//! Any number is a measurement unless it is shown to be something else. The first version
//! of this scanner did the opposite — a number was a measurement only when a known noun
//! followed it — and it missed most of the figures it was written to guard: "78 when
//! counted", "264 against 274", "220 on the national catalog" (TOOL-10 review, TEST-01).
//! What is not a measurement: a limit or a default (`Defaults to 25`, `At most 10`,
//! `1–500`), a year, an HTTP status, a list marker, `24` (the governorates), and a count
//! of the resources a tool pins, which is the server's own configuration. A number word
//! is a measurement when it counts something a portal publishes or is what a portal
//! "has" or "found": "the subject had sixteen".
//!
//! Every figure found is pinned in [`EXPECTED`], so a figure the scanner stops seeing
//! fails the test instead of passing silently.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;
use tn_conformance::surfaces;

/// What a portal publishes, counted. A single digit or a number word before one of these
/// is a measurement.
const COUNTED: [&str; 17] = [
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
    "regions",
];

/// Number words, from two: "one" is how English says "a", not a count.
const NUMBER_WORDS: [&str; 27] = [
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
];

/// Verbs whose object is a count: "the subject has sixteen".
const COUNTING_VERBS: [&str; 7] = [
    "has", "had", "have", "finds", "found", "returns", "returned",
];

/// Every figure the servers state, `server: figure`, sorted. A change to the served text
/// that adds or removes a measured figure changes this list; a figure that vanishes from
/// it while still in the text means the scanner stopped seeing it.
const EXPECTED: &[&str] = &[
    "tn-ins-mcp: 31",
    "tn-ins-mcp: 54",
    "tn-ins-mcp: 78",
    "tn-ins-mcp: 9,774",
    "tn-interieur-mcp: 140",
    "tn-interieur-mcp: 2,085",
    "tn-interieur-mcp: 210",
    "tn-interieur-mcp: 262",
    "tn-interieur-mcp: 264",
    "tn-interieur-mcp: 274",
    "tn-interieur-mcp: two",
    "tn-opendata-mcp: 1,452",
    "tn-opendata-mcp: 10,902",
    "tn-opendata-mcp: 1203",
    "tn-opendata-mcp: 1212",
    "tn-opendata-mcp: 128",
    "tn-opendata-mcp: 13 of 24",
    "tn-opendata-mcp: 220",
    "tn-opendata-mcp: 23 of 35",
    "tn-opendata-mcp: 309",
    "tn-opendata-mcp: 33",
    "tn-opendata-mcp: 360",
    "tn-opendata-mcp: 4.1%",
    "tn-opendata-mcp: 419",
    "tn-opendata-mcp: 43",
    "tn-opendata-mcp: 492",
    "tn-opendata-mcp: 55",
    "tn-opendata-mcp: 62%",
    "tn-opendata-mcp: 92",
    "tn-opendata-mcp: sixteen",
    "tn-opendata-mcp: ~1.8%",
    "tn-opendata-mcp: ~21.7%",
    "tn-opendata-mcp: ~7.2%",
    // A product's code, not a measurement.
    "tn-publications-mcp: 150920",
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

/// `9,774`, `3.7`, `~62`, `≈62`: digits, with separators, and nothing else.
fn is_number(token: &str) -> bool {
    let token = token.trim_start_matches(['~', '≈']);
    token.starts_with(|c: char| c.is_ascii_digit())
        && token
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// Whether the number at `i` is shown to be something other than a measurement.
fn is_not_a_measurement(tokens: &[String], i: usize, sentence: &str) -> bool {
    let token = tokens[i].as_str();
    let before = |back: usize| {
        i.checked_sub(back)
            .and_then(|at| tokens.get(at))
            .map(|t| t.to_lowercase())
            .unwrap_or_default()
    };
    let digits = token.trim_start_matches(['~', '≈']);
    // A year.
    if digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20")) {
        return true;
    }
    // A limit or a default: `Defaults to 25`, `up to 100`, `At most 10`.
    if matches!(
        (before(2).as_str(), before(1).as_str()),
        ("defaults" | "default" | "up", "to") | ("at", "most")
    ) {
        return true;
    }
    // The range of a count, the same limit in the server's words (#538): `A value outside 1
    // to 100 is brought into range`.
    if sentence.starts_with("A value outside ") && sentence.contains(" is brought into range") {
        return true;
    }
    // An HTTP status.
    if digits.len() == 3 && sentence.contains("HTTP") {
        return true;
    }
    // The range of a coordinate, in an argument's description. The numbers are the extent that
    // `tn-geo` checks a point against (ADR-0034), which is decided and not measured.
    if sentence.contains("decimal degrees") {
        return true;
    }
    // The governorates.
    digits == "24"
}

/// Whether a noun a portal publishes follows `i` within two tokens, with no `pinned` or
/// `source` between: "Reads five pinned resources" and "one of the four source datasets"
/// count the tool's own configuration.
fn counts_what_a_portal_publishes(tokens: &[String], i: usize) -> bool {
    for next in tokens.iter().skip(i + 1).take(2) {
        let next = next.to_lowercase();
        if next == "pinned" || next == "source" {
            return false;
        }
        if COUNTED.contains(&next.as_str()) {
            return true;
        }
    }
    false
}

/// The measurements `sentence` states.
fn measurements(sentence: &str) -> Vec<String> {
    let tokens: Vec<String> = sentence
        .split_whitespace()
        .map(|t| bare(t).to_owned())
        .collect();
    let mut found = Vec::new();
    let mut consumed = vec![false; tokens.len()];
    for (i, token) in tokens.iter().enumerate() {
        if consumed[i] {
            continue;
        }
        let next = tokens
            .get(i + 1)
            .map(|t| t.to_lowercase())
            .unwrap_or_default();
        // `3.7%`, `~62%`, `3.7 percent`.
        if let Some(number) = token.strip_suffix('%')
            && is_number(number)
        {
            found.push(token.clone());
            continue;
        }
        if is_number(token) && next == "percent" {
            found.push(format!("{token} percent"));
            continue;
        }
        // `23/35`.
        if let Some((part, whole)) = token.split_once('/')
            && is_number(part)
            && is_number(whole)
        {
            found.push(token.clone());
            continue;
        }
        // A number word.
        let word = token.to_lowercase();
        if NUMBER_WORDS.contains(&word.as_str()) {
            let previous = i
                .checked_sub(1)
                .and_then(|at| tokens.get(at))
                .map(|t| t.to_lowercase())
                .unwrap_or_default();
            if counts_what_a_portal_publishes(&tokens, i)
                || COUNTING_VERBS.contains(&previous.as_str())
            {
                found.push(word);
            }
            continue;
        }
        if !is_number(token) {
            continue;
        }
        // `28 of 29`, `13 of Tunisia's 24`, `23 out of 35`.
        let skip = if next == "of" {
            Some(i + 2)
        } else if next == "out" && tokens.get(i + 2).is_some_and(|t| t == "of") {
            Some(i + 3)
        } else {
            None
        };
        if let Some(from) = skip
            && let Some(at) =
                (from..from + 2).find(|&at| tokens.get(at).is_some_and(|t| is_number(t)))
        {
            consumed[at] = true;
            found.push(format!("{token} of {}", tokens[at]));
            continue;
        }
        if is_not_a_measurement(&tokens, i, sentence) {
            continue;
        }
        let digits = token.trim_start_matches(['~', '≈']);
        let several = digits.chars().filter(char::is_ascii_digit).count() > 1;
        if several || digits.contains('.') || counts_what_a_portal_publishes(&tokens, i) {
            found.push(token.clone());
        }
    }
    found
}

/// Whether `sentence` names a month: `20YY-MM`, with or without a day. A year range
/// (`2013-2015`, `2015-16`) is not one: the month must be 01 to 12 and end there or
/// continue with a day.
fn is_dated(sentence: &str) -> bool {
    let bytes = sentence.as_bytes();
    (0..bytes.len().saturating_sub(6)).any(|at| {
        let window = &bytes[at..at + 7];
        let shaped = window.starts_with(b"20")
            && window[2..4].iter().all(u8::is_ascii_digit)
            && window[4] == b'-'
            && window[5..7].iter().all(u8::is_ascii_digit);
        if !shaped {
            return false;
        }
        let month = (window[5] - b'0') * 10 + (window[6] - b'0');
        let before_is_digit = at > 0 && bytes[at - 1].is_ascii_digit();
        let after_is_digit = bytes.get(at + 7).is_some_and(u8::is_ascii_digit);
        (1..=12).contains(&month) && !before_is_digit && !after_is_digit
    })
}

/// Every text a server shows the model, as `(server, place, text)`: instructions, tool
/// descriptions and schema descriptions, and the fixed texts its results carry —
/// `list_portals`' notes and the divisions tool's `deeper_levels`.
async fn served_texts() -> Vec<(String, String, String)> {
    let mut texts = Vec::new();
    for surface in surfaces().await {
        let server = surface.info.server_info.name.clone();
        if let Some(instructions) = surface.info.instructions.as_deref() {
            texts.push((
                server.clone(),
                "instructions".to_owned(),
                instructions.to_owned(),
            ));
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
            texts.extend(
                found
                    .into_iter()
                    .map(|text| (server.clone(), tool.name.to_string(), text)),
            );
        }
    }
    for portal in tn_ckan_server::PortalId::ALL {
        texts.push((
            "tn-opendata-mcp".to_owned(),
            format!("list_portals notes for {portal}"),
            tn_ckan_server::PortalProfile::of(portal).notes.to_owned(),
        ));
    }
    for (slug, holds) in tn_html_crawl::Divisions::deeper_levels() {
        texts.push((
            "tn-interieur-mcp".to_owned(),
            format!("deeper_levels {slug}"),
            holds.to_owned(),
        ));
    }
    texts
}

#[tokio::test]
async fn every_figure_a_server_states_says_when_it_was_measured() {
    let mut undated = Vec::new();
    let mut figures = Vec::new();
    for (server, place, text) in served_texts().await {
        for sentence in sentences(&text) {
            let found = measurements(&sentence);
            if found.is_empty() {
                continue;
            }
            if !is_dated(&sentence) {
                undated.push(format!("{server} {place}: {found:?} in \"{sentence}\""));
            }
            figures.extend(
                found
                    .into_iter()
                    .map(|figure| format!("{server}: {figure}")),
            );
        }
    }
    undated.sort();
    undated.dedup();
    assert!(
        undated.is_empty(),
        "a figure the model reads has no date beside it, so it reads as current:\n{}",
        undated.join("\n")
    );
    figures.sort();
    figures.dedup();
    assert_eq!(
        figures, EXPECTED,
        "the figures the servers state changed. If a figure was added or removed on \
         purpose, update EXPECTED; if one is still in the text but missing here, the \
         scanner stopped seeing it"
    );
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
        ("— 10,902 stops covering the network.", vec!["10,902"]),
        ("a real text layer — 28 of 29 sampled —", vec!["28 of 29"]),
        (
            "**9,774 observations across 31 years**",
            vec!["9,774", "31"],
        ),
        ("Present on ~21.7% of the datasets.", vec!["~21.7%"]),
        ("Rows to return, 1–500. Defaults to 50.", vec![]),
        ("all 24 governorates with their counts", vec![]),
        ("At most 10.", vec![]),
        ("a survey found 309 distinct schemas", vec!["309"]),
        (
            "13 of Tunisia's 24 governorates publish one",
            vec!["13 of 24"],
        ),
        // The phrasings the first scanner missed (TOOL-10 review, TEST-01).
        ("cubes (78 when counted on 2026-08-01)", vec!["78"]),
        (
            "disagreed on 2026-08-17 — 264 against 274 —",
            vec!["264", "274"],
        ),
        (
            "Measured 2026-08-03: 220 on the national catalog, 55 on agriculture.",
            vec!["220", "55"],
        ),
        ("a real text layer: 23 out of 35 sampled", vec!["23 of 35"]),
        ("a real text layer: 23/35 sampled", vec!["23/35"]),
        ("3.7 percent of the national catalog", vec!["3.7 percent"]),
        ("on ≈62% of resources", vec!["≈62%"]),
        ("10,902 bus and rail stops", vec!["10,902"]),
        // Number words (TEST-04, CORR-10).
        (
            "finds one dataset where the subject has sixteen",
            vec!["sixteen"],
        ),
        ("the subject has sixteen datasets", vec!["sixteen"]),
        (
            "Reads five pinned resources on the transport portal.",
            vec![],
        ),
        ("If one of the four source datasets does not answer", vec![]),
        ("Three things worth knowing: 1.", vec![]),
        // Not measurements.
        ("Omit for all 24.", vec![]),
        (
            "published between 2013 and 2015, the newest dates from 2022",
            vec![],
        ),
        (
            "answered with HTTP 200 and its home page rather than a 404",
            vec![],
        ),
        ("Rows to return, up to 100.", vec![]),
    ] {
        assert_eq!(measurements(sentence), expected, "{sentence}");
    }
    assert!(is_dated("measured on 2026-08-17, 3.7%"));
    assert!(is_dated("a 2026-08 sample"));
    assert!(is_dated("counted on 2026-12-11."));
    assert!(!is_dated("between 2013 and 2015"));
    // A year range is not a month (TEST-03).
    assert!(!is_dated("from 2013-2015"));
    assert!(!is_dated("the 2015-16 season"));
    assert!(!is_dated("covering 2019-2020 records"));
    assert_eq!(
        sentences("One. Two\nlines? Three"),
        ["One.", "Two lines?", "Three"]
    );
}

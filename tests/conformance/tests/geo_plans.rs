//! Which source answers which question: a bank of questions with the plan each one gets (#770).
//!
//! `golden/geo-plans/` has one file for each group of questions. A line that begins with `?` is
//! the arguments of `find_geographic_sources`, and what follows is the plan for them. The planner
//! reads no clock and no network, so a file changes only when a rule, a source or a layer does.
//! Read the difference before accepting it: it is what every user will be told.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tn_geo_server::evidence::plan::plan_at;

/// 2027-01-02 12:00 UTC, the day the recordings were made.
const NOON: u64 = 1_798_891_200;
/// The fewest questions the bank may hold.
const FEWEST: usize = 60;

fn folder() -> PathBuf {
    tn_conformance::root().join("tests/conformance/golden/geo-plans")
}

/// The files of the bank, by name, with what they hold.
fn bank() -> BTreeMap<String, String> {
    let files = std::fs::read_dir(folder()).expect("the folder");
    files
        .map(|file| file.expect("a file").path())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).expect("a text"))
        })
        .collect()
}

fn questions(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|line| line.strip_prefix("? "))
        .map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}")))
        .collect()
}

fn word<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

fn list<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    value[field].as_array().into_iter().flatten()
}

/// The arguments on one line, in the order of the alphabet.
fn on_one_line(value: &Value) -> String {
    value.to_string()
}

/// The plan for one question, as the files have it.
fn rendered(question: &Value) -> String {
    let mut text = format!("? {}\n", on_one_line(question));
    let args = serde_json::from_value(question.clone()).expect("arguments");
    let answer = match plan_at(&args, NOON) {
        Ok(answer) => serde_json::to_value(answer).expect("json"),
        Err(failure) => {
            let _ = writeln!(text, "  refused: {}", failure.message());
            return text;
        }
    };
    let data = &answer["data"];
    for plan in list(data, "plans") {
        let _ = write!(
            text,
            "  {}: {} reads",
            word(plan, "indicator"),
            plan["reads"]
        );
        let _ = write!(text, "; second source {}", word(plan, "second_source"));
        if let Some(because) = plan["second_source_because"].as_str() {
            let _ = write!(text, " ({because})");
        }
        let _ = writeln!(text, "; national source {}", word(plan, "national_source"));
        for step in list(plan, "steps") {
            let score = &step["score"];
            let _ = write!(
                text,
                "    {} {} {} = {}+{}+{}+{}+{}, {} reads",
                word(step, "role"),
                word(step, "dataset_id"),
                score["total"],
                score["spatial"],
                score["time"],
                score["coverage"],
                score["terms"],
                score["cost"],
                step["reads"],
            );
            if let (Some(from), Some(to)) = (step["from"].as_str(), step["to"].as_str()) {
                let _ = write!(text, ", {from} to {to}");
            }
            if step["left_out"].as_u64().unwrap_or(0) > 0 {
                let _ = write!(text, ", {} left out", step["left_out"]);
            }
            if step["needs_point"] == true {
                text.push_str(", needs a point");
            }
            if step["sends_position"] == true {
                text.push_str(", sends the point");
            }
            if let Some(source) = step["placed_by"].as_str() {
                let _ = write!(text, ", placed by {source}");
            }
            let _ = writeln!(text, "\n      {}", word(step, "why_selected"));
            if step["call"].is_object() {
                let call = &step["call"];
                let _ = writeln!(
                    text,
                    "      {} {}",
                    word(call, "tool"),
                    on_one_line(&call["arguments"])
                );
            }
        }
        for link in list(plan, "links") {
            let _ = writeln!(
                text,
                "    link {} ({}): {}",
                word(link, "dataset_id"),
                word(link, "authority"),
                word(link, "not_read")
            );
        }
        for source in list(plan, "rejected_sources") {
            let _ = writeln!(
                text,
                "    refused {} at {}: {}",
                word(source, "dataset_id"),
                word(source, "gate"),
                word(source, "reason")
            );
        }
    }
    for note in list(data, "notes") {
        let _ = writeln!(text, "  note: {}", note.as_str().unwrap_or_default());
    }
    text
}

/// What a file should hold: its comment lines as they are, and the plan for each of its questions.
fn expected(text: &str) -> String {
    let head: String = text
        .lines()
        .take_while(|line| line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect();
    questions(text).iter().fold(head, |mut file, question| {
        file.push('\n');
        file.push_str(&rendered(question));
        file
    })
}

#[test]
fn every_question_of_the_bank_gets_the_plan_on_record() {
    let seen = Path::new(env!("CARGO_TARGET_TMPDIR")).join("geo-plans");
    std::fs::create_dir_all(&seen).expect("a folder");
    let mut changed = Vec::new();
    for (name, text) in bank() {
        let now = expected(&text);
        if now != text {
            std::fs::write(seen.join(&name), now).expect("written");
            changed.push(format!(
                "  cp {} {}",
                seen.join(&name).display(),
                folder().join(&name).display()
            ));
        }
    }
    assert!(
        changed.is_empty(),
        "\nThe plans changed. Read the difference; if it is meant, accept it with:\n{}\n",
        changed.join("\n")
    );
}

/// The bank is large enough, and every rule that can leave a source out does so more than once.
#[test]
fn the_bank_covers_every_gate_and_both_kinds_of_order() {
    let bank = bank();
    let all: Vec<Value> = bank.values().flat_map(|text| questions(text)).collect();
    assert!(all.len() >= FEWEST, "{} questions", all.len());
    let mut once: Vec<String> = all.iter().map(on_one_line).collect();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), all.len(), "a question is asked twice");

    let text: String = bank.into_values().collect();
    // The words of the schema, so that a new gate has to be shown too.
    let schema = serde_json::to_value(schemars::schema_for!(tn_geo_server::evidence::plan::Gate))
        .expect("a schema");
    let gates: Vec<String> = find_words(&schema);
    assert_eq!(gates.len(), 6, "{gates:?}");
    for gate in gates {
        let plans = text
            .split("\n? ")
            .filter(|plan| plan.contains(&format!(" at {gate}: ")))
            .count();
        assert!(plans >= 2, "{gate} leaves a source out in {plans} plans");
    }
    // What a Tunisian body decides goes before the score, and for what is measured the score
    // decides. No indicator has sources of two kinds of evidence yet, so that order is shown by the
    // table tests of `tn_geo::route` alone.
    for order in [
        "A Tunisian body answers for it, which comes before ",
        "It fits better than ",
        "It fits as well as ",
    ] {
        assert!(text.matches(order).count() >= 2, "{order}");
    }
}

/// Every word that a schema of an enumeration allows.
fn find_words(schema: &Value) -> Vec<String> {
    match schema {
        Value::Object(fields) => fields
            .iter()
            .flat_map(|(key, value)| match (key.as_str(), value) {
                ("const", Value::String(word)) => vec![word.clone()],
                ("enum", Value::Array(words)) => words
                    .iter()
                    .filter_map(|word| word.as_str().map(str::to_owned))
                    .collect(),
                _ => find_words(value),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(find_words).collect(),
        _ => Vec::new(),
    }
}

/// The questions of the five use cases are in the bank, as their recorded answers were asked.
#[test]
fn the_five_use_cases_are_in_the_bank() {
    let cases: Vec<Value> =
        serde_json::from_slice(&tn_conformance_fixture("geo/use-cases.json")).expect("a list");
    let asked: Vec<Value> = cases.iter().map(|case| case["arguments"].clone()).collect();
    assert_eq!(questions(&bank()["use-cases.txt"]), asked);
}

fn tn_conformance_fixture(name: &str) -> Vec<u8> {
    std::fs::read(tn_conformance::root().join("fixtures").join(name)).expect("the recording")
}

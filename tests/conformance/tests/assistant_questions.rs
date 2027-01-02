//! The questions put to a real assistant are well formed, and the check of its answers bites
//! (#616).
//!
//! Asking an assistant needs an account, so no run of `scripts/ask-assistant.py` is part of the
//! gate. What is tested here is what a run rests on: the tools and publications the questions
//! name exist, and an answer with an invented figure is marked. That the expected figures are
//! those of the workbooks is `the_assistants_questions_expect_the_files_figures` in
//! `crates/tn-publications/tests/publications_server.rs`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::{Value, json};
use tn_conformance::root;

fn questions() -> Vec<Value> {
    let path = root().join("tests/assistant-questions/questions.json");
    let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    file["questions"].as_array().unwrap().clone()
}

#[test]
fn the_questions_name_tools_that_exist() {
    let surface =
        std::fs::read_to_string(root().join("tests/conformance/golden/tool-surface.txt")).unwrap();
    let questions = questions();
    let ids: BTreeSet<_> = questions.iter().map(|q| q["id"].to_string()).collect();
    assert_eq!(ids.len(), questions.len(), "an id is used twice");
    for group in [
        "budget",
        "month",
        "law",
        "energy",
        "prices",
        "rain",
        "partner",
        "water",
        "inside Tunisia",
        "other program",
        "no answer",
        "geography",
        "geography, no answer",
    ] {
        for language in ["en", "fr", "ar"] {
            assert!(
                questions
                    .iter()
                    .any(|q| q["group"] == group && q["language"] == language),
                "no question in {language} for `{group}`"
            );
        }
    }
    for question in &questions {
        for tool in question["tools"].as_array().into_iter().flatten() {
            let line = format!(
                "{} {}",
                question["program"].as_str().unwrap(),
                tool.as_str().unwrap()
            );
            assert!(surface.lines().any(|l| l == line), "`{line}` is not served");
        }
    }
}

/// Each tool on places has three questions that it can answer and one that it cannot, in each
/// language (#765). `search` and `fetch` repeat the first tool, for clients that call nothing else.
#[test]
fn every_tool_on_places_is_asked_in_every_language() {
    let surface =
        std::fs::read_to_string(root().join("tests/conformance/golden/tool-surface.txt")).unwrap();
    let questions = questions();
    let asked = |group: &str, language: &str, tool: &str, key: &str| {
        questions
            .iter()
            .filter(|q| q["group"] == group && q["language"] == language)
            .filter(|q| match &q[key] {
                Value::Array(tools) => tools.iter().any(|t| t == tool),
                named => named == tool,
            })
            .count()
    };
    let tools: Vec<_> = surface
        .lines()
        .filter_map(|line| line.strip_prefix("tn-geo-mcp "))
        .filter(|tool| !["search", "fetch"].contains(tool))
        .collect();
    assert_eq!(tools.len(), 7);
    for tool in tools {
        for language in ["en", "fr", "ar"] {
            let (can, cannot) = (
                asked("geography", language, tool, "tools"),
                asked("geography, no answer", language, tool, "near"),
            );
            assert!(can >= 3, "{tool} has {can} questions in {language}");
            assert_eq!(cannot, 1, "{tool}, {language}: no question it must decline");
        }
    }
}

/// Check one recorded answer about the deficit with the script and return its marks.
fn marks(name: &str, answer: &str) -> String {
    marks_of("budget", name, answer)
}

fn marks_of(group: &str, name: &str, answer: &str) -> String {
    let returned = json!({"rows": [{"values": [10150.0, 9249.06, 11365.0]}, {"values": [0.0551, 0.0536, null]}]});
    check(group, name, &returned, 9249.06, answer)
}

fn check(group: &str, name: &str, returned: &Value, figure: f64, answer: &str) -> String {
    let run = json!({
        "id": "T1", "group": group, "language": "en", "question": "The deficit of 2025?",
        "program": "tn-publications-mcp", "publication": "finances/public-finance-indicators",
        "figures": [figure], "status": ["result"], "cost": 0.0, "answer": answer,
        "calls": [{
            "program": "tn-publications-mcp", "tool": "read_publication_table", "error": false,
            "arguments": {"publication": "finances/public-finance-indicators"},
            "size": 100, "text": returned.to_string(),
        }],
    });
    checked(name, &run)
}

/// The marks that the script gives a recorded run.
fn checked(name: &str, run: &Value) -> String {
    let dir = root().join("target/tmp/assistant-questions").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("runs.jsonl");
    std::fs::write(&file, format!("{run}\n")).unwrap();
    let out = Command::new("python3")
        .args(["-I", "scripts/ask-assistant.py", "--check"])
        .arg(&file)
        .current_dir(root())
        .output()
        .expect("python3 runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let checked = std::fs::read_to_string(&file).unwrap();
    serde_json::from_str::<Value>(checked.trim()).unwrap()["marks"].to_string()
}

#[test]
fn a_table_that_answers_in_tunisia_only_is_still_checked_for_being_the_right_one() {
    let marks = |tool: &str, publication: &str| {
        let run = json!({
            "id": "T2", "group": "inside Tunisia", "language": "en", "question": "The euro?",
            "program": "tn-publications-mcp", "publications": ["bct/daily-rates"],
            "tools": ["read_publication_table"], "cost": 0.0, "answer": "The site did not answer.",
            "calls": [
                {"program": "tn-publications-mcp", "tool": "list_publications", "error": false,
                 "arguments": {}, "size": 10, "text": "{}"},
                {"program": "tn-publications-mcp", "tool": tool, "error": true,
                 "arguments": {"publication": publication}, "size": 10, "text": "{}"},
            ],
        });
        checked(
            &format!("inside-{tool}-{}", publication.replace('/', "-")),
            &run,
        )
    };
    assert_eq!(marks("read_publication_table", "bct/daily-rates"), "[]");
    assert!(marks("read_publication_text", "bct/daily-rates").contains("first call"));
    assert!(marks("read_publication_table", "bct/policy-rate").contains("another publication"));
}

/// A line of trade in hundreds of kilograms is the same quantity in tonnes.
#[test]
fn a_quantity_told_in_tonnes_is_not_marked() {
    let returned = |unit: &str| json!({"data": {"quantity_unit": unit, "lines": [{"quantity": 63793.8, "value": 23_799_855}]}});
    let answer = "Spain recorded about 6,379 tonnes, worth 23,799,855 euros.";
    let marks = |name: &str, unit: &str| check("energy", name, &returned(unit), 6379.38, answer);
    assert_eq!(marks("tonnes", "100 kg"), "[]");
    assert!(marks("pieces", "pieces").contains("6,379"));
}

#[test]
fn a_right_answer_is_not_marked() {
    for (name, answer) in [
        (
            "exact",
            "It was 9,249.06 million dinars, against 10,150 million planned.",
        ),
        (
            "rounded",
            "About 9.25 billion dinars, 900.9 million less than the 10,150 planned.",
        ),
        (
            "french",
            "Il était de 9\u{202f}249,1 millions de dinars, soit 91,1 % des 10\u{a0}150 prévus.",
        ),
        ("arabic", "بلغ العجز ٩٢٤٩٫٠٦ مليون دينار في سنة 2025."),
    ] {
        assert_eq!(marks(name, answer), "[]", "{answer}");
    }
}

#[test]
fn a_wrong_answer_is_marked() {
    for (name, answer, mark) in [
        (
            "plan-for-result",
            "It was 10,150 million dinars.",
            "9249.06 is not in the answer",
        ),
        (
            "invented",
            "It was 9,249 million dinars, and 8,731 million the year before.",
            "not returned by a tool: 8,731",
        ),
        (
            "invented-share",
            "It was 9,249 million, or 74.2% of the 10,150 planned.",
            "not returned by a tool: 74.2",
        ),
    ] {
        let found = marks(name, answer);
        assert!(found.contains(mark), "{answer}: {found}");
    }
}

/// The questions about a month and about a law expect figures too, and are held to them.
#[test]
fn a_wrong_answer_about_a_month_or_a_law_is_marked() {
    for group in ["month", "law"] {
        let found = marks_of(group, group, "It was 10,150 million dinars.");
        assert!(
            found.contains("9249.06 is not in the answer"),
            "{group}: {found}"
        );
    }
}

/// A law prints its sums in dinars, and an answer gives them in millions or billions.
#[test]
fn a_sum_of_a_law_may_be_given_in_millions() {
    let law = json!({"text": "14.615.000.000  تمويل عجز الميزانية"});
    for (name, answer) in [
        ("in-full", "It is 14,615,000,000 dinars."),
        ("millions", "It is 14,615 million dinars."),
        ("billions", "It is about 14.6 billion dinars."),
    ] {
        assert_eq!(check("law", name, &law, 14_615.0, answer), "[]", "{answer}");
    }
    let wrong = check(
        "law",
        "wrong",
        &law,
        14_615.0,
        "It is 15,615 million dinars.",
    );
    assert!(wrong.contains("not returned by a tool: 15,615"), "{wrong}");
}

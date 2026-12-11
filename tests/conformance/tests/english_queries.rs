//! A model asked in English is told to search in French or Arabic (TOOL-19).
//!
//! The catalogues match words, not meanings. On 2026-12-11 `water` found no dataset on
//! the national catalog, where `eau` found 128 and `مياه` 43; `rainfall` found none on
//! agridata, where `pluviométrie` found 92. Nothing a server said told a model this: the
//! word "translate" appeared nowhere in the four servers' text, so an English-speaking
//! user's assistant would search `water`, find nothing, and report that the data does
//! not exist.
//!
//! So every server's instructions say to translate an English query first, and every
//! free-text `query` argument names the language it must be written in.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::Value;
use tn_conformance::surfaces;

#[tokio::test]
async fn every_server_says_to_translate_an_english_query() {
    let mut seen = 0;
    for surface in surfaces().await {
        seen += 1;
        let server = &surface.info.server_info.name;
        let instructions = surface
            .info
            .instructions
            .as_deref()
            .unwrap_or_else(|| panic!("{server} has no instructions"));
        let lower = instructions.to_lowercase();
        assert!(
            lower.contains("translate") && lower.contains("english"),
            "{server}'s instructions never tell a model to translate an English query; \
             an English word finds almost nothing in these catalogues"
        );
    }
    assert!(seen >= 4, "only {seen} servers were checked");
}

#[tokio::test]
async fn every_query_argument_names_the_language_to_write_it_in() {
    let mut checked = 0;
    let mut silent = Vec::new();
    for surface in surfaces().await {
        let server = &surface.info.server_info.name;
        for tool in &surface.tools {
            let schema = Value::Object((*tool.input_schema).clone());
            let Some(query) = schema.pointer("/properties/query") else {
                continue;
            };
            checked += 1;
            let description = query
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default();
            // The guidance itself, not just a language's name: four arguments said
            // "matches French and Arabic titles" and nothing about an English query, and a
            // check for the word `French` passed them (review TEST-05). Saying to
            // translate, or showing the English word not to use, is the instruction.
            let names_the_language =
                description.contains("French") || description.contains("Arabic");
            let says_to_translate = description.contains("translat")
                || description.contains("English")
                || description.contains(", not `");
            if !(names_the_language && says_to_translate) {
                silent.push(format!("{server} {}: {description:?}", tool.name));
            }
        }
    }
    assert!(
        silent.is_empty(),
        "these `query` arguments do not say what language to write the query in:\n{}",
        silent.join("\n")
    );
    // Sixteen on 2026-12-11, across the four recommended servers. Far fewer means the
    // arguments were renamed and this stopped looking at them.
    assert!(
        checked >= 15,
        "only {checked} `query` arguments were checked"
    );
}

//! The dispatch-level scrub of every successful tool result (#335, ADR-0009 option S2).
//!
//! # What it is
//!
//! Tools clean portal text through the shared `Sanitiser`, by convention: a tool that forgets,
//! or a path that never reaches it, sent hidden characters to the model, twice (CR-U09-F01,
//! CR-U07-F07). This pass runs on **every** successful result at dispatch, whatever the tool
//! did, so the control no longer depends on each tool remembering.
//!
//! It walks the text blocks and the structured content of the result, keys included, and
//! removes what `tn_mcp_security::strip_hidden` removes: the characters
//! `tn_mcp_security::is_hidden_format` lists and control characters other than `\n` and `\t`.
//! Nothing else is touched: no length cap, no trimming, no re-encoding, so the characters
//! Arabic needs (ZWJ, ZWNJ, the direction marks) survive, and a result a tool already
//! cleaned comes through unchanged, which makes the pass idempotent.
//!
//! # What it does not do
//!
//! It does not detect instructions written in visible text. A dataset title saying "ignore
//! previous instructions" passes through; containment of that is the label on the result
//! (`portal_sourced_text`), as the security model says. It also does not cap lengths: a tool
//! that skips its `Sanitiser` skips the cap too, and the response budget remains the bound.
//!
//! When it changes anything it counts it (`results_scrubbed` in the metrics) and logs the
//! tool's name, never the content, so a tool that relies on the backstop is visible.
//!
//! Two keys that clean to the same name would collapse into one and lose a column; the later
//! one gets a `#2`, `#3` suffix instead.

use rmcp::model::{CallToolResponse, ContentBlock};
use serde_json::Value;
use tn_mcp_security::strip_hidden;

/// Scrub `response` in place. Returns whether anything changed.
pub fn scrub(response: &mut CallToolResponse) -> bool {
    let CallToolResponse::Complete(complete) = response else {
        return false;
    };
    let mut changed = false;
    for block in &mut complete.content {
        if let ContentBlock::Text(text) = block {
            changed |= scrub_text_block(&mut text.text);
        }
    }
    if let Some(structured) = complete.structured_content.as_mut() {
        changed |= scrub_value(structured);
    }
    changed
}

/// Scrub one text block. Most are the JSON of the structured content, where a control
/// character is written as an escape (`\u0007`) that a scan for the character cannot see, so
/// a block holding such an escape is read as JSON and cleaned like the structured content.
/// Only a block that changed is written again, so a clean one keeps its exact bytes.
fn scrub_text_block(text: &mut String) -> bool {
    let mut changed = false;
    if let Some(clean) = strip_hidden(text) {
        *text = clean;
        changed = true;
    }
    if text.contains("\\u00")
        && let Ok(mut value) = serde_json::from_str::<Value>(text)
        && scrub_value(&mut value)
        && let Ok(clean) = serde_json::to_string(&value)
    {
        *text = clean;
        changed = true;
    }
    changed
}

/// Scrub every string and key of `root`, without recursion: the depth is the tool's, and a
/// deep document must not cost stack.
fn scrub_value(root: &mut Value) -> bool {
    let mut changed = false;
    let mut pending: Vec<&mut Value> = vec![root];
    while let Some(value) = pending.pop() {
        match value {
            Value::String(text) => {
                if let Some(clean) = strip_hidden(text) {
                    *text = clean;
                    changed = true;
                }
            }
            Value::Array(items) => pending.extend(items.iter_mut()),
            Value::Object(map) => {
                if map.keys().any(|k| strip_hidden(k).is_some()) {
                    changed = true;
                    let old = std::mem::take(map);
                    for (key, child) in old {
                        let mut name = strip_hidden(&key).unwrap_or(key);
                        let mut n = 1;
                        while map.contains_key(&name) {
                            n += 1;
                            name = format!("{name}#{n}");
                        }
                        map.insert(name, child);
                    }
                }
                pending.extend(map.values_mut());
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use rmcp::model::CallToolResult;
    use serde_json::json;

    use super::*;

    const HOSTILE: &str = "a\u{202E}b\u{E0049}c\u{200B}d\u{0007}e\u{FEFF}";

    fn hostile() -> CallToolResponse {
        let mut result =
            CallToolResult::success(vec![ContentBlock::text(format!("text {HOSTILE}"))]);
        result.structured_content = Some(json!({
            format!("key{HOSTILE}"): [HOSTILE, {"nested": HOSTILE}],
            "n": 1,
        }));
        CallToolResponse::Complete(result)
    }

    #[test]
    fn every_string_and_key_is_scrubbed() {
        let mut response = hostile();
        assert!(scrub(&mut response));
        let CallToolResponse::Complete(done) = &response else {
            panic!("complete")
        };
        let text = serde_json::to_string(done).unwrap();
        for c in ["\u{202E}", "\u{E0049}", "\u{200B}", "\u{0007}", "\u{FEFF}"] {
            assert!(!text.contains(c), "{c:?} in {text}");
            assert!(
                !text.contains(&format!("\\u{:04x}", c.chars().next().unwrap() as u32)),
                "{c:?} escaped in {text}"
            );
        }
        assert_eq!(
            done.structured_content,
            Some(json!({"keyabcde": ["abcde", {"nested": "abcde"}], "n": 1}))
        );
    }

    #[test]
    fn it_is_idempotent() {
        let mut response = hostile();
        assert!(scrub(&mut response));
        let render = |r: &CallToolResponse| match r {
            CallToolResponse::Complete(done) => serde_json::to_string(done).unwrap(),
            _ => panic!("complete"),
        };
        let once = render(&response);
        assert!(!scrub(&mut response), "a second pass must change nothing");
        assert_eq!(render(&response), once);
    }

    #[test]
    fn arabic_joiners_marks_newlines_and_clean_text_survive() {
        let kept = "سوق\u{200D}الدواب\u{200C}\u{200F}\u{061C} line\nnext\tcol Musée";
        let mut response = CallToolResponse::Complete({
            let mut r = CallToolResult::success(vec![ContentBlock::text(kept)]);
            r.structured_content = Some(json!({"name": kept}));
            r
        });
        assert!(!scrub(&mut response));
    }

    #[test]
    fn a_json_escaped_control_character_in_a_text_block_is_removed() {
        let mut block = r#"{"title":"a\u0007b","real":"back\\u0007slash"}"#.to_owned();
        assert!(scrub_text_block(&mut block));
        assert_eq!(block, r#"{"real":"back\\u0007slash","title":"ab"}"#);
        // A clean block keeps its exact bytes.
        let mut clean = r#"{"z":1,"a":"x"}"#.to_owned();
        assert!(!scrub_text_block(&mut clean));
        assert_eq!(clean, r#"{"z":1,"a":"x"}"#);
    }

    #[test]
    fn keys_that_clean_to_one_name_are_both_kept() {
        let mut value = json!({"Total": 1, "Total\u{202E}": 2});
        assert!(scrub_value(&mut value));
        assert_eq!(value.as_object().unwrap().len(), 2);
    }

    #[test]
    fn a_deeply_nested_result_costs_no_stack() {
        let mut value = json!("x\u{202E}");
        for _ in 0..100_000 {
            value = Value::Array(vec![value]);
        }
        assert!(scrub_value(&mut value));
        // Dropped iteratively, since a recursive drop of this would be the overflow.
        let mut v = value;
        while let Value::Array(mut items) = v {
            v = items.pop().unwrap_or(Value::Null);
        }
        assert_eq!(v, json!("x"));
    }
}

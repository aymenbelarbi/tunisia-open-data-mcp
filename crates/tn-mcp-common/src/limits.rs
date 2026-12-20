//! Size limits on tool arguments (#213, ADR-0009).
//!
//! Every string, list and map a tool takes states its size in its input schema —
//! `maxLength`, `maxItems`, `maxProperties` — and [`check`] refuses a call that exceeds
//! one before the tool runs, so before any request leaves the server. Over stdio nothing
//! else caps an argument, and over HTTP only the 4 MiB body limit does; without these a
//! model could send a megabyte into a portal query string and a log line.
//!
//! The numbers follow ADR-0009 (starting at 256 characters, 16 entries). Every argument
//! the conformance suite, the recorded answers and the fixtures send is far inside them;
//! an over-long one is refused with the limit named. A schema declares a limit once,
//! here, and every tool's refusal is derived from its own schema.

use serde_json::Value;

/// The most characters any text argument takes: a query, a column name, a filter value,
/// an identifier. Counted in characters, not bytes, so Arabic is not penalised.
pub const MAX_TEXT_CHARS: usize = 256;

/// The most entries a list or a map takes, unless its schema says fewer (`tags` ten,
/// `indicators` twenty — each stated where it is declared).
pub const MAX_ENTRIES: usize = 16;

/// A schema transform for a text argument: at most [`MAX_TEXT_CHARS`] characters.
///
/// For `#[schemars(transform = tn_mcp_common::limits::text)]` on a `String` or
/// `Option<String>`.
pub fn text(schema: &mut schemars::Schema) {
    schema.insert("maxLength".to_owned(), MAX_TEXT_CHARS.into());
}

/// A schema transform for a list of text: at most [`MAX_ENTRIES`] entries (unless the
/// field already declares fewer or more), each at most [`MAX_TEXT_CHARS`] characters.
pub fn list(schema: &mut schemars::Schema) {
    if !schema
        .as_object()
        .is_some_and(|o| o.contains_key("maxItems"))
    {
        schema.insert("maxItems".to_owned(), MAX_ENTRIES.into());
    }
    if let Some(Value::Object(items)) = schema.get_mut("items") {
        items.insert("maxLength".to_owned(), MAX_TEXT_CHARS.into());
    }
}

/// A schema transform for a map of column to value (`filters`): at most
/// [`MAX_ENTRIES`] entries, values of scalar type, text values at most
/// [`MAX_TEXT_CHARS`] characters. Key length is bounded to the same figure by [`check`].
pub fn scalar_map(schema: &mut schemars::Schema) {
    schema.insert("maxProperties".to_owned(), MAX_ENTRIES.into());
    schema.insert(
        "additionalProperties".to_owned(),
        serde_json::json!({
            "type": ["string", "number", "boolean"],
            "maxLength": MAX_TEXT_CHARS,
        }),
    );
}

fn limit(schema: &Value, keyword: &str) -> Option<usize> {
    schema
        .get(keyword)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
}

fn too_long(name: &str, what: &str, got: usize, max: usize, unit: &str) -> crate::ToolFailure {
    crate::ToolFailure::invalid_arguments(format!(
        "`{name}`{what} is {got} {unit}; at most {max} are accepted. Nothing was run."
    ))
}

/// Refuse an argument that exceeds a size its schema declares, or `Ok` when none does.
///
/// Strings are counted in characters. A list is checked for its length and each text
/// entry; a map for its entry count, each key, and each text value.
///
/// # Errors
///
/// [`crate::ToolFailure::invalid_arguments`] naming the argument and its limit.
pub fn check(
    properties: &serde_json::Map<String, Value>,
    arguments: &serde_json::Map<String, Value>,
) -> Result<(), crate::ToolFailure> {
    for (name, value) in arguments {
        let Some(schema) = properties.get(name) else {
            continue;
        };
        match value {
            Value::String(text) => text_within(name, "", schema, text)?,
            Value::Array(items) => {
                if let Some(max) = limit(schema, "maxItems")
                    && items.len() > max
                {
                    return Err(too_long(name, "", items.len(), max, "entries"));
                }
                if let Some(item_schema) = schema.get("items") {
                    for item in items {
                        if let Value::String(text) = item {
                            text_within(name, " entry", item_schema, text)?;
                        }
                    }
                }
            }
            Value::Object(entries) => {
                if let Some(max) = limit(schema, "maxProperties")
                    && entries.len() > max
                {
                    return Err(too_long(name, "", entries.len(), max, "entries"));
                }
                if let Some(value_schema) = schema.get("additionalProperties") {
                    let key_max = limit(value_schema, "maxLength");
                    for (key, entry) in entries {
                        if let Some(max) = key_max {
                            let got = key.chars().count();
                            if got > max {
                                return Err(too_long(name, " column name", got, max, "characters"));
                            }
                        }
                        if let Value::String(text) = entry {
                            text_within(name, " value", value_schema, text)?;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn text_within(
    name: &str,
    what: &str,
    schema: &Value,
    text: &str,
) -> Result<(), crate::ToolFailure> {
    if let Some(max) = limit(schema, "maxLength") {
        // Bytes bound the characters from above: only count when it could matter.
        if text.len() > max {
            let got = text.chars().count();
            if got > max {
                return Err(too_long(name, what, got, max, "characters"));
            }
        }
    }
    Ok(())
}

//! Advertising a tool surface a client other than one can actually read.
//!
//! # What was being advertised
//!
//! `schemars` renders a Rust enum argument as a named definition, a pointer to
//! it, and a union. One optional `PortalId` argument produces this:
//!
//! ```json
//! "$defs": {
//!   "PortalId": { "oneOf": [ {"const": "data-gov-tn", "type": "string"}, … ] }
//! },
//! "properties": {
//!   "portal": { "anyOf": [ {"$ref": "#/$defs/PortalId"}, {"type": "null"} ] }
//! }
//! ```
//!
//! Measured across `tn-opendata-mcp`'s tool surface before this existed: **8
//! `$defs`, 8 `$ref`, 8 `anyOf`, 8 `oneOf` and 32 `const`** — every one of them
//! that same argument, on the eight tools that take it.
//!
//! What it *means* is "one of four strings, or absent". What it *is* is four
//! JSON Schema features, three of which a client has to implement before it can
//! discover that. Clients that translate an MCP schema into their own
//! function-calling format commonly do not resolve `$ref`, and several reject
//! `oneOf` outright — so on those clients the argument is either dropped or the
//! whole tool is.
//!
//! # What is advertised now
//!
//! ```json
//! "portal": {
//!   "type": ["string", "null"],
//!   "enum": ["data-gov-tn", "agridata", "transport", "openculture", null],
//!   "description": "…\n\nValues: `data-gov-tn` — The national catalog…"
//! }
//! ```
//!
//! Same information, in the subset of JSON Schema every client implements. The
//! per-variant documentation is not dropped: it is folded into the property's
//! own description, because that is the text a model actually reads when
//! choosing an argument, and it was previously buried in a definition most
//! clients never resolve.
//!
//! # Why a pass over the surface rather than an attribute on the field
//!
//! `schemars` offers `#[schemars(inline)]`, which would remove the `$ref`. Two
//! reasons not to use it. It leaves the `oneOf`, which is the half more clients
//! reject. And it is per-field: the next argument of an enum type reintroduces
//! everything unless someone remembers, which is the shape of defect this
//! repository has now fixed several times. One pass over what a server
//! advertises cannot be forgotten on a field that does not exist yet, and
//! `client_portability.rs` fails the build if the pass stops being applied.

use std::sync::Arc;

use rmcp::model::Tool;
use serde_json::{Map, Value};

/// Rewrite a tool's schemas into the JSON Schema subset every client reads.
///
/// The flattening is lossless: every constraint survives, and documentation that was
/// reachable only by resolving a `$ref` is moved somewhere a client will show it. It is
/// applied to `input_schema` and `output_schema` alike, because a client that chokes on
/// `$ref` chokes on it in either position.
///
/// After it, each is shaped for what it is. An input schema is closed and stripped of
/// what no client can use (`tidy_input`). An output schema keeps its shape and loses
/// its prose and its Rust number formats, and the caveat union becomes its list of tags (`shape_only`) — which is
/// not lossless, on purpose: what was dropped is documentation, said to the model in
/// every answer's `warnings` and to people in the README.
#[must_use]
pub fn portable(mut tool: Tool) -> Tool {
    let mut input = flatten(&tool.input_schema);
    tidy_input(&mut input);
    tool.input_schema = Arc::new(input);
    tool.output_schema = tool.output_schema.map(|schema| {
        let mut output = flatten(&schema);
        shape_only(&mut output);
        Arc::new(output)
    });
    tool
}

/// An output schema as the shape of the answer, without the prose or the Rust number
/// formats (TOOL-14, #477).
///
/// # What it cost
///
/// `schemars` copies every doc comment on an output type into its schema, and the
/// family's output types are documented for the people who maintain them: which crate a
/// caveat comes from, what to pass a URL through, what a field used to be called. Every
/// enveloped tool inlined the same envelope, provenance and six-variant caveat union, so
/// that text was repeated eighteen times on the bundled server. Measured before this:
/// `tn-opendata-mcp`'s `tools/list` was 136 KB, 106 KB of it output schemas, with 72
/// Rust paths (`tn_mcp_security::redact_url`, `tn_cache::Freshness::Stale`) in what a
/// client was sent.
///
/// # Why the prose can go and the shape cannot
///
/// An output schema tells a client what structure to expect, and a client validates
/// against the structure. What the fields mean reaches the model elsewhere, in the words
/// it actually reads: the tool's description, the server's instructions, and the answer
/// itself, whose `warnings` say every caveat as a sentence. So every `description` and
/// `title` keyword in an output schema is dropped — a *property* named `title` or
/// `description` is kept, since it is a field of the answer — and the caveat union, the
/// largest repeated block, becomes the list of tags it can carry. The tags are the
/// vocabulary; each caveat's extra fields are documented in the README.
///
/// A `format` outside [`STANDARD_FORMATS`] (`uint`, `uint32`, `uint64`, `double`, `int64`)
/// goes as well, because a client's validator logs a warning for each one it finds.
///
/// So does every `default`. `schemars` writes the value serde would fill in on *reading* the
/// type, and a client reads an answer, where an absent field is absent: the annotation told it
/// nothing, and cost 5 to 8 per cent of every tool list (#698).
fn shape_only(root: &mut Map<String, Value>) {
    collapse_caveat_union(root);
    drop_prose(root);
    drop_defaults(root, false);
    drop_rust_formats(root, false);
}

/// `caveats.items`' seven-variant union to `{"caveat": one of the seven tags}`.
///
/// Validation stays true: each variant is an object with a `caveat` tag, and the
/// collapsed schema admits every one of them. It admits more — any extra field — which
/// an output schema may: it describes what is sent, not what is refused.
fn collapse_caveat_union(root: &mut Map<String, Value>) {
    let Some(Value::Object(items)) = root
        .get_mut("properties")
        .and_then(|properties| properties.get_mut("caveats"))
        .and_then(|caveats| caveats.get_mut("items"))
    else {
        return;
    };
    let Some(Value::Array(variants)) = items.get("oneOf") else {
        return;
    };
    let mut tags = Vec::new();
    for variant in variants {
        let tag = variant.pointer("/properties/caveat");
        match tag
            .and_then(|tag| tag.get("const"))
            .or_else(|| tag.and_then(|tag| tag.pointer("/enum/0")))
        {
            Some(value) => tags.push(value.clone()),
            // Not the shape this expects. Left whole for the union guard to name.
            None => return,
        }
    }
    *items = serde_json::json!({
        "type": "object",
        "properties": {"caveat": {"type": "string", "enum": tags}},
        "required": ["caveat"]
    })
    .as_object()
    .cloned()
    .unwrap_or_default();
}

/// Every `description` and `title` *keyword* — a string — removed, recursively.
fn drop_prose(object: &mut Map<String, Value>) {
    object.retain(|key, value| !((key == "description" || key == "title") && value.is_string()));
    for value in object.values_mut() {
        match value {
            Value::Object(inner) => drop_prose(inner),
            Value::Array(items) => {
                for item in items {
                    if let Value::Object(inner) = item {
                        drop_prose(inner);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every `default` *keyword* removed, recursively. `names` says that the keys of `object` are
/// field names and not keywords, as they are under `properties`: a field called `default` stays.
fn drop_defaults(object: &mut Map<String, Value>, names: bool) {
    if !names {
        object.remove("default");
    }
    for (key, value) in object.iter_mut() {
        match value {
            Value::Object(inner) => drop_defaults(inner, !names && key == "properties"),
            Value::Array(items) => {
                for item in items {
                    if let Value::Object(inner) = item {
                        drop_defaults(inner, false);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The formats JSON Schema defines that a schema here can carry, input or output.
///
/// `schemars` writes `uint32` and `double`, which are Rust's names, not JSON Schema's:
/// a validator ignores them at best, and a strict function-calling translator may
/// refuse the argument. `schemars` writes the lower half of an integer format's range as
/// `minimum` and not the upper; [`format_ceiling`] supplies it when the format goes, so
/// an `offset` still says it ends at `u32::MAX`.
const STANDARD_FORMATS: &[&str] = &["date", "date-time", "uri", "email"];

/// The largest value a Rust integer format holds, for the formats `schemars` writes.
fn format_ceiling(format: &str) -> Option<Value> {
    Some(match format {
        "uint8" => Value::from(u8::MAX),
        "uint16" => Value::from(u16::MAX),
        "uint32" => Value::from(u32::MAX),
        "uint64" | "uint" => Value::from(u64::MAX),
        "int8" => Value::from(i8::MAX),
        "int16" => Value::from(i16::MAX),
        "int32" => Value::from(i32::MAX),
        "int64" | "int" => Value::from(i64::MAX),
        _ => return None,
    })
}

/// What an input schema says beyond its shape, made true and portable (MCP-23, TOOL-08).
///
/// - **No argument the tool does not declare.** The root gets
///   `additionalProperties: false`, which `dispatch` enforces: a misspelt or invented
///   argument — `organisation`, `lang`, `page` — used to be dropped without a word,
///   and the call answered as if it had not been sent.
/// - **No `"default": null`.** `schemars` writes it on every optional argument, which
///   tells a client nothing it did not know from `"type": [..., "null"]` and costs
///   seventy-one keys across the family. A real default is kept.
/// - **No non-standard `format`**: see [`STANDARD_FORMATS`].
///
/// Input only. An output schema describes what this server sends; it goes through
/// [`shape_only`] instead, which drops the same formats and adds no `maximum`.
fn tidy_input(root: &mut Map<String, Value>) {
    root.entry("additionalProperties".to_owned())
        .or_insert(Value::Bool(false));
    tidy_node(root);
}

fn tidy_node(object: &mut Map<String, Value>) {
    if object.get("default").is_some_and(Value::is_null) {
        object.remove("default");
    }
    remove_rust_format(object, true);
    for value in object.values_mut() {
        match value {
            Value::Object(inner) => tidy_node(inner),
            Value::Array(items) => {
                for item in items {
                    if let Value::Object(inner) = item {
                        tidy_node(inner);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Remove a `format` outside [`STANDARD_FORMATS`] from one schema node.
///
/// With `add_ceiling`, an integer format's upper bound becomes a `maximum` (inputs: a
/// client validates its arguments against it). An output schema describes what the server
/// sends and adds no bound: `u64::MAX` is not exact as a JSON number in most clients, and
/// a validator that rounds it would reject a value the server can send.
fn remove_rust_format(object: &mut Map<String, Value>, add_ceiling: bool) {
    if let Some(format) = object
        .get("format")
        .and_then(Value::as_str)
        .map(str::to_owned)
        && !STANDARD_FORMATS.contains(&format.as_str())
    {
        object.remove("format");
        if add_ceiling && let Some(ceiling) = format_ceiling(&format) {
            object.entry("maximum".to_owned()).or_insert(ceiling);
        }
    }
}

/// [`remove_rust_format`] on every node, recursively (output schemas).
fn drop_rust_formats(object: &mut Map<String, Value>, add_ceiling: bool) {
    remove_rust_format(object, add_ceiling);
    for value in object.values_mut() {
        match value {
            Value::Object(inner) => drop_rust_formats(inner, add_ceiling),
            Value::Array(items) => {
                for item in items {
                    if let Value::Object(inner) = item {
                        drop_rust_formats(inner, add_ceiling);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Inline the definitions, then simplify what inlining exposed.
fn flatten(schema: &Map<String, Value>) -> Map<String, Value> {
    // `$defs` is the lookup table for the whole document, so it is read before
    // the walk and dropped after it. A `$ref` pointing anywhere else — an
    // external document, a nested definition block — is left alone rather than
    // guessed at, and `client_portability.rs` then fails on it, which is the
    // right outcome: a `$ref` this cannot resolve is one a client cannot either.
    let defs = schema.get("$defs").and_then(Value::as_object).cloned();

    let mut out = Map::new();
    for (key, value) in schema {
        if key == "$defs" {
            continue;
        }
        out.insert(key.clone(), simplify(value, defs.as_ref(), &mut Vec::new()));
    }
    out
}

/// One node: resolve, recurse, then collapse the unions.
///
/// `open` holds the definitions being expanded on the way down to this node. A
/// definition that refers to itself, directly or through another, would
/// otherwise be expanded without end and overflow the stack when the server
/// builds its tool list (#334). Such a `$ref` is left in place instead: the
/// definition is expanded once, and `client_portability.rs` then fails on the
/// `$ref` that remains, by name, which is the right place to learn of it.
fn simplify<'a>(
    value: &Value,
    defs: Option<&'a Map<String, Value>>,
    open: &mut Vec<&'a str>,
) -> Value {
    match value {
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| simplify(v, defs, open)).collect())
        }
        Value::Object(object) => {
            let resolved = resolve_ref(object, defs).filter(|(name, _)| !open.contains(name));
            let source: &Map<String, Value> = resolved.map_or(object, |(_, definition)| definition);

            let mut out = Map::new();
            if let Some((name, _)) = resolved {
                open.push(name);
            }
            for (key, inner) in source {
                out.insert(key.clone(), simplify(inner, defs, open));
            }
            // A `$ref` beside a description — the shape `anyOf` produces — keeps
            // the description that was written at the use site.
            if resolved.is_some() {
                open.pop();
                for (key, inner) in object {
                    if key != "$ref" {
                        out.insert(key.clone(), simplify(inner, defs, open));
                    }
                }
            }

            collapse_nullable(&mut out);
            collapse_const_union(&mut out);
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// `{"$ref": "#/$defs/Name"}` to the name and the definition it names.
fn resolve_ref<'a>(
    object: &Map<String, Value>,
    defs: Option<&'a Map<String, Value>>,
) -> Option<(&'a str, &'a Map<String, Value>)> {
    let pointer = object.get("$ref")?.as_str()?;
    let name = pointer.strip_prefix("#/$defs/")?;
    let (name, definition) = defs?.get_key_value(name)?;
    Some((name.as_str(), definition.as_object()?))
}

/// Append to a schema's description without losing what is already there.
///
/// Two sentences about one argument, from two places: the property says what it
/// is for, the type says what its values mean. Both reach the model.
fn append_description(object: &mut Map<String, Value>, extra: &str) {
    let extra = extra.trim();
    if extra.is_empty() {
        return;
    }
    let existing = object
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim_end()
        .to_owned();
    let merged = if existing.is_empty() {
        extra.to_owned()
    } else if existing.contains(extra) {
        existing
    } else {
        format!("{existing}\n\n{extra}")
    };
    object.insert("description".to_owned(), Value::String(merged));
}

/// `anyOf: [X, {"type": "null"}]` to `X`, made nullable.
///
/// This is how `schemars` renders `Option<T>` for a `T` that is not a primitive
/// — and the primitive case already renders as `"type": ["string", "null"]`, so
/// collapsing here makes one schema consistent with itself rather than
/// inventing a convention.
fn collapse_nullable(object: &mut Map<String, Value>) {
    let Some(branches) = object.get("anyOf").and_then(Value::as_array) else {
        return;
    };
    let [first, second] = branches.as_slice() else {
        return;
    };
    let is_null = |v: &Value| v.get("type").and_then(Value::as_str) == Some("null");
    let subject = match (is_null(first), is_null(second)) {
        (false, true) => first.clone(),
        (true, false) => second.clone(),
        // Two nulls, or two real branches. Neither is the `Option<T>` shape, so
        // it is left for the guard to refuse rather than collapsed into
        // something that admits more than the tool accepts.
        _ => return,
    };

    let Some(subject) = subject.as_object() else {
        return;
    };
    object.remove("anyOf");
    for (key, value) in subject {
        // `description` is the one key that must not simply lose: the property
        // says what the argument is for and the branch says what its values
        // mean, and by the time this runs the branch's description already
        // carries the folded variant list. Keeping only the use site's — which
        // is what a plain `or_insert` does — silently drops every variant's
        // documentation, which is the whole thing this module exists to save.
        if key == "description" {
            append_description(object, value.as_str().unwrap_or_default());
            continue;
        }
        object.entry(key.clone()).or_insert_with(|| value.clone());
    }
    mark_nullable(object);
}

/// Add `null` to a schema's `type`, however that type is currently spelled.
fn mark_nullable(object: &mut Map<String, Value>) {
    match object.get("type") {
        Some(Value::String(single)) => {
            let single = single.clone();
            object.insert(
                "type".to_owned(),
                Value::Array(vec![
                    Value::String(single),
                    Value::String("null".to_owned()),
                ]),
            );
        }
        Some(Value::Array(types)) => {
            if !types.iter().any(|t| t.as_str() == Some("null")) {
                let mut types = types.clone();
                types.push(Value::String("null".to_owned()));
                object.insert("type".to_owned(), Value::Array(types));
            }
        }
        // No `type` to widen. Leaving it absent is correct: a schema with no
        // type already admits null.
        _ => {}
    }
    if let Some(Value::Array(values)) = object.get_mut("enum")
        && !values.iter().any(Value::is_null)
    {
        values.push(Value::Null);
    }
}

/// `oneOf: [{"const": "a"}, {"const": "b"}]` to `{"enum": ["a", "b"]}`.
///
/// Each branch's `description` is the documentation for one variant, and it is
/// the reason this is a fold rather than a delete: dropping the union would
/// silently drop the sentence explaining what `agridata` is.
fn collapse_const_union(object: &mut Map<String, Value>) {
    for keyword in ["oneOf", "anyOf"] {
        let Some(branches) = object.get(keyword).and_then(Value::as_array) else {
            continue;
        };
        if branches.is_empty() {
            continue;
        }

        let mut values = Vec::with_capacity(branches.len());
        let mut notes = Vec::new();
        let mut types = Vec::new();
        for branch in branches {
            let Some(branch) = branch.as_object() else {
                return;
            };
            // Every branch must be a bare constant. Anything else is a real
            // union and is left for `client_portability.rs` to refuse loudly,
            // rather than being flattened into something that admits more than
            // the tool accepts.
            let Some(constant) = branch.get("const") else {
                return;
            };
            if let Some(kind) = branch.get("type").and_then(Value::as_str)
                && !types.contains(&kind.to_owned())
            {
                types.push(kind.to_owned());
            }
            if let (Some(Value::String(name)), Some(Value::String(note))) =
                (branch.get("const"), branch.get("description"))
            {
                notes.push(format!("`{name}` — {}", note.trim_end_matches('.')));
            }
            values.push(constant.clone());
        }

        object.remove(keyword);
        object.insert("enum".to_owned(), Value::Array(values));
        if types.len() == 1 {
            object.insert("type".to_owned(), Value::String(types.remove(0)));
        }
        if !notes.is_empty() {
            append_description(object, &format!("Values: {}.", notes.join("; ")));
        }
    }
}

#[cfg(test)]
mod tests {
    // Indexing a `serde_json::Value` by key is how these read; a missing key
    // panicking is the assertion. Same allow as `rows.rs`'s test module.
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;
    use serde_json::json;

    fn flat(schema: Value) -> Value {
        Value::Object(flatten(schema.as_object().expect("an object")))
    }

    /// The exact shape eight of this family's tools advertised.
    #[test]
    fn the_portal_argument_becomes_a_plain_nullable_enum() {
        let before = json!({
            "type": "object",
            "$defs": {
                "PortalId": {
                    "description": "A portal in the CKAN family.",
                    "oneOf": [
                        {"const": "data-gov-tn", "type": "string",
                         "description": "The national catalog."},
                        {"const": "agridata", "type": "string",
                         "description": "Agriculture."}
                    ]
                }
            },
            "properties": {
                "portal": {
                    "anyOf": [{"$ref": "#/$defs/PortalId"}, {"type": "null"}],
                    "default": null,
                    "description": "Which portal to ask."
                }
            }
        });

        let after = flat(before);
        let portal = &after["properties"]["portal"];

        assert!(
            after.get("$defs").is_none(),
            "the definitions block is gone"
        );
        assert_eq!(portal["type"], json!(["string", "null"]));
        assert_eq!(
            portal["enum"],
            json!(["data-gov-tn", "agridata", null]),
            "the values, plus null because the argument is optional"
        );
        assert!(portal.get("anyOf").is_none());
        assert!(portal.get("oneOf").is_none());
        assert!(portal.get("$ref").is_none());

        let description = portal["description"].as_str().expect("a description");
        assert!(
            description.starts_with("Which portal to ask."),
            "the sentence written at the use site comes first: {description}"
        );
        assert!(
            description.contains("`agridata` — Agriculture"),
            "the per-variant documentation survives somewhere a client shows it: {description}"
        );
        assert_eq!(portal["default"], Value::Null, "the default is untouched");
    }

    /// Nothing is invented for a schema that was already portable.
    #[test]
    fn a_schema_with_nothing_to_flatten_is_returned_unchanged() {
        let before = json!({
            "type": "object",
            "properties": {
                "query": {"type": ["string", "null"], "description": "Free text."},
                "limit": {"type": ["integer", "null"], "format": "uint32", "minimum": 0}
            },
            "required": []
        });
        assert_eq!(flat(before.clone()), before);
    }

    /// A union that is not a set of constants is left alone, not flattened.
    ///
    /// Collapsing it would produce a schema admitting more than the tool
    /// accepts, which is worse than the `oneOf` — a client would send something
    /// the server then rejects. `client_portability.rs` fails on what is left,
    /// which is the outcome that gets it looked at.
    #[test]
    fn a_real_union_is_preserved_rather_than_guessed_at() {
        let before = json!({
            "type": "object",
            "properties": {
                "value": {"oneOf": [{"type": "string"}, {"type": "integer"}]}
            }
        });
        let after = flat(before);
        assert!(
            after["properties"]["value"].get("oneOf").is_some(),
            "a genuine union must survive so the guard can refuse it"
        );
    }

    /// #334: a definition that refers to itself is expanded once, and the `$ref`
    /// inside it stays for the guard to name. Before, this overflowed the stack.
    #[test]
    fn a_definition_that_refers_to_itself_is_expanded_once() {
        let before = json!({
            "type": "object",
            "$defs": {
                "Node": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string"},
                        "child": {"$ref": "#/$defs/Node"}
                    }
                },
                "A": {"type": "object", "properties": {"b": {"$ref": "#/$defs/B"}}},
                "B": {"type": "object", "properties": {"a": {"$ref": "#/$defs/A"}}}
            },
            "properties": {
                "root": {"$ref": "#/$defs/Node"},
                "pair": {"$ref": "#/$defs/A"}
            }
        });
        let after = Value::Object(flatten(before.as_object().unwrap()));

        // Expanded once: the definition's own properties are there.
        let root = &after["properties"]["root"];
        assert_eq!(root["properties"]["name"]["type"], "string");
        assert!(root.get("$ref").is_none(), "{root}");
        // The repeat is kept, not followed.
        assert_eq!(root["properties"]["child"]["$ref"], "#/$defs/Node");

        // The same through two definitions that refer to each other.
        let pair = &after["properties"]["pair"];
        assert_eq!(pair["properties"]["b"]["type"], "object");
        assert_eq!(
            pair["properties"]["b"]["properties"]["a"]["$ref"],
            "#/$defs/A"
        );
    }

    /// A `$ref` this cannot resolve is left in place for the guard to catch.
    #[test]
    fn an_unresolvable_ref_is_not_silently_dropped() {
        let before = json!({
            "type": "object",
            "properties": {"thing": {"$ref": "https://example.invalid/schema.json"}}
        });
        let after = flat(before);
        assert!(
            after["properties"]["thing"].get("$ref").is_some(),
            "a reference this pass cannot follow is one a client cannot either; \
             dropping it would advertise an argument with no constraints at all"
        );
    }

    /// An input schema declares every argument and nothing a client cannot read.
    #[test]
    fn an_input_schema_is_closed_and_free_of_rust_formats_and_null_defaults() {
        let schema = json!({
            "type": "object",
            "properties": {
                "limit": {"type": ["integer", "null"], "format": "uint32", "minimum": 0,
                          "default": null},
                "near": {"type": ["number", "null"], "format": "double", "default": null},
                "since": {"type": "string", "format": "date"},
                "rows": {"type": "integer", "default": 50},
                "filters": {"type": "object", "additionalProperties": {"type": "string"}}
            }
        });
        let tool = portable(Tool::new(
            "t",
            "d",
            Arc::new(schema.as_object().expect("an object").clone()),
        ));
        let input = Value::Object((*tool.input_schema).clone());
        assert_eq!(input["additionalProperties"], json!(false));
        assert!(input["properties"]["limit"].get("format").is_none());
        assert!(input["properties"]["limit"].get("default").is_none());
        assert_eq!(
            input["properties"]["limit"]["maximum"],
            json!(u32::MAX),
            "the ceiling the dropped `uint32` implied is kept"
        );
        assert_eq!(
            input["properties"]["limit"]["minimum"],
            json!(0),
            "the range stays"
        );
        assert!(input["properties"]["near"].get("format").is_none());
        assert_eq!(input["properties"]["since"]["format"], json!("date"));
        assert_eq!(
            input["properties"]["rows"]["default"],
            json!(50),
            "a real default stays"
        );
        assert_eq!(
            input["properties"]["filters"]["additionalProperties"],
            json!({"type": "string"}),
            "only the root is closed; a map argument keeps its value schema"
        );
    }

    /// An output schema keeps its shape and loses its prose.
    #[test]
    fn an_output_schema_is_a_shape_without_prose() {
        let schema = json!({
            "type": "object",
            "description": "For maintainers: see `tn_cache::Freshness`.",
            "properties": {
                "n": {"type": "integer", "format": "uint32", "description": "A count."},
                "title": {"type": "string", "description": "The document's title."},
                "default": {"type": "string", "default": "x"},
                "list": {"type": "array", "default": [], "items": {"type": "object",
                         "properties": {"default": {"type": "integer", "default": 1}}}},
                "caveats": {"type": "array", "items": {"oneOf": [
                    {"type": "object", "description": "Served from cache.",
                     "properties": {"caveat": {"type": "string", "const": "stale"},
                                    "age_seconds": {"type": "integer"}},
                     "required": ["caveat", "age_seconds"]},
                    {"type": "object",
                     "properties": {"caveat": {"type": "string", "const": "truncated"}},
                     "required": ["caveat"]}
                ]}}
            },
            "required": ["n", "title"]
        });
        let object = schema.as_object().expect("an object").clone();
        let mut tool = Tool::new("t", "d", Arc::new(object.clone()));
        tool.output_schema = Some(Arc::new(object));
        let output = Value::Object((*portable(tool).output_schema.expect("kept")).clone());
        assert!(output.get("description").is_none(), "{output}");
        assert!(output["properties"]["n"].get("description").is_none());
        assert!(
            output["properties"]["n"].get("format").is_none(),
            "a Rust number format is not a JSON Schema format"
        );
        assert!(
            output["properties"]["n"].get("maximum").is_none(),
            "an output schema adds no bound"
        );
        assert!(
            output["properties"].get("title").is_some(),
            "a field named `title` is a field, not prose"
        );
        assert_eq!(
            output["properties"]["default"],
            json!({"type": "string"}),
            "a field named `default` stays, and the value serde would read for it goes"
        );
        assert_eq!(
            output["properties"]["list"],
            json!({"type": "array", "items": {"type": "object",
                   "properties": {"default": {"type": "integer"}}}})
        );
        assert_eq!(
            output["properties"]["caveats"]["items"],
            json!({"type": "object",
                   "properties": {"caveat": {"type": "string", "enum": ["stale", "truncated"]}},
                   "required": ["caveat"]})
        );
        assert_eq!(output["required"], json!(["n", "title"]));
    }

    /// Applied to both schemas a tool carries.
    #[test]
    fn the_output_schema_is_flattened_too() {
        let schema = json!({
            "type": "object",
            "$defs": {"K": {"oneOf": [{"const": "a", "type": "string"}]}},
            "properties": {"k": {"$ref": "#/$defs/K"}}
        });
        let object = schema.as_object().expect("an object").clone();

        let mut tool = Tool::new("t", "d", Arc::new(object.clone()));
        tool.output_schema = Some(Arc::new(object));
        let tool = portable(tool);

        for (which, schema) in [
            ("input", &*tool.input_schema),
            (
                "output",
                &**tool.output_schema.as_ref().expect("an output schema"),
            ),
        ] {
            assert!(schema.get("$defs").is_none(), "{which} kept its $defs");
            let k = &schema["properties"]["k"];
            assert_eq!(k["enum"], json!(["a"]), "{which} kept its union");
            assert_eq!(k["type"], json!("string"), "{which} lost its type");
        }
    }
}

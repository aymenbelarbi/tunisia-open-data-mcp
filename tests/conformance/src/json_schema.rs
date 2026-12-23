//! The JSON Schema validator the output-schema tests share (#457, #532).
//!
//! The workspace has no JSON Schema crate and this does not add one: the validator covers the
//! keywords the servers' schemas use (`type`, `properties`, `required`,
//! `additionalProperties`, `items`, `enum`, `const`, `anyOf`, `oneOf`, `allOf`, `$ref` to
//! `$defs` or `definitions`, `minimum`, `maximum`). A keyword it does not know is reported,
//! so a schema cannot pass by using one it skips.
//!
//! It uses nothing but `serde_json`, so that a test inside a server's own crate can include
//! this file by path (`crates/tn-ckan-server/src/server/output_schema.rs` does).

use serde_json::Value;

/// Keywords that describe a value without constraining it, or that the validator checks.
const KNOWN: &[&str] = &[
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "anyOf",
    "oneOf",
    "allOf",
    "$ref",
    "$defs",
    "definitions",
    "$schema",
    "title",
    "description",
    "default",
    "examples",
    "format",
    "minimum",
    "maximum",
    "nullable",
    "readOnly",
    "deprecated",
];

fn type_matches(name: &str, value: &Value) -> bool {
    match name {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        _ => false,
    }
}

/// The errors of `value` against `schema`, each with the JSON pointer it is at, appended to
/// `errors`. `root` is the schema that `$ref` resolves in and `at` the pointer of `value`.
pub fn validate(schema: &Value, value: &Value, root: &Value, at: &str, errors: &mut Vec<String>) {
    let Some(schema) = schema.as_object() else {
        // `true` accepts everything; `false` nothing.
        if schema == &Value::Bool(false) {
            errors.push(format!("{at}: the schema is `false`"));
        }
        return;
    };
    for key in schema.keys() {
        if !KNOWN.contains(&key.as_str()) {
            errors.push(format!("{at}: the validator does not know `{key}`"));
        }
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix('#')
            .and_then(|pointer| root.pointer(pointer));
        match target {
            Some(target) => validate(target, value, root, at, errors),
            None => errors.push(format!("{at}: `$ref` {reference} does not resolve")),
        }
    }
    if let Some(kind) = schema.get("type") {
        let names: Vec<&str> = match kind {
            Value::String(s) => vec![s.as_str()],
            Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        let nullable = schema.get("nullable") == Some(&Value::Bool(true)) && value.is_null();
        if !nullable && !names.iter().any(|n| type_matches(n, value)) {
            errors.push(format!("{at}: {value} is not of type {kind}"));
            return;
        }
    }
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.contains(value)
    {
        errors.push(format!("{at}: {value} is not one of {options:?}"));
    }
    if let Some(constant) = schema.get("const")
        && constant != value
    {
        errors.push(format!("{at}: {value} is not {constant}"));
    }
    if let (Some(number), Some(min)) = (
        value.as_f64(),
        schema.get("minimum").and_then(Value::as_f64),
    ) && number < min
    {
        errors.push(format!("{at}: {number} is below the minimum {min}"));
    }
    if let (Some(number), Some(max)) = (
        value.as_f64(),
        schema.get("maximum").and_then(Value::as_f64),
    ) && number > max
    {
        errors.push(format!("{at}: {number} is above the maximum {max}"));
    }
    for (keyword, need) in [("anyOf", 1_usize), ("oneOf", 1)] {
        if let Some(options) = schema.get(keyword).and_then(Value::as_array) {
            let passing = options
                .iter()
                .filter(|option| {
                    let mut inner = Vec::new();
                    validate(option, value, root, at, &mut inner);
                    inner.is_empty()
                })
                .count();
            let ok = if keyword == "oneOf" {
                passing == need
            } else {
                passing >= need
            };
            if !ok {
                errors.push(format!(
                    "{at}: {passing} of the {} `{keyword}` branches accept {value}",
                    options.len()
                ));
            }
        }
    }
    if let Some(all) = schema.get("allOf").and_then(Value::as_array) {
        for part in all {
            validate(part, value, root, at, errors);
        }
    }
    if let Some(object) = value.as_object() {
        let properties = schema.get("properties").and_then(Value::as_object);
        for name in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !object.contains_key(name) {
                errors.push(format!("{at}: required `{name}` is missing"));
            }
        }
        for (name, member) in object {
            let path = format!("{at}/{name}");
            match properties.and_then(|p| p.get(name)) {
                Some(sub) => validate(sub, member, root, &path, errors),
                None => match schema.get("additionalProperties") {
                    Some(Value::Bool(false)) => {
                        errors.push(format!("{path}: not declared and none allowed"));
                    }
                    Some(extra @ Value::Object(_)) => validate(extra, member, root, &path, errors),
                    _ => {}
                },
            }
        }
    }
    if let (Some(items), Some(array)) = (schema.get("items"), value.as_array()) {
        for (i, item) in array.iter().enumerate() {
            validate(items, item, root, &format!("{at}/{i}"), errors);
        }
    }
}

/// The range a count's description states: `(1, 50)` for an argument ending "A value outside
/// 1 to 50 is brought into range, and the result says so." (#538). A count publishes no
/// `minimum` or `maximum`, because a value outside its range is answered and not refused, so
/// this sentence is where its bounds are read.
pub fn range_in_words(property: &Value) -> Option<(i64, i64)> {
    let (_, said) = property
        .get("description")?
        .as_str()?
        .rsplit_once("A value outside ")?;
    let range = said.strip_suffix(" is brought into range, and the result says so.")?;
    let (lowest, highest) = range.split_once(" to ")?;
    Some((lowest.parse().ok()?, highest.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::validate;

    /// The validator rejects what it should, so a pass above means something.
    #[test]
    fn the_validator_rejects_a_wrong_type_a_missing_field_and_an_unknown_keyword() {
        let schema = serde_json::json!({
            "type": "object",
            "required": ["a"],
            "properties": {"a": {"type": "integer"}, "b": {"$ref": "#/$defs/B"}},
            "additionalProperties": false,
            "$defs": {"B": {"type": "string", "enum": ["x"]}}
        });
        let mut errors = Vec::new();
        validate(
            &schema,
            &serde_json::json!({"a": 1, "b": "x"}),
            &schema,
            "",
            &mut errors,
        );
        assert!(errors.is_empty(), "{errors:?}");
        for wrong in [
            serde_json::json!({"a": "1"}),
            serde_json::json!({"b": "x"}),
            serde_json::json!({"a": 1, "b": "y"}),
            serde_json::json!({"a": 1, "c": 2}),
        ] {
            let mut errors = Vec::new();
            validate(&schema, &wrong, &schema, "", &mut errors);
            assert!(!errors.is_empty(), "{wrong} passed");
        }
        let unknown = serde_json::json!({"type": "string", "pattern": "^x$"});
        let mut errors = Vec::new();
        validate(&unknown, &serde_json::json!("x"), &unknown, "", &mut errors);
        assert!(!errors.is_empty(), "an unknown keyword passed unnoticed");
    }
}

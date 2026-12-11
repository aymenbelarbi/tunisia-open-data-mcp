//! Filter values a model will naturally send as numbers (TOOL-12).
//!
//! `query_tabular_dataset` and `get_ins_observations` take `filters` as
//! `{"column": "value"}`, and both send every value upstream as text. Declared as a map of
//! strings, they refused `{"Annee": 2019}` — the call a model makes first for a year —
//! with serde's "invalid type: integer `2019`, expected a string", and the model had to
//! guess that the fix was quotation marks. A number or a boolean now means its text, which
//! is what the portal compares; anything else, a list or an object, is still refused.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// `filters` as text, from strings, numbers or booleans.
///
/// For `#[serde(default, deserialize_with = "tn_mcp_common::filters::scalar_map")]` on
/// an `Option<BTreeMap<String, String>>`. A `null` value is dropped, as an absent filter.
///
/// # Errors
///
/// When a value is a list or an object, naming the column.
pub fn scalar_map<'de, D>(deserializer: D) -> Result<Option<BTreeMap<String, String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(raw) = Option::<BTreeMap<String, Value>>::deserialize(deserializer)? else {
        return Ok(None);
    };
    let mut out = BTreeMap::new();
    for (column, value) in raw {
        let text = match value {
            Value::String(text) => text,
            Value::Number(number) => number.to_string(),
            Value::Bool(flag) => flag.to_string(),
            Value::Null => continue,
            Value::Array(_) | Value::Object(_) => {
                return Err(serde::de::Error::custom(format!(
                    "filter `{column}` must be a string, a number or a boolean; one value \
                     per column, matched exactly"
                )));
            }
        };
        out.insert(column, text);
    }
    Ok(Some(out))
}

/// Advertise what [`scalar_map`] accepts: `{"column": string | number | boolean}`.
///
/// For `#[schemars(transform = tn_mcp_common::filters::scalar_values)]`. A type list, not
/// a union: `anyOf` is what several clients refuse in an input schema.
pub fn scalar_values(schema: &mut schemars::Schema) {
    schema.insert(
        "additionalProperties".to_owned(),
        serde_json::json!({"type": ["string", "number", "boolean"]}),
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    #[derive(Debug, Deserialize)]
    struct Args {
        #[serde(default, deserialize_with = "scalar_map")]
        filters: Option<BTreeMap<String, String>>,
    }

    fn parse(json: &str) -> Result<Args, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn a_number_or_a_boolean_means_its_text() {
        let args =
            parse(r#"{"filters": {"Annee": 2019, "Taux": 4.5, "Actif": true, "Region": "Tunis"}}"#)
                .expect("accepted");
        let filters = args.filters.expect("present");
        assert_eq!(filters["Annee"], "2019");
        assert_eq!(filters["Taux"], "4.5");
        assert_eq!(filters["Actif"], "true");
        assert_eq!(filters["Region"], "Tunis");
    }

    #[test]
    fn absent_null_and_empty_are_no_filter() {
        assert!(parse("{}").expect("ok").filters.is_none());
        assert!(parse(r#"{"filters": null}"#).expect("ok").filters.is_none());
        let only_null = parse(r#"{"filters": {"Annee": null}}"#).expect("ok");
        assert!(only_null.filters.expect("present").is_empty());
    }

    #[test]
    fn a_list_or_an_object_is_refused_by_column() {
        let error = parse(r#"{"filters": {"Annee": [2019, 2020]}}"#).expect_err("refused");
        assert!(error.to_string().contains("`Annee`"), "{error}");
    }
}

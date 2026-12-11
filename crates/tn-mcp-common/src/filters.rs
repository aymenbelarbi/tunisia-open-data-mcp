//! Filter values a model will naturally send as numbers (TOOL-12).
//!
//! `query_tabular_dataset` and `get_ins_observations` take `filters` as
//! `{"column": "value"}`, and both send every value upstream as text. Declared as a map of
//! strings, they refused `{"Annee": 2019}` — the call a model makes first for a year —
//! with serde's "invalid type: integer `2019`, expected a string", and the model had to
//! guess that the fix was quotation marks. A whole number now means its digits and a
//! decimal its shortest exact text, which is what a portal stores for a year or a rate; a
//! boolean means `true` or `false`. A column that holds `Oui` or `2019.0` still needs the
//! string. A list, an object, a `null` or a number only writable in exponent form is
//! refused, by column.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// `filters` as text, from strings, numbers or booleans.
///
/// For `#[serde(default, deserialize_with = "tn_mcp_common::filters::scalar_map")]` on
/// an `Option<BTreeMap<String, String>>`.
///
/// # Errors
///
/// When a value is a list, an object, a `null` or a number with no plain decimal text,
/// naming the column. A `null` is refused rather than dropped: dropping it widened the
/// query while the answer read as if the column had been filtered, and the DataStore
/// cannot match an empty cell by equality anyway.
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
            Value::Number(number) => as_text(&number).ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "filter `{column}` is {number}, which has no plain decimal text; pass \
                     the value as the column writes it, as a string"
                ))
            })?,
            Value::Bool(flag) => flag.to_string(),
            Value::Null => {
                return Err(serde::de::Error::custom(format!(
                    "filter `{column}` is null; the DataStore cannot match an empty cell by \
                     equality. Omit the column to leave it unfiltered"
                )));
            }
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

/// A number as the text a portal stores it as.
///
/// A whole number is written without a fraction however it arrived: JSON parses `2019.0`
/// and `1e3` as floating point, and their text would be `2019.0` and `1000.0`, which no
/// `Annee` column holds. Anything else keeps its shortest exact text, `4.5`.
///
/// `None` for a number whose text would be in exponent form — `1.2345678901234567e+19` —
/// which no column holds.
fn as_text(number: &serde_json::Number) -> Option<String> {
    if let Some(whole) = number.as_i64() {
        return Some(whole.to_string());
    }
    if let Some(whole) = number.as_u64() {
        return Some(whole.to_string());
    }
    match number.as_f64() {
        // 2^53: past it a float no longer holds every whole number exactly.
        Some(float) if float.fract() == 0.0 && float.abs() < 9_007_199_254_740_992.0 => {
            Some((float as i64).to_string())
        }
        _ => {
            let text = number.to_string();
            (!text.contains(['e', 'E'])).then_some(text)
        }
    }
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
        let args = parse(
            r#"{"filters": {"Annee": 2019, "Taux": 4.5, "Actif": true, "Region": "Tunis",
                             "Mois": 3.0, "Total": 1e3}}"#,
        )
        .expect("accepted");
        let filters = args.filters.expect("present");
        assert_eq!(filters["Annee"], "2019");
        assert_eq!(filters["Taux"], "4.5");
        assert_eq!(filters["Actif"], "true");
        assert_eq!(filters["Region"], "Tunis");
        assert_eq!(
            filters["Mois"], "3",
            "a whole number has no fraction, however written"
        );
        assert_eq!(filters["Total"], "1000");
    }

    #[test]
    fn absent_filters_are_no_filter_and_a_null_value_is_refused() {
        assert!(parse("{}").expect("ok").filters.is_none());
        assert!(parse(r#"{"filters": null}"#).expect("ok").filters.is_none());
        let error = parse(r#"{"filters": {"Annee": null}}"#).expect_err("refused");
        assert!(error.to_string().contains("`Annee`"), "{error}");
    }

    #[test]
    fn a_number_with_no_plain_text_is_refused() {
        let error = parse(r#"{"filters": {"Code": 1.5e300}}"#).expect_err("refused");
        assert!(error.to_string().contains("`Code`"), "{error}");
    }

    #[test]
    fn a_list_or_an_object_is_refused_by_column() {
        let error = parse(r#"{"filters": {"Annee": [2019, 2020]}}"#).expect_err("refused");
        assert!(error.to_string().contains("`Annee`"), "{error}");
    }
}

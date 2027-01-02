//! Words, filters, columns, order and distinct values of a table that was read whole.
//!
//! The open route gives rows and no count, and answers a word to look for, and a column it does
//! not have, with a server error and a page of HTML. So the whole table is read and the question
//! is answered here, where the count is exact and a wrong column can be named. The longest of the tables that the
//! culture tools read had 929 rows on 2027-01-02.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::query::{holds, words};
use crate::client::DatastoreQuery;
use crate::models::{DatastoreField, DatastoreSearchResult};

/// The most rows the open route gives in one answer, which is the portal's own limit.
pub(crate) const MOST_ROWS: u32 = 32_000;

/// A table as the open route sends it: the columns once, then each row in their order.
#[derive(Debug, Deserialize)]
pub(crate) struct Dump {
    fields: Vec<DatastoreField>,
    records: Vec<Vec<Value>>,
}

impl Dump {
    /// The rows as the rest of this crate has them, each value under its column's name.
    pub(crate) fn into_page(self, resource: &str, total: Option<u64>) -> DatastoreSearchResult {
        let Self { fields, records } = self;
        let records = records
            .into_iter()
            .map(|row| {
                fields
                    .iter()
                    .map(|field| field.id.clone())
                    .zip(row)
                    .collect::<Map<String, Value>>()
            })
            .collect();
        DatastoreSearchResult {
            resource_id: resource.to_owned(),
            fields,
            records,
            total,
        }
    }

    pub(crate) fn rows(&self) -> usize {
        self.records.len()
    }
}

/// Answer `query` from a whole table. The error is the portal's own wording for a column that
/// the table does not have.
pub(crate) fn answer(
    mut table: DatastoreSearchResult,
    query: &DatastoreQuery,
) -> Result<DatastoreSearchResult, String> {
    let held: BTreeSet<String> = table.fields.iter().map(|f| f.id.clone()).collect();
    let order = query.sort.as_deref().map(ordering).unwrap_or_default();
    let asked = query
        .fields
        .iter()
        .chain(query.filters.keys())
        .chain(order.iter().map(|(column, _)| column));
    for column in asked {
        if !held.contains(column) {
            return Err(format!(
                "invalid value \"{column}\"; this resource has: {}",
                table
                    .fields
                    .iter()
                    .map(|f| f.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    table.records.retain(|row| {
        query
            .filters
            .iter()
            .all(|(column, wanted)| row.get(column).is_some_and(|value| is(value, wanted)))
    });
    if let Some(text) = &query.q {
        let wanted = words(text);
        table.records.retain(|row| mentions(row, &wanted));
    }
    if !order.is_empty() {
        table.records.sort_by(|a, b| {
            order
                .iter()
                .fold(Ordering::Equal, |so_far, (column, down)| {
                    so_far.then_with(|| {
                        let between = compare(a.get(column), b.get(column));
                        if *down { between.reverse() } else { between }
                    })
                })
        });
    }
    if !query.fields.is_empty() {
        let wanted: BTreeSet<&str> = query.fields.iter().map(String::as_str).collect();
        table.fields.retain(|f| wanted.contains(f.id.as_str()));
        for row in &mut table.records {
            row.retain(|column, _| wanted.contains(column.as_str()));
        }
        if query.distinct {
            let mut seen = BTreeSet::new();
            table
                .records
                .retain(|row| seen.insert(serde_json::to_string(row).unwrap_or_default()));
        }
    }
    table.total = Some(table.records.len() as u64);
    table.records = table
        .records
        .into_iter()
        .skip(query.offset as usize)
        .take(query.limit as usize)
        .collect();
    Ok(table)
}

/// `a, b desc` as columns and whether each runs downwards.
fn ordering(sort: &str) -> Vec<(String, bool)> {
    sort.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (column, way) = match part.rsplit_once(char::is_whitespace) {
                Some((column, way)) if way.eq_ignore_ascii_case("desc") => (column, true),
                Some((column, way)) if way.eq_ignore_ascii_case("asc") => (column, false),
                _ => (part, false),
            };
            (column.trim().trim_matches('"').to_owned(), way)
        })
        .collect()
}

/// Whether every word of `wanted` is in some cell of the row, its number in the table left out.
/// A portal's own search over rows asks for every word too.
fn mentions(row: &Map<String, Value>, wanted: &[String]) -> bool {
    let cells: Vec<Vec<String>> = row
        .iter()
        .filter(|(column, _)| *column != "_id")
        .filter_map(|(_, value)| match value {
            Value::Null => None,
            Value::String(text) => Some(words(text)),
            other => Some(words(&other.to_string())),
        })
        .collect();
    wanted.iter().all(|word| {
        cells
            .iter()
            .any(|cell| holds(cell, std::slice::from_ref(word), false))
    })
}

/// Whether a cell equals what was asked for, a number being equal however it is written.
fn is(value: &Value, wanted: &str) -> bool {
    match value {
        Value::String(text) => {
            text == wanted
                // A day, asked of a column that holds times.
                || (wanted.len() == 10 && text.strip_prefix(wanted) == Some("T00:00:00"))
        }
        Value::Number(number) => wanted.trim().parse::<f64>().is_ok_and(|wanted| {
            number
                .as_f64()
                .is_some_and(|have| have.total_cmp(&wanted).is_eq())
        }),
        Value::Bool(flag) => wanted.eq_ignore_ascii_case(if *flag { "true" } else { "false" }),
        _ => false,
    }
}

/// Numbers by size, text by letter, and a missing value last.
fn compare(a: Option<&Value>, b: Option<&Value>) -> Ordering {
    let missing = |value: Option<&Value>| value.is_none_or(Value::is_null);
    match (a, b) {
        _ if missing(a) || missing(b) => missing(a).cmp(&missing(b)),
        (Some(a), Some(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            _ => match (a.as_str(), b.as_str()) {
                (Some(a), Some(b)) => tn_mcp_common::fold(a)
                    .cmp(&tn_mcp_common::fold(b))
                    .then_with(|| a.cmp(b)),
                _ => a.to_string().cmp(&b.to_string()),
            },
        },
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

    use super::{Dump, answer};
    use crate::client::DatastoreQuery;
    use crate::models::DatastoreSearchResult;
    use serde_json::json;

    fn table() -> DatastoreSearchResult {
        let dump: Dump = serde_json::from_value(json!({
            "fields": [{"id": "_id", "type": "int"}, {"id": "gov", "type": "text"},
                       {"id": "musees,sites", "type": "numeric"}, {"id": "jour", "type": "timestamp"}],
            "records": [[1, "Tunis", 12, "1901-12-05T00:00:00"], [2, "Sfax", 3, null],
                        [3, "Tunis", 2.5, "2020-01-01T08:30:00"], [4, "Béja", null, null]],
        }))
        .unwrap();
        dump.into_page("r", None)
    }

    fn ids(query: &DatastoreQuery) -> Vec<i64> {
        answer(table(), query)
            .unwrap()
            .records
            .iter()
            .map(|row| row["_id"].as_i64().unwrap())
            .collect()
    }

    #[test]
    fn filters_match_a_value_however_a_number_is_written() {
        let only = |column: &str, value: &str| ids(&DatastoreQuery::new(10).filter(column, value));
        assert_eq!(only("gov", "Tunis"), [1, 3]);
        assert_eq!(only("gov", "tunis"), [0_i64; 0]);
        assert_eq!(only("musees,sites", "12"), [1]);
        assert_eq!(only("musees,sites", "12.0"), [1]);
        assert_eq!(only("jour", "1901-12-05"), [1]);
        assert_eq!(only("jour", "2020-01-01"), [0_i64; 0]);
    }

    #[test]
    fn a_word_is_looked_for_in_every_column_but_the_row_number() {
        let with = |text: &str| ids(&DatastoreQuery::new(10).text(text));
        assert_eq!(with("tunis"), [1, 3]);
        assert_eq!(with("beja"), [4]);
        // Every word, wherever in the row it is, and a number as it is written.
        assert_eq!(with("2020 Tunis"), [3]);
        assert_eq!(with("12 Tunis"), [1]);
        assert_eq!(with("Tunis Sfax"), [0_i64; 0]);
        assert_eq!(with("4"), [0_i64; 0]);
        assert_eq!(with("tun"), [0_i64; 0]);
    }

    #[test]
    fn the_count_is_of_every_row_and_the_page_of_some() {
        let page = answer(table(), &DatastoreQuery::new(2).offset(1)).unwrap();
        assert_eq!((page.total, page.records.len()), (Some(4), 2));
        assert_eq!(page.records[0]["_id"], 2);
    }

    #[test]
    fn distinct_is_over_the_whole_table_and_works_with_a_comma_in_a_name() {
        let gov = DatastoreQuery::new(10)
            .fields(["gov".to_owned()])
            .distinct();
        assert_eq!(answer(table(), &gov).unwrap().total, Some(3));
        let comma = DatastoreQuery::new(10)
            .fields(["musees,sites".to_owned()])
            .distinct();
        let page = answer(table(), &comma).unwrap();
        assert_eq!(page.total, Some(4));
        assert_eq!(page.fields.len(), 1);
    }

    #[test]
    fn rows_are_sorted_by_size_by_letter_and_with_the_empty_last() {
        assert_eq!(
            ids(&DatastoreQuery::new(10).sort("gov, _id desc")),
            [4, 2, 3, 1]
        );
        assert_eq!(ids(&DatastoreQuery::new(10).sort("jour")), [1, 3, 2, 4]);
    }

    #[test]
    fn a_column_the_table_does_not_have_is_named() {
        for query in [
            DatastoreQuery::new(1).fields(["governorate".to_owned()]),
            DatastoreQuery::new(1).filter("governorate", "Tunis"),
            DatastoreQuery::new(1).sort("governorate desc"),
        ] {
            let said = answer(table(), &query).unwrap_err();
            assert!(
                said.contains("\"governorate\"") && said.contains("gov, musees"),
                "{said}"
            );
        }
    }
}

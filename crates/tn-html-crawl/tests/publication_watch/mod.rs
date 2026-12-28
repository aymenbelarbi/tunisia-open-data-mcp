//! What a look at a publication on the ministry's live site can find (#573).
//!
//! `publications_live.rs` takes the look, every Monday and by hand. `publications_server.rs` and
//! `publications_monthly.rs` show each finding once with a prepared page. `docs/06-runbooks/smoke-tests.md` says what to
//! do about each.

#![allow(dead_code)]

use tn_html_crawl::publications::{PublicationTable, SeriesColumn, Status, TableRow};
use tn_mcp_common::{Caveat, ResultEnvelope, ToolErrorKind, ToolFailure};

/// One finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Signal {
    /// The page no longer links the file, or links two that fit.
    ChangedPage(String),
    /// The file is there and does not have the layout the reader knows.
    NewLayout(String),
    /// A total is not the sum of its parts, so a column or a row was misread, or the ministry
    /// made a mistake.
    TotalOff(String),
    /// No budget law for this year yet. That is news about the ministry and no fault of ours.
    Late(String),
    /// The site did not answer. The weekly run counts such hosts by itself.
    NoAnswer(String),
}

impl Signal {
    /// Whether someone has to act: withhold the publication, then repair it.
    pub(crate) fn needs_action(&self) -> bool {
        matches!(
            self,
            Self::ChangedPage(_) | Self::NewLayout(_) | Self::TotalOff(_)
        )
    }
}

/// The totals the ministry prints, by the number it gives each row: the total, then its parts.
const TOTALS: [(&str, &str, &[&str]); 5] = [
    ("finances/tax-revenue", "3", &["1", "2"]),
    (
        "finances/non-tax-revenue",
        "8",
        &["1", "2", "3", "4", "5", "6", "7"],
    ),
    ("finances/borrowing", "3", &["1", "2"]),
    ("finances/expenditure", "4", &["1", "2", "3"]),
    ("finances/debt-service", "I", &["1", "2"]),
];

/// What the look found. Nothing means that all is well.
pub(crate) fn look(
    publication: &str,
    answer: &Result<ResultEnvelope<PublicationTable>, ToolFailure>,
    this_year: u16,
) -> Vec<Signal> {
    let table = match answer {
        Ok(envelope) => &envelope.data,
        Err(failure) => return vec![failed(failure)],
    };
    let mut found: Vec<Signal> = totals_off(publication, &table.columns, &table.rows)
        .into_iter()
        .map(Signal::TotalOff)
        .collect();
    let newest = table
        .columns
        .iter()
        .filter(|column| column.status == Status::BudgetLaw)
        .map(|column| column.year)
        .max()
        .unwrap_or_default();
    if newest < this_year {
        found.push(Signal::Late(format!(
            "{publication}: the newest budget law is that of {newest}"
        )));
    }
    found
}

/// What the look found in one table of the newest monthly bulletin. The reader checks its sums
/// itself, so a figure it left out is the finding.
pub(crate) fn look_month(
    answer: &Result<ResultEnvelope<PublicationTable>, ToolFailure>,
) -> Vec<Signal> {
    match answer {
        Ok(envelope) => {
            let left_out = &envelope.data.left_out;
            let rows = left_out
                .rows
                .iter()
                .map(|row| format!("the row `{}`: {}", row.label, row.why));
            let values = left_out.values.iter().map(|value| {
                format!(
                    "`{}` in {}, printed {}: {}",
                    value.label, value.column, value.printed, value.why
                )
            });
            // A bulletin the list no longer dates: the newest month read may not be the newest.
            let undated = envelope.caveats.iter().map(Caveat::describe);
            let undated = undated.filter(|said| said.contains("names no month"));
            undated
                .map(Signal::ChangedPage)
                .chain(rows.chain(values).map(Signal::TotalOff))
                .collect()
        }
        Err(failure) => vec![failed(failure)],
    }
}

fn failed(failure: &ToolFailure) -> Signal {
    let said = failure.to_string();
    match failure.kind() {
        ToolErrorKind::PortalUnavailable => Signal::NoAnswer(said),
        ToolErrorKind::UnsupportedResource | ToolErrorKind::BudgetExceeded => {
            Signal::NewLayout(said)
        }
        _ => Signal::ChangedPage(said),
    }
}

/// Each column whose total is more than a million dinars away from the sum of its parts. For
/// the indicators, which have no total, each column whose two ratios imply GDPs more than 4%
/// apart: in the files of 2026 they are at most 3.2% apart, in 2004, but for the 2014 budget law.
pub(crate) fn totals_off(
    publication: &str,
    columns: &[SeriesColumn],
    rows: &[TableRow],
) -> Vec<String> {
    let mut off = Vec::new();
    if publication == "finances/public-finance-indicators" {
        let shares: Vec<(&TableRow, &TableRow)> = rows
            .iter()
            .filter_map(|share| Some((rows.iter().find(|row| Some(row.at) == share.of)?, share)))
            .collect();
        assert_eq!(shares.len(), 2, "the deficit's share of GDP and the debt's");
        for column in columns {
            let key = column.key();
            let gdp: Vec<f64> = shares
                .iter()
                .filter_map(|(amount, share)| Some(amount.values[&key]? / share.values[&key]?))
                .collect();
            if let [first, second] = gdp[..]
                && (first / second - 1.0).abs() > 0.04
            {
                off.push(format!(
                    "{}: the two ratios imply a GDP of {first:.0} and of {second:.0}",
                    column.at
                ));
            }
        }
        return off;
    }
    let (_, total, parts) = TOTALS
        .iter()
        .find(|(name, _, _)| *name == publication)
        .unwrap_or_else(|| panic!("{publication} has no total to check"));
    let row = |number: &str| {
        rows.iter()
            .find(|row| row.number.as_deref() == Some(number))
            .unwrap_or_else(|| panic!("{publication} has no row {number}"))
    };
    for column in columns {
        let key = column.key();
        let sum: f64 = parts.iter().filter_map(|part| row(part).values[&key]).sum();
        let printed = row(total).values[&key];
        if printed.is_none_or(|printed| (printed - sum).abs() > 1.0) {
            off.push(format!(
                "{}: the total is {printed:?} and its parts add up to {sum:.1}",
                column.at
            ));
        }
    }
    off
}

//! The one shape in which every figure of a published file is returned (#567).
//!
//! A header per column, a place per row, and each value under its year and status. The column's
//! letters and the row's number give the cell, so a reader can open the file and check it.
//!
//! Inside the program a row is a plain list of values ([`SeriesRow`]). In an answer each value
//! carries its year and status ([`TableRow`]): an assistant that had to count along a list took a
//! neighbouring year in 8 of 3,580 cells, and in none of 3,580 when the year stood beside the
//! value (`docs/07-reference/ASSISTANT-QUESTIONS.md`). One object per value would say the same
//! and take several times the room.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What the publisher says a column's figures are.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The budget as voted before the year (`LF`, loi de finances).
    BudgetLaw,
    /// The budget as changed during the year (`LFC`, loi de finances complémentaire).
    AmendedBudgetLaw,
    /// What was collected or spent, as opposed to planned. It does not say that the year's
    /// accounts are closed.
    Result,
    /// As `Result`, where the publisher itself calls the figure provisional.
    Provisional,
    /// The file marks the column in a way it does not explain.
    NotStated,
}

impl std::fmt::Display for Status {
    /// The word the answers use.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BudgetLaw => "budget_law",
            Self::AmendedBudgetLaw => "amended_budget_law",
            Self::Result => "result",
            Self::Provisional => "provisional",
            Self::NotStated => "not_stated",
        })
    }
}

/// One column of figures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesColumn {
    /// The header as the file writes it.
    pub label: String,
    /// What the column counts, in a table whose columns are not years, such as `natural gas`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The year the figures are for.
    pub year: u16,
    /// The months of the year the figures cover, such as `January-November`. Absent for a whole
    /// year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub months: Option<String>,
    /// Plan or result.
    pub status: Status,
    /// The column's letters in the workbook, such as `BL`. In a PDF, its place among the columns
    /// of figures, counted from the left.
    pub at: String,
}

impl SeriesColumn {
    /// The name of this column's values in an answer, such as `2025 result`,
    /// `January-November 2025 provisional` or `natural gas`.
    #[must_use]
    pub fn key(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        match &self.months {
            Some(months) => format!("{months} {} {}", self.year, self.status),
            None => format!("{} {}", self.year, self.status),
        }
    }
}

/// One row of figures, as the reader finds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeriesRow {
    /// The number the file gives the row, such as `1.1`.
    pub number: Option<String>,
    /// The row's label as the file writes it.
    pub label: String,
    /// The row's number in the workbook.
    pub at: usize,
    /// The unit, when the rows of the table do not share one.
    pub unit: Option<String>,
    /// The row this one is a share of, or whose share of GDP it gives.
    pub of: Option<usize>,
    /// One value per column, in the columns' order; `None` where the cell is empty. Empty for a
    /// heading, which has no figures.
    pub values: Vec<Option<f64>>,
    /// The row as the page prints it, from left to right. Only for a table read from a page.
    pub printed: Option<String>,
}

/// One row of figures, as an answer gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TableRow {
    /// The number the file gives the row, such as `1.1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The row's label as the file writes it.
    pub label: String,
    /// The row's number in the workbook.
    pub at: usize,
    /// The unit, when the rows of the table do not share one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The row this one is a share of, or whose share of GDP it gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<usize>,
    /// The values by year and status, such as `2025 result`, one for each column; `null` where
    /// the cell is empty. In a table whose columns have a `name`, by that name and without the
    /// empty cells. Empty for a heading, which has no figures.
    pub values: BTreeMap<String, Option<f64>>,
    /// The row as the page of a PDF prints it, from left to right, with a bar between two columns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printed: Option<String>,
}

/// A note the file prints under the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Note {
    /// The mark in front of it, such as `(1)`.
    pub mark: String,
    /// The note.
    pub text: String,
    /// The cells the file marks with it. Empty when the mark stands in a label.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<String>,
}

/// Why a cell of a labelled row gives no figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GapReason {
    /// The workbook holds an error there, such as `#DIV/0!`.
    SourceError,
    /// The cell holds text that is not a number.
    Unreadable,
}

/// A cell that should hold a figure and does not. An empty cell is not listed: its value is
/// `null`, and that is all the file says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Gap {
    /// The cell.
    pub at: String,
    /// Why.
    pub reason: GapReason,
}

/// A table of yearly figures, as read from one sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// The sheet.
    pub sheet: String,
    /// The unit of every row that names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The columns, in the file's order.
    pub columns: Vec<SeriesColumn>,
    /// The rows, in the file's order.
    pub rows: Vec<SeriesRow>,
    /// The notes under the table.
    pub notes: Vec<Note>,
    /// Cells of a labelled row that hold something other than a number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<Gap>,
    /// Numbers of the sheet that are not given as figures.
    pub left_out: LeftOut,
}

/// A row of figures that is printed and not given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOutRow {
    /// The row.
    pub label: String,
    /// Why, such as two numbers that stand in one column.
    pub why: String,
}

/// One figure that is printed and not given: its value in the row is `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOutValue {
    /// The row.
    pub label: String,
    /// The column, as the row's values name it.
    pub column: String,
    /// The figure as printed.
    pub printed: String,
    /// Why, such as a total that is not the sum of its parts.
    pub why: String,
}

/// Numbers that stand in the sheet without a label of their own. A figure nobody named is not
/// given as one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOut {
    /// Rows without a label under a labelled one. They hold rates of change, and the file does
    /// not say against what: in most columns it is the result of the year before, in others an
    /// amended budget law, the plan of the same year or an older result.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unlabelled_rows: Vec<usize>,
    /// Single cells with a number that no label explains.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<String>,
    /// Rows of a PDF table that are printed and not given, each with the reason.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<LeftOutRow>,
    /// Single figures of a PDF table that do not agree with what is printed around them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<LeftOutValue>,
}

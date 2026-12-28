//! The one shape in which every figure of a published file is returned (#567).
//!
//! A header per column, a place per row, and plain lists of values. The column's letters and the
//! row's number give the cell, so a reader can open the file and check it. One object per value
//! would say the same and take ten times the room: the six finance workbooks came to 32,000 to
//! 169,000 characters that way.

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
    /// The file marks the column in a way it does not explain.
    NotStated,
}

/// One column of figures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesColumn {
    /// The header as the file writes it.
    pub label: String,
    /// The year the figures are for.
    pub year: u16,
    /// Plan or result.
    pub status: Status,
    /// The column's letters in the workbook, such as `BL`.
    pub at: String,
}

/// One row of figures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SeriesRow {
    /// The number the file gives the row, such as `1.1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The row's label as the file writes it. Absent when the file gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The row's number in the workbook.
    pub at: usize,
    /// The unit, when the rows of the table do not share one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The row this one is about: its change from the year before, or its share.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<usize>,
    /// One value per column, in the columns' order; `null` where the cell is empty. Empty for a
    /// heading, which has no figures.
    pub values: Vec<Option<f64>>,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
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
    /// Cells that hold a number no label explains. They are not given as figures.
    pub not_served: Vec<String>,
}

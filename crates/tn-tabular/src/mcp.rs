//! Mapping ingestion results onto the MCP taxonomy — failures and caveats both.
//!
//! Enabled by the `mcp` feature, off by default — see `tn_http::mcp` for why
//! the mapping lives here rather than in `tn-mcp-common`.
//!
//! # Why the caveats moved here
//!
//! Two callers read a [`TabularTable`] and turn it into a tool result:
//! `tn-ckan-server`'s `read_tabular` and `tn-html-crawl`'s
//! `read_environment_inventory`. They shared seven steps in order, several of
//! them byte-identical — and where they had drifted, the drift was in what a
//! model reads:
//!
//! - one wrote prose for each `HeaderConfidence` and distinguished `Low` from
//!   `None`; the other formatted `{:?}` of the enum, so the caveat said
//!   *"header detection was **Low**"* — a Rust variant name — and gave the same
//!   sentence for both states;
//! - one used an exhaustive `match`, the other `!= High`. `HeaderConfidence` is
//!   not `#[non_exhaustive]`, so a fourth variant would break the first at
//!   compile time and leave the second quietly asserting "may be a data row"
//!   about a state nobody had considered.
//!
//! What a table *is* is this crate's business, so the sentences describing one
//! belong here rather than being written twice by its readers.
//!
//! The `Stale` caveat deliberately does **not** live here: it reads
//! `tn_cache::Freshness`, and this crate has no `tn-cache` dependency. It stays
//! at the call sites, which is where the cache is.

use tn_mcp_common::{Caveat, ToolErrorKind, ToolFailure};
use tn_mcp_security::{Budget, Sanitiser};

use crate::error::TabularError;
use crate::limits::IngestLimits;
use crate::table::{Cell, HeaderConfidence, TabularTable};

impl From<TabularError> for ToolFailure {
    fn from(error: TabularError) -> Self {
        // Cleaned, because `TabularError::Malformed`'s `detail` is whatever the parser
        // said, and the parsers quote the file: `calamine` names the missing zip entry,
        // and a workbook chooses its own entry names. `NoSuchSheet` echoes sheet names
        // for the same reason. This message goes into a `ToolFailure` the model reads.
        let message = Sanitiser::new(Budget::default()).text(&error.to_string());

        // Every variant here is a property of the *file*, so all of them reach
        // the model rather than becoming opaque protocol errors. None is
        // retryable: the same bytes will fail the same way.
        let kind = match &error {
            TabularError::UnsupportedFormat { .. }
            | TabularError::Malformed { .. }
            | TabularError::NoSuchSheet { .. }
            | TabularError::Empty => ToolErrorKind::UnsupportedResource,
            TabularError::InputTooLarge { .. }
            | TabularError::DecompressionBomb { .. }
            | TabularError::SheetTooSparse { .. }
            | TabularError::WorkbookTooLarge { .. }
            | TabularError::TextTooLarge { .. }
            | TabularError::StyleTableTooLarge { .. } => ToolErrorKind::BudgetExceeded,
        };

        let failure = Self::new(kind, message);
        match &error {
            TabularError::UnsupportedFormat { .. } => failure.suggesting(
                "Only XLSX, XLS, CSV and TSV can be read here. Check the dataset for another \
                 resource in one of those formats — PDF and GeoJSON resources cannot be \
                 parsed by this server.",
            ),
            TabularError::DecompressionBomb { .. } => failure.suggesting(
                "The file expands far beyond its download size, so it was refused before \
                 being decompressed. This is a property of the file, not a transient error.",
            ),
            TabularError::SheetTooSparse { .. }
            | TabularError::WorkbookTooLarge { .. }
            | TabularError::TextTooLarge { .. }
            | TabularError::StyleTableTooLarge { .. } => failure.suggesting(
                "The spreadsheet spans a larger grid than this server expands: a few cells \
                     placed far apart, or a table too large to read here. Refused as a property \
                     of the file; it is not transient. Give the user the resource's download URL \
                     to open it directly.",
            ),
            TabularError::Empty => failure.suggesting(
                "The file parsed but held no rows. The resource may be a placeholder; check \
                 the dataset for a populated resource.",
            ),
            _ => failure,
        }
    }
}

/// What a caller must be told about this table, short of the cache.
///
/// Everything a reader of a [`TabularTable`] owes the model that can be decided
/// from the table itself: rows dropped at ingest, and how far to trust the
/// column names. The `Stale` caveat is the caller's, because freshness is the
/// cache's business and this crate does not depend on it.
///
/// # `limits` is a parameter rather than a guess
///
/// [`TabularTable`] records *that* it was truncated and not *what* it was
/// truncated to, so this used to report `IngestLimits::default().max_rows` —
/// correct for both callers today, and wrong for anyone following this crate's
/// own documented example, which parses with [`IngestLimits::preview`]. A cap
/// that was never applied is worse than no number: the caveat renders as
/// *"capped at {limit}"*, so it would name a limit the caller could not
/// reconcile with what it asked for.
///
/// Passing the same value used to parse is now the caller's job, which is where
/// it can be got right — both call sites parse and report inside one function.
#[must_use]
pub fn caveats(table: &TabularTable, limits: &IngestLimits) -> Vec<Caveat> {
    let mut caveats = Vec::new();

    if table.truncated {
        caveats.push(Caveat::Truncated {
            returned: table.row_count(),
            limit: limits.max_rows,
        });
    }

    // A dropped column is `PartialCoverage`, not `Truncated`. `Truncated` carries
    // `returned` and `limit` as row counts and renders as "showing N of a capped read";
    // saying that about columns would report the wrong dimension. The loss is that the
    // answer covers less than the file does, which is what `PartialCoverage` is for.
    if table.dropped_columns {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "this file has more than {} columns; the ones past that are not in this \
                 result, so the field list here is incomplete",
                limits.max_columns
            ),
        });
    }

    // Exhaustive on purpose. `HeaderConfidence` is not `#[non_exhaustive]`, so a
    // new variant fails here — once — rather than being absorbed by an `!= High`
    // that keeps saying something plausible about a state nobody has thought
    // about. One of the two callers used exactly that `!=`.
    match table.header_confidence {
        HeaderConfidence::High => {}
        HeaderConfidence::Low => caveats.push(Caveat::UncertainHeader {
            detail: "the first row may be data rather than column labels; column names here \
                     are a best guess"
                .to_owned(),
        }),
        HeaderConfidence::None => caveats.push(Caveat::UncertainHeader {
            detail: "no header row was detected, so columns are named positionally \
                     (`column_1`, `column_2`, …)"
                .to_owned(),
        }),
    }

    caveats
}

/// Convert a parsed cell to JSON, preserving the inferred type.
///
/// `clean` is a closure rather than a `tn_mcp_security::Sanitiser` on purpose.
/// Both callers pass a sanitiser, but what a cell needs is *a way to clean
/// text*, not a particular type — and taking the type would mean a new
/// `tn-tabular → tn-mcp-security` dependency edge to share thirteen lines. The
/// closure keeps the dependency graph unchanged and states the requirement more
/// honestly.
///
/// Only [`Cell::Text`] is cleaned: it is the one arm that can carry anything a
/// publisher typed. The numbers are this crate's own parse of the file.
pub fn cell_to_json(cell: &Cell, clean: &mut impl FnMut(&str) -> String) -> serde_json::Value {
    match cell {
        Cell::Null => serde_json::Value::Null,
        Cell::Integer(i) => serde_json::Value::from(*i),
        Cell::Float(f) => serde_json::Number::from_f64(*f)
            .map_or_else(|| serde_json::Value::from(f.to_string()), Into::into),
        Cell::Boolean(b) => serde_json::Value::from(*b),
        Cell::Text(s) => serde_json::Value::from(clean(s)),
    }
}

/// The caveat a workbook read without naming a sheet carries, when it has others (TOOL-05).
///
/// `read` is the sheet returned, `sheets` every sheet the workbook has (both already
/// cleaned: they are the file's text), and `asked` whether the caller named one. A caller
/// who named a sheet knows the workbook has sheets; one who did not was handed the first
/// with rows, and is told what else there is. Whether the others have rows is not known
/// without reading them, so it is not said.
#[must_use]
pub fn other_sheets(read: Option<&str>, sheets: &[String], asked: bool) -> Option<Caveat> {
    if asked || sheets.len() < 2 {
        return None;
    }
    let others: Vec<String> = sheets
        .iter()
        .filter(|s| Some(s.as_str()) != read)
        .map(|s| format!("`{s}`"))
        .collect();
    Some(Caveat::PartialCoverage {
        detail: format!(
            "this workbook has {} sheets; this is `{}`, the first with rows. The others are \
             {}. Pass `sheet` to read one.",
            sheets.len(),
            read.unwrap_or_default(),
            others.join(", ")
        ),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_workbook_read_without_a_sheet_names_its_other_sheets() {
        let sheets: Vec<String> = ["Notice", "2022", "2023"].map(String::from).to_vec();
        let Some(Caveat::PartialCoverage { detail }) = other_sheets(Some("2022"), &sheets, false)
        else {
            panic!("three sheets, one read, none named: the others must be said");
        };
        assert!(
            detail.contains("3 sheets") && detail.contains("`2022`"),
            "{detail}"
        );
        assert!(detail.contains("`Notice`, `2023`"), "{detail}");
        assert!(detail.contains("`sheet`"), "{detail}");
        // A caller who named the sheet, or a file with one, is told nothing.
        assert!(other_sheets(Some("2022"), &sheets, true).is_none());
        assert!(other_sheets(Some("S"), &["S".to_owned()], false).is_none());
        assert!(other_sheets(None, &[], false).is_none());
    }
    use crate::format::TabularFormat;

    #[test]
    fn a_pdf_resource_is_readable_by_the_model_and_not_retryable() {
        // 419 resources on the national catalog are PDFs. The model needs to
        // learn that and move on, not retry.
        let failure: ToolFailure = TabularError::UnsupportedFormat {
            format: "PDF".to_owned(),
        }
        .into();

        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        assert!(
            !failure.kind().is_protocol_error(),
            "the model must read this"
        );
        assert!(!failure.kind().is_retryable());
    }

    #[test]
    fn a_decompression_bomb_is_a_budget_failure_not_a_parse_failure() {
        let failure: ToolFailure = TabularError::DecompressionBomb {
            uncompressed_bytes: 8 * 1024 * 1024,
            compressed_bytes: 1024,
            ratio: 8192,
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::BudgetExceeded);
        assert!(!failure.kind().is_retryable());
    }

    #[test]
    fn a_malformed_file_says_so_without_blaming_the_portal() {
        let failure: ToolFailure = TabularError::Malformed {
            format: TabularFormat::Xlsx,
            detail: "not a zip archive".to_owned(),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        assert!(failure.message().contains("not a zip archive"));
    }

    /// The reported cap is the one that was applied, not the default.
    ///
    /// `caveats` used to read `IngestLimits::default().max_rows` off nothing —
    /// correct for both in-tree callers, and wrong for the parse this crate's
    /// own module documentation demonstrates, which uses `IngestLimits::preview`.
    /// The caveat renders as *"capped at {limit}"*, so a guessed number is not a
    /// harmless approximation: it names a cap the caller never asked for and
    /// cannot reconcile with what it did.
    #[test]
    fn the_truncation_caveat_names_the_cap_that_was_applied() {
        let table = TabularTable {
            columns: Vec::new(),
            rows: vec![Vec::new(); 50],
            truncated: true,
            dropped_columns: false,
            header_confidence: HeaderConfidence::High,
            sheet_name: None,
            sheet_names: Vec::new(),
        };

        let preview = IngestLimits::preview();
        let reported = caveats(&table, &preview);
        assert_eq!(
            reported,
            vec![Caveat::Truncated {
                returned: 50,
                limit: preview.max_rows,
            }],
            "a preview parse must not report the default cap"
        );
        assert_ne!(
            preview.max_rows,
            IngestLimits::default().max_rows,
            "this test proves nothing unless the two limits differ"
        );
    }
}

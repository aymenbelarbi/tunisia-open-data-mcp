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
use crate::pdf::PdfText;
use crate::table::{Cell, HeaderConfidence, TabularTable, TextRead};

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
            TabularError::UnsupportedFormat { .. } => {
                failure.suggesting(tn_mcp_common::routing::unsupported_format_suggestion())
            }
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

    // What the reader passed over or could not make whole of a workbook (#194). Sheet names
    // are the file's text, so they are cleaned like any cell before they reach a caveat.
    let mut clean = Sanitiser::new(Budget::default());
    let mut quoted = |names: &[String]| {
        names
            .iter()
            .map(|n| format!("`{}`", clean.text(n)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if table.sheet_hidden {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "the sheet read, {}, is hidden in the workbook: it may be working data, not \
                 a published table",
                quoted(table.sheet_name.as_slice())
            ),
        });
    } else if !table.hidden_sheets.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "the workbook has hidden sheets, {}, which a read without `sheet` does not \
                 choose. Pass `sheet` to read one.",
                quoted(&table.hidden_sheets)
            ),
        });
    }
    if !table.unreadable_sheets.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} could not be opened and was passed over, so this is not the first sheet of \
                 the workbook that holds data; the file may be damaged",
                quoted(&table.unreadable_sheets)
            ),
        });
    }
    if table.merged_regions > 0 {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "the sheet has {} merged cell region(s); a merged value sits in its top-left \
                 cell only and was not copied into the cells it covers, so some rows show \
                 an empty label or value that the spreadsheet displays as filled",
                table.merged_regions
            ),
        });
    }
    if table.ambiguous_numbers > 0 {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} cell(s) hold a number written so it can be read two ways, such as `1,234` \
                 (one thousand two hundred and thirty-four, or one and 234 thousandths). They \
                 are returned as the text the file has, and their column is not typed as numbers",
                table.ambiguous_numbers
            ),
        });
    }
    if table.workbook_cells_cut > 0 {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} cell(s) of the workbook were cut at {} bytes; the rest of their text is not \
                 in this result",
                table.workbook_cells_cut, limits.max_cell_bytes
            ),
        });
    }
    if table.invalid_dates > 0 {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} date-formatted cell(s) hold a number that is no date. They are returned as \
                 `{}<number>`, the number the cell holds, not as a date",
                table.invalid_dates,
                crate::table::INVALID_DATE_MARK
            ),
        });
    }

    if let Some(read) = &table.text_read {
        text_read_caveats(read, limits, &mut caveats);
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

/// What a CSV or TSV reader guessed or cut (#195). The cells themselves are as the file has
/// them: a decimal comma stays a comma, so the raw text is always recoverable.
fn text_read_caveats(read: &TextRead, limits: &IngestLimits, caveats: &mut Vec<Caveat>) {
    if read.delimiter_inferred {
        let name = match read.delimiter {
            ';' => "a semicolon",
            '\t' => "a tab",
            '|' => "a pipe",
            _ => "another character",
        };
        let decimals = if read.delimiter == ';' {
            "; numbers keep the decimal comma the file wrote (`12,5` is twelve and a half)"
        } else {
            ""
        };
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "the file is named CSV but the comma does not split it into a steady number of columns, so it was read with {name} as the separator: the one that gave the same number of fields on every line sampled{decimals}. If the columns look wrong, the guess was wrong"
            ),
        });
    }
    if read.encoding_guessed {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "the file is not valid UTF-8, so its text was decoded as {} by a guess from its bytes. If names or values look garbled, the guess was wrong",
                read.encoding
            ),
        });
    }
    if read.cells_cut > 0 {
        let lines = if read.cut_cell_line_breaks > 0 {
            format!(
                ". The longest held {} line break(s): an unbalanced quote makes the reader take everything after it as one cell, so the rows after it may be missing from this result",
                read.cut_cell_line_breaks
            )
        } else {
            String::new()
        };
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{} cell(s) were cut at {} bytes; the rest of their text is not in this result{lines}",
                read.cells_cut, limits.max_cell_bytes
            ),
        });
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
            "this workbook has {} sheets; this is `{}`, the first visible sheet with rows (the first hidden one when no visible sheet has rows). The others are \
             {}. Pass `sheet` to read one.",
            sheets.len(),
            read.unwrap_or_default(),
            others.join(", ")
        ),
    })
}

/// What these pages of a PDF owe the caller: the ones that were not read, the Arabic that was
/// turned, the words that cannot be read, and the pages without text.
///
/// `shown` holds the numbers of the pages in the answer, counted from 1. A fault of a page that
/// is not in the answer is not told.
#[must_use]
pub fn pdf_page_caveats(text: &PdfText, shown: &[u32]) -> Vec<Caveat> {
    let mut caveats = Vec::new();
    // A page whose content is too large to parse comes back empty, in its place. Said
    // here, or an empty page 7 reads as a blank page 7. Only the pages in this window.
    let skipped: Vec<u32> = text
        .skipped_pages
        .iter()
        .copied()
        .filter(|n| shown.contains(n))
        .collect();
    if !skipped.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "page(s) {} were not read: each would take more than {} bytes of memory to \
                 parse, which this server does not spend on one page. Such pages are usually \
                 maps or drawings; the file itself has them.",
                page_list(&skipped),
                text.page_limit_bytes
            ),
        });
    }
    // A page the parser failed on, said for the same reason.
    let failed: Vec<u32> = text
        .failed_pages
        .iter()
        .copied()
        .filter(|n| shown.contains(n))
        .collect();
    if !failed.is_empty() {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "page(s) {} could not be read: the PDF parser of this server fails on them. \
                 The file itself has them.",
                page_list(&failed)
            ),
        });
    }
    let skipped = [skipped, failed].concat();
    let turned: Vec<u32> = text
        .turned_pages
        .iter()
        .copied()
        .filter(|n| shown.contains(n))
        .collect();
    if !turned.is_empty() {
        caveats.push(Caveat::TransformedText {
            detail: format!(
                "the Arabic of page(s) {} was put in the order it is read. The file holds it in \
                 the order it is drawn. Compare a quotation with the page itself",
                page_list(&turned)
            ),
        });
    }
    if let Some((words, pages)) = counted(&text.unreadable_words, shown) {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{words} word(s) on page(s) {pages} are in a font that does not say which letters \
                 it draws. They stand here as `{}`; the page itself shows them",
                tn_mcp_common::UNREADABLE
            ),
        });
    }
    if let Some((words, pages)) = counted(&text.words_with_gaps, shown) {
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{words} word(s) on page(s) {pages} lack a letter that their font draws and does \
                 not name. `{}` stands for each such letter; the page itself shows it",
                tn_mcp_common::MISSING_LETTER
            ),
        });
    }
    // Pages in this window with no text to speak of. Whether a document is a scan is
    // decided from the window and the first pages, not page by page, so a report with a
    // scanned annex passes and `from_page` into the annex would come back as pages of
    // nothing, presented as a success — the empty answer this tool exists to prevent
    // (review CORR-11).
    let textless: Vec<u32> = shown
        .iter()
        .copied()
        .filter(|n| !skipped.contains(n))
        .filter(|n| {
            (*n as usize)
                .checked_sub(text.first_page)
                .and_then(|i| text.pages.get(i))
                .is_none_or(|page| !crate::pdf::reads_as_text(page))
        })
        .collect();
    if !textless.is_empty() {
        let which = if textless.len() + skipped.len() == shown.len() {
            "every page in this window has".to_owned()
        } else {
            format!("page(s) {} have", page_list(&textless))
        };
        caveats.push(Caveat::PartialCoverage {
            detail: format!(
                "{which} no text: a scanned image, a drawing or a blank page. A scan needs \
                 OCR, which this server does not do; the file itself has the image"
            ),
        });
    }
    caveats
}

/// How many words the pages shown have of those counted by page, and which pages; `None` when
/// they have none.
fn counted(words: &[(u32, usize)], shown: &[u32]) -> Option<(usize, String)> {
    let (pages, words): (Vec<u32>, Vec<usize>) = words
        .iter()
        .copied()
        .filter(|(page, _)| shown.contains(page))
        .unzip();
    (!pages.is_empty()).then(|| (words.iter().sum(), page_list(&pages)))
}

/// Page numbers as `3, 4, 5, 9`, or `3-5, 9` once a run is three long.
#[must_use]
pub fn page_list(numbers: &[u32]) -> String {
    let mut parts = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for &n in numbers {
        run = match run {
            Some((first, last)) if n == last + 1 => Some((first, n)),
            Some(done) => {
                parts.push(done);
                Some((n, n))
            }
            None => Some((n, n)),
        };
    }
    parts.extend(run);
    parts
        .into_iter()
        .map(|(first, last)| match last - first {
            0 => first.to_string(),
            1 => format!("{first}, {last}"),
            _ => format!("{first}-{last}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// #181: the refusal of a PDF or any other unreadable format never claims a PDF cannot
    /// be parsed, which is false (`read_pdf_resource` and `fetch` read its text).
    #[test]
    fn the_unsupported_format_suggestion_does_not_say_pdfs_cannot_be_parsed() {
        let failure = ToolFailure::from(TabularError::UnsupportedFormat {
            format: "PDF".to_owned(),
        });
        let suggestion = failure.suggestion().expect("a suggestion");
        assert!(!suggestion.contains("cannot be parsed"), "{suggestion}");
        assert!(suggestion.contains("read_pdf_resource"), "{suggestion}");
    }

    fn bare() -> TabularTable {
        TabularTable {
            columns: Vec::new(),
            rows: vec![Vec::new(); 3],
            truncated: false,
            dropped_columns: false,
            header_confidence: HeaderConfidence::High,
            sheet_name: Some("S".to_owned()),
            sheet_names: vec!["S".to_owned()],
            hidden_sheets: Vec::new(),
            sheet_hidden: false,
            unreadable_sheets: Vec::new(),
            merged_regions: 0,
            ambiguous_numbers: 0,
            invalid_dates: 0,
            workbook_cells_cut: 0,
            text_read: None,
        }
    }

    fn details(table: &TabularTable) -> Vec<String> {
        caveats(table, &IngestLimits::default())
            .into_iter()
            .filter_map(|c| match c {
                Caveat::PartialCoverage { detail } => Some(detail),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn what_the_reader_passed_over_is_said() {
        assert!(details(&bare()).is_empty());

        let mut hidden_elsewhere = bare();
        hidden_elsewhere.hidden_sheets = vec!["Calcul".to_owned()];
        let said = details(&hidden_elsewhere);
        assert!(said.iter().any(|d| d.contains("`Calcul`")), "{said:?}");

        let mut hidden_read = bare();
        hidden_read.sheet_hidden = true;
        let said = details(&hidden_read);
        assert!(
            said.iter().any(|d| d.contains("`S`, is hidden")),
            "{said:?}"
        );

        let mut unreadable = bare();
        unreadable.unreadable_sheets = vec!["S1".to_owned()];
        let said = details(&unreadable);
        assert!(
            said.iter().any(|d| d.contains("`S1` could not be opened")),
            "{said:?}"
        );

        let mut merged = bare();
        merged.merged_regions = 2;
        let said = details(&merged);
        assert!(said.iter().any(|d| d.contains("2 merged")), "{said:?}");
    }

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
            hidden_sheets: Vec::new(),
            sheet_hidden: false,
            unreadable_sheets: Vec::new(),
            merged_regions: 0,
            ambiguous_numbers: 0,
            invalid_dates: 0,
            workbook_cells_cut: 0,
            text_read: None,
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
    /// The reading caveats, end to end from the bytes (#195).
    mod text_reading {
        use super::*;
        use crate::{TabularFormat, parse};

        fn said(bytes: &[u8]) -> Vec<String> {
            let limits = IngestLimits::default();
            let table = parse(bytes, TabularFormat::Csv, &limits).expect("readable");
            caveats(&table, &limits)
                .into_iter()
                .map(|c| match c {
                    Caveat::PartialCoverage { detail } | Caveat::UncertainHeader { detail } => {
                        detail
                    }
                    other => format!("{other:?}"),
                })
                .collect()
        }

        #[test]
        fn a_semicolon_file_says_the_separator_and_keeps_its_decimal_commas() {
            let said = said("a;b\nx;12,5\ny;8,25\n".as_bytes());
            assert!(
                said.iter()
                    .any(|d| d.contains("semicolon") && d.contains("decimal comma")),
                "{said:?}"
            );
        }

        #[test]
        fn the_reading_caveats_carry_no_runs_of_spaces() {
            let mut all = said("a;b\nx;1,5\ny;2,5\n".as_bytes());
            all.extend(said(
                &format!("a,b\nx,{}\n", "z".repeat(40_000)).into_bytes(),
            ));
            let (bytes, _, _) = encoding_rs::WINDOWS_1256.encode("الولاية,السكان\nتونس,1\n");
            all.extend(said(&bytes));
            for detail in all {
                assert!(!detail.contains("  "), "{detail}");
            }
        }

        #[test]
        fn a_plain_comma_file_says_nothing_about_how_it_was_read() {
            assert!(said(b"a,b\nx,1\ny,2\n").is_empty());
        }

        #[test]
        fn a_legacy_encoding_is_named_as_a_guess() {
            let (bytes, _, _) =
                encoding_rs::WINDOWS_1256.encode("الولاية,السكان\nتونس,1\nصفاقس,2\n");
            let said = said(&bytes);
            assert!(said.iter().any(|d| d.contains("windows-1256")), "{said:?}");
        }

        #[test]
        fn a_cell_cut_at_the_limit_is_said_with_the_limit() {
            let csv = format!("a,b\nx,{}\ny,1\n", "z".repeat(40_000));
            let said = said(csv.as_bytes());
            assert!(
                said.iter().any(|d| d.contains("cut at 32768 bytes")),
                "{said:?}"
            );
        }

        #[test]
        fn a_stray_quote_is_named_as_the_likely_cause() {
            let mut csv = String::from("a,b\n\"x,1\n");
            for i in 0..5_000 {
                csv.push_str(&format!("row{i},{i}\n"));
            }
            let said = said(csv.as_bytes());
            assert!(
                said.iter()
                    .any(|d| d.contains("unbalanced quote") && d.contains("line break")),
                "{said:?}"
            );
        }
    }

    #[test]
    fn page_lists_collapse_runs_of_three() {
        assert_eq!(page_list(&[3, 4, 5, 9]), "3-5, 9");
        assert_eq!(page_list(&[1, 2]), "1, 2");
        assert_eq!(page_list(&[7]), "7");
        assert_eq!(page_list(&[]), "");
    }
}

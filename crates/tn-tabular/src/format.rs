//! Format allowlist and detection.
//!
//! An allowlist rather than a denylist: anything not named here is refused, so a new
//! upstream format cannot silently reach a parser that was never hardened for it.

use std::fmt;

use crate::error::TabularError;

/// A format this crate can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TabularFormat {
    /// Office Open XML workbook. A zip container, hence the decompression limits.
    Xlsx,
    /// Legacy BIFF workbook.
    Xls,
    /// Comma-separated text.
    Csv,
    /// Tab-separated text.
    Tsv,
}

impl fmt::Display for TabularFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Xlsx => "XLSX",
            Self::Xls => "XLS",
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
        };
        f.write_str(s)
    }
}

impl TabularFormat {
    /// Resolve a CKAN `format` field, a file extension or a MIME type.
    ///
    /// CKAN casing is inconsistent across the family — `CSV`, `csv` and `.XLSX` all occur —
    /// so matching is case- and dot-insensitive.
    ///
    /// # Errors
    ///
    /// [`TabularError::UnsupportedFormat`] for anything outside the spreadsheet allowlist.
    /// That includes PDF, which accounted for 419 of the national-catalog resources
    /// counted on 2026-08-01: a PDF is not a table, and its text is read by [`crate::extract_pdf_pages`],
    /// which does not go through this allowlist.
    pub fn parse(hint: &str) -> Result<Self, TabularError> {
        let normalised = hint
            .trim()
            .trim_start_matches('.')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();

        match normalised.as_str() {
            "xlsx" | "xlsm" | "vnd.openxmlformats-officedocument.spreadsheetml.sheet" => {
                Ok(Self::Xlsx)
            }
            "xls" | "vnd.ms-excel" => Ok(Self::Xls),
            "csv" => Ok(Self::Csv),
            "tsv" | "tab-separated-values" => Ok(Self::Tsv),
            _ => Err(TabularError::UnsupportedFormat {
                format: hint.trim().to_owned(),
            }),
        }
    }

    /// Whether the format is a compressed container needing bomb checks.
    #[must_use]
    pub fn is_archive(self) -> bool {
        matches!(self, Self::Xlsx)
    }

    /// Delimiter for the text formats.
    #[must_use]
    pub fn delimiter(self) -> Option<u8> {
        match self {
            Self::Csv => Some(b','),
            Self::Tsv => Some(b'\t'),
            Self::Xlsx | Self::Xls => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn ckan_format_casing_variants_all_resolve() {
        for hint in ["CSV", "csv", " Csv ", ".csv"] {
            assert_eq!(TabularFormat::parse(hint).unwrap(), TabularFormat::Csv);
        }
        for hint in ["XLSX", ".XLSX", "xlsx"] {
            assert_eq!(TabularFormat::parse(hint).unwrap(), TabularFormat::Xlsx);
        }
    }

    #[test]
    fn mime_types_resolve() {
        assert_eq!(
            TabularFormat::parse(
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            )
            .unwrap(),
            TabularFormat::Xlsx
        );
        assert_eq!(
            TabularFormat::parse("application/vnd.ms-excel").unwrap(),
            TabularFormat::Xls
        );
    }

    #[test]
    fn formats_outside_the_allowlist_are_refused() {
        // PDF is 419 resources on the national catalog; the table allowlist excludes it and
        // the separate `read_pdf_resource` path reads its text.
        for hint in ["PDF", "application/pdf", "ZIP", "GeoJSON", "DOC", "exe", ""] {
            assert!(
                TabularFormat::parse(hint).is_err(),
                "{hint} should not be accepted"
            );
        }
    }

    #[test]
    fn only_xlsx_needs_bomb_checks() {
        assert!(TabularFormat::Xlsx.is_archive());
        assert!(!TabularFormat::Xls.is_archive());
        assert!(!TabularFormat::Csv.is_archive());
    }
}

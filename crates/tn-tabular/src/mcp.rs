//! Mapping ingestion failures onto the MCP tool-error taxonomy.
//!
//! Enabled by the `mcp` feature, off by default — see `tn_http::mcp` for why
//! the mapping lives here rather than in `tn-mcp-common`.

use tn_mcp_common::{ToolErrorKind, ToolFailure};

use crate::error::TabularError;

impl From<TabularError> for ToolFailure {
    fn from(error: TabularError) -> Self {
        let message = error.to_string();

        // Every variant here is a property of the *file*, so all of them reach
        // the model rather than becoming opaque protocol errors. None is
        // retryable: the same bytes will fail the same way.
        let kind = match &error {
            TabularError::UnsupportedFormat { .. }
            | TabularError::Malformed { .. }
            | TabularError::NoSuchSheet { .. }
            | TabularError::Empty => ToolErrorKind::UnsupportedResource,
            TabularError::InputTooLarge { .. } | TabularError::DecompressionBomb { .. } => {
                ToolErrorKind::BudgetExceeded
            }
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
            TabularError::Empty => failure.suggesting(
                "The file parsed but held no rows. The resource may be a placeholder; check \
                 the dataset for a populated resource.",
            ),
            _ => failure,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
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
}

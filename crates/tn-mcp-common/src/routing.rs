//! Which tool reads a resource of a given format: one table, one set of sentences (#266).
//!
//! The advice that follows "this resource is not in the DataStore" decides the model's next
//! call. It was written in three places (the catalogue's access hint, the not-queryable
//! answer of `query_tabular_dataset` and the tabular reader's unsupported-format
//! suggestion), and they disagreed about PDF. Each now calls [`next_step`] or
//! [`unsupported_format_suggestion`], which read the same table, and a test in each crate
//! compares them for every format.

/// The formats `read_tabular_resource` reads, uppercase.
pub const TABULAR_FORMATS: &[&str] = &["CSV", "TSV", "XLSX", "XLS"];

/// The tool that reads a spreadsheet or delimited file.
pub const TABULAR_TOOL: &str = "read_tabular_resource";

/// The tool that reads the text of a PDF.
pub const PDF_TOOL: &str = "read_pdf_resource";

/// What can be done with a resource that is not in the DataStore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadRoute<'a> {
    /// Download and parse it as a table: [`TABULAR_TOOL`].
    Tabular,
    /// Read its text: [`PDF_TOOL`] or `fetch`.
    Pdf,
    /// Declared in a format no tool reads (GeoJSON, ZIP, DOC, ...), as the portal wrote it.
    Unreadable(&'a str),
    /// No format declared, or a blank one.
    Undeclared,
}

/// The route for a declared format. The one table: case and surrounding space are ignored,
/// an empty string is no format, and a format not listed is [`ReadRoute::Unreadable`].
#[must_use]
pub fn route(format: Option<&str>) -> ReadRoute<'_> {
    let Some(format) = format.map(str::trim).filter(|f| !f.is_empty()) else {
        return ReadRoute::Undeclared;
    };
    if TABULAR_FORMATS
        .iter()
        .any(|f| f.eq_ignore_ascii_case(format))
    {
        ReadRoute::Tabular
    } else if format.eq_ignore_ascii_case("PDF") {
        ReadRoute::Pdf
    } else {
        ReadRoute::Unreadable(format)
    }
}

/// The sentence that tells a caller what to do with a resource that is not in the DataStore.
///
/// `resource_id` is written into the sentence when given and read as "this resource_id"
/// otherwise. An unreadable format is written as given, so the caller cleans it first when
/// it is portal text. The unreachable-host case is decided before the format and is not
/// here.
#[must_use]
pub fn next_step(route: ReadRoute<'_>, resource_id: Option<&str>) -> String {
    let with = resource_id.map_or_else(
        || "this resource_id".to_owned(),
        |id| format!("resource_id `{id}`"),
    );
    match route {
        ReadRoute::Tabular => match resource_id {
            None => format!(
                "Not in the DataStore, but the file is machine-readable: use `{TABULAR_TOOL}` \
                 to download and parse it."
            ),
            Some(_) => format!(
                "Not in the DataStore, but the file is machine-readable: use `{TABULAR_TOOL}` \
                 with {with} to download and parse it."
            ),
        },
        ReadRoute::Pdf => format!(
            "PDF: use `{PDF_TOOL}` with {with} to read its text, page by page, or `fetch` on \
             the resource's id. A scanned PDF with no text layer is refused with the reason; \
             it holds no rows to read either way."
        ),
        ReadRoute::Unreadable(format) => format!(
            "Format `{format}` is neither DataStore-queryable nor a supported tabular file, \
             so rows cannot be read here. The download URL is provided as-is."
        ),
        ReadRoute::Undeclared => "The portal declares no format for this resource, so it cannot \
             be parsed without downloading it blind. Treat the URL as a plain download."
            .to_owned(),
    }
}

/// The suggestion that goes with a refusal of an unsupported format by the tabular reader.
#[must_use]
pub fn unsupported_format_suggestion() -> String {
    format!(
        "Only {} can be read as a table (`{TABULAR_TOOL}`). A PDF resource is read as text \
         (`{PDF_TOOL}`, or `fetch` on its id). GeoJSON and other formats are not parsed by \
         this server: check the dataset for another resource in a readable format, or give \
         the user the download link.",
        TABULAR_FORMATS
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The suggestion that goes with a refusal of a non-PDF resource by the PDF reader: the
/// tabular formats go to the tabular tool.
#[must_use]
pub fn not_a_pdf_suggestion() -> String {
    format!(
        "Use `{TABULAR_TOOL}` for {} resources.",
        TABULAR_FORMATS.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every format and spelling goes to one route, whatever its case or spacing.
    #[test]
    fn one_table_routes_every_format() {
        for (format, expected) in [
            (Some("CSV"), ReadRoute::Tabular),
            (Some(" tsv "), ReadRoute::Tabular),
            (Some("xlsx"), ReadRoute::Tabular),
            (Some("XLS"), ReadRoute::Tabular),
            (Some("pdf"), ReadRoute::Pdf),
            (Some("GeoJSON"), ReadRoute::Unreadable("GeoJSON")),
            (Some("ZIP"), ReadRoute::Unreadable("ZIP")),
            (Some(""), ReadRoute::Undeclared),
            (Some("  "), ReadRoute::Undeclared),
            (None, ReadRoute::Undeclared),
        ] {
            assert_eq!(route(format), expected, "{format:?}");
        }
    }

    /// Only the two reading tools are ever named, each for its own formats.
    #[test]
    fn each_sentence_names_only_the_tool_for_its_route() {
        for id in [None, Some("res-1")] {
            let tabular = next_step(ReadRoute::Tabular, id);
            assert!(tabular.contains(TABULAR_TOOL) && !tabular.contains(PDF_TOOL));
            let pdf = next_step(ReadRoute::Pdf, id);
            assert!(pdf.contains(PDF_TOOL) && !pdf.contains(TABULAR_TOOL));
            for other in [
                next_step(ReadRoute::Unreadable("ZIP"), id),
                next_step(ReadRoute::Undeclared, id),
            ] {
                assert!(!other.contains(TABULAR_TOOL) && !other.contains(PDF_TOOL));
            }
        }
        assert!(next_step(ReadRoute::Pdf, Some("res-1")).contains("`res-1`"));
    }

    /// The tabular reader's refusal lists exactly the table's formats and points a PDF to
    /// the PDF tool.
    #[test]
    fn the_refusal_agrees_with_the_table() {
        let text = unsupported_format_suggestion();
        for format in TABULAR_FORMATS {
            assert!(text.contains(format), "{text}");
        }
        assert!(text.contains(PDF_TOOL) && text.contains(TABULAR_TOOL));
        assert!(!text.contains("cannot be parsed"));
    }

    /// Every format of the table is routed to the tabular tool by all three sentences, and
    /// the PDF reader's refusal lists the same formats.
    #[test]
    fn every_table_format_gets_advice_naming_its_tool() {
        let refusal = not_a_pdf_suggestion();
        for format in TABULAR_FORMATS {
            let found = route(Some(format));
            assert_eq!(found, ReadRoute::Tabular, "{format}");
            assert!(next_step(found, None).contains(TABULAR_TOOL), "{format}");
            assert!(refusal.contains(format), "{refusal}");
        }
    }
}

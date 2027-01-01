//! Text extraction from PDF resources.
//!
//! # Why this exists, and why it took a measurement first
//!
//! `KNOWN-LIMITATIONS.md` carried "419 PDF resources are not readable in v1" as
//! the family's largest coverage gap. That is a true statement that does not
//! answer the only question worth asking: *could* they be read?
//!
//! A PDF with a text layer extracts mechanically. A PDF that is a scanned image
//! does not — a reader over one returns nothing, or the handful of stray
//! characters that survive, which reads as data and is worse than nothing.
//! Whether to build this therefore depends on a proportion, so the proportion
//! was measured before any dependency was added
//! (`crates/tn-ckan-server/tests/pdf_survey.rs`):
//!
//! ```text
//! 29 sampled national-catalog PDFs: 28 with a text layer, 1 scanned — 96%
//! ```
//!
//! Hence this module. The 4% is not ignored: a PDF that yields no text is
//! **refused with a reason**, never returned as an empty success.
//!
//! # What this deliberately does not do
//!
//! No OCR. A scanned page needs a different tool, a much larger dependency and
//! a quality conversation this project has not had; pretending otherwise by
//! returning blank pages would hide the gap rather than close it.
//!
//! No layout or table reconstruction. The text comes out in the order the producer drew
//! it, with a space wherever the page shows a gap (`pdf_text`), so two numbers of a row
//! stay two numbers. A PDF table is a visual arrangement, not a structure, and inferring
//! one would produce rows nobody can check against the source.

use std::borrow::Cow;
use std::collections::BTreeMap;

use lopdf::Document;

use crate::limits::IngestLimits;
use crate::pdf_guard::{self, Meter, PagePlan, Refusal};
use crate::pdf_text::PageText;
use crate::{pdf_digits, pdf_letters, pdf_widths};

/// Why a PDF could not be read.
///
/// Separate from [`crate::TabularError`] on purpose: a PDF is not a tabular
/// format, and forcing it into `TabularError::Malformed { format, .. }` would
/// require inventing a `TabularFormat::Pdf` that no parser here accepts — a
/// variant whose only job is to be rejected.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PdfError {
    /// The input exceeded the byte cap before parsing began.
    #[error("PDF is {actual_bytes} bytes, over the {limit_bytes} byte cap")]
    TooLarge {
        /// Observed size.
        actual_bytes: u64,
        /// The cap.
        limit_bytes: u64,
    },

    /// The bytes are not a PDF, or the parser could not read them.
    #[error("could not read PDF: {detail}")]
    Malformed {
        /// What went wrong.
        detail: String,
    },

    /// The document would expand past the decompression budget, or is built to cost more
    /// to check than any real document; refused before the parser inflated anything.
    #[error("PDF refused before parsing: {reason}")]
    DecompressionBomb {
        /// What the check found, in a sentence.
        reason: String,
    },

    /// The document is encrypted and indexed by a cross-reference stream.
    ///
    /// lopdf decrypts such a file while it loads it and, in the same step, inflates every
    /// object stream the cross-reference stream points into, with no limit and no point at
    /// which a check can run. Its streams are ciphertext until then, so their size cannot
    /// be measured beforehand either. Refused unread rather than read on trust.
    #[error(
        "this PDF is encrypted and indexes its objects with a cross-reference stream, so \
         the parser would decrypt and inflate its object streams before their size could \
         be checked; it is not read. The file itself is at the resource's download URL."
    )]
    EncryptedObjectStreams,

    /// The document parses and holds no text.
    ///
    /// A distinct variant rather than an empty success, because "this document
    /// is a photograph" and "this document is empty" are different answers and
    /// only one of them has a next step.
    #[error(
        "this PDF has {pages} page(s) and no text layer — it is a scanned image. \
         Reading it needs OCR, which this server does not do; the file itself is at \
         the resource's download URL."
    )]
    NoTextLayer {
        /// How many pages the scan holds.
        pages: usize,
    },

    /// The document has text, and its fonts do not say which letters it is, or say it wrongly.
    #[error(
        "this PDF has {pages} page(s) of text in fonts that do not say which letters they \
         draw, or name the wrong ones. It cannot be read here: even its figures could come out \
         wrong. A person can read it: the file itself is at the resource's download URL."
    )]
    UnreadableFonts {
        /// How many pages the document has.
        pages: usize,
    },
}

/// Text extracted from one PDF.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PdfText {
    /// Pages, in document order from [`Self::first_page`], each already trimmed.
    ///
    /// Blank pages are kept. A document whose page 3 is a full-page photograph
    /// has an empty page 3, and dropping it would silently renumber everything
    /// after it.
    pub pages: Vec<String>,
    /// The number of the first page in [`Self::pages`], from 1.
    pub first_page: usize,
    /// Pages the document holds in total.
    pub total_pages: usize,
    /// Whether pages after the window remain unread.
    pub truncated: bool,
    /// Pages left unread because parsing them would cost too much, numbered from 1.
    ///
    /// Each is present in [`Self::pages`] as an empty page, so the numbering holds. The
    /// parser holds about six hundred bytes for each drawing operation, so a page whose
    /// content, with the forms it draws and the fonts it uses, would hold more than
    /// [`Self::page_limit_bytes`] is skipped rather than allowed to take the process's
    /// memory; a map or an engraved drawing is the usual case.
    pub skipped_pages: Vec<u32>,
    /// Pages the parser failed on, numbered from 1, each present in [`Self::pages`] as an
    /// empty page. Only pages it was asked to read are here.
    pub failed_pages: Vec<u32>,
    /// Pages whose Arabic is in another order than in the file: the one it is read in, by
    /// [`tn_mcp_common::reading_order`].
    pub turned_pages: Vec<u32>,
    /// Pages with words that no one can read, and how many. In [`Self::pages`] these words are
    /// [`tn_mcp_common::UNREADABLE`].
    pub unreadable_words: Vec<(u32, usize)>,
    /// Pages with words that lack a letter, because their font does not name it, and how many.
    /// In [`Self::pages`] each gap is [`tn_mcp_common::MISSING_LETTER`].
    pub words_with_gaps: Vec<(u32, usize)>,
    /// What reading one page may hold, in bytes.
    pub page_limit_bytes: u64,
    /// Pages whose text was extracted: the window asked for, and the first few pages read
    /// only to tell a text document from a scan ([`SCAN_SAMPLE_PAGES`]).
    ///
    /// Never more than the window plus that sample, however long the document is: a page
    /// outside both costs a count in [`Self::total_pages`] and nothing else.
    pub pages_parsed: usize,
}

impl PdfText {
    /// What holding this costs, for the byte budget of a cache: its text. The lists of pages
    /// are a few bytes each.
    #[must_use]
    pub fn approximate_bytes(&self) -> usize {
        self.pages.iter().map(String::len).sum()
    }
}

/// A page with fewer than this many non-whitespace characters is not text.
///
/// Scanned pages are not always perfectly empty: a header stamp or a page
/// number may be a real text object over the image. Counting those as "this
/// document has text" would return three characters and call it a document.
const MIN_CHARS_PER_PAGE: usize = 24;

/// How many pages from the start of the document are read, whatever window was asked for,
/// to tell a scan from a text document. A scan is a scan on its first pages; reading every
/// page to learn it took 28 s on an 8,000-page file asked for ten pages (#208).
pub const SCAN_SAMPLE_PAGES: usize = 8;

/// A page's text is cut at the cell cap, and the writer stops a little past it so leading
/// whitespace, which the trim removes, cannot eat into what is kept.
const PAGE_SLACK_BYTES: usize = 4_096;

/// Whether a page of extracted text reads as text: at least 24 characters that are not
/// whitespace. A page below that is a scanned image, a drawing or a blank page, and reads
/// as nothing without OCR.
///
/// ```
/// use tn_tabular::pdf_page_reads_as_text;
///
/// // A stamp or a page number over a scanned image is not a page of text.
/// assert!(!pdf_page_reads_as_text(&"x ".repeat(23)));
/// assert!(pdf_page_reads_as_text(&"x ".repeat(24)));
/// ```
#[must_use]
pub fn reads_as_text(page: &str) -> bool {
    page.chars().filter(|c| !c.is_whitespace()).count() >= MIN_CHARS_PER_PAGE
}

/// Extract text, or say why there is none.
///
/// # Errors
///
/// - [`PdfError::TooLarge`] when the input exceeds `limits.max_input_bytes`.
/// - [`PdfError::Malformed`] when the bytes are not a PDF, or the parser cannot
///   read them.
/// - [`PdfError::NoTextLayer`] when the document parses but carries no text.
/// - [`PdfError::UnreadableFonts`] when it carries text that its fonts do not let anyone read.
///   [`PdfError::NoTextLayer`] is the scanned-image case, and it is an error on purpose: an empty
///   success would be indistinguishable from an empty document.
pub fn extract_text(bytes: &[u8], limits: &IngestLimits) -> Result<PdfText, PdfError> {
    extract_pages(bytes, limits, 1)
}

/// Extract text from page `first_page` on, numbered from 1, or say why there is none.
///
/// The whole document is checked by the guard, and judged a scan or not from the pages
/// asked for and the first [`SCAN_SAMPLE_PAGES`] — a scan is a scan on its first pages. Only
/// those pages are extracted ([`PdfText::pages_parsed`]), so a long report can be read past
/// its first [`IngestLimits::max_rows`] pages (TOOL-20) at the cost of the window, not of the
/// document. A `first_page` past the last
/// page returns no pages, with [`PdfText::total_pages`] saying how many there are; 0 is
/// read as 1.
///
/// # Errors
///
/// As [`extract_text`].
pub fn extract_pages(
    bytes: &[u8],
    limits: &IngestLimits,
    first_page: usize,
) -> Result<PdfText, PdfError> {
    let first_page = first_page.max(1);
    let checked = check(bytes, limits)?;

    // The most one page may keep, and the most the whole document may keep: what is written
    // is bounded as it is written, not cut after a font map has multiplied it (#208).
    let page_cap = limits.max_cell_bytes.max(1_024);
    let window = Window {
        first: first_page,
        count: limits.max_rows.max(1),
        page_cap,
        document_cap: usize::try_from(limits.max_uncompressed_bytes).unwrap_or(usize::MAX),
    };

    // A page the parser panics on is caught where it is read. This catches the rest, such as
    // loading the file, and the unwind becomes the error it is: a file it cannot read.
    let (read, plan) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_pages(checked, &window)
    }))
    .map_err(|_| parser_failed())??;

    let total_pages = read.total_pages;
    // `max_rows` doubles as the page cap: both answer "how much of this may
    // reach the model", and a second knob for the same question is a second
    // thing to get out of step.
    let skip = first_page - 1;
    let readable = read
        .texts
        .values()
        .filter(|page| reads_as_text(&page.replace(tn_mcp_common::UNREADABLE, "")))
        .count();

    if readable == 0 {
        // A scan, unless some pages were never read: then it is not known to be one.
        if plan.too_large.is_empty() {
            if !read.failed.is_empty() {
                return Err(parser_failed());
            }
            if !read.unreadable.is_empty() {
                return Err(PdfError::UnreadableFonts { pages: total_pages });
            }
            return Err(PdfError::NoTextLayer { pages: total_pages });
        }
        return Err(refused(Refusal::PageTooLarge {
            page_budget: plan.page_budget,
        }));
    }

    if misread(&read) {
        return Err(PdfError::UnreadableFonts { pages: total_pages });
    }

    let mut kept: Vec<String> = Vec::new();
    for number in first_page..=total_pages.min(skip.saturating_add(window.count)) {
        let Some(page) = read.texts.get(&number) else {
            break;
        };
        kept.push(finish_page(page, read.cut.contains(&number), page_cap));
    }
    let truncated = total_pages > skip.saturating_add(kept.len());

    Ok(PdfText {
        pages: kept,
        first_page,
        total_pages,
        truncated,
        skipped_pages: plan.too_large.into_iter().collect(),
        failed_pages: read.failed,
        turned_pages: read.turned,
        unreadable_words: read.unreadable,
        words_with_gaps: read.with_gaps,
        page_limit_bytes: plan.page_budget,
        pages_parsed: read.parsed,
    })
}

/// Whether the fonts of a document keep its text from being read, although some of it looks like
/// words: more than half of the words lack letters, or a tenth of the Arabic ones hold a sign where
/// Arabic never puts it.
///
/// Measured on 167 PDFs, most of them from the ministries of finance and energy and the
/// agriculture observatory. The five finance laws with a wrong map have such a sign in 16 to 37 Arabic
/// words of 100, and no other file in more than two. The file for 2017 lacks letters in more than
/// half of its words, and no other in more than 41 of 100.
fn misread(read: &Read) -> bool {
    const A_SAMPLE: usize = 20;
    let (mut arabic, mut misplaced, mut words) = (0, 0, 0);
    for page in read.texts.values() {
        let (of_page, wrong) = tn_mcp_common::letters_out_of_place(page);
        arabic += of_page;
        misplaced += wrong;
        words += page
            .replace(tn_mcp_common::UNREADABLE, "")
            .split_whitespace()
            .count();
    }
    let count = |pages: &[(u32, usize)]| pages.iter().map(|(_, words)| words).sum::<usize>();
    let unreadable = count(&read.unreadable);
    let lacking = unreadable + count(&read.with_gaps);
    (arabic >= A_SAMPLE && misplaced * 10 >= arabic)
        || (lacking >= A_SAMPLE && lacking * 2 > words + unreadable)
}

/// A file the guard let through, with what is left of its budget.
pub(crate) struct Checked<'a> {
    /// The file, with the data of its pictures overwritten.
    bytes: Cow<'a, [u8]>,
    encrypted: bool,
    meter: Meter,
    budget: u64,
}

/// The checks every reader of a PDF starts with, before the parser sees the file.
pub(crate) fn check<'a>(bytes: &'a [u8], limits: &IngestLimits) -> Result<Checked<'a>, PdfError> {
    if bytes.len() as u64 > limits.max_input_bytes {
        return Err(PdfError::TooLarge {
            actual_bytes: bytes.len() as u64,
            limit_bytes: limits.max_input_bytes,
        });
    }
    // Checked before handing anything to the parser: a mislabelled resource is
    // the normal case in this family, and `%PDF` is the cheapest way to know.
    if !bytes.starts_with(b"%PDF") {
        return Err(PdfError::Malformed {
            detail: "not a PDF: the file does not begin with `%PDF`".to_owned(),
        });
    }

    // Spent on the raw bytes first: lopdf inflates the cross-reference stream and every
    // object stream while it loads, with no limit, so the budget has to be spent before
    // it is called at all. See `pdf_guard` for what this covers and how.
    //
    // Pictures are overwritten before either looks: they hold no text, and the file that is
    // measured has to be the file that is read.
    let bytes = pdf_guard::blank_pictures(bytes).map_err(refused)?;
    let budget = limits.max_uncompressed_bytes;
    let mut meter = Meter::new(budget);
    let structure =
        pdf_guard::scan_raw(&bytes, &mut meter, limits.max_parsed_bytes).map_err(refused)?;
    if structure.encrypted && structure.xref_stream {
        return Err(PdfError::EncryptedObjectStreams);
    }
    Ok(Checked {
        bytes,
        encrypted: structure.encrypted,
        meter,
        budget,
    })
}

/// The parser unwound where no single page is to blame.
pub(crate) fn parser_failed() -> PdfError {
    PdfError::Malformed {
        detail: "the PDF parser failed on this file".to_owned(),
    }
}

/// What a read keeps of a document, and how it was asked for.
struct Window {
    /// First page wanted, from 1.
    first: usize,
    /// Pages wanted.
    count: usize,
    /// What one page may keep, in bytes.
    page_cap: usize,
    /// What the pages of the window may keep between them, in bytes.
    document_cap: usize,
}

/// The pages a read extracted.
struct Read {
    /// The document's page count, as its page tree gives it.
    total_pages: usize,
    /// Pages extracted: the window, and the pages read to tell a scan from a text document.
    texts: BTreeMap<usize, String>,
    /// Pages whose text stopped at the writer's cap.
    cut: Vec<usize>,
    /// Extractions started, empty pages left unread by the guard not counted.
    parsed: usize,
    /// Pages the parser failed on, from 1.
    failed: Vec<u32>,
    /// As in [`PdfText`].
    turned: Vec<u32>,
    unreadable: Vec<(u32, usize)>,
    with_gaps: Vec<(u32, usize)>,
}

/// A page as the caller reads it: trimmed, and cut at the cell cap with a marker.
fn finish_page(text: &str, writer_stopped: bool, page_cap: usize) -> String {
    let mut page = truncate_chars(text.trim(), page_cap);
    if writer_stopped && !page.ends_with(TRUNCATION_MARKER) {
        page.push_str(TRUNCATION_MARKER);
    }
    page
}

/// What a cut page ends with.
const TRUNCATION_MARKER: &str = "\n[… page truncated]";

/// Load, decrypt and read the pages asked for, measuring what the raw scan could not see.
///
/// This is `pdf_extract::extract_text_from_mem_by_pages` taken apart, so a check can sit
/// between its steps. Only the pages of the window are extracted, with the first
/// [`SCAN_SAMPLE_PAGES`] pages beside them to tell a scan from a text document; the page
/// count comes from the page tree, which is read once. A page too large to parse is not
/// handed to pdf-extract at all, and the returned [`PagePlan`] names it. A page that fails
/// to extract is left empty and named in [`Read::failed`], and the others are read.
///
/// # Encrypted documents
///
/// lopdf 0.42 decrypts with the empty password while it loads, so the raw scan saw only
/// ciphertext. A file that would make that load inflate object streams was refused before
/// this point ([`PdfError::EncryptedObjectStreams`]); for the rest, every stream is
/// measured from lopdf's own decrypted objects before any page is read.
fn read_pages(checked: Checked<'_>, window: &Window) -> Result<(Read, PagePlan), PdfError> {
    let Loaded { doc, plan, .. } = load(checked)?;

    let total_pages = doc.get_pages().len();
    let last_wanted = window.first.saturating_add(window.count - 1);
    let wanted = |number: usize| {
        number <= SCAN_SAMPLE_PAGES || (window.first..=last_wanted).contains(&number)
    };
    let mut read = Read {
        total_pages,
        texts: BTreeMap::new(),
        cut: Vec::new(),
        parsed: 0,
        failed: Vec::new(),
        turned: Vec::new(),
        unreadable: Vec::new(),
        with_gaps: Vec::new(),
    };
    let mut kept: usize = 0;
    for number in 1..=total_pages {
        if !wanted(number) {
            // Between the sample and the window nothing is read; past the window, nothing is.
            if number > last_wanted.max(SCAN_SAMPLE_PAGES) {
                break;
            }
            continue;
        }
        let in_window = (window.first..=last_wanted).contains(&number);
        if in_window && kept >= window.document_cap {
            // The pages of the window have kept all they may; the rest are left unread.
            if number > SCAN_SAMPLE_PAGES {
                break;
            }
            continue;
        }
        let page_num = u32::try_from(number).unwrap_or(u32::MAX);
        if plan.too_large.contains(&page_num) {
            read.texts.insert(number, String::new());
            continue;
        }
        let mut page = PageText::new(window.page_cap.saturating_add(PAGE_SLACK_BYTES));
        // pdf-extract has dozens of `panic!`, `unwrap` and `expect` sites, and a 638-byte PDF
        // whose font names an unknown encoding reaches one. It costs that page alone.
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pdf_extract::output_doc_page(&doc, &mut page, page_num)
        }));
        read.parsed += 1;
        if !matches!(outcome, Ok(Ok(()))) && !page.stopped {
            read.failed.push(page_num);
            read.texts.insert(number, String::new());
            continue;
        }
        let page = page.finish();
        if page.stopped {
            read.cut.push(number);
        }
        if page.turned {
            read.turned.push(page_num);
        }
        let readable = tn_mcp_common::readable(&page.text);
        if readable.unreadable > 0 {
            read.unreadable.push((page_num, readable.unreadable));
        }
        if readable.with_gaps > 0 {
            read.with_gaps.push((page_num, readable.with_gaps));
        }
        let text = readable.text.into_owned();
        if in_window {
            kept = kept.saturating_add(text.len().min(window.page_cap));
        }
        read.texts.insert(number, text);
    }
    Ok((read, plan))
}

/// A document ready to be read page by page.
pub(crate) struct Loaded {
    pub(crate) doc: Document,
    pub(crate) plan: PagePlan,
    pub(crate) meter: Meter,
}

/// Parse and decrypt the file, correct the widths, digits and letters of its fonts, and measure its pages.
pub(crate) fn load(checked: Checked<'_>) -> Result<Loaded, PdfError> {
    let Checked {
        bytes,
        encrypted,
        mut meter,
        budget,
    } = checked;
    let malformed = |e: lopdf::Error| PdfError::Malformed {
        detail: format!("the PDF could not be parsed: {e}"),
    };
    let mut doc = Document::load_mem(&bytes).map_err(malformed)?;
    drop(bytes);
    // What pdf-extract does: a document lopdf could not open with the empty password is
    // tried once more, and fails with the reason.
    if doc.is_encrypted() {
        doc.decrypt("").map_err(malformed)?;
    }
    if encrypted {
        pdf_guard::check_loaded_streams(&doc, &mut meter).map_err(refused)?;
    }
    pdf_widths::write_out_ranges(&mut doc, &mut meter).map_err(refused)?;
    pdf_digits::name_by_code(&mut doc, &mut meter).map_err(refused)?;
    pdf_letters::name_letters(&mut doc, &mut meter).map_err(refused)?;
    let plan = pdf_guard::check_pages(&doc, budget).map_err(refused)?;
    Ok(Loaded { doc, plan, meter })
}

/// A budget refusal as the error the caller reads.
pub(crate) fn refused(refusal: Refusal) -> PdfError {
    PdfError::DecompressionBomb {
        reason: refusal.describe(),
    }
}

/// Cut a string to at most `max` bytes without splitting a character.
///
/// Byte-based because the limit is about payload size, char-boundary-aware
/// because these documents are French and Arabic and slicing mid-codepoint
/// would panic.
fn truncate_chars(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = text[..end].to_owned();
    out.push_str("\n[… page truncated]");
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_file_that_is_not_a_pdf_is_refused_before_the_parser_sees_it() {
        let limits = IngestLimits::default();
        for bytes in [&b"PK\x03\x04not a pdf"[..], b"<html>", b"", b"%PD"] {
            let error = extract_text(bytes, &limits).unwrap_err();
            assert!(
                error.to_string().contains("not a PDF"),
                "{bytes:?} gave {error}"
            );
        }
    }

    #[test]
    fn an_oversized_input_is_refused_by_size_not_by_parsing_it() {
        let limits = IngestLimits::default().with_max_rows(1);
        let huge = vec![b'%'; (limits.max_input_bytes + 1) as usize];
        let error = extract_text(&huge, &limits).unwrap_err();
        assert!(matches!(error, PdfError::TooLarge { .. }), "{error}");
    }

    #[test]
    fn a_page_with_a_stray_stamp_does_not_count_as_text() {
        // The guard that matters for the scanned case: a scanned page often
        // carries a page number or a header as a real text object. Three
        // characters is not a document.
        assert!("12".chars().filter(|c| !c.is_whitespace()).count() < MIN_CHARS_PER_PAGE);
        assert!(
            "Ministère de l'Agriculture — rapport annuel"
                .chars()
                .filter(|c| !c.is_whitespace())
                .count()
                >= MIN_CHARS_PER_PAGE
        );
    }

    #[test]
    fn truncation_never_splits_a_character() {
        // These documents are French and Arabic; slicing mid-codepoint panics.
        let text = "é".repeat(100);
        for max in 1..40 {
            let out = truncate_chars(&text, max);
            assert!(out.is_char_boundary(0));
            // Round-trips as valid UTF-8, which is the whole claim.
            assert_eq!(out, String::from_utf8(out.clone().into_bytes()).unwrap());
        }
        let arabic = "وزارة الفلاحة ".repeat(50);
        assert!(!truncate_chars(&arabic, 25).is_empty());
    }

    #[test]
    fn short_text_is_returned_unchanged() {
        assert_eq!(truncate_chars("short", 100), "short");
    }
}

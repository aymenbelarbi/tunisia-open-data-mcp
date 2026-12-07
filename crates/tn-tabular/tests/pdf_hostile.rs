//! PDFs built to hurt the reader, each refused as a property of the file (SEC-02, CODE-02).
//!
//! Every test here was run against the reader as it was before the budget, and failed
//! there: the panic was never answered, and each bomb was inflated in full.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use common::{Builder, flate, save, show, win_ansi, zlib_spaces};
use lopdf::{Object, dictionary};
use tn_tabular::{IngestLimits, PdfError, extract_pdf_text};

/// A budget small enough that a bomb a test can build in milliseconds is past it.
fn one_mib_budget() -> IngestLimits {
    IngestLimits {
        max_uncompressed_bytes: 1 << 20,
        ..IngestLimits::default()
    }
}

fn expect_bomb(result: Result<tn_tabular::PdfText, PdfError>) -> String {
    match result {
        Err(PdfError::DecompressionBomb { reason }) => reason,
        Err(other) => panic!("expected DecompressionBomb, got the error {other}"),
        Ok(text) => panic!(
            "expected DecompressionBomb, got {} page(s) of text",
            text.pages.len()
        ),
    }
}

#[test]
fn a_parser_panic_is_a_readable_error() {
    let mut pdf = Builder::new();
    pdf.bogus_encoding_font("F1");
    pdf.page(show("F1", win_ansi("Ministère de l'Agriculture"), false));
    let bytes = pdf.bytes();

    match extract_pdf_text(&bytes, &IngestLimits::default()) {
        Err(PdfError::Malformed { detail }) => {
            assert!(detail.contains("parser failed"), "{detail}");
        }
        other => panic!("expected the panic as Malformed, got {other:?}"),
    }
}

#[test]
fn an_inflating_stream_is_refused_under_budget() {
    let mut pdf = Builder::new();
    let bomb = pdf.stream(flate(), zlib_spaces(16));
    pdf.page_with_contents(Object::Reference(bomb));
    let bytes = pdf.bytes();
    assert!(bytes.len() < 64 * 1024, "the bomb is {} bytes", bytes.len());

    let reason = expect_bomb(extract_pdf_text(&bytes, &one_mib_budget()));
    assert!(reason.contains("1048576 bytes"), "{reason}");
}

/// The audit's shape at full size: about a megabyte that inflates to a gibibyte.
///
/// Through the old path this aborted the process (`memory allocation of 1073741893 bytes
/// failed`). Refused here with the default budget, it must cost a small fraction of what it
/// asks for. Linux only, because peak memory is read from `/proc/self/status`.
#[cfg(target_os = "linux")]
#[test]
fn a_gibibyte_bomb_is_refused_in_bounded_memory() {
    let mut pdf = Builder::new();
    let bomb = pdf.stream(flate(), zlib_spaces(1024));
    pdf.page_with_contents(Object::Reference(bomb));
    let bytes = pdf.bytes();
    assert!(bytes.len() < 2 << 20, "the bomb is {} bytes", bytes.len());

    expect_bomb(extract_pdf_text(&bytes, &IngestLimits::default()));

    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak_kib: u64 = status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .expect("VmHWM in /proc/self/status");
    assert!(
        peak_kib < 300 * 1024,
        "refusing a 1 GiB bomb peaked at {peak_kib} KiB"
    );
}

#[test]
fn an_object_stream_bomb_is_refused_before_lopdf_loads_it() {
    // lopdf expands every object stream while it loads, before any page is read.
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    pdf.page(show("F1", win_ansi("Ministère de l'Agriculture"), false));
    let mut dict = flate();
    // See `as_object_stream` for why it is not called ObjStm yet.
    dict.set("Type", "ObjStX");
    dict.set("N", 1);
    dict.set("First", 4);
    pdf.stream(dict, zlib_spaces(16));
    let bytes = as_object_stream(pdf.bytes());

    expect_bomb(extract_pdf_text(&bytes, &one_mib_budget()));
}

#[test]
fn a_cross_reference_stream_bomb_is_refused_before_lopdf_parses_the_xref() {
    // lopdf inflates the cross-reference stream while it reads the xref, before any hook
    // on its loader could run. Written by hand: the file is only an xref stream.
    let bomb = zlib_spaces(16);
    let mut bytes = b"%PDF-1.5\n".to_vec();
    let offset = bytes.len();
    bytes.extend_from_slice(
        format!(
            "1 0 obj\n<< /Type /XRef /Size 2 /W [1 1 1] /Filter /FlateDecode /Length {} >>\nstream\n",
            bomb.len()
        )
        .as_bytes(),
    );
    bytes.extend_from_slice(&bomb);
    bytes
        .extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{offset}\n%%EOF\n").as_bytes());

    expect_bomb(extract_pdf_text(&bytes, &one_mib_budget()));
}

#[test]
fn a_filter_chain_is_followed_to_its_end() {
    // ASCII85 around Flate: the raw bytes are printable text, so a scan that only tried
    // zlib on them would see nothing to inflate.
    let inner = zlib_spaces(16);
    let mut encoded = ascii85(&inner);
    encoded.extend_from_slice(b"~>");
    let mut pdf = Builder::new();
    let bomb = pdf.stream(
        dictionary! { "Filter" => vec!["ASCII85Decode".into(), "FlateDecode".into()] },
        encoded,
    );
    pdf.page_with_contents(Object::Reference(bomb));
    let bytes = pdf.bytes();

    expect_bomb(extract_pdf_text(&bytes, &one_mib_budget()));
}

#[test]
fn one_stream_listed_many_times_is_charged_each_time() {
    // 1 KiB of content listed 64 times: the raw scan sees 1 KiB once, and lopdf would join
    // 64 KiB into one buffer for the page, past its 16 KiB share of a 1 MiB budget. The
    // page is skipped; counted once, it would have been read.
    let mut compress = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut compress, &vec![b' '; 1 << 10]).unwrap();
    let small = compress.finish().unwrap();
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let id = pdf.stream(flate(), small);
    pdf.page_with_contents(Object::Array(vec![Object::Reference(id); 64]));
    let bytes = pdf.bytes();

    let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("page 1 still reads");
    assert_eq!(text.skipped_pages, vec![2]);
}

/// The same document, set to be written with a classic `xref` table.
///
/// lopdf writes a cross-reference *stream* by default, which is the structure the next
/// tests are about, so the controls ask for a table explicitly.
fn classic(mut doc: lopdf::Document) -> lopdf::Document {
    doc.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;
    doc
}

/// A document encrypted for viewing with the empty password, as owner-restricted PDFs are.
fn encrypted(mut doc: lopdf::Document) -> lopdf::Document {
    doc.trailer.set(
        "ID",
        vec![
            Object::string_literal(b"0123456789abcdef".to_vec()),
            Object::string_literal(b"0123456789abcdef".to_vec()),
        ],
    );
    let state = lopdf::EncryptionState::try_from(lopdf::EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: "",
        key_length: 128,
        permissions: lopdf::Permissions::default(),
    })
    .unwrap();
    doc.encrypt(&state).unwrap();
    doc
}

fn readable_page(pdf: &mut Builder) {
    pdf.helvetica("F1");
    pdf.page(show(
        "F1",
        win_ansi("Ministère de l'Agriculture — rapport annuel 2024"),
        false,
    ));
}

/// A page too large to parse is skipped and named; the rest of the document is read.
///
/// A page of text operators costs about fifty times its size to parse (861 MB for 16 MiB,
/// measured in a release build), so a page may use a sixty-fourth of the budget: 16 KiB of
/// the 1 MiB here. 512 KiB fits the whole budget, so the raw scan passes it.
#[test]
fn a_page_too_large_to_parse_is_skipped_and_reported() {
    let mut compress = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut compress, &vec![b' '; 512 << 10]).unwrap();
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let id = pdf.stream(flate(), compress.finish().unwrap());
    pdf.page_with_contents(Object::Reference(id));

    let text = extract_pdf_text(&pdf.bytes(), &one_mib_budget()).expect("page 1 still reads");
    assert_eq!(text.skipped_pages, vec![2]);
    assert_eq!(text.page_limit_bytes, 16 << 10);
    assert_eq!(text.total_pages, 2, "the skipped page keeps its place");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
    assert!(text.pages[1].is_empty());
}

/// A document whose only page is too large is refused, not reported as a scan.
#[test]
fn a_document_with_only_oversized_pages_is_refused() {
    let mut compress = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut compress, &vec![b' '; 512 << 10]).unwrap();
    let mut pdf = Builder::new();
    let id = pdf.stream(flate(), compress.finish().unwrap());
    pdf.page_with_contents(Object::Reference(id));

    let reason = expect_bomb(extract_pdf_text(&pdf.bytes(), &one_mib_budget()));
    assert!(reason.contains("every page"), "{reason}");
}

#[test]
fn an_encrypted_bomb_is_measured_after_decryption() {
    // The raw bytes are RC4 ciphertext, so the raw scan sees nothing to inflate. lopdf
    // decrypts while it loads; every stream is measured from its decrypted objects after.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    pdf.stream(flate(), zlib_spaces(16));
    let bytes = save(encrypted(classic(pdf.finish())));
    assert!(
        !bytes.windows(4).any(|w| w == b"/W ["),
        "a classic table, not a stream"
    );

    expect_bomb(extract_pdf_text(&bytes, &one_mib_budget()));
}

#[test]
fn an_encrypted_pdf_with_a_classic_xref_still_reads() {
    // The control for the test above: encryption alone is not a reason to refuse.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let bytes = save(encrypted(classic(pdf.finish())));

    let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("an encrypted PDF reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

#[test]
fn an_encrypted_pdf_indexed_by_a_cross_reference_stream_is_refused_unread() {
    // lopdf decrypts this while loading it and inflates every object stream its xref
    // stream points into, in one step with no limit. Nothing can be measured first.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let mut doc = encrypted(pdf.finish());
    let mut bytes = Vec::new();
    doc.save_with_options(
        &mut bytes,
        lopdf::SaveOptions::builder()
            .use_object_streams(true)
            .use_xref_streams(true)
            .build(),
    )
    .unwrap();

    match extract_pdf_text(&bytes, &IngestLimits::default()) {
        Err(PdfError::EncryptedObjectStreams) => {}
        other => panic!("expected EncryptedObjectStreams, got {other:?}"),
    }
}

#[test]
fn a_modern_pdf_with_object_and_cross_reference_streams_reads() {
    // The control for the raw scan on the structures modern producers write.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let mut doc = pdf.finish();
    let mut bytes = Vec::new();
    doc.save_with_options(
        &mut bytes,
        lopdf::SaveOptions::builder()
            .use_object_streams(true)
            .use_xref_streams(true)
            .build(),
    )
    .unwrap();
    assert!(
        bytes.windows(7).any(|w| w == b"/ObjStm"),
        "the file uses object streams"
    );

    let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("a modern PDF reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

#[test]
fn a_real_document_fits_the_budget_it_is_refused_under() {
    // The control: the same small budget reads an ordinary document, so the refusals above
    // are about their bombs and not about the budget.
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    pdf.page(show(
        "F1",
        win_ansi("Ministère de l'Agriculture — rapport annuel 2024"),
        false,
    ));
    let bytes = pdf.bytes();

    let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("an ordinary PDF reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

fn expect_recursion(result: Result<tn_tabular::PdfText, PdfError>) {
    let reason = expect_bomb(result);
    assert!(reason.contains("refers back to itself"), "{reason}");
}

// Each of the next four aborted the whole test process on the old path: pdf-extract
// recursed until the stack overflowed, and a stack overflow is not a panic, so nothing
// caught it. They were run one at a time to show that.

#[test]
fn a_form_that_draws_itself_is_refused() {
    let mut pdf = Builder::new();
    let form = pdf.doc.new_object_id();
    pdf.form(
        form,
        b"/X1 Do",
        Some(dictionary! { "XObject" => dictionary! { "X1" => form } }),
    );
    pdf.xobjects.set("X1", form);
    pdf.page(vec![lopdf::content::Operation::new(
        "Do",
        vec!["X1".into()],
    )]);

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

#[test]
fn two_forms_drawing_each_other_are_refused() {
    let mut pdf = Builder::new();
    let a = pdf.doc.new_object_id();
    let b = pdf.doc.new_object_id();
    let both = dictionary! { "XObject" => dictionary! { "A" => a, "B" => b } };
    pdf.form(a, b"/B Do", Some(both.clone()));
    pdf.form(b, b"/A Do", Some(both));
    pdf.xobjects.set("A", a);
    pdf.page(vec![lopdf::content::Operation::new("Do", vec!["A".into()])]);

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

#[test]
fn a_form_without_resources_that_redraws_itself_through_the_page_is_refused() {
    // The form has no `/Resources`, so pdf-extract draws it with the page's, where `/X1`
    // is the form itself.
    let mut pdf = Builder::new();
    let form = pdf.doc.new_object_id();
    pdf.form(form, b"/X1 Do", None);
    pdf.xobjects.set("X1", form);
    pdf.page(vec![lopdf::content::Operation::new(
        "Do",
        vec!["X1".into()],
    )]);

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

#[test]
fn a_page_tree_that_loops_is_refused() {
    // No `/MediaBox` anywhere and a `/Parent` that is its own parent: `get_inherited`
    // climbs for ever.
    let mut pdf = Builder::new();
    let node = pdf.doc.new_object_id();
    pdf.doc.objects.insert(
        node,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Parent" => node }),
    );
    let content = pdf.stream(lopdf::Dictionary::new(), b"BT ET".to_vec());
    pdf.raw_page(dictionary! { "Type" => "Page", "Parent" => node, "Contents" => content });
    let mut doc = pdf.finish();
    // `finish` gives the page tree a MediaBox; the loop needs it gone.
    let root = doc
        .catalog()
        .unwrap()
        .get(b"Pages")
        .unwrap()
        .as_reference()
        .unwrap();
    doc.get_dictionary_mut(root).unwrap().remove(b"MediaBox");

    expect_recursion(extract_pdf_text(&save(doc), &IngestLimits::default()));
}

#[test]
fn forms_nested_three_deep_still_read() {
    // The control: nesting is ordinary, only a loop or an absurd depth is refused.
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let (a, b, c) = (
        pdf.doc.new_object_id(),
        pdf.doc.new_object_id(),
        pdf.doc.new_object_id(),
    );
    let mut text = Vec::new();
    for op in show(
        "F1",
        win_ansi("Ministère de l'Agriculture — rapport annuel"),
        false,
    ) {
        text.extend(
            lopdf::content::Content {
                operations: vec![op],
            }
            .encode()
            .unwrap(),
        );
        text.push(b'\n');
    }
    pdf.form(
        a,
        b"/B Do",
        Some(dictionary! { "XObject" => dictionary! { "B" => b } }),
    );
    pdf.form(
        b,
        b"/C Do",
        Some(dictionary! { "XObject" => dictionary! { "C" => c } }),
    );
    pdf.form(c, &text, Some(dictionary! { "Font" => pdf.fonts.clone() }));
    pdf.xobjects.set("A", a);
    pdf.page(vec![lopdf::content::Operation::new("Do", vec!["A".into()])]);

    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("nesting reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

/// Rename the one `/ObjStX` in a saved file to `/ObjStm`.
///
/// lopdf's writer leaves out any stream typed `ObjStm`, since it builds its own, so the
/// bomb is written under a name of the same length and renamed after saving: every xref
/// offset stays true. Names are not encrypted, so this works on an encrypted file too.
fn as_object_stream(mut bytes: Vec<u8>) -> Vec<u8> {
    let at = bytes
        .windows(7)
        .position(|w| w == b"/ObjStX")
        .expect("the placeholder type is in the file");
    bytes[at..at + 7].copy_from_slice(b"/ObjStm");
    assert!(
        !bytes.windows(7).any(|w| w == b"/ObjStX"),
        "exactly one placeholder"
    );
    bytes
}

/// ASCII85, for building the chain test; the decoder under test is not used to check itself.
fn ascii85(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for chunk in data.chunks(4) {
        let mut word = [0_u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        let mut value = u32::from_be_bytes(word);
        if chunk.len() == 4 && value == 0 {
            out.push(b'z');
            continue;
        }
        let mut digits = [0_u8; 5];
        for digit in digits.iter_mut().rev() {
            *digit = u8::try_from(value % 85).unwrap() + b'!';
            value /= 85;
        }
        out.extend_from_slice(&digits[..=chunk.len()]);
    }
    out
}

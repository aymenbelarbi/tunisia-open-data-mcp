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
use tn_tabular::{IngestLimits, PdfError, extract_pdf_pages, extract_pdf_text};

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

/// Content that costs lopdf far more to parse than to hold: `q Q` is two operations in
/// four bytes, and lopdf holds about 600 bytes for each operation.
fn operations(bytes: usize) -> Vec<u8> {
    b"q Q\n".repeat(bytes / 4)
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut compress = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut compress, data).unwrap();
    compress.finish().unwrap()
}

#[test]
fn one_stream_listed_many_times_is_charged_each_time() {
    // 1 KiB of operations, about 160 KB to parse, listed 16 times: lopdf joins them into
    // one buffer for the page, which then holds about 2.6 MB, past the 1 MiB a page may
    // hold here. The page is skipped; counted once, it would have been read.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let id = pdf.stream(flate(), zlib(&operations(1 << 10)));
    pdf.page_with_contents(Object::Array(vec![Object::Reference(id); 16]));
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
fn encrypted(doc: lopdf::Document) -> lopdf::Document {
    encrypted_with(doc, false)
}

/// The same, with RC4 or, as writers since PDF 1.6 do, with AES.
fn encrypted_with(mut doc: lopdf::Document, aes: bool) -> lopdf::Document {
    doc.trailer.set(
        "ID",
        vec![
            Object::string_literal(b"0123456789abcdef".to_vec()),
            Object::string_literal(b"0123456789abcdef".to_vec()),
        ],
    );
    let filter: std::sync::Arc<dyn lopdf::encryption::crypt_filters::CryptFilter> =
        std::sync::Arc::new(lopdf::encryption::crypt_filters::Aes128CryptFilter);
    let version = if aes {
        lopdf::EncryptionVersion::V4 {
            document: &doc,
            encrypt_metadata: true,
            crypt_filters: [(b"StdCF".to_vec(), filter)].into(),
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: "owner",
            user_password: "",
            permissions: lopdf::Permissions::default(),
        }
    } else {
        lopdf::EncryptionVersion::V2 {
            document: &doc,
            owner_password: "owner",
            user_password: "",
            key_length: 128,
            permissions: lopdf::Permissions::default(),
        }
    };
    let state = lopdf::EncryptionState::try_from(version).unwrap();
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
/// 32 KiB of operations would hold about 5 MB once lopdf parsed them, past the 1 MiB a
/// page may hold here, while the decoded bytes fit the budget, so the raw scan passes it.
#[test]
fn a_page_too_large_to_parse_is_skipped_and_reported() {
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let id = pdf.stream(flate(), zlib(&operations(32 << 10)));
    pdf.page_with_contents(Object::Reference(id));

    let text = extract_pdf_text(&pdf.bytes(), &one_mib_budget()).expect("page 1 still reads");
    assert_eq!(text.skipped_pages, vec![2]);
    assert_eq!(text.page_limit_bytes, 1 << 20);
    assert_eq!(text.total_pages, 2, "the skipped page keeps its place");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
    assert!(text.pages[1].is_empty());
}

/// A document whose only page is too large is refused, not reported as a scan.
#[test]
fn a_document_with_only_oversized_pages_is_refused() {
    let mut pdf = Builder::new();
    let id = pdf.stream(flate(), zlib(&operations(32 << 10)));
    pdf.page_with_contents(Object::Reference(id));

    let reason = expect_bomb(extract_pdf_text(&pdf.bytes(), &one_mib_budget()));
    assert!(reason.contains("every page"), "{reason}");
}

/// The control for the two above: an image costs its size, not fifty times it.
///
/// pdf-extract hands an image drawn with `Do` to the same content parser as a page, and
/// lopdf stops at the first byte that is not an operation, which for image data is the
/// first. 900 KiB of image reads under a 1 MiB budget, as it did before pages were
/// charged for what they draw.
#[test]
fn a_page_that_draws_a_large_image_still_reads() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let image = pdf.stream(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 960,
            "Height" => 960,
            "ColorSpace" => "DeviceGray",
            "BitsPerComponent" => 8,
            "Filter" => "FlateDecode",
        },
        zlib(&vec![0x80; 900 << 10]),
    );
    pdf.xobjects.set("Im1", image);
    let mut operations = show(
        "F1",
        win_ansi("Ministère de l'Agriculture — rapport annuel 2024"),
        false,
    );
    operations.push(lopdf::content::Operation::new("Do", vec!["Im1".into()]));
    pdf.page(operations);

    let text = extract_pdf_text(&pdf.bytes(), &one_mib_budget()).expect("the page reads");
    assert!(text.skipped_pages.is_empty(), "{:?}", text.skipped_pages);
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

/// A dictionary that calls its stream a picture.
fn picture() -> lopdf::Dictionary {
    dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => 4096,
        "Height" => 4096,
        "ColorSpace" => "DeviceGray",
        "BitsPerComponent" => 8,
        "Filter" => "FlateDecode",
    }
}

/// A page of text that draws `count` pictures of 16 MiB each.
fn illustrated(count: usize) -> Builder {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    let mut operations = show(
        "F1",
        win_ansi("Ministère de l'Agriculture — rapport annuel 2024"),
        false,
    );
    for n in 0..count {
        let image = pdf.stream(picture(), zlib_spaces(16));
        let name = format!("Im{n}");
        pdf.xobjects.set(name.as_bytes().to_vec(), image);
        operations.push(lopdf::content::Operation::new(
            "Do",
            vec![Object::Name(name.into_bytes())],
        ));
    }
    pdf.page(operations);
    pdf
}

/// Pictures are not read, so what they would expand to does not count (#558).
///
/// The monthly energy report of October 2026 draws pictures 629 times and was refused for
/// their size, though its text is 47,000 characters.
#[test]
fn the_text_of_a_page_full_of_pictures_is_read() {
    let bytes = illustrated(3).bytes();
    let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("the page reads");
    assert!(text.skipped_pages.is_empty(), "{:?}", text.skipped_pages);
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);

    // Encrypted, a picture's data is overwritten as ciphertext, and what it decrypts to, or
    // that it does not decrypt at all, is nobody's concern.
    for aes in [false, true] {
        let bytes = save(encrypted_with(classic(illustrated(3).finish()), aes));
        let text = extract_pdf_text(&bytes, &one_mib_budget()).expect("so does an encrypted one");
        assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
    }
}

/// A bomb that calls itself a picture and is used as a page's text is never inflated: it is
/// overwritten like any picture, and the page has no text.
#[cfg(target_os = "linux")]
#[test]
fn a_bomb_dressed_as_a_picture_is_never_inflated() {
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let bomb = pdf.stream(picture(), zlib_spaces(1024));
    pdf.page_with_contents(Object::Reference(bomb));

    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("page 1 reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
    assert!(text.pages[1].is_empty(), "{:?}", text.pages);
    assert!(
        peak_kib() < 300 * 1024,
        "a 1 GiB bomb dressed as a picture peaked at {} KiB",
        peak_kib()
    );
}

/// The guard and lopdf could disagree on what a stream is: a dictionary may give its subtype
/// twice. The overwritten file is the one both read, so neither order of the two gets a bomb
/// past the budget.
#[test]
fn a_stream_with_two_subtypes_is_refused_or_overwritten() {
    for subtypes in [
        "/Subtype /Image /Subtype /Form",
        "/Subtype /Form /Subtype /Image",
    ] {
        let mut pdf = ByHand::new();
        let text =
            b"BT /F1 12 Tf 72 700 Td (Ministere de l'Agriculture, rapport annuel) Tj ET /X Do";
        let entries = [
            (1, pdf.object(1, b"<< /Type /Catalog /Pages 2 0 R >>")),
            (2, pdf.object(2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 595 842] >>")),
            (
                3,
                pdf.object(
                    3,
                    b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /X 6 0 R >> >> >>",
                ),
            ),
            (4, pdf.stream(4, "", text)),
            (
                5,
                pdf.object(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
            ),
            (
                6,
                pdf.stream(
                    6,
                    &format!("/Type /XObject {subtypes} /BBox [0 0 1 1] /Filter /FlateDecode"),
                    &zlib_spaces(16),
                ),
            ),
        ];
        match extract_pdf_text(&pdf.table(&entries, 1), &one_mib_budget()) {
            Ok(text) => assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages),
            Err(PdfError::DecompressionBomb { .. }) => {}
            Err(other) => panic!("{subtypes}: {other}"),
        }
    }
}

/// lopdf inflates two kinds of stream while it loads, and it takes them from where the
/// cross-references point, not from their type: whatever `startxref` names, and whatever a
/// compressed entry names as its container. A picture in either place is a bomb too.
#[cfg(target_os = "linux")]
#[test]
fn a_picture_that_lopdf_reads_while_it_loads_is_never_inflated() {
    let bomb = zlib_spaces(1024);
    let dress = "/Type /XObject /Subtype /Image /Filter /FlateDecode";

    // As the cross-reference stream.
    let mut pdf = ByHand::new();
    let offset = pdf.stream(1, dress, &bomb);
    let mut bytes = pdf.bytes;
    bytes.extend_from_slice(format!("startxref\n{offset}\n%%EOF\n").as_bytes());
    assert!(extract_pdf_text(&bytes, &IngestLimits::default()).is_err());

    // As the container of the catalogue, which a cross-reference stream says is object 0 of
    // object 2: type 2, container 2, index 0.
    let mut pdf = ByHand::new();
    let container = pdf.stream(2, dress, &bomb);
    let mut entries = vec![0, 0, 0, 0];
    entries.extend_from_slice(&[2, 0, 2, 0]);
    entries.push(1);
    entries.extend_from_slice(&u16::try_from(container).unwrap().to_be_bytes());
    entries.push(0);
    let offset = pdf.stream(3, "/Type /XRef /Size 3 /W [1 2 1] /Root 1 0 R", &entries);
    let mut bytes = pdf.bytes;
    bytes.extend_from_slice(format!("startxref\n{offset}\n%%EOF\n").as_bytes());
    assert!(extract_pdf_text(&bytes, &IngestLimits::default()).is_err());

    // As an object stream that nothing needs. The page is read.
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let mut dict = flate();
    dict.set("Type", "ObjStX");
    dict.set("Subtype", "Image");
    dict.set("N", 1);
    dict.set("First", 4);
    pdf.stream(dict, bomb);
    let bytes = as_object_stream(pdf.bytes());
    let text = extract_pdf_text(&bytes, &IngestLimits::default()).expect("the page reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);

    assert!(
        peak_kib() < 300 * 1024,
        "a 1 GiB bomb read while loading peaked at {} KiB",
        peak_kib()
    );
}

/// A picture whose dictionary gives a length past its end does not take the objects after it
/// with it.
#[test]
fn a_picture_with_a_wrong_length_leaves_the_page_after_it_alone() {
    let mut pdf = ByHand::new();
    let data = zlib_spaces(1);
    let mut picture = format!(
        "<< /Type /XObject /Subtype /Image /Filter /FlateDecode /Length {} >>\nstream\n",
        data.len() + 400
    )
    .into_bytes();
    picture.extend_from_slice(&data);
    picture.extend_from_slice(b"\nendstream");
    let entries = [
        (6, pdf.object(6, &picture)),
        (
            4,
            pdf.stream(
                4,
                "",
                b"BT /F1 12 Tf 72 700 Td (Ministere de l'Agriculture, rapport annuel) Tj ET",
            ),
        ),
        (1, pdf.object(1, b"<< /Type /Catalog /Pages 2 0 R >>")),
        (
            2,
            pdf.object(
                2,
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 595 842] >>",
            ),
        ),
        (
            3,
            pdf.object(
                3,
                b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            ),
        ),
        (
            5,
            pdf.object(
                5,
                b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            ),
        ),
    ];
    let text = extract_pdf_text(&pdf.table(&entries, 1), &one_mib_budget()).expect("it reads");
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
}

/// One page the parser fails on is named, and the pages around it are read (#558).
///
/// The energy report of September 2017 has 31 pages, and pdf-extract panics on the second.
#[test]
fn a_page_the_parser_fails_on_is_named_and_the_others_are_read() {
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    pdf.bogus_encoding_font("F2");
    pdf.page(show("F2", win_ansi("Ministère de l'Agriculture"), false));
    pdf.page(show(
        "F1",
        win_ansi("Production nationale de pétrole brut, en milliers de tonnes"),
        false,
    ));

    let text = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("two pages read");
    assert_eq!(text.failed_pages, vec![2]);
    assert_eq!(text.total_pages, 3);
    assert!(!text.truncated);
    assert!(text.pages[0].contains("rapport annuel"), "{:?}", text.pages);
    assert!(text.pages[1].is_empty());
    assert!(text.pages[2].contains("pétrole brut"), "{:?}", text.pages);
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

// --- the review of 2026-12-07 ------------------------------------------------------------
//
// An adversarial review of the guard above found files that passed it and still hurt the
// reader. Each test below failed against the guard as it was at c34bc7a: the file was read,
// or failed some other way, instead of being refused.

/// A budget for parsed objects small enough that a test can pass it in milliseconds.
fn small_object_budget() -> IngestLimits {
    IngestLimits {
        max_uncompressed_bytes: 1 << 20,
        max_parsed_bytes: 16 << 20,
        ..IngestLimits::default()
    }
}

fn expect_reason(result: Result<tn_tabular::PdfText, PdfError>, needle: &str) {
    let reason = expect_bomb(result);
    assert!(reason.contains(needle), "{reason}");
}

/// A PDF written by hand, for structures lopdf's writer will not produce.
struct ByHand {
    bytes: Vec<u8>,
}

impl ByHand {
    fn new() -> Self {
        Self {
            bytes: b"%PDF-1.5\n".to_vec(),
        }
    }

    /// `number 0 obj`, the body, `endobj`; returns the object's offset.
    fn object(&mut self, number: u32, body: &[u8]) -> usize {
        let offset = self.bytes.len();
        self.bytes
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.bytes.extend_from_slice(body);
        self.bytes.extend_from_slice(b"\nendobj\n");
        offset
    }

    /// A stream object with a direct `/Length`.
    fn stream(&mut self, number: u32, dict: &str, data: &[u8]) -> usize {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        self.object(number, &body)
    }

    /// A classic table listing `entries` (number and offset), one section each.
    fn table(mut self, entries: &[(u32, usize)], root: u32) -> Vec<u8> {
        let size = entries.iter().map(|(n, _)| n + 1).max().unwrap_or(1);
        let xref = self.bytes.len();
        self.bytes
            .extend_from_slice(b"xref\n0 1\n0000000000 65535 f\r\n");
        for (number, offset) in entries {
            self.bytes
                .extend_from_slice(format!("{number} 1\n{offset:010} 00000 n\r\n").as_bytes());
        }
        self.bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root {root} 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        self.bytes
    }
}

/// Review finding 2.0: a predicted stage hands its rows, not its raw output, to the next.
///
/// Stage one inflates to rows of a PNG filter byte and one data byte; without their filter
/// bytes the rows are a zlib stream of 16 MiB. The guard decoded the rows themselves at
/// stage two, which is not zlib, found nothing, and lopdf inflated the 16 MiB while it
/// loaded the object stream.
#[test]
fn a_predicted_filter_chain_is_measured_on_what_the_predictor_hands_on() {
    let inner = zlib_spaces(16);
    let rows: Vec<u8> = inner.iter().flat_map(|&b| [0, b]).collect();
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    pdf.stream(
        dictionary! {
            // See `as_object_stream` for why it is not called ObjStm yet.
            "Type" => "ObjStX",
            "N" => 1,
            "First" => 4,
            "Filter" => vec!["FlateDecode".into(), "FlateDecode".into()],
            "DecodeParms" => dictionary! { "Predictor" => 10, "Columns" => 1 },
        },
        zlib(&rows),
    );
    let bytes = as_object_stream(pdf.bytes());

    expect_reason(extract_pdf_text(&bytes, &one_mib_budget()), "expand past");
}

/// Review finding 2.1: ASCII85 whose sum overflows is decoded on, as release lopdf does.
///
/// `s8W-"` sums to exactly 2^32, which wraps to four zero bytes in a release build. The
/// zero bytes fail zlib, so lopdf retries as raw deflate two bytes in, where they and the
/// next three bytes are an empty stored block, and the bomb follows. The guard stopped
/// counting at the overflow.
#[test]
fn an_ascii85_sum_that_overflows_is_decoded_on_as_lopdf_decodes_it() {
    let inner = zlib_spaces(16);
    let mut stage_one = vec![0x00, 0xFF, 0xFF];
    stage_one.extend_from_slice(&inner[2..]);
    let mut encoded = b"s8W-\"".to_vec();
    encoded.extend_from_slice(&ascii85(&stage_one));
    encoded.extend_from_slice(b"~>");
    let mut pdf = Builder::new();
    let bomb = pdf.stream(
        dictionary! { "Filter" => vec!["ASCII85Decode".into(), "FlateDecode".into()] },
        encoded,
    );
    pdf.page_with_contents(Object::Reference(bomb));

    expect_reason(
        extract_pdf_text(&pdf.bytes(), &one_mib_budget()),
        "expand past",
    );
}

/// Review finding 2.2: whether an encrypted file has a cross-reference stream is not
/// decided from offsets, which a file can disguise.
///
/// lopdf reads a signed `startxref`, and counts offsets from the first `%PDF-`. The guard
/// read only digits, from byte 0, so both files below passed it as having classic tables.
#[test]
fn an_encrypted_cross_reference_stream_is_found_however_its_offset_is_written() {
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
    let at = bytes
        .windows(10)
        .rposition(|w| w == b"startxref\n")
        .unwrap()
        + 10;
    let mut signed = bytes.clone();
    signed.insert(at, b'+');
    let mut shifted = b"%PDF\n".to_vec();
    shifted.extend_from_slice(&bytes);

    for variant in [signed, shifted] {
        assert!(
            lopdf::Document::load_mem(&variant).is_ok(),
            "lopdf reads this variant"
        );
        match extract_pdf_text(&variant, &IngestLimits::default()) {
            Err(PdfError::EncryptedObjectStreams) => {}
            other => panic!("expected EncryptedObjectStreams, got {other:?}"),
        }
    }
}

/// Review finding 2.4: a page `/Resources` that is not a dictionary is passed over.
///
/// pdf-extract climbs to the parent for it, as it would for a missing one, and draws the
/// form found there, which draws itself. The guard stopped at the integer, saw no forms,
/// and the process overflowed its stack.
#[test]
fn a_page_whose_resources_are_not_a_dictionary_inherits_them_and_is_checked() {
    let mut pdf = Builder::new();
    let form = pdf.doc.new_object_id();
    pdf.form(form, b"/X Do", None);
    pdf.xobjects.set("X", form);
    let content = pdf.stream(lopdf::Dictionary::new(), b"/X Do".to_vec());
    let parent = pdf.pages();
    pdf.raw_page(dictionary! {
        "Type" => "Page",
        "Parent" => parent,
        "Resources" => 0,
        "Contents" => content,
    });

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

/// Review finding 2.10: the bytes a decoder reads are charged, not only what it writes.
///
/// Three hundred dictionaries open with a hexadecimal string that runs to the same
/// `/Filter`, so each is a stream over the same mebibyte of spaces, which ASCII85 reads
/// without writing a byte. The guard decoded the mebibyte three hundred times, uncharged.
#[test]
fn decoding_that_writes_nothing_is_still_charged_for_what_it_reads() {
    let mut bytes = b"%PDF-1.5\n".to_vec();
    bytes.extend_from_slice(&b"obj<< <".repeat(300));
    bytes.extend_from_slice(b"> /Filter /ASCII85Decode >>stream\n");
    bytes.extend_from_slice(&vec![b' '; 1 << 20]);

    expect_reason(
        extract_pdf_text(&bytes, &one_mib_budget()),
        "object syntax costs more",
    );
}

/// Review finding 2.7: a cross-reference stream's entries are charged before lopdf builds
/// them.
///
/// `/W [0 0 0]` reads no bytes per entry, so lopdf inserts one per count of `/Size` from an
/// empty stream. The guard never read `/W` or `/Size`.
#[test]
fn a_cross_reference_stream_that_counts_without_reading_is_refused() {
    let mut by_hand = ByHand::new();
    let xref = by_hand.stream(1, "/Type /XRef /Size 3000000 /W [0 0 0] /Root 1 0 R", b"");
    let mut bytes = by_hand.bytes;
    bytes.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());

    expect_reason(extract_pdf_text(&bytes, &one_mib_budget()), "expand past");
}

/// Review finding 2.6, in the file itself: lopdf holds hundreds of bytes for each value.
///
/// 200 KB of empty arrays, one object, became about 60 MB in lopdf.
#[test]
fn objects_that_cost_far_more_parsed_than_written_are_refused() {
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    pdf.doc
        .add_object(Object::Array(vec![Object::Array(Vec::new()); 100_000]));

    expect_reason(
        extract_pdf_text(&pdf.bytes(), &small_object_budget()),
        "once parsed",
    );
}

/// lopdf collects every object it loads into one vector before it drops duplicates, so a
/// table that lists one object two hundred times holds it two hundred times.
#[test]
fn a_cross_reference_table_that_lists_one_object_many_times_is_charged_each_time() {
    let mut by_hand = ByHand::new();
    let big = by_hand.stream(2, "", &vec![b' '; 100 << 10]);
    let root = by_hand.object(1, b"<< /Type /Catalog >>");
    let mut entries = vec![(1, root)];
    entries.extend((10..210).map(|number| (number, big)));
    let bytes = by_hand.table(&entries, 1);

    expect_reason(
        extract_pdf_text(&bytes, &small_object_budget()),
        "once parsed",
    );
}

/// Review finding 2.6, in an object stream: lopdf parses one object per index entry and
/// keeps every copy, so an index that names one offset ten times holds ten copies.
#[test]
fn an_object_stream_whose_index_repeats_one_offset_is_charged_each_time() {
    let index: String = (1..=10).map(|n| format!("{n} 0 ")).collect();
    let mut content = index.clone().into_bytes();
    content.extend_from_slice(b"[");
    content.extend_from_slice(&b"[]".repeat(20_000));
    content.extend_from_slice(b"]");
    let mut by_hand = ByHand::new();
    let root = by_hand.object(20, b"<< /Type /Catalog >>");
    let packed = by_hand.stream(
        21,
        &format!("/Type /ObjStm /N 10 /First {}", index.len()),
        &content,
    );
    let bytes = by_hand.table(&[(20, root), (21, packed)], 20);

    expect_reason(
        extract_pdf_text(&bytes, &small_object_budget()),
        "once parsed",
    );
}

/// Review finding 2.5: a stream whose `/Length` lives in the object stream it is.
///
/// lopdf reads object 1, resolves `/Length 2 0 R`, finds object 2 compressed in object 1,
/// and reads object 1 again, with a fresh record of what it is reading. It recursed until
/// the stack overflowed, inside `Document::load_mem`.
#[test]
fn an_object_stream_whose_length_is_inside_itself_is_refused() {
    let mut by_hand = ByHand::new();
    let content = b"2 0 12";
    let mut body = b"<< /Type /ObjStm /N 1 /First 4 /Length 2 0 R >>\nstream\n".to_vec();
    body.extend_from_slice(content);
    body.extend_from_slice(b"\nendstream");
    let packed = by_hand.object(1, &body);
    // Entries of one type byte, a four-byte field and a two-byte field.
    let mut entries = Vec::new();
    for (kind, field, index) in [(0_u8, 0_u32, 65535_u16), (1, packed as u32, 0), (2, 1, 0)] {
        entries.push(kind);
        entries.extend_from_slice(&field.to_be_bytes());
        entries.extend_from_slice(&index.to_be_bytes());
    }
    let xref = by_hand.bytes.len();
    entries.push(1);
    entries.extend_from_slice(&(xref as u32).to_be_bytes());
    entries.extend_from_slice(&0_u16.to_be_bytes());
    by_hand.stream(3, "/Type /XRef /Size 4 /W [1 4 2] /Root 1 0 R", &entries);
    let mut bytes = by_hand.bytes;
    bytes.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());

    expect_recursion(extract_pdf_text(&bytes, &IngestLimits::default()));
}

/// Each stream's `/Length` names the next stream, seventeen deep: lopdf reads each inside
/// the read of the one before. Real files go one or two deep; a long chain overflows.
#[test]
fn a_long_chain_of_stream_lengths_is_refused() {
    let mut by_hand = ByHand::new();
    let root = by_hand.object(1, b"<< /Type /Catalog >>");
    let mut entries = vec![(1, root)];
    for number in 2..=18 {
        let body = format!("<< /Length {} 0 R >>\nstream\nx\nendstream", number + 1);
        entries.push((number, by_hand.object(number, body.as_bytes())));
    }
    entries.push((19, by_hand.object(19, b"1")));
    let bytes = by_hand.table(&entries, 1);

    expect_recursion(extract_pdf_text(&bytes, &IngestLimits::default()));
}

/// Review finding 2.3: a form is charged to the page that draws it.
///
/// The page's own content is `/Fm Do`, seven bytes; the form's is 32 KiB of operations,
/// which lopdf would hold as about 5 MB. The guard charged the page seven bytes.
#[test]
fn a_page_is_charged_for_the_forms_it_draws() {
    let mut pdf = Builder::new();
    readable_page(&mut pdf);
    let form = pdf.doc.new_object_id();
    pdf.form(form, &operations(32 << 10), None);
    pdf.xobjects.set("Fm", form);
    pdf.page(vec![lopdf::content::Operation::new(
        "Do",
        vec!["Fm".into()],
    )]);

    let text = extract_pdf_text(&pdf.bytes(), &one_mib_budget()).expect("page 1 still reads");
    assert_eq!(text.skipped_pages, vec![2]);
}

/// Review finding 2.8: a character map nested deeper than any real one is refused.
///
/// `adobe-cmap-parser` recurses once per `[`, with no limit; 200,000 of them overflowed the
/// stack. A hundred is enough to show the check without the overflow.
#[test]
fn a_character_map_nested_past_any_real_one_is_refused() {
    let mut cmap = b"1 beginbfchar <01> ".to_vec();
    cmap.extend_from_slice(&[b'['; 100]);
    let mut pdf = Builder::new();
    pdf.font_with_to_unicode("F1", cmap);
    pdf.page(show("F1", win_ansi("x"), false));

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

/// Review finding 2.8: a character range is written out one code at a time.
///
/// `<00000000> <FFFFFFFF>` is four billion map entries. 2^19 is enough to show the check.
#[test]
fn a_character_range_wider_than_any_real_font_is_refused() {
    let cmap = b"1 beginbfrange <00000000> <0007FFFF> <0000> endbfrange".to_vec();
    let mut pdf = Builder::new();
    pdf.font_with_to_unicode("F1", cmap);
    pdf.page(show("F1", win_ansi("x"), false));

    expect_reason(
        extract_pdf_text(&pdf.bytes(), &IngestLimits::default()),
        "character map spans",
    );
}

/// Review finding 2.8: an embedded Type 1 program is parsed with the same kind of parser,
/// which recurses once per `{`.
#[test]
fn a_type1_program_nested_past_any_real_one_is_refused() {
    let mut program = b"%!PS-AdobeFont-1.0: Embedded\n/Encoding 256 array\n".to_vec();
    program.extend_from_slice(&[b'{'; 100]);
    let mut pdf = Builder::new();
    pdf.type1_font("F1", program);
    pdf.page(show("F1", win_ansi("x"), false));

    expect_recursion(extract_pdf_text(&pdf.bytes(), &IngestLimits::default()));
}

/// The control for the font checks: a real character map reads.
#[test]
fn a_font_with_an_ordinary_character_map_still_reads() {
    let mut pdf = Builder::new();
    // As a producer draws it, from the left edge of the line.
    let line = "وزارة الفلاحة والموارد المائية والصيد البحري";
    let drawn = pdf.unicode_font("F1", &line.chars().rev().collect::<String>());
    pdf.page(show("F1", drawn, true));

    let read = extract_pdf_text(&pdf.bytes(), &small_object_budget()).expect("it reads");
    assert!(read.pages[0].contains("الفلاحة"), "{:?}", read.pages);
}

// --- bounds on cost: time and output (#208) ---------------------------------------------
//
// The tests above bound what a hostile file may hold. These bound what it may cost to read:
// the guard's own work, the pages extracted, and the text a font map writes.

/// Run `read` and return its result with how long it took.
fn timed<T>(read: impl FnOnce() -> T) -> (T, std::time::Duration) {
    let start = std::time::Instant::now();
    let result = read();
    (result, start.elapsed())
}

/// CR U06-F06: every stream's `/Length` names object 900000, and the cross-reference table
/// lists that object once per copy. Resolving the length walked every copy for every stream:
/// 20,000 of each took 6.7 s before the file was refused, and the cost grew with the square.
#[test]
fn stream_lengths_naming_one_object_listed_many_times_cost_a_linear_pass() {
    const COPIES: u32 = 20_000;
    const TARGET: u32 = 900_000;
    let mut by_hand = ByHand::new();
    let root = by_hand.object(1, b"<< /Type /Catalog >>");
    let mut entries = vec![(1, root)];
    for number in 2..2 + COPIES {
        let body = format!("<< /Length {TARGET} 0 R >>\nstream\nx\nendstream");
        entries.push((number, by_hand.object(number, body.as_bytes())));
    }
    for _ in 0..COPIES {
        entries.push((TARGET, by_hand.object(TARGET, b"1")));
    }
    let bytes = by_hand.table(&entries, 1);

    let (result, took) = timed(|| extract_pdf_text(&bytes, &IngestLimits::default()));
    assert!(result.is_err(), "no page, so nothing to read");
    assert!(
        took < std::time::Duration::from_secs(15),
        "the check took {took:?}; it must be a single pass over the table"
    );
}

/// A document of `pages` pages, each a line of prose in Helvetica.
fn long_document(pages: usize) -> Vec<u8> {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    for n in 1..=pages {
        pdf.page(show(
            "F1",
            win_ansi(&format!(
                "Page {n} du rapport annuel sur la gestion des eaux"
            )),
            false,
        ));
    }
    pdf.bytes()
}

/// CR U06-F07: `read_pages` extracted every page whatever window was asked for, and
/// pdf-extract looks the page tree up again for each, so the cost grew with the square:
/// 8,000 pages and a ten-page window took 28.3 s, 2,000 pages 0.84 s.
///
/// Only the window and the scan-detection sample are extracted now, and the count says so.
#[test]
fn a_ten_page_window_of_a_long_document_extracts_the_window_and_the_sample_only() {
    let bytes = long_document(8_000);
    let limits = IngestLimits::default().with_max_rows(10);

    let (read, took) = timed(|| extract_pdf_pages(&bytes, &limits, 3_000));
    let read = read.expect("a long document reads");

    assert_eq!(read.total_pages, 8_000);
    assert_eq!(read.first_page, 3_000);
    assert_eq!(read.pages.len(), 10);
    assert!(read.pages[0].contains("Page 3000 "), "{:?}", read.pages[0]);
    assert!(read.truncated);
    assert!(
        read.pages_parsed <= 10 + tn_tabular::PDF_SCAN_SAMPLE_PAGES,
        "{} pages were extracted for a ten-page window",
        read.pages_parsed
    );
    // A busy machine can stretch one reading. Growth with the square stretches the second too.
    let limit = std::time::Duration::from_secs(10);
    let took = if took < limit {
        took
    } else {
        timed(|| extract_pdf_pages(&bytes, &limits, 3_000)).1
    };
    assert!(
        took < limit,
        "a ten-page window of 8,000 pages took {took:?}"
    );
}

/// The window past the end still says how long the document is, and what it was read for.
#[test]
fn a_window_past_the_end_reads_the_sample_and_reports_the_length() {
    let bytes = long_document(40);
    let read = extract_pdf_pages(&bytes, &IngestLimits::default().with_max_rows(10), 500)
        .expect("a text document reads");

    assert_eq!(read.total_pages, 40);
    assert!(read.pages.is_empty());
    assert!(!read.truncated);
    assert_eq!(read.pages_parsed, tn_tabular::PDF_SCAN_SAMPLE_PAGES);
}

/// The sample is what tells a scan from a text document: a document whose first pages hold
/// no text is refused as a scan without reading the rest.
#[test]
fn a_scan_is_recognised_from_the_sample() {
    let mut pdf = Builder::new();
    for _ in 0..100 {
        pdf.page(Vec::new());
    }
    let read = extract_pdf_pages(&pdf.bytes(), &IngestLimits::default().with_max_rows(10), 50);
    match read {
        Err(PdfError::NoTextLayer { pages }) => assert_eq!(pages, 100),
        other => panic!("expected NoTextLayer, got {other:?}"),
    }
}

/// Peak resident memory of this process so far, in KiB (Linux).
#[cfg(target_os = "linux")]
fn peak_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .expect("VmHWM in /proc/self/status")
}

/// A page that draws `glyphs` times the letter `A` in a font whose map writes `units`
/// UTF-16 letters `A` for it.
fn amplifying_font(units: usize, glyphs: usize) -> Vec<u8> {
    let destination = "0041".repeat(units);
    let cmap = format!("1 beginbfchar <41> <{destination}> endbfchar").into_bytes();
    let mut pdf = Builder::new();
    pdf.font_with_to_unicode("F1", cmap);
    pdf.page(show("F1", vec![b'A'; glyphs], false));
    pdf.bytes()
}

/// CR U06-F01: a map that writes 256 letters for each glyph, and a page that draws two
/// million glyphs, are a few kilobytes and 512 million characters. The text was collected
/// in full before the page was cut to its cap; 20,000 letters and 100,000 glyphs in a
/// 1,151-byte file peaked at 1.96 GB.
///
/// The writer stops at the page's cap now, so the page ends where its cap is, says it was
/// cut, and the process never holds more than that.
#[cfg(target_os = "linux")]
#[test]
fn a_font_map_that_multiplies_each_glyph_is_cut_as_it_is_written() {
    let bytes = amplifying_font(256, 2_000_000);
    assert!(bytes.len() < 16 * 1024, "the file is {} bytes", bytes.len());
    let limits = IngestLimits::default();

    let (read, took) = timed(|| extract_pdf_text(&bytes, &limits));
    let read = read.expect("the first letters are text");

    let page = &read.pages[0];
    assert!(page.starts_with("AAAA"), "{page:.40}");
    assert!(
        page.ends_with("[… page truncated]"),
        "the page says it was cut"
    );
    assert!(
        page.len() <= limits.max_cell_bytes + 64,
        "{} bytes",
        page.len()
    );
    assert!(took < std::time::Duration::from_secs(15), "took {took:?}");
    assert!(
        peak_kib() < 300 * 1024,
        "a 2M-glyph page of a multiplying map peaked at {} KiB",
        peak_kib()
    );
}

/// The destination of a map is held once for each glyph drawn, so a destination no real
/// font has is refused before the font is read, whatever the page draws.
#[test]
fn a_font_map_destination_longer_than_any_real_one_is_refused() {
    let bytes = amplifying_font(2_000, 10);

    expect_reason(
        extract_pdf_text(&bytes, &IngestLimits::default()),
        "destination",
    );
}

/// The control: a map with real destinations, a ligature and an accented letter, reads.
#[test]
fn a_font_map_with_ordinary_destinations_still_reads() {
    let cmap = b"2 beginbfchar <41> <00660069> <42> <00E9> endbfchar".to_vec();
    let mut pdf = Builder::new();
    pdf.font_with_to_unicode("F1", cmap);
    pdf.page(show(
        "F1",
        b"ABABABABABABABABABABABABABABAB".to_vec(),
        false,
    ));

    let read = extract_pdf_text(&pdf.bytes(), &IngestLimits::default()).expect("it reads");
    assert!(read.pages[0].starts_with("fié"), "{:?}", read.pages);
}

/// The other side of reading only a sample: a document whose first pages are images and
/// whose later pages are text reads where the text is, when the window asks for it.
#[test]
fn a_window_with_text_reads_though_the_sample_has_none() {
    let mut pdf = Builder::new();
    pdf.helvetica("F1");
    for _ in 0..20 {
        pdf.page(Vec::new());
    }
    for n in 21..=40 {
        pdf.page(show(
            "F1",
            win_ansi(&format!(
                "Page {n} du rapport annuel sur la gestion des eaux"
            )),
            false,
        ));
    }
    let bytes = pdf.bytes();
    let limits = IngestLimits::default().with_max_rows(10);

    let read = extract_pdf_pages(&bytes, &limits, 25).expect("the window holds text");
    assert_eq!(read.total_pages, 40);
    assert!(read.pages[0].contains("Page 25 "), "{:?}", read.pages[0]);

    // Asked for its first pages, it is judged from them and the sample, which are images.
    assert!(matches!(
        extract_pdf_pages(&bytes, &limits, 1),
        Err(PdfError::NoTextLayer { pages: 40 })
    ));
}

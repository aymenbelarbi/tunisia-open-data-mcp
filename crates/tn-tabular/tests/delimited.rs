//! CSV and TSV files that used to be read as confident, altered tables (#195).
//!
//! A semicolon file with decimal commas came back split at the decimal commas; Windows-1256
//! Arabic came back as Latin mojibake; a DOS-codepage file as punctuation; a cell over the
//! size limit was cut with nothing said; a stray opening quote swallowed the rest of the
//! file into one cut cell. Each fixture is built here so the property it tests is visible.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic
)]

use tn_tabular::{Cell, HeaderConfidence, IngestLimits, TabularFormat, TabularTable, parse};

fn read(bytes: &[u8], format: TabularFormat) -> TabularTable {
    parse(bytes, format, &IngestLimits::default()).expect("a readable file")
}

fn names(table: &TabularTable) -> Vec<&str> {
    table.column_names().collect()
}

#[test]
fn a_semicolon_file_with_decimal_commas_keeps_its_columns_and_says_so() {
    let csv = "Gouvernorat;Population;Taux de chômage\nTunis;1000;12,5\nSfax;900;8,25\n";
    let table = read(csv.as_bytes(), TabularFormat::Csv);

    assert_eq!(
        names(&table),
        ["Gouvernorat", "Population", "Taux de chômage"]
    );
    // The raw text stays recoverable: the decimal comma is not rewritten.
    assert_eq!(table.rows[0][2], Cell::Text("12,5".to_owned()));
    assert_eq!(table.rows[1][2], Cell::Text("8,25".to_owned()));
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.delimiter, ';');
    assert!(read.delimiter_inferred);
    assert!(table.needs_caveat());
}

#[test]
fn a_plain_comma_file_carries_no_reading_caveat() {
    let table = read(
        b"station,temperature\nSfax,30.5\nTunis,28.1\n",
        TabularFormat::Csv,
    );
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.delimiter, ',');
    assert!(!read.delimiter_inferred);
    assert!(!read.encoding_guessed);
}

#[test]
fn pipe_and_tab_separated_csv_are_found() {
    let pipe = read(b"a|b|c\n1|2|3\n4|5|6\n", TabularFormat::Csv);
    assert_eq!(names(&pipe), ["a", "b", "c"]);
    let tab = read(b"a\tb\n1\t2\n3\t4\n", TabularFormat::Csv);
    assert_eq!(names(&tab), ["a", "b"]);
}

#[test]
fn windows_1256_arabic_is_decoded_to_arabic_and_the_guess_is_named() {
    let text = "الولاية,عدد السكان\nتونس,1000\nصفاقس,900\nقابس,300\n";
    let (bytes, _, _) = encoding_rs::WINDOWS_1256.encode(text);
    let table = read(&bytes, TabularFormat::Csv);

    assert_eq!(names(&table), ["الولاية", "عدد السكان"]);
    assert_eq!(table.rows[0][0], Cell::Text("تونس".to_owned()));
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.encoding, "windows-1256");
    assert!(read.encoding_guessed);
}

/// `Précipitation,Gabès,Été` as an MS-DOS (CP850) export writes it: the byte at `0x80 + n` is
/// the n-th character of this table (the accented letters the fixtures use, in CP850 order).
fn cp850(text: &str) -> Vec<u8> {
    const LETTERS: &str = "ÇüéâäàåçêëèïîìÄÅÉ";
    text.chars()
        .map(|c| match LETTERS.chars().position(|l| l == c) {
            Some(at) => 0x80 + u8::try_from(at).expect("sixteen letters"),
            None => u8::try_from(u32::from(c)).expect("ASCII in this fixture"),
        })
        .collect()
}

#[test]
fn a_dos_codepage_export_gets_its_accents_back_or_says_it_guessed() {
    let bytes = cp850("Station,Précipitation,Période\nGabès,12,Été\nMédenine,3,Été\n");
    let table = read(&bytes, TabularFormat::Csv);

    assert_eq!(names(&table), ["Station", "Précipitation", "Période"]);
    assert_eq!(table.rows[0][0], Cell::Text("Gabès".to_owned()));
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.encoding, "IBM850");
    assert!(read.encoding_guessed);
    // A guess from this little evidence is not a header to trust.
    assert_eq!(table.header_confidence, HeaderConfidence::Low);
}

#[test]
fn a_windows_1252_export_is_still_read_as_french_and_the_guess_is_named() {
    let (bytes, _, _) =
        encoding_rs::WINDOWS_1252.encode("Station,Précipitation\nGabès,12\nMédenine,3\n");
    let table = read(&bytes, TabularFormat::Csv);
    assert_eq!(names(&table), ["Station", "Précipitation"]);
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.encoding, "windows-1252");
}

#[test]
fn a_cell_over_the_cap_is_marked_as_cut() {
    let big = "x".repeat(40_000);
    let csv = format!("name,note\nSfax,{big}\nTunis,ok\n");
    let table = read(csv.as_bytes(), TabularFormat::Csv);

    let Cell::Text(kept) = &table.rows[0][1] else {
        panic!("text expected")
    };
    assert_eq!(kept.len(), IngestLimits::default().max_cell_bytes);
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.cells_cut, 1);
    assert!(table.needs_caveat());
}

#[test]
fn a_stray_opening_quote_is_reported_instead_of_losing_the_rows_silently() {
    let mut csv = String::from("name,value\n");
    for i in 0..5_000 {
        if i == 10 {
            csv.push_str("\"Sfax,10\n");
        } else {
            csv.push_str(&format!("row{i},{i}\n"));
        }
    }
    let table = read(csv.as_bytes(), TabularFormat::Csv);

    // The rest of the file is inside one cell, which the cap cut.
    assert!(table.row_count() < 100, "{}", table.row_count());
    assert!(!table.truncated);
    assert!(table.needs_caveat());
}

#[test]
fn a_tsv_with_quoted_tabs_and_arabic_text_is_read_whole() {
    let tsv = "المحافظة\tالقيمة\n\"تونس\tالعاصمة\"\t5\nصفاقس\t7\n";
    let table = read(tsv.as_bytes(), TabularFormat::Tsv);

    assert_eq!(names(&table), ["المحافظة", "القيمة"]);
    assert_eq!(table.rows[0][0], Cell::Text("تونس\tالعاصمة".to_owned()));
    assert_eq!(table.row_count(), 2);
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.delimiter, '\t');
    assert!(!read.delimiter_inferred);
}

#[test]
fn a_windows_1252_file_full_of_curly_quotes_is_not_taken_for_a_dos_codepage() {
    // 0x92 and 0x94 are curly quotes in Windows-1252 but `Æ` and `ö` in IBM850: a file whose
    // only high bytes are quotes is Windows-1252, not a DOS export.
    let (bytes, _, _) =
        encoding_rs::WINDOWS_1252.encode("Lieu,Note\n“Tunis”,l’été\n“Sfax”,l’an\n“Gabès”,l’eau\n");
    let table = read(&bytes, TabularFormat::Csv);
    let read = table.text_read.as_ref().expect("how it was read");
    assert_eq!(read.encoding, "windows-1252");
    assert_eq!(table.rows[0][0], Cell::Text("“Tunis”".to_owned()));
}

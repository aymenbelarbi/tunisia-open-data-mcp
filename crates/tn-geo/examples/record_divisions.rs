//! Writes `data/divisions.tsv` from the statistics institute's census workbook.
//!
//! ```sh
//! cargo run -p tn-geo --example record_divisions -- path/to/workbook.xlsx
//! ```
//!
//! The workbook is a local file: this program makes no request. It writes only when the file is
//! the one named in [`EXPECTED`] and every check passes; otherwise it says which check failed
//! and leaves the committed table as it is. The same workbook gives the same bytes.
//!
//! For a new edition, change [`EXPECTED`] in the same commit as the table
//! (`docs/06-runbooks/geo-data.md`).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::process::ExitCode;

use calamine::{Data, DataType as _, Reader as _, Xlsx};
use sha2::{Digest as _, Sha256};

/// What the workbook must be for its table to be written.
struct Expected {
    sha256: &'static str,
    governorates: usize,
    delegations: usize,
    sectors: usize,
    population: u64,
}

const EXPECTED: Expected = Expected {
    sha256: "70f8f9f872862d6947d08fc1b2775c66cf6b4d114a55f68092e7a4ce70d5d9ae",
    governorates: 24,
    delegations: 279,
    sectors: 2_082,
    population: 11_972_169,
};

/// The lines above the table. Every statement in them is about the one file in [`EXPECTED`].
const HEADER: &str = "\
# The governorates, delegations and sectors of Tunisia, as the census of 2024 lists them.
#
# Written by crates/tn-geo/examples/record_divisions.rs. Do not edit by hand: that program
# rebuilds this file byte for byte. Dates, decrees and full names are in divisions-notes.tsv.
#
# title        Population par secteur, âge et sexe (workbook of the census results)
# publisher    Institut National de la Statistique
# address      https://www.ins.tn/sites/default/files-ftp3/files/2025-05/Population_Secteur_Age_Sexe_Dynamique.xlsx
# edition      RGPH 2024 (general census of population and housing, 2024)
# retrieved    2026-12-25
# terms        Reuse allowed, commercial or not, when the producer, the source and the date of
#              the last update are named, stated at https://www.ins.tn/conditions-utilisation
#              and read 2026-12-19
";

/// The columns read, by the heading the workbook gives them.
const COLUMNS: [&str; 11] = [
    "Code_Département",
    "Code_Gouvernorat",
    "Gouvernorat",
    "الولاية",
    "Code_Delegation",
    "Délégations",
    "المعتمدية",
    "Code_secteur_D",
    "Secteurs",
    "العمادة",
    "Population",
];

/// One unit of any level. The level is the length of its code: 2, 4 or 6 digits.
#[derive(Default, Clone, PartialEq, Eq)]
struct Unit {
    french: String,
    arabic: String,
    district: String,
    population: u64,
}

type Units = BTreeMap<String, Unit>;

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: record_divisions <workbook.xlsx>");
        return ExitCode::from(2);
    };
    let written = std::fs::read(&path)
        .map_err(|e| vec![format!("the workbook cannot be read: {e}")])
        .and_then(|bytes| {
            let sha256 = hex(&Sha256::digest(&bytes));
            if sha256 != EXPECTED.sha256 {
                return Err(vec![format!(
                    "the file's SHA-256 is {sha256}; the recorded workbook's is {}",
                    EXPECTED.sha256
                )]);
            }
            table(&bytes, &EXPECTED)
        })
        .and_then(|text| {
            let to = concat!(env!("CARGO_MANIFEST_DIR"), "/data/divisions.tsv");
            std::fs::write(to, text).map_err(|e| vec![format!("the table cannot be written: {e}")])
        });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(problems) => {
            eprintln!("nothing was written:");
            for problem in problems.iter().take(20) {
                eprintln!("  {problem}");
            }
            if problems.len() > 20 {
                eprintln!("  and {} more", problems.len() - 20);
            }
            ExitCode::FAILURE
        }
    }
}

/// The file's text, or everything that is wrong with the workbook.
fn table(bytes: &[u8], expected: &Expected) -> Result<String, Vec<String>> {
    let units = read(bytes)?;
    check(&units, expected)?;
    let mut text = format!(
        "{HEADER}\
         # sha256       {}\n\
         # steps        one row per code; spaces at the ends of names removed; population summed\n\
         #              over age and sex, and over the units below\n\
         # as published names are not corrected: five French delegation names are cut at 20\n\
         #              characters and capitals are irregular\n\
         # not in it    three sectors that the Interior ministry lists: Galite island in Bizerte\n\
         #              Nord, Borj El Khadra in Remada and Ain Ouled El Ghrissi in Hazoua. So the\n\
         #              ministry has 2,085 sectors and this table 2,082 (checked 2027-01-02)\n\
         # columns      code, French name, Arabic name, population, district (governorates only)\n",
        expected.sha256
    );
    for (code, unit) in &units {
        // Writing to a `String` cannot fail.
        let _ = writeln!(
            text,
            "{code}\t{}\t{}\t{}\t{}",
            unit.french, unit.arabic, unit.population, unit.district
        );
    }
    Ok(text)
}

/// Every unit of the sheet `Population`.
fn read(bytes: &[u8]) -> Result<Units, Vec<String>> {
    let sheet = Xlsx::new(std::io::Cursor::new(bytes))
        .and_then(|mut book| book.worksheet_range("Population"))
        .map_err(|e| vec![format!("the sheet `Population` cannot be read: {e}")])?;
    let mut rows = sheet.rows();
    let heading: Vec<String> = rows
        .next()
        .unwrap_or_default()
        .iter()
        .map(|cell| cell.to_string().trim().to_owned())
        .collect();
    let mut at = [0_usize; COLUMNS.len()];
    let mut problems = Vec::new();
    for (slot, name) in at.iter_mut().zip(COLUMNS) {
        match heading.iter().position(|h| h == name) {
            Some(position) => *slot = position,
            None => problems.push(format!("the sheet has no column `{name}`")),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }

    let mut units = Units::new();
    for (n, row) in rows.enumerate() {
        let line = n + 2;
        let text = |column: usize| row.get(column).map(cell_text).unwrap_or_default();
        let [
            district,
            gov,
            gov_fr,
            gov_ar,
            del,
            del_fr,
            del_ar,
            sec,
            sec_fr,
            sec_ar,
            people,
        ] = at;
        if text(sec).is_empty() && text(del).is_empty() && text(gov).is_empty() {
            continue;
        }
        let Some(people) = row.get(people).and_then(whole) else {
            problems.push(format!("row {line}: the population is not a whole number"));
            continue;
        };
        for (code, french, arabic, district) in [
            (text(gov), text(gov_fr), text(gov_ar), text(district)),
            (text(del), text(del_fr), text(del_ar), String::new()),
            (text(sec), text(sec_fr), text(sec_ar), String::new()),
        ] {
            let unit = units.entry(code.clone()).or_insert_with(|| Unit {
                french: french.clone(),
                arabic: arabic.clone(),
                district: district.clone(),
                population: 0,
            });
            if unit.french != french || unit.arabic != arabic || unit.district != district {
                problems.push(format!("row {line}: a second name or district for {code}"));
            }
            unit.population += people;
        }
        if !(text(del).starts_with(&text(gov)) && text(sec).starts_with(&text(del))) {
            problems.push(format!(
                "row {line}: sector {} is not inside delegation {} and governorate {}",
                text(sec),
                text(del),
                text(gov)
            ));
        }
    }
    if problems.is_empty() {
        Ok(units)
    } else {
        Err(problems)
    }
}

/// What is wrong with the units read, if anything.
fn check(units: &Units, expected: &Expected) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    for (code, unit) in units {
        if !matches!(code.len(), 2 | 4 | 6) || !code.bytes().all(|b| b.is_ascii_digit()) {
            problems.push(format!("`{code}` is not a code of 2, 4 or 6 digits"));
        }
        for name in [&unit.french, &unit.arabic] {
            if name.is_empty() || name.contains(['\t', '\n', '\r']) {
                problems.push(format!("{code} has an empty or broken name"));
            }
        }
    }
    let count = |digits: usize| units.keys().filter(|code| code.len() == digits).count();
    for (level, found, wanted) in [
        ("governorates", count(2), expected.governorates),
        ("delegations", count(4), expected.delegations),
        ("sectors", count(6), expected.sectors),
    ] {
        if found != wanted {
            problems.push(format!("{found} {level}; {wanted} expected"));
        }
    }
    let people: u64 = units
        .iter()
        .filter(|(code, _)| code.len() == 2)
        .map(|(_, unit)| unit.population)
        .sum();
    if people != expected.population {
        problems.push(format!(
            "{people} people in all; {} expected",
            expected.population
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn cell_text(cell: &Data) -> String {
    cell.to_string().trim().to_owned()
}

/// A count, whether the cell holds it as a whole number, as a decimal with nothing after the
/// point, or as text.
fn whole(cell: &Data) -> Option<u64> {
    let number = cell.as_i64()?;
    let exact = cell
        .as_f64()
        .is_some_and(|f| f.fract() == 0.0 || cell.is_int());
    exact.then(|| u64::try_from(number).ok())?
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]
    use super::*;
    use std::io::Write as _;

    /// A workbook of one sheet, as small as the format allows.
    fn workbook(rows: &[Vec<String>]) -> Vec<u8> {
        let mut sheet = String::from(
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
        );
        for (r, row) in rows.iter().enumerate() {
            let _ = write!(sheet, r#"<row r="{}">"#, r + 1);
            for (c, cell) in row.iter().enumerate() {
                let letter = char::from(b'A' + u8::try_from(c).expect("few columns"));
                let _ = write!(
                    sheet,
                    r#"<c r="{letter}{}" t="inlineStr"><is><t>{cell}</t></is></c>"#,
                    r + 1
                );
            }
            sheet.push_str("</row>");
        }
        sheet.push_str("</sheetData></worksheet>");
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in [
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#,
            ),
            (
                "_rels/.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Population" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/worksheets/sheet1.xml", sheet.as_str()),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .expect("a zip entry");
            zip.write_all(text.as_bytes()).expect("written");
        }
        zip.finish().expect("a zip").into_inner()
    }

    fn rows() -> Vec<Vec<String>> {
        let row = |cells: [&str; 11]| cells.map(str::to_owned).to_vec();
        vec![
            COLUMNS.map(str::to_owned).to_vec(),
            row([
                "2",
                "11",
                "Tunis",
                "تونس",
                "1151",
                "Carthage",
                "قرطاج",
                "115151",
                "Amilcar ",
                "أميلكار",
                "23",
            ]),
            row([
                "2",
                "11",
                "Tunis",
                "تونس",
                "1151",
                "Carthage",
                "قرطاج",
                "115151",
                "Amilcar",
                "أميلكار",
                "29",
            ]),
            row([
                "2",
                "11",
                "Tunis",
                "تونس",
                "1152",
                "La medina",
                "المدينة",
                "115251",
                "El hafsia",
                "الحفصية",
                "40",
            ]),
        ]
    }

    const SMALL: Expected = Expected {
        sha256: "none",
        governorates: 1,
        delegations: 2,
        sectors: 2,
        population: 92,
    };

    #[test]
    fn a_sound_workbook_gives_one_row_per_code() {
        let text = table(&workbook(&rows()), &SMALL).unwrap_or_else(|p| panic!("{p:?}"));
        let body: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(
            body,
            [
                "11\tTunis\tتونس\t92\t2",
                "1151\tCarthage\tقرطاج\t52\t",
                "115151\tAmilcar\tأميلكار\t52\t",
                "1152\tLa medina\tالمدينة\t40\t",
                "115251\tEl hafsia\tالحفصية\t40\t",
            ]
        );
    }

    /// One altered cell at a time: nothing is written and the failed check is named.
    #[test]
    fn an_altered_workbook_gives_no_table() {
        for (row, column, value, problem) in [
            (1, 7, "125151", "is not inside delegation"),
            (1, 7, "11515", "is not a code of 2, 4 or 6 digits"),
            (2, 5, "Cartage", "a second name or district for 1151"),
            (3, 10, "41", "93 people in all; 92 expected"),
            (3, 10, "4.5", "the population is not a whole number"),
            (3, 8, "", "an empty or broken name"),
            (0, 10, "Habitants", "no column `Population`"),
        ] {
            let mut rows = rows();
            value.clone_into(
                rows.get_mut(row)
                    .and_then(|r| r.get_mut(column))
                    .expect("a cell"),
            );
            let problems = table(&workbook(&rows), &SMALL).expect_err(problem);
            assert!(
                problems.iter().any(|p| p.contains(problem)),
                "{problem}: {problems:?}"
            );
        }
    }
}

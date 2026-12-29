//! The table of a full rainfall report, from recorded files (#587).
//!
//! `second-reader-rain.tsv` holds the figures as Poppler finds them, row by row. It is written
//! without this project's code (`fixtures/publications/README.md`).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod publisher_sites;

use std::collections::BTreeMap;

use publisher_sites::recorded_of;
use tn_publications::{
    Month, RAIN_PAGES, Refused, Series, SeriesColumn, SeriesRow, Tables, Why, read_rain_report,
};
use tn_tabular::{IngestLimits, PlacedPages};

/// The report whose figures of last season are right but for one.
const DECEMBER: (&str, Month, u8) = ("pluviometrie-2026-12-25.pdf", month(2026, 12), 25);
/// One titled with the last day it covers, whose averages of last season are wrong.
const OCTOBER: (&str, Month, u8) = ("pluviometrie-2026-10-11.pdf", month(2026, 10), 11);
/// One whose font writes `عٌن` for `عين` and `طبرلة` for `طبرقة`.
const FEBRUARY: (&str, Month, u8) = ("pluviometrie-2018-02-06.pdf", month(2018, 2), 6);

const fn month(year: u16, month: u8) -> Month {
    Month { year, month }
}

fn placed(file: &str) -> PlacedPages {
    let pages: Vec<u32> = RAIN_PAGES.collect();
    let bytes = recorded_of("onagri", file);
    tn_tabular::extract_placed_text(&bytes, &IngestLimits::default(), &pages)
        .expect("the recorded report is read")
}

fn tables((file, month, day): (&str, Month, u8)) -> Tables {
    read_rain_report(&placed(file), month, day)
}

fn table(report: (&str, Month, u8), id: &str) -> Series {
    let table = tables(report).remove(id).expect("a table of the report");
    table.unwrap_or_else(|refused| panic!("{} {id}: {refused:?}", report.0))
}

/// The report of December after a change of its text; its words stand as they are drawn, the last
/// letter of an Arabic word first.
fn changed(change: impl Fn(&mut PlacedPages)) -> BTreeMap<&'static str, Result<Series, Refused>> {
    let mut pages = placed(DECEMBER.0);
    change(&mut pages);
    read_rain_report(&pages, DECEMBER.1, DECEMBER.2)
}

/// Change the words that are `from`, the first `count` of them.
fn write(pages: &mut PlacedPages, from: &str, to: &str, count: usize) {
    let mut left = count;
    for piece in pages.pages.iter_mut().flat_map(|page| &mut page.pieces) {
        if left > 0 && piece.text.trim() == from {
            piece.text = to.to_owned();
            left -= 1;
        }
    }
    assert_eq!(left, 0, "`{from}` is not {count} times on the pages");
}

fn why(read: &BTreeMap<&'static str, Result<Series, Refused>>, id: &str) -> String {
    match read[id].as_ref().map_err(|refused| &refused.why) {
        Err(Why::UnknownLayout(what) | Why::AnotherDocument(what)) => what.clone(),
        Err(Why::FailedChecks(which)) => which.join("; "),
        other => panic!("{id} is not refused as expected: {other:?}"),
    }
}

fn row<'a>(series: &'a Series, label: &str) -> &'a SeriesRow {
    let found = series
        .rows
        .iter()
        .find(|row| row.label.trim_end_matches(" *") == label || row.label.starts_with(label));
    found.unwrap_or_else(|| panic!("no row `{label}`"))
}

/// The figures of a row by the name of their column, without those that are not given.
fn cells(series: &Series, label: &str) -> BTreeMap<String, f64> {
    let names = series.columns.iter().map(SeriesColumn::key);
    names
        .zip(&row(series, label).values)
        .filter_map(|(name, value)| Some((name, (*value)?)))
        .collect()
}

fn named(figures: &[(&str, f64)]) -> BTreeMap<String, f64> {
    figures
        .iter()
        .map(|(name, value)| ((*name).to_owned(), *value))
        .collect()
}

#[test]
fn a_station_has_its_thirteen_figures() {
    let stations = table(DECEMBER, "stations");
    // Typed from the page.
    let jendouba = named(&[
        ("day", 0.2),
        ("month", 18.6),
        ("month usual", 60.5),
        ("month % of usual", 31.0),
        ("season", 80.9),
        ("season usual", 170.3),
        ("season % of usual", 47.0),
        ("month last season", 26.6),
        ("season last season", 149.9),
        ("month less last season", -8.0),
        ("season % of last season", 54.0),
        ("year usual", 462.0),
        ("season % of year", 17.0),
    ]);
    assert_eq!(cells(&stations, "جندوبة"), jendouba);
    assert_eq!(row(&stations, "جندوبة").label, "جندوبة *");
    assert_eq!(stations.sheet, "pages 1-2");
    let star = stations.notes.iter().find(|note| note.mark == "*");
    let star = star.expect("what the star says");
    assert!(
        star.text.contains("National Institute of Meteorology"),
        "{star:?}"
    );
}

/// The periods are those the page prints: rain to the 24th, reported on the 25th.
#[test]
fn each_column_says_which_days_it_covers() {
    let of = |report, id: &str| -> Vec<(String, u16, Option<String>)> {
        let columns = table(report, id).columns;
        let said = columns.into_iter();
        said.map(|column| (column.key(), column.year, column.months))
            .collect()
    };
    let december = of(DECEMBER, "regions");
    let period = |name: &str, columns: &[(String, u16, Option<String>)]| {
        let found = columns.iter().find(|(key, ..)| key == name);
        let (_, year, months) = found
            .unwrap_or_else(|| panic!("no column `{name}`"))
            .clone();
        (year, months.unwrap_or_default())
    };
    assert_eq!(period("day", &december), (2026, "24 December".to_owned()));
    assert_eq!(
        period("month", &december),
        (2026, "1-24 December".to_owned())
    );
    let season = "1 September-24 December".to_owned();
    assert_eq!(period("season", &december), (2026, season.clone()));
    assert_eq!(period("season last season", &december), (2025, season));
    assert_eq!(period("year usual", &december), (2026, String::new()));
    // The season begins in the year before.
    let february = of(FEBRUARY, "regions");
    let season = "1 September 2017-5 February".to_owned();
    assert_eq!(period("season", &february), (2018, season));
    let season = "1 September 2016-5 February".to_owned();
    assert_eq!(period("season last season", &february), (2017, season));
}

#[test]
fn the_regions_and_the_country_are_a_table_of_their_own() {
    let regions = table(DECEMBER, "regions");
    let labels: Vec<&str> = regions.rows.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "الشمال الغربي / North-West",
            "الشمال الشرقي / North-East",
            "الوسط الغربي / Centre-West",
            "الوسط الشرقي / Centre-East",
            "الجنوب الغربي / South-West",
            "الجنوب الشرقي / South-East",
            "كامل البلاد / Whole country",
        ]
    );
    let country = cells(&regions, "كامل البلاد");
    assert_eq!(country.len(), 13);
    assert_eq!(
        (country["season last season"], country["year usual"]),
        (71.1, 231.5)
    );
    assert_eq!(regions.sheet, "page 2");
}

/// The font of the older reports has no letter for some it draws.
#[test]
fn a_damaged_name_is_given_as_it_is_drawn() {
    let stations = table(FEBRUARY, "stations");
    for name in [
        "عين دراهم",
        "طبرقة",
        "سد ملاق",
        "ساقية سيدي يوسف",
        "قليبية",
        "بني خداش",
    ] {
        row(&stations, name);
    }
    assert!(stations.left_out.rows.is_empty(), "{:?}", stations.left_out);
}

/// No title names a group, so its average says whose it is.
#[test]
fn an_average_names_its_stations() {
    let stations = table(DECEMBER, "stations");
    let averages: Vec<&str> = stations
        .rows
        .iter()
        .map(|row| row.label.as_str())
        .filter(|label| label.starts_with("المعدل"))
        .collect();
    assert_eq!(averages.len(), 21);
    assert_eq!(
        averages[0],
        "المعدل: جندوبة، بوسالم، غار الدماء، عين دراهم، طبرقة، سد بوهرتمة"
    );
    assert_eq!(averages[20], "المعدل: تطاوين، غمراسن، رمادة");
}

/// Every figure of the two tables is the one Poppler finds, or is named as left out.
#[test]
fn every_figure_is_the_second_readers() {
    let second = String::from_utf8(recorded_of("", "second-reader-rain.tsv"));
    let second = second.expect("the second reading is text");
    for report in [DECEMBER, OCTOBER, FEBRUARY] {
        let read = [table(report, "stations"), table(report, "regions")];
        let lines: Vec<Vec<&str>> = second
            .lines()
            .map(|line| line.split('\t').collect())
            .filter(|line: &Vec<&str>| line[0].ends_with(report.0))
            .collect();
        let rows: Vec<(&Series, &SeriesRow)> = read
            .iter()
            .flat_map(|series| series.rows.iter().map(move |row| (series, row)))
            .collect();
        assert_eq!(rows.len(), lines.len(), "{}", report.0);
        let mut compared = 0;
        for ((series, row), line) in rows.into_iter().zip(lines) {
            for (at, printed) in line[4].split('|').enumerate() {
                let column = &series.columns[at];
                let figure: Option<f64> =
                    printed.trim_end_matches('%').replace(',', ".").parse().ok();
                if let Some(value) = row.values[at] {
                    assert_eq!(
                        Some(value),
                        figure,
                        "{} {} {}",
                        report.0,
                        row.label,
                        column.key()
                    );
                    compared += 1;
                    continue;
                }
                let of_a_note = series.notes.iter().any(|note| {
                    note.mark == "averages" && row.label.starts_with("المعدل")
                        || note.mark == "last season" && line[2] == "3"
                });
                let cell = format!("{}:{}", column.at, row.at);
                let mut left_out = series.left_out.values.iter();
                let said = match printed {
                    "" => true,
                    "#DIV/0!" => of_a_note || series.gaps.iter().any(|gap| gap.at == cell),
                    _ => {
                        of_a_note
                            || left_out.any(|value| {
                                value.label == row.label && value.column == column.key()
                            })
                    }
                };
                assert!(
                    said,
                    "{} {} {}: {printed} is lost",
                    report.0,
                    row.label,
                    column.key()
                );
            }
        }
        assert!(compared > 1_800, "{}: {compared}", report.0);
    }
}

/// The observatory left the averages of last season empty in October 2026, and its regions have the
/// figures of another day. What the stations say of the same columns is right.
#[test]
fn an_average_that_cannot_be_one_is_left_out() {
    let stations = table(OCTOBER, "stations");
    let average = cells(&stations, "المعدل: جندوبة");
    for column in [
        "month last season",
        "season last season",
        "month less last season",
        "season % of last season",
    ] {
        assert!(!average.contains_key(column), "{column}: {average:?}");
    }
    assert_eq!(average["season"], 45.8);
    assert_eq!(cells(&stations, "جندوبة")["season last season"], 65.7);
    let note = stations.notes.iter().find(|note| note.mark == "averages");
    assert!(note.expect("a note").text.contains("8 to 11"), "{note:?}");

    let regions = table(OCTOBER, "regions");
    let country = cells(&regions, "كامل البلاد");
    assert_eq!((country["season"], country["season usual"]), (31.7, 32.7));
    assert!(!country.contains_key("season last season"), "{country:?}");
    let note = regions.notes.iter().find(|note| note.mark == "last season");
    assert!(note.expect("a note").text.contains("8 to 11"), "{note:?}");

    // One alone is named, and the others stay.
    let stations = table(DECEMBER, "stations");
    let left_out: Vec<(&str, &str, &str)> = stations
        .left_out
        .values
        .iter()
        .map(|value| {
            (
                value.label.as_str(),
                value.column.as_str(),
                value.printed.as_str(),
            )
        })
        .collect();
    let gabes = "المعدل: قابس، الحامة، المطوية، مطماطة";
    assert_eq!(
        left_out,
        [
            (gabes, "season last season", "50,0"),
            (gabes, "season % of last season", "38%"),
        ]
    );
    assert!(cells(&stations, "المعدل: جندوبة").contains_key("season last season"));
}

/// What is left out of a table, for one row.
fn left_out_of(series: &Series, label: &str) -> Vec<String> {
    let values = series.left_out.values.iter();
    values
        .filter(|value| value.label.starts_with(label))
        .map(|value| value.column.clone())
        .collect()
}

/// `0,0` stands where an average was not filled in. One of its stations had none, so it is not
/// outside their range.
#[test]
fn an_empty_average_is_left_out() {
    let read = changed(|pages| write(pages, "1,6", "0,0", 1));
    let stations = read["stations"].as_ref().expect("the others");
    assert_eq!(left_out_of(stations, "المعدل: جندوبة"), ["day"]);
}

/// The average of the group is that of its stations, so the amount is right and its share is not.
#[test]
fn an_amount_that_its_average_confirms_stays() {
    let read = changed(|pages| write(pages, "45%", "95%", 1));
    let stations = read["stations"].as_ref().expect("the others");
    assert_eq!(left_out_of(stations, "طبرقة"), ["season % of last season"]);
    assert_eq!(cells(stations, "طبرقة")["season last season"], 505.7);
}

/// Without the end of a group its stations would be read as those of the next.
#[test]
fn a_report_without_all_its_groups_or_regions_is_refused() {
    let without = |name: &str| {
        let read = changed(|pages| {
            let mut pieces = pages.pages.iter_mut().flat_map(|page| &mut page.pieces);
            let named = pieces.find(|piece| piece.left > 480.0 && piece.text.trim() == name);
            named.expect("the name").text = "ةدج".to_owned();
        });
        why(&read, "stations")
    };
    let said = without("لدعملا");
    assert!(said.contains("20 groups"), "{said}");
    let said = without("يبرغلا طسولا");
    assert!(said.contains("its regions are"), "{said}");
}

/// Where nothing fell the season before, the file has an error for its share.
#[test]
fn an_error_of_the_file_is_named_as_one() {
    let stations = table(OCTOBER, "stations");
    assert!(!stations.gaps.is_empty());
    for gap in &stations.gaps {
        let (column, line) = gap.at.split_once(':').expect("a column and a row");
        assert!(
            stations.columns.iter().any(|known| known.at == column),
            "{gap:?}"
        );
        let line: usize = line.parse().expect("a row");
        assert!(stations.rows.iter().any(|row| row.at == line), "{gap:?}");
    }
}

/// A report is named by its title. It must be the report of that day, or of the rain to it.
#[test]
fn a_report_of_another_day_is_refused() {
    let read = |day: u8| read_rain_report(&placed(DECEMBER.0), DECEMBER.1, day);
    assert!(read(25)["stations"].is_ok());
    assert!(read(24)["stations"].is_ok());
    for day in [23, 26] {
        let said = why(&read(day), "stations");
        assert!(said.contains("24 December 2026"), "{said}");
    }
    let read = changed(|pages| {
        for piece in &mut pages.pages[0].pieces {
            piece.text = piece.text.replace("ةياغ", "دعب");
        }
    });
    let said = why(&read, "regions");
    assert!(said.contains("to which day"), "{said}");
}

#[test]
fn a_list_of_the_last_hours_has_no_table() {
    for file in ["pluies-24h-2026-12-08.pdf", "pluies-24h-2026-12-28.pdf"] {
        let read = read_rain_report(&placed(file), month(2026, 12), 8);
        for id in ["regions", "stations"] {
            let refused = read[id].as_ref().expect_err("no table");
            assert!(
                matches!(&refused.why, Why::AnotherDocument(_)),
                "{file}: {refused:?}"
            );
        }
    }
}

/// The line over the figures numbers the columns and says how five of them are reckoned.
#[test]
fn another_head_is_refused() {
    let read = changed(|pages| write(pages, "8-2=10", "9-2=10", 3));
    let said = why(&read, "stations");
    assert!(said.contains("9-2=10"), "{said}");
}

/// A figure that disagrees with those beside it goes, with what nothing else confirms.
#[test]
fn a_share_that_does_not_fit_is_left_out() {
    // The share of the month in Jendouba: 18,6 of 60,5 is 31%.
    let read = changed(|pages| write(pages, "60,5", "160,5", 1));
    let stations = read["stations"].as_ref().expect("one wrong figure");
    let left_out: Vec<&str> = stations
        .left_out
        .values
        .iter()
        .filter(|value| value.label == "جندوبة *")
        .map(|value| value.column.as_str())
        .collect();
    assert_eq!(left_out, ["month usual", "month % of usual"]);
    assert_eq!(cells(stations, "جندوبة")["month"], 18.6);
}

/// A share without its sign, or an amount with one, is a figure from the next column.
#[test]
fn a_figure_of_another_kind_takes_its_line_out() {
    for (from, to) in [("47%", "47"), ("80,9", "80,9%")] {
        let read = changed(|pages| write(pages, from, to, 1));
        let stations = read["stations"].as_ref().expect("the others");
        let [row] = stations.left_out.rows.as_slice() else {
            panic!("{to}: {:?}", stations.left_out.rows);
        };
        assert_eq!(stations.rows.len(), 143, "{to}");
        assert!(
            row.why.contains(&format!("`{to}` is no figure of")),
            "{row:?}"
        );
    }
}

#[test]
fn a_table_that_disagrees_in_many_places_is_refused() {
    let read = changed(|pages| {
        // The usual rain of the season, moved one line down.
        let mut before = String::from("1,0");
        for piece in pages.pages.iter_mut().flat_map(|page| &mut page.pieces) {
            let middle = f64::midpoint(piece.left, piece.right);
            let figure = piece.text.contains(',');
            if figure && (325.0..350.0).contains(&middle) {
                std::mem::swap(&mut piece.text, &mut before);
            }
        }
    });
    let said = why(&read, "stations");
    assert!(said.contains("season"), "{said}");
}

#[test]
fn a_station_that_is_not_known_is_named_and_left_out() {
    let read = changed(|pages| write(pages, "ةقربط", "ةدج", 1));
    let stations = read["stations"].as_ref().expect("the others");
    let [row] = stations.left_out.rows.as_slice() else {
        panic!("{:?}", stations.left_out.rows);
    };
    assert!(row.label.contains("جدة"), "{row:?}");
    assert_eq!(stations.rows.len(), 143);

    let read = changed(|pages| {
        for piece in pages.pages.iter_mut().flat_map(|page| &mut page.pieces) {
            if piece.text.contains('س') && !piece.text.contains('م') {
                piece.text = "ةدج".to_owned();
            }
        }
    });
    let said = why(&read, "stations");
    assert!(said.contains("جدة"), "{said}");
}

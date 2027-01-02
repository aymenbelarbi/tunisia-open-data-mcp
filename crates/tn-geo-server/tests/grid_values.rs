//! `read_grid_values` over the publishers' recorded bytes, against what GDAL read from the same
//! files on the same day (#755, #756).

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

mod grid_publishers;
mod map_services;

use std::collections::BTreeSet;

use grid_publishers::GridPublishers;
use grid_publishers::recording::folder;
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tn_geo_server::GeoMcpServer;
use tn_geo_server::grids::{TEST_POINTS, grid_ids};
use tn_mcp_common::{ToolErrorKind, ToolFailure};

async fn ask(server: &GeoMcpServer, arguments: Value) -> Result<Value, ToolFailure> {
    let args = serde_json::from_value(arguments).expect("arguments");
    server
        .read_grid_values(Parameters(args))
        .await
        .map(|answer| serde_json::to_value(answer.0).expect("json"))
}

/// A question about Tunis.
fn tunis(layer: &str) -> Value {
    json!({ "layer": layer, "latitude": 36.806, "longitude": 10.181 })
}

fn months(from: &str, to: &str) -> Value {
    let mut arguments = tunis("rainfall");
    arguments["from"] = json!(from);
    arguments["to"] = json!(to);
    arguments
}

fn values(answer: &Value) -> &Vec<Value> {
    answer["data"]["values"].as_array().expect("values")
}

/// The caveats of a kind.
fn caveats(answer: &Value, kind: &str) -> Vec<Value> {
    answer["caveats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|caveat| caveat["caveat"] == kind)
        .cloned()
        .collect()
}

/// One line of the comparison with the other reader.
#[derive(Debug, Clone)]
struct Compared {
    layer: String,
    measure: String,
    period: String,
    place: String,
    theirs: String,
    same: String,
    address: String,
}

fn compared() -> Vec<Compared> {
    let text = std::fs::read_to_string(folder().join("compared.tsv")).expect("the comparison");
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .skip(1)
        .map(|line| {
            let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            let [layer, measure, period, place, _, theirs, same, address] =
                fields.try_into().expect("eight fields");
            Compared {
                layer,
                measure,
                period,
                place,
                theirs,
                same,
                address,
            }
        })
        .collect()
}

/// Every layer at every test point, over the recorded bytes, gives what the other reader has. The
/// table of layers and the comparison hold the same measures, so a layer that is added without
/// being compared fails here.
#[tokio::test]
async fn every_value_is_the_one_that_another_reader_has() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let compared = compared();
    let mut looked_at = 0;
    for layer in grid_ids() {
        for (place, latitude, longitude) in TEST_POINTS {
            let arguments = json!({ "layer": layer, "latitude": latitude, "longitude": longitude });
            let answer = ask(&server, arguments).await.expect("an answer");
            let rows: Vec<&Compared> = compared
                .iter()
                .filter(|row| row.layer == layer && row.place == place)
                .collect();
            assert_eq!(values(&answer).len(), rows.len(), "{layer} at {place}");
            for (value, row) in values(&answer).iter().zip(rows) {
                let what = format!("{layer} {} at {place}", row.measure);
                assert_eq!(row.same, "yes", "{what}");
                assert_eq!(value["measure"], row.measure.as_str(), "{what}");
                assert_eq!(value["period"].as_str().unwrap_or(""), row.period, "{what}");
                assert_eq!(value["address"], row.address.as_str(), "{what}");
                match row.theirs.parse::<f64>() {
                    Ok(theirs) => {
                        let ours = value["value"].as_f64().expect("a number");
                        let near = theirs.abs().mul_add(1e-6, 1e-9);
                        assert!((ours - theirs).abs() <= near, "{what}: {ours}, {theirs}");
                        assert_eq!(value.get("absent"), None, "{what}");
                    }
                    Err(_) => {
                        assert_eq!(value["absent"], row.theirs.as_str(), "{what}");
                        assert_eq!(value.get("value"), None, "{what}");
                    }
                }
                looked_at += 1;
            }
        }
    }
    assert_eq!(looked_at, compared.len(), "the comparison has other layers");
}

/// Every recorded question again, in a process that was started in an empty folder which is also
/// its home and its place for temporary files. The answers are the same, and the folder is still
/// empty: nothing of a grid is stored (#751, ADR-0010).
#[test]
fn nothing_of_a_grid_is_written_to_disk() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("grids-store-nothing");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("an empty folder");
    let mut child = std::process::Command::new(std::env::current_exe().expect("this program"));
    child.args([
        "--exact",
        "every_value_is_the_one_that_another_reader_has",
        "--test-threads=1",
    ]);
    for place in [
        "HOME",
        "TMPDIR",
        "TEMP",
        "TMP",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "LOCALAPPDATA",
    ] {
        child.env(place, &folder);
    }
    let run = child.current_dir(&folder).output().expect("a run");
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let left: Vec<_> = std::fs::read_dir(&folder)
        .expect("the folder")
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .collect();
    assert!(left.is_empty(), "written beside the program: {left:?}");
}

/// The comparison meets each reason for which a cell has no value, apart from a missing file.
#[test]
fn the_comparison_has_empty_cells_and_points_outside() {
    let compared = compared();
    let reasons: BTreeSet<&str> = compared
        .iter()
        .map(|row| row.theirs.as_str())
        .filter(|theirs| theirs.parse::<f64>().is_err())
        .collect();
    assert_eq!(reasons, BTreeSet::from(["no_data", "outside"]));
}

/// The report shows the numbers that were compared, and a row for each layer.
#[test]
fn the_report_shows_what_was_compared() {
    let report = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/07-reference/GEO-GRID-CHECK-2027-01-02.md"),
    )
    .expect("the report");
    let shown: Vec<&str> = report
        .split("grid-values -->")
        .nth(1)
        .expect("the table, between two marks")
        .lines()
        .filter(|line| line.starts_with("| `"))
        .collect();
    let mut expected: Vec<String> = Vec::new();
    for row in compared() {
        let period = match row.period.as_str() {
            "" => "—",
            period => period,
        };
        let start = format!("| `{}` | `{}` | {period} | ", row.layer, row.measure);
        let cell = format!("{} | ", row.theirs.replace("no_data", "no data"));
        match expected.iter_mut().find(|line| line.starts_with(&start)) {
            Some(line) => line.push_str(&cell),
            None => expected.push(start + &cell),
        }
    }
    let expected: Vec<&str> = expected.iter().map(|line| line.trim_end()).collect();
    assert_eq!(shown, expected);
}

/// The study inside the program is the one its publisher posted, byte for byte.
#[test]
fn the_recorded_study_is_as_its_publisher_posted_it() {
    use sha2::Digest as _;

    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recorded/ras-jebel");
    let posted = [
        (
            "pente.tif",
            "34a411871854286942e4c1b9d5c837c9b42bc0ff0d0988b74e5337cf9877284a",
        ),
        (
            "prof_eau.tif",
            "a56560f17bfdebba881c7671f2e346faddf7027472c9f3373d125a7022c7c227",
        ),
        (
            "recharge_eff.tif",
            "fc5ff844570e4ed4e2b2b22f5b25a07ad91935b3d8a09a6e82a279342aa3337d",
        ),
        (
            "vulnerabilite_globale.tif",
            "9ec1d68771dc2f6be66494a8bd184344fb4edca8d849819d41ba7f736f42f962",
        ),
        (
            "vulnerabilite_horizontale.tif",
            "a59af5ad3c6ebab1138e9a1a8a486eed320967ce6047022dd5b54d2cc470c64c",
        ),
        (
            "vulnerabilite_verticale.tif",
            "4625ff3d4910c589a8259f2ecb59199823405cebb0d5281196e6b49fba4e325b",
        ),
    ];
    for (file, expected) in posted {
        let bytes = std::fs::read(folder.join(file)).expect("a recorded file");
        let found: String = sha2::Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(found, expected, "{file}");
    }
    let files = std::fs::read_dir(&folder).expect("the folder").count();
    assert_eq!(files, posted.len());
}

/// An answer says what its numbers are, whose they are and on which terms, and holds nothing of
/// another layer.
#[tokio::test]
async fn an_answer_describes_its_own_layer_and_no_other() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    for layer in grid_ids() {
        let answer = ask(&server, tunis(layer)).await.expect("an answer");
        let data = &answer["data"];
        assert_eq!(data["layer"], layer);
        for field in ["holds", "data", "coverage", "limits"] {
            assert!(data[field].as_str().is_some_and(|text| !text.is_empty()));
        }
        assert!(data["cell_metres"].as_u64().is_some_and(|side| side > 0));
        let described: BTreeSet<&str> = data["measures"]
            .as_array()
            .expect("measures")
            .iter()
            .map(|measure| measure["measure"].as_str().expect("a name"))
            .collect();
        let given: BTreeSet<&str> = values(&answer)
            .iter()
            .map(|value| value["measure"].as_str().expect("a name"))
            .collect();
        assert_eq!(given, described, "{layer}");
        // A day, and never the text of a header.
        for date in values(&answer).iter().filter_map(|v| v.get("file_date")) {
            let day = date.as_str().expect("text");
            assert_eq!(day.len(), 10, "{layer}: {day}");
            assert!(
                tn_mcp_common::date::read_date(day).is_ok(),
                "{layer}: {day}"
            );
        }
        let [source] = data["sources"].as_array().expect("sources").as_slice() else {
            panic!("{layer} has one source");
        };
        assert_eq!(source["id"], data["source_id"], "{layer}");
        assert_eq!(source["authority"], "external", "{layer}");
        assert!(source["publisher"].is_string() && source["evidence"].is_string());
        let terms = &answer["source"]["terms"];
        assert!(terms["terms_ref"].is_string(), "{layer}: {terms}");
        assert!(terms["publisher_kind"].is_string(), "{layer}: {terms}");
    }
}

/// A class is given with its code and its name.
#[tokio::test]
async fn a_class_has_the_name_of_the_legend() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let answer = ask(&server, tunis("land-cover-2021")).await.expect("land");
    assert_eq!(values(&answer)[0]["value"], 50.0);
    assert_eq!(values(&answer)[0]["class"], "built-up");
    let answer = ask(&server, tunis("rainfall")).await.expect("rain");
    assert_eq!(values(&answer)[0].get("class"), None);
}

#[tokio::test]
async fn the_newest_month_is_the_newest_that_is_published() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let answer = ask(&server, tunis("rainfall")).await.expect("rain");
    // At noon of 2 January the last whole month is December, which was not out yet.
    assert_eq!(values(&answer)[0]["period"], "2026-11");
    let asked = publishers.asked();
    assert!(asked[0].contains("data_20261201_"), "{asked:?}");
    assert!(asked[1].contains("data_20261101_"), "{asked:?}");
}

/// A month that is asked for by name is not replaced by another.
#[tokio::test]
async fn a_month_without_a_file_is_said_to_have_none() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let answer = ask(&server, months("2026-12", "2026-12"))
        .await
        .expect("an answer");
    assert_eq!(values(&answer).len(), 1);
    assert_eq!(values(&answer)[0]["period"], "2026-12");
    assert_eq!(values(&answer)[0]["absent"], "no_file");
    assert_eq!(values(&answer)[0].get("value"), None);
}

/// More months than a call reads: the first twelve, and where to go on.
#[tokio::test]
async fn a_long_series_is_cut_and_says_where_it_goes_on() {
    let publishers = GridPublishers::start();
    publishers.repeat_the_recorded_step();
    let (server, _) = publishers.server();
    let answer = ask(&server, months("2024-11", "2026-02"))
        .await
        .expect("an answer");
    let periods: Vec<&str> = values(&answer)
        .iter()
        .map(|value| value["period"].as_str().expect("a month"))
        .collect();
    assert_eq!(periods.len(), 12);
    assert_eq!((periods[0], periods[11]), ("2024-11", "2025-10"));
    assert_eq!(answer["data"]["next_from"], "2025-11");
    assert_eq!(caveats(&answer, "truncated").len(), 1);

    let rest = ask(&server, months("2025-11", "2026-02"))
        .await
        .expect("an answer");
    assert_eq!(values(&rest).len(), 4);
    assert_eq!(rest["data"].get("next_from"), None);
    assert!(caveats(&rest, "truncated").is_empty());
}

/// One file of several does not answer: the others are given, and the gap is named.
#[tokio::test]
async fn a_value_that_could_not_be_read_is_named_and_the_others_stay() {
    let publishers = GridPublishers::start();
    publishers.silence("lossyear");
    let (server, _) = publishers.server();
    let answer = ask(&server, tunis("tree-cover")).await.expect("an answer");
    let gaps: Vec<&Value> = values(&answer)
        .iter()
        .filter(|value| value["absent"] == "not_read")
        .collect();
    assert_eq!(gaps.len(), 1);
    assert!(values(&answer).len() > 1);
    let [caveat] = &caveats(&answer, "partial_coverage")[..] else {
        panic!("one caveat: {answer}");
    };
    let measure = gaps[0]["measure"].as_str().expect("a name");
    assert!(caveat["detail"].as_str().expect("text").contains(measure));
}

#[tokio::test]
async fn a_publisher_that_answers_nothing_is_an_error_and_no_empty_answer() {
    let publishers = GridPublishers::start();
    publishers.silence("/");
    let (server, _) = publishers.server();
    for layer in ["rainfall", "sea-depth", "population-2021"] {
        let failure = ask(&server, tunis(layer)).await.expect_err("no answer");
        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable, "{layer}");
    }
}

/// A file that is replaced between two reads is read again from the start. One that is replaced
/// every time is refused: half of one edition and half of another is no value.
#[tokio::test]
async fn parts_of_two_editions_are_never_put_together() {
    let publishers = GridPublishers::start();
    publishers.replace("N36_00_E010", 1);
    let (server, _) = publishers.server();
    let answer = ask(&server, tunis("elevation")).await.expect("an answer");
    assert_eq!(values(&answer)[0]["value"], 6.160_082);
    let asked = publishers.asked();
    let heads = asked.iter().filter(|a| a.ends_with(" 0-32767")).count();
    assert_eq!(heads, 2, "{asked:?}");

    let publishers = GridPublishers::start();
    publishers.replace("N36_00_E010", 1_000);
    let (server, _) = publishers.server();
    let failure = ask(&server, tunis("elevation")).await.expect_err("refused");
    assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
    assert!(failure.message().contains("replaced"), "{failure:?}");
}

/// What was read is kept for a day, and a second question about the same square asks nobody.
#[tokio::test]
async fn a_file_is_read_once_a_day() {
    let publishers = GridPublishers::start();
    let (server, hands) = publishers.server();
    let first = ask(&server, tunis("elevation")).await.expect("an answer");
    let cost = publishers.asked().len();
    assert!(cost > 0);
    hands.forward(3_600);
    let second = ask(&server, tunis("elevation")).await.expect("an answer");
    assert!(publishers.asked().is_empty());
    assert_eq!(first["data"]["values"], second["data"]["values"]);
    // The answer is as old as what it was read from.
    assert_eq!(
        first["source"]["retrieved_at"],
        second["source"]["retrieved_at"]
    );
    hands.forward(3 * 86_400);
    ask(&server, tunis("elevation")).await.expect("an answer");
    assert_eq!(publishers.asked().len(), cost);
}

/// A service for one point is told the point, rounded to some hundred metres, and nothing of it
/// is kept (ADR-0030).
#[tokio::test]
async fn a_point_service_sees_a_rounded_point_and_is_asked_each_time() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    for _ in 0..2 {
        let arguments = json!({
            "layer": "sea-depth", "latitude": 36.806_043, "longitude": 10.181_317,
        });
        ask(&server, arguments).await.expect("an answer");
        let asked = publishers.asked();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert!(asked[0].contains("10.181"), "{asked:?}");
        assert!(!asked[0].contains("10.1813"), "{asked:?}");
    }
}

/// The aquifer maps are in the program.
#[tokio::test]
async fn a_recorded_grid_asks_nobody() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let arguments = json!({
        "layer": "aquifer-ras-jebel", "latitude": 37.215, "longitude": 10.12,
    });
    let answer = ask(&server, arguments).await.expect("an answer");
    assert!(
        values(&answer)
            .iter()
            .all(|value| value["value"].is_number())
    );
    assert!(publishers.asked().is_empty());
}

#[tokio::test]
async fn what_cannot_be_asked_is_refused_before_any_request() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let failure = ask(&server, tunis("gold"))
        .await
        .expect_err("no such layer");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    let suggestion = failure.suggestion().expect("the list");
    for layer in grid_ids() {
        assert!(suggestion.contains(layer), "{layer} is not in {suggestion}");
    }
    for (layer, latitude, longitude) in [
        ("elevation", 48.85, 2.35),
        ("elevation", 10.181, 36.806),
        ("sea-depth", f64::NAN, 10.0),
    ] {
        let args = tn_geo_server::grids::ReadGridArgs {
            latitude,
            longitude,
            ..serde_json::from_value(tunis(layer)).expect("arguments")
        };
        let failure = server
            .read_grid_values(Parameters(args))
            .await
            .map(|_| ())
            .expect_err("outside");
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    }
    for (layer, from, to) in [
        ("elevation", Some("2020"), None),
        ("rainfall", Some("last winter"), None),
        ("rainfall", Some("2026-03"), Some("2025-03")),
        ("rainfall", None, Some("2026-03")),
        ("rainfall", Some("1960-01"), None),
        ("rainfall", Some("2031-01"), None),
    ] {
        let mut arguments = tunis(layer);
        arguments["from"] = json!(from);
        arguments["to"] = json!(to);
        let failure = ask(&server, arguments).await.expect_err("refused");
        assert_eq!(
            failure.kind(),
            ToolErrorKind::InvalidArguments,
            "{layer} {from:?} {to:?}"
        );
        assert!(failure.suggestion().is_some(), "{layer} {from:?} {to:?}");
    }
    assert!(publishers.asked().is_empty());
}

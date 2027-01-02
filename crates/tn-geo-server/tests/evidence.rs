//! `get_geographic_evidence` over recorded answers: the five use cases of the design (#776), and
//! what happens when a publisher does not answer (#774).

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
use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};
use tn_geo_server::GeoMcpServer;
use tn_mcp_common::{ToolErrorKind, ToolFailure};

/// The questions of the use cases, as `fixtures/geo/use-cases.json` has them.
fn cases() -> Vec<Value> {
    let file = map_services::recorded("use-cases.json").expect("the questions");
    serde_json::from_slice(&file).expect("a list")
}

fn case(name: &str) -> Value {
    cases()
        .into_iter()
        .find(|case| case["case"] == name)
        .map(|case| case["arguments"].clone())
        .unwrap_or_else(|| panic!("no case {name}"))
}

async fn ask(server: &GeoMcpServer, arguments: Value) -> Result<Value, ToolFailure> {
    let args = serde_json::from_value(arguments).expect("arguments");
    server
        .get_geographic_evidence(Parameters(args))
        .await
        .map(|answer| serde_json::to_value(answer.0).expect("json"))
}

async fn plan(server: &GeoMcpServer, arguments: Value) -> Value {
    let args = serde_json::from_value(arguments).expect("arguments");
    let plan = server.find_geographic_sources(Parameters(args)).await;
    serde_json::to_value(plan.expect("a plan").0).expect("json")
}

/// The answer to a use case, and that every number of its text is in its fields.
async fn answered(name: &str) -> Value {
    let (server, _) = GridPublishers::of_the_use_cases().server();
    let answer = ask(&server, case(name)).await.expect("an answer");
    assert_eq!(only_in_the_text(&answer["data"]), BTreeSet::new(), "{name}");
    answer["data"].clone()
}

fn list<'a>(value: &'a Value, field: &str) -> Vec<&'a Value> {
    value[field].as_array().into_iter().flatten().collect()
}

fn word<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

/// What each source is in the answer.
fn roles(answer: &Value) -> Vec<(&str, &str)> {
    list(answer, "sources")
        .into_iter()
        .map(|source| (word(source, "dataset_id"), word(source, "role")))
        .collect()
}

/// Each source that was left out, with the gate it did not pass.
fn rejected(answer: &Value) -> Vec<(&str, &str)> {
    list(answer, "rejected_sources")
        .into_iter()
        .map(|source| (word(source, "dataset_id"), word(source, "gate")))
        .collect()
}

fn findings<'a>(answer: &'a Value, id: &str) -> Vec<&'a Value> {
    list(answer, "findings")
        .into_iter()
        .filter(|finding| finding["dataset_id"] == id)
        .collect()
}

fn agreement(answer: &Value) -> &str {
    word(&answer["validation"], "cross_source_agreement")
}

/// The word for the whole answer, and the rule behind the first finding.
fn confidence(answer: &Value) -> (&str, &str) {
    (
        word(answer, "overall_confidence"),
        word(&answer["findings"][0], "confidence_rule"),
    )
}

/// Whether one of the gaps holds `text`.
fn lacks(answer: &Value, text: &str) -> bool {
    list(answer, "gaps")
        .into_iter()
        .any(|gap| gap.as_str().unwrap_or_default().contains(text))
}

/// The numbers of a text, without the commas between thousands.
fn numbers(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut number = String::new();
    let letters: Vec<char> = text.chars().chain([' ']).collect();
    for (n, letter) in letters.iter().enumerate() {
        let next_is_a_digit = letters.get(n + 1).is_some_and(char::is_ascii_digit);
        let goes_on = letter.is_ascii_digit()
            || (!number.is_empty() && matches!(letter, '.' | ',') && next_is_a_digit);
        if goes_on {
            if *letter != ',' {
                number.push(*letter);
            }
        } else if !number.is_empty() {
            found.insert(std::mem::take(&mut number));
        }
    }
    found
}

/// The numbers of the text that no field holds.
fn only_in_the_text(answer: &Value) -> BTreeSet<String> {
    let mut fields = answer.clone();
    let summary = fields
        .as_object_mut()
        .and_then(|fields| fields.remove("summary"))
        .expect("a text");
    let held = numbers(&fields.to_string());
    numbers(summary.as_str().expect("a text"))
        .into_iter()
        .filter(|number| !held.contains(number) && !held.contains(&format!("{number}.0")))
        .collect()
}

#[test]
fn a_number_that_only_the_text_has_is_noticed() {
    let mut answer = json!({ "summary": "12,500 people, 0.5 km away, in 2024",
                             "value": 12500.0, "distance_km": 0.5, "date": "2024" });
    assert_eq!(only_in_the_text(&answer), BTreeSet::new());
    answer["summary"] = json!("12,500 people, which is 7 more");
    assert_eq!(only_in_the_text(&answer), BTreeSet::from(["7".to_owned()]));
}

// ------------------------------------------------------------------------------- the five cases

#[tokio::test]
async fn exploration_gives_the_titles_first_and_what_the_ground_is_known_for_beside() {
    let answer = answered("exploration").await;
    assert_eq!(
        roles(&answer),
        [
            ("hydrocarbon-permits", "primary"),
            ("hydrocarbon-concessions", "contextual"),
            ("hydrocarbon-open-blocks", "contextual"),
            ("magnetic-anomaly", "contextual"),
            ("crustal-faults", "contextual"),
            ("earthquakes", "contextual"),
        ]
    );
    let counts: Vec<_> = list(&answer, "findings")
        .into_iter()
        .filter_map(|finding| Some((word(finding, "dataset_id"), finding["count"].as_u64()?)))
        .collect();
    assert_eq!(
        counts,
        [
            ("hydrocarbon-permits", 2),
            ("hydrocarbon-concessions", 0),
            ("hydrocarbon-open-blocks", 4),
            ("crustal-faults", 1),
            ("earthquakes", 12),
        ]
    );
    let block = findings(&answer, "hydrocarbon-open-blocks")[1];
    assert_eq!(block["name"], "MAJOURA");
    assert_eq!(block["distance_km"], 0.0);
    let magnetic = findings(&answer, "magnetic-anomaly")[0];
    assert_eq!(magnetic["unit"], "nT");
    assert_eq!(magnetic["value"], -25.82404);
    assert_eq!(agreement(&answer), "single_source");
    assert_eq!(
        confidence(&answer),
        ("high", "It is the record of a Tunisian public body.")
    );
    assert_eq!(rejected(&answer), []);
    // The one publisher that was told the point is named.
    let told: Vec<_> = list(&answer, "sources")
        .into_iter()
        .filter(|source| source["position_was_sent"] == true)
        .map(|source| word(source, "dataset_id"))
        .collect();
    assert_eq!(told, ["magnetic-anomaly"]);
}

#[tokio::test]
async fn agriculture_gives_the_rain_of_the_month_and_says_that_the_gauges_are_not_read() {
    let answer = answered("agriculture").await;
    assert_eq!(
        roles(&answer),
        [
            ("rainfall", "primary"),
            ("vegetation", "contextual"),
            ("evapotranspiration", "contextual"),
            ("land-cover-yearly", "contextual"),
            ("worldbank-boundaries", "contextual"),
        ]
    );
    let rain = findings(&answer, "rainfall")[0];
    assert_eq!(rain["value"], 2.527115);
    assert_eq!(rain["observation_date"], "2026-11");
    assert_eq!(rain["observation_period"]["end"], "2026-11-30");
    assert_eq!(rain["geometry"]["point_kind"], "representative");
    // There is no map of 2026 yet, so the newest one stands beside the month.
    assert_eq!(
        findings(&answer, "land-cover-yearly")[0]["observation_date"],
        "2025"
    );
    assert_eq!(
        confidence(&answer),
        ("medium", "It is an estimate between measurements.")
    );
    assert!(lacks(&answer, "A Tunisian public body publishes this"));
    assert_eq!(answer["links"][0]["authority"], "national");
    assert_eq!(answer["links"][0]["dataset_id"], "tn-rain-bulletins");

    let plants = answered("agriculture-plants").await;
    assert_eq!(roles(&plants)[0], ("vegetation", "primary"));
    assert_eq!(plants["findings"][0]["value"], -0.96151);
    assert_eq!(
        confidence(&plants),
        (
            "medium",
            "It is the value of one cell, and the question is about a whole unit."
        )
    );
}

#[tokio::test]
async fn groundwater_is_answered_by_the_study_and_gravity_is_refused_for_a_delegation() {
    let answer = answered("groundwater").await;
    assert_eq!(
        roles(&answer),
        [
            ("aquifer-ras-jebel", "primary"),
            ("surface-water-yearly", "contextual"),
        ]
    );
    let classes: Vec<_> = findings(&answer, "aquifer-ras-jebel")
        .into_iter()
        .map(|finding| (word(finding, "indicator"), word(finding, "class")))
        .collect();
    assert_eq!(
        classes,
        [
            ("aquifer_vulnerability", "high"),
            ("water_table_depth", "9.1 to 15.2"),
            ("groundwater_recharge", "102 to 178"),
            ("ground_slope", "2 to 6"),
        ]
    );
    assert_eq!(
        confidence(&answer),
        ("medium", "It was made from other data.")
    );
    assert!(lacks(&answer, "No source of a Tunisian public body"));

    let mass = answered("groundwater-mass").await;
    assert_eq!(rejected(&mass), [("gsfc-mascons", "resolution")]);
    assert_eq!(list(&mass, "findings").len(), 0);
    assert_eq!(list(&mass, "links").len(), 0);
    assert!(lacks(&mass, "wider than the place asked about"));
    assert_eq!(mass["overall_confidence"], "low");

    // For a region as large as the country the same source is offered, as a link.
    let (server, _) = GridPublishers::of_the_use_cases().server();
    let region = ask(&server, json!({ "indicator": "water_mass_change" }))
        .await
        .expect("an answer");
    assert_eq!(region["data"]["links"][0]["dataset_id"], "gsfc-mascons");
    assert_eq!(rejected(&region["data"]), []);
}

#[tokio::test]
async fn the_city_gives_its_zone_its_people_and_its_ground_each_from_another_source() {
    let zone = answered("city-zone").await;
    assert_eq!(roles(&zone), [("sousse-zoning-2008", "primary")]);
    assert_eq!(zone["findings"][0]["count"], 39);
    assert_eq!(zone["findings"][1]["details"]["zone"], "UPa");
    assert_eq!(zone["findings"][1]["distance_km"], 0.0);
    assert_eq!(zone["findings"][1]["observation_date"], "2008");
    let source = list(&zone, "sources")[0];
    assert_eq!(source["licence"], "none stated");
    assert_eq!(source["score"]["terms"], 8);

    let people = answered("city-people").await;
    assert_eq!(
        roles(&people),
        [
            ("ins", "primary"),
            ("population-2021", "contextual"),
            ("worldbank-boundaries", "contextual"),
        ]
    );
    assert_eq!(people["findings"][0]["value"], 32_220.0);
    assert_eq!(people["findings"][0]["unit"], "people");
    let pair = list(&people["validation"], "comparisons")[0];
    assert_eq!(pair["second"], "population-2021");
    assert_eq!(pair["result"], "not_comparable");
    assert_eq!(pair["independent"], Value::Null);
    assert_eq!(agreement(&people), "single_source");
    assert!(lacks(&people, "none that was made from other data"));

    let ground = answered("city-ground").await;
    assert_eq!(roles(&ground), [("land-cover-yearly", "primary")]);
    let years: Vec<_> = list(&ground, "findings")
        .into_iter()
        .map(|finding| (word(finding, "observation_date"), word(finding, "class")))
        .collect();
    assert_eq!(years.len(), 9);
    assert_eq!(years[0], ("2017", "built area"));
    assert_eq!(years[8], ("2025", "built area"));
    // Two maps by two methods are no change over time.
    assert!(rejected(&ground).contains(&("land-cover-2020", "purpose")));
    assert!(rejected(&ground).contains(&("land-cover-2021", "purpose")));
    assert_eq!(ground["overall_confidence"], "medium");
}

#[tokio::test]
async fn the_coast_gives_its_rates_and_says_which_source_is_no_check_of_them() {
    let answer = answered("coast").await;
    assert_eq!(
        roles(&answer),
        [
            ("shoreline-change", "primary"),
            ("worldbank-boundaries", "contextual"),
        ]
    );
    let counts: Vec<_> = list(&answer, "findings")
        .into_iter()
        .filter_map(|finding| finding["count"].as_u64())
        .collect();
    assert_eq!(counts, [29, 11, 3]);
    let rates: Vec<_> = list(&answer, "findings")
        .into_iter()
        .filter_map(|finding| finding["value"].as_f64())
        .collect();
    assert_eq!(rates, [-0.611, 0.744]);
    assert_eq!(
        confidence(&answer),
        (
            "medium",
            "A second source was wanted, and none made from other data has a value."
        )
    );
    assert!(lacks(&answer, "A second source is needed"));
    assert_eq!(answer["cost"]["reads"], 0);

    let beside = answered("coast-beside").await;
    assert_eq!(
        roles(&beside),
        [
            ("shoreline-change", "primary"),
            ("surface-water-yearly", "contextual"),
            ("sea-depth", "contextual"),
            ("land-cover-yearly", "contextual"),
        ]
    );
    let water = list(&beside, "sources")[1];
    assert_eq!(water["independent"], false);
    assert!(word(water, "why_selected").contains("no check of it"));
    assert!(word(&beside, "summary").contains("so it is no check of it"));
    // The publisher counts from 0 to 1, and the answer says so beside its own number.
    let seen = findings(&beside, "surface-water-yearly")[0];
    assert_eq!(seen["unit"], "%");
    assert_eq!(seen["native_unit"], "1");
    assert_eq!(beside["overall_confidence"], "medium");
}

/// The website shows three answers about a place, and `places.json` says which value of which
/// answer each of its numbers is. The words around them are the website's own.
#[tokio::test]
async fn the_website_quotes_what_the_server_answers() {
    let (server, _) = GridPublishers::of_the_use_cases().server();
    let examples: Vec<Value> =
        serde_json::from_str(include_str!("../../../docs/site/source/places.json")).expect("json");
    assert_eq!(examples.len(), 3);
    for example in examples {
        let (key, arguments) = (word(&example, "key"), example["arguments"].clone());
        let answer = match word(&example, "tool") {
            "get_geographic_evidence" => {
                assert!(
                    cases().iter().any(|case| case["arguments"] == arguments),
                    "{key}: no recorded use case asks this"
                );
                ask(&server, arguments).await.expect("an answer")
            }
            "find_containing_areas" => {
                let args = serde_json::from_value(arguments).expect("arguments");
                let areas = server.find_containing_areas(Parameters(args)).await;
                serde_json::to_value(areas.expect("areas").0).expect("json")
            }
            other => panic!("{key}: no example asks {other}"),
        };
        let quoted = example["quoted"].as_object().expect("the values");
        assert!(!quoted.is_empty(), "{key}");
        for (name, value) in quoted {
            assert_eq!(
                answer["data"].pointer(word(value, "at")),
                Some(&value["is"]),
                "{key}: the page quotes `{name}`"
            );
        }
    }
}

// ------------------------------------------------------------------------ the plan and its calls

/// Every step of a plan is a call that its tool takes as it stands.
#[tokio::test]
async fn every_call_of_a_plan_is_taken_by_the_tool_it_names() {
    let (server, _) = GridPublishers::of_the_use_cases().server();
    let mut tools = BTreeSet::new();
    for case in cases() {
        let plan = plan(&server, case["arguments"].clone()).await;
        for step in list(&plan["data"]["plans"][0], "steps") {
            made(&server, &step["call"]).await;
            tools.insert(word(&step["call"], "tool").to_owned());
        }
    }
    assert_eq!(tools.len(), 3, "{tools:?}");
}

/// A call that an answer proposes is answered too, by either of the two tools.
#[tokio::test]
async fn every_next_call_is_taken_by_the_tool_it_names() {
    let (server, _) = GridPublishers::of_the_use_cases().server();
    for case in cases() {
        let answer = ask(&server, case["arguments"].clone())
            .await
            .expect("an answer");
        let next = list(&answer["data"], "next_calls");
        assert!((1..=3).contains(&next.len()), "{}", case["case"]);
        for call in next {
            assert!(!word(call, "why").is_empty());
            made(&server, call).await;
        }
    }
}

// -------------------------------------------------------------------- when nobody answers, and cost

/// What `call` answers, by the tool it names.
async fn made(server: &GeoMcpServer, call: &Value) -> Value {
    let given = call["arguments"].clone();
    macro_rules! of {
        ($tool:ident) => {
            server
                .$tool(Parameters(
                    serde_json::from_value(given).expect("its arguments"),
                ))
                .await
                .map(|answer| serde_json::to_value(answer.0).expect("json"))
        };
    }
    let answer = match word(call, "tool") {
        "find_administrative_areas" => of!(find_administrative_areas),
        "find_containing_areas" => of!(find_containing_areas),
        "find_geographic_features" => of!(find_geographic_features),
        "read_grid_values" => of!(read_grid_values),
        "find_geographic_sources" => of!(find_geographic_sources),
        "get_geographic_evidence" => of!(get_geographic_evidence),
        other => panic!("{other}"),
    };
    answer.unwrap_or_else(|refused| panic!("{call}: {}", refused.message()))["data"].clone()
}

/// The tools that read one thing name the call that goes on from it, and that call is taken.
#[tokio::test]
async fn each_tool_that_reads_one_thing_names_the_next_call() {
    let (server, _) = GridPublishers::of_the_use_cases().server();
    let sbikha = json!({ "tool": "find_containing_areas",
        "arguments": { "latitude": 35.933, "longitude": 10.02 } });
    let held = made(&server, &sbikha).await;
    assert_eq!(held["near_border"], false);
    let record = made(&server, &held["next_call"]).await;
    assert_eq!(record["areas"][0]["code"], held["delegations"][0]["code"]);
    let inside = made(&server, &record["next_call"]).await;
    assert_eq!(inside["within"]["code"], record["areas"][0]["code"]);
    assert_eq!(inside["areas"][0]["level"], "sector");
    assert_eq!(inside["next_call"], Value::Null);

    // Near a border no unit is the answer, so none is named.
    let border = json!({ "tool": "find_containing_areas",
        "arguments": { "latitude": 36.8008, "longitude": 10.1865 } });
    assert_eq!(made(&server, &border).await["next_call"], Value::Null);

    let sousse = case("city-zone");
    let zones = json!({ "tool": "find_geographic_features", "arguments": {
        "category": sousse["indicator"],
        "near_latitude": sousse["latitude"], "near_longitude": sousse["longitude"],
        "within_km": sousse["within_km"], "limit": 5 } });
    let mut page = made(&server, &zones).await;
    let matched = page["matched"].as_u64().expect("a count");
    assert_eq!(page["next_call"]["arguments"]["offset"], 5);
    let mut listed = list(&page, "features").len();
    while page["next_call"]["tool"] == "find_geographic_features" {
        page = made(&server, &page["next_call"].clone()).await;
        listed += list(&page, "features").len();
    }
    assert_eq!(listed as u64, matched);
    let evidence = made(&server, &page["next_call"]).await;
    assert_eq!(evidence["query"]["indicator"], sousse["indicator"]);

    let rain = case("agriculture");
    let month = plan(&server, rain).await["data"]["plans"][0]["steps"][0]["call"].clone();
    assert_eq!(month["tool"], "read_grid_values");
    let cell = made(&server, &month).await;
    let evidence = made(&server, &cell["next_call"]).await;
    assert_eq!(evidence["findings"][0]["value"], cell["values"][0]["value"]);
}

fn tunis(indicator: &str) -> Value {
    json!({ "indicator": indicator, "latitude": 36.806, "longitude": 10.181 })
}

#[tokio::test]
async fn two_independent_heights_are_compared_and_neither_is_changed() {
    let (server, _) = GridPublishers::start().server();
    let mut question = tunis("elevation");
    question["corroborate"] = json!("always");
    let answer = ask(&server, question).await.expect("an answer");
    let data = &answer["data"];
    assert_eq!(only_in_the_text(data), BTreeSet::new());
    let roles = roles(data);
    assert_eq!(roles[0], ("elevation", "primary"));
    assert_eq!(roles[1].1, "corroborating");
    assert_eq!(agreement(data), "agree");
    let pair = &data["validation"]["comparisons"][0];
    let apart = data["findings"][0]["value"].as_f64().unwrap()
        - data["findings"][1]["value"].as_f64().unwrap();
    assert!((pair["difference"].as_f64().unwrap() - apart.abs()).abs() < 1e-6);
    assert_eq!(pair["tolerance"], 10.0);
    assert_eq!(confidence(data), ("high", "An independent source agrees."));
    assert_eq!(answer["source"]["terms"]["derived"], true);
}

#[tokio::test]
async fn a_source_that_is_silent_is_replaced_and_the_answer_is_worth_less() {
    let publishers = GridPublishers::start();
    publishers.silence("Copernicus_DSM");
    let (server, _) = publishers.server();
    let answer = ask(&server, tunis("elevation")).await.expect("an answer");
    let data = &answer["data"];
    let substitution = &data["substitutions"][0];
    assert_eq!(substitution["planned"], "elevation", "{data:#}");
    let used = word(substitution, "used");
    assert_eq!(roles(data)[0], (used, "primary"));
    assert_eq!(data["overall_confidence"], "low");
    assert!(lacks(data, "did not answer"));
    assert_eq!(only_in_the_text(data), BTreeSet::new());
    let caveat = &answer["caveats"][0];
    assert_eq!(caveat["caveat"], "partial_coverage");
    assert!(word(caveat, "detail").contains("`elevation`"));
}

/// When nobody answers there is still an answer: the source, when it was last checked, and no
/// value.
#[tokio::test]
async fn when_nobody_answers_the_source_is_named_and_no_value_is_made_up() {
    let publishers = GridPublishers::of_the_use_cases();
    publishers.silence("/");
    let (server, _) = publishers.server();
    let question = json!({ "indicator": "hydrocarbon_permit" });
    let answer = ask(&server, question).await.expect("an answer");
    let data = &answer["data"];
    assert_eq!(list(data, "findings").len(), 0);
    assert_eq!(data["overall_confidence"], "low");
    assert!(lacks(data, "`hydrocarbon-permits`"));
    assert!(lacks(data, "It was last checked on 20"));
    assert_eq!(answer["source"]["portal"], "tn-geo-mcp");
    let again = &data["next_calls"][0];
    assert_eq!(again["tool"], "get_geographic_evidence");

    // A file of a Tunisian site has a dated copy, and the answer says why that is used.
    let schools = ask(
        &server,
        json!({ "indicator": "school", "within": "Sousse Medina" }),
    )
    .await
    .expect("an answer");
    let schools = &schools["data"];
    assert_eq!(schools["sources"][0]["from_a_copy"], true);
    assert!(
        word(schools, "summary").contains("often refuses connections from abroad"),
        "{schools:#}"
    );
}

/// A year that could not be read is said, and the others stand.
#[tokio::test]
async fn a_year_that_is_silent_leaves_the_other_years() {
    let publishers = GridPublishers::of_the_use_cases();
    publishers.silence("2020");
    let (server, _) = publishers.server();
    let answer = ask(&server, case("city-ground")).await.expect("an answer");
    let years = list(&answer["data"], "findings");
    assert_eq!(years.len(), 9);
    for year in years {
        let is_silent = year["observation_date"] == "2020";
        assert_eq!(year["no_value_reason"] == "not_read", is_silent, "{year}");
        assert_eq!(year["class"] == "built area", !is_silent, "{year}");
    }
    assert!(word(&answer["caveats"][0], "detail").contains("of 2020 could not be read"));
}

#[tokio::test]
async fn what_costs_too_much_is_refused_before_anything_is_asked() {
    let publishers = GridPublishers::start();
    let (server, _) = publishers.server();
    let mut question = tunis("rainfall");
    question["purpose"] = json!("trend");
    question["max_reads"] = json!(2);
    let failure = ask(&server, question).await.expect_err("too much");
    assert_eq!(failure.kind(), ToolErrorKind::BudgetExceeded);
    assert!(failure.message().contains("`rainfall`"), "{failure}");

    let failure = ask(&server, json!({ "indicator": "elevation" }))
        .await
        .expect_err("no place");
    assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
    assert_eq!(publishers.asked(), Vec::<String>::new());

    // A plan reads nothing at all.
    for indicator in ["rainfall", "school", "elevation", "land_cover"] {
        plan(&server, tunis(indicator)).await;
    }
    assert_eq!(publishers.asked(), Vec::<String>::new());
}

/// Every month since 1981 is asked for: 16 are read, and the answer says where to go on.
#[tokio::test]
async fn a_long_series_stops_at_the_ceiling_and_says_where_to_go_on() {
    let publishers = GridPublishers::start();
    publishers.repeat_the_recorded_step();
    let (server, _) = publishers.server();
    let mut question = tunis("rainfall");
    question["from"] = json!("1981");
    question["to"] = json!("2026");
    let answer = ask(&server, question).await.expect("an answer");
    let data = &answer["data"];
    let months = list(data, "findings");
    assert_eq!(
        data["cost"],
        json!({ "reads": months.len(), "ceiling": 24 })
    );
    assert_eq!(months.len(), 12);
    let files: BTreeSet<String> = publishers
        .asked()
        .into_iter()
        .map(|asked| asked.split(' ').next().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(files.len(), months.len());
    assert!(lacks(data, "earlier ones were asked for"));
    let earlier = &data["next_calls"][0]["arguments"];
    assert_eq!(earlier["from"], "1981");
    let first = word(months[0], "observation_date");
    assert!(word(earlier, "to") < first, "{earlier}");
    assert_eq!(answer["caveats"][0]["caveat"], "truncated");
}

/// A series that begins after the time asked for says so, and gives what it has.
#[tokio::test]
async fn a_series_says_where_it_begins() {
    let publishers = GridPublishers::start();
    publishers.repeat_the_recorded_step();
    let (server, _) = publishers.server();
    let mut question = tunis("land_cover");
    question["from"] = json!("2010");
    question["to"] = json!("2018");
    let answer = ask(&server, question).await.expect("an answer");
    let years: Vec<_> = list(&answer["data"], "findings")
        .into_iter()
        .map(|finding| word(finding, "observation_date"))
        .collect();
    assert_eq!(years, ["2017", "2018"]);
    assert!(lacks(
        &answer["data"],
        "`land-cover-yearly` has nothing before 2017."
    ));
}

/// The fields of an answer with sixteen findings or more are under 40,000 bytes.
#[tokio::test]
async fn an_answer_stays_small() {
    let mut most = 0;
    let (server, _) = GridPublishers::of_the_use_cases().server();
    for case in cases() {
        let mut question = case["arguments"].clone();
        question["purpose"] = json!("context");
        let answer = ask(&server, question).await.expect("an answer");
        let size = answer["data"].to_string().len();
        most = most.max(list(&answer["data"], "findings").len());
        assert!(size < 40_000, "{}: {size} bytes", case["case"]);
    }
    assert!(most >= 15, "{most} findings at most");
}

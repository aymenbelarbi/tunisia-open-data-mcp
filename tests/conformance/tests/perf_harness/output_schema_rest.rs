//! The structured results of the tools the recordings cannot drive, against their output
//! schemas (#532), so that with `output_schema.rs` every served tool is checked.
//!
//! **Every portal answer in this file is written for the test. None is a recording.** Each
//! is in the shape the portal type returns for that action, as the client that parses it
//! reads it. No portal is contacted: the answers are served from a loopback socket.
//!
//! Each case is one `tools/call` through the server's handler over the in-memory pipe, and
//! its `structuredContent` is checked against the `outputSchema` the same connection lists.
//! `expect` says which shape the case shows, so that a case meant to carry rows cannot pass
//! by answering with none.
//!
//! `read_tabular_resource`, `read_pdf_resource` and `fetch` of a resource id download a file
//! only from a portal's own host, which cannot be a loopback socket. They are checked inside
//! `tn-ckan-server`, in `src/server/output_schema.rs`, with the same validator.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Value, json};
use tn_ckan_server::{CkanMcpServer, PortalId};
use tn_conformance::json_schema::validate;

use crate::cases::{self, Family};
use crate::common::loopback_http;
use crate::portal::{Handler, Portal};
use crate::run::{self, Connection, Transport};

const RESOURCE: &str = "11111111-1111-4111-8111-111111111111";
const DATASET: &str = "22222222-2222-4222-8222-222222222222";

/// The written CKAN answer for one request (the request line, then the body): the `result`
/// member, or `None` for a 404.
type Answers = fn(&str) -> Option<Value>;

/// Where a case's server reads from.
#[derive(Clone, Copy)]
enum Source {
    /// The recorded portal of the family, as the other cases use it.
    Recorded(Family),
    /// The CKAN server over one portal that has a DataStore, answering as written here.
    Ckan(PortalId, Answers),
}

impl Source {
    /// The name `tn_conformance::surfaces()` gives the server.
    fn server(self) -> &'static str {
        match self {
            Source::Recorded(Family::Ins) => "tn-ins-mcp",
            Source::Recorded(Family::Environment) => "tn-environnement-mcp",
            Source::Recorded(Family::Interior) => "tn-interieur-mcp",
            Source::Recorded(Family::Publications) => "tn-publications-mcp",
            Source::Recorded(Family::Geography) => "tn-geo-mcp",
            Source::Recorded(Family::Ckan) | Source::Ckan(..) => "tn-opendata-mcp",
        }
    }
}

/// What a case passes to the tool.
enum Args {
    Given(Value),
    /// `fetch` of the first id that `search` returns for this query on the same connection.
    FetchFirstHit(&'static str),
}

struct Case {
    tool: &'static str,
    /// Which shape of the result this case shows.
    shape: &'static str,
    source: Source,
    args: Args,
    /// JSON pointers into `structuredContent` and the value each must have.
    expect: Vec<(&'static str, Value)>,
}

fn case(
    tool: &'static str,
    shape: &'static str,
    source: Source,
    args: Value,
    expect: Vec<(&'static str, Value)>,
) -> Case {
    Case {
        tool,
        shape,
        source,
        args: Args::Given(args),
        expect,
    }
}

// --------------------------------------------------------------- answers written for the test

/// `organization_list`: a list of slugs.
fn organizations(request: &str) -> Option<Value> {
    request
        .contains("organization_list")
        .then(|| json!(["dgacta", "avfa"]))
}

fn no_organizations(request: &str) -> Option<Value> {
    request.contains("organization_list").then(|| json!([]))
}

fn resource_record(datastore_active: bool) -> Value {
    json!({
        "id": RESOURCE, "package_id": DATASET, "name": "mesures", "format": "CSV",
        "url": "https://data.example.invalid/mesures.csv",
        "datastore_active": datastore_active, "size": 2048,
    })
}

fn package_record() -> Value {
    json!({
        "id": DATASET, "name": "mesures", "title": "Mesures",
        "license_id": "cc-by", "license_title": "Creative Commons Attribution",
        "resources": [resource_record(true)],
    })
}

/// `resource_show`, `package_show` and a `datastore_search` with two typed columns, one of
/// which the publisher described.
fn with_schema(request: &str) -> Option<Value> {
    if request.contains("resource_show") {
        Some(resource_record(true))
    } else if request.contains("package_show") {
        Some(package_record())
    } else {
        request.contains("datastore_search").then(|| {
            json!({
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "gouvernorat", "type": "text",
                      "info": { "label": "Gouvernorat", "notes": "Nom en français" } },
                    { "id": "valeur", "type": "numeric" },
                ],
                "records": [{ "_id": 1, "gouvernorat": "Sfax", "valeur": "12.5" }],
                "total": 1,
            })
        })
    }
}

/// A plain file: the record says there is no DataStore table.
fn without_schema(request: &str) -> Option<Value> {
    if request.contains("resource_show") {
        Some(resource_record(false))
    } else {
        request.contains("package_show").then(package_record)
    }
}

/// `resource_show`, `package_show` and `datastore_search` rows with a null, a number and an
/// empty string, of three in total.
fn rows(request: &str) -> Option<Value> {
    if !request.contains("datastore_search") {
        return with_schema(request);
    }
    Some({
        json!({
            "fields": [
                { "id": "_id", "type": "int" },
                { "id": "gouvernorat", "type": "text" },
                { "id": "valeur", "type": "numeric" },
            ],
            "records": [
                { "_id": 1, "gouvernorat": "Sfax", "valeur": 12.5 },
                { "_id": 2, "gouvernorat": "", "valeur": null },
            ],
            "total": 3,
        })
    })
}

fn no_rows(request: &str) -> Option<Value> {
    if !request.contains("datastore_search") {
        return with_schema(request);
    }
    Some(json!({
        "fields": [{ "id": "_id", "type": "int" }, { "id": "a", "type": "text" }],
        "records": [],
        "total": 0,
    }))
}

/// `package_search` with one hit, and `package_show` of it: Arabic text, a resource `fetch`
/// reads and one it does not.
fn bilingual_dataset(request: &str) -> Option<Value> {
    let package = json!({
        "id": DATASET, "name": "barrages", "title": "Barrages", "title_ar": "السدود",
        "notes": "Niveau des barrages.", "notes_ar": "مستوى السدود",
        "organization": { "name": "dgbgth" },
        "resources": [
            resource_record(true),
            { "id": DATASET, "name": "carte", "format": "SHP",
              "url": "https://data.example.invalid/carte.zip" },
        ],
    });
    if request.contains("package_search") {
        Some(json!({ "count": 1, "results": [package] }))
    } else {
        request.contains("package_show").then_some(package)
    }
}

/// The pinned resources of the transport and culture maps, with the columns each map names:
/// resource id, then the name, latitude, longitude, venue and category columns (`""` where
/// the map has none).
const PINNED: &[(&str, [&str; 5])] = &[
    (
        "c7b11fad-3da8-4f67-a8da-c7ef33cd1233",
        [
            "Nom de la station",
            "lat",
            "lon",
            "Commune",
            "Type de la station",
        ],
    ),
    (
        "865fa088-4648-4b49-8244-9095160df494",
        [
            "Nom de la station",
            "lat",
            "lon",
            "Commune",
            "Type de la station",
        ],
    ),
    (
        "15e96c6e-fab4-4bec-8d7e-8b81515d4ac7",
        ["Non de station", "Latitude", "Longitude", "", ""],
    ),
    (
        "ef474254-d7e3-4943-9367-152219dc451a",
        ["stop_name", "stop_lat", "stop_lon", "", ""],
    ),
    (
        "95feab10-3284-4fba-9667-9c12940a2e49",
        ["stop_name", "stop_lat", "stop_lon", "", ""],
    ),
    (
        "f776cced-8bd4-410c-a464-079f57b5b1c9",
        ["Nom_monument", "Latitude", "Longitude", "", ""],
    ),
    (
        "309c3fd4-fbb3-4ee5-8aa6-14aff45f6de3",
        ["Toponyme", "Latitude", "Longitude", "", ""],
    ),
    (
        "649bd78e-95ed-4820-9a83-0b5ececce7ec",
        ["musse_name_f", "lattitude", "longitude", "", ""],
    ),
    (
        "7b3ae5c1-2be1-4e1f-b8aa-306489f1e7bf",
        ["Nom-Bibliotheque", "Latitude", "Longitude", "Adresse", ""],
    ),
    (
        "5443bffd-c3f8-4f87-862a-f9af23004a22",
        ["musee_site_fr", "lattitude", "longitude", "", ""],
    ),
    (
        "be7967a0-b6c6-41d6-9c92-fe525b862751",
        ["maison_culture_a", "Latitude", "Longitude", "adresse_a", ""],
    ),
    (
        "ebe893b4-9359-4636-b7c7-26f33cbea37d",
        ["bibliotheque_a", "Latitude", "Longitude", "adresse_a", ""],
    ),
    (
        "5235f775-fe83-40b5-bace-ca12161e0e72",
        ["Nom-de-festival", "lattitude", "longitude", "", ""],
    ),
    (
        "dffa2305-86b9-4edc-bcc3-7ae04905bccf",
        [
            "Non_ de _ festivals",
            "Lattitude",
            "Longitude",
            "Espace",
            "Categoris",
        ],
    ),
    (
        "1c7985e3-aa90-44a5-8f95-51d7e496b9ea",
        [
            "Non_de_festival_ete_2024",
            "Latitude",
            "Longitude",
            "Espace",
            "Categories",
        ],
    ),
    (
        "36447c3b-4cbb-4da0-852e-8afb9f1d1a02",
        ["المهرجان", "Y", "X", "", ""],
    ),
];

/// The pinned resources whose two coordinate columns the DataStore types `numeric` and so
/// returns as JSON numbers, as the recorded surveys say; the others are `text`.
const NUMERIC_COORDINATES: &[&str] = &[
    "15e96c6e", "309c3fd4", "649bd78e", "7b3ae5c1", "5443bffd", "5235f775", "dffa2305", "1c7985e3",
    "36447c3b",
];

/// A `datastore_search` page of one pinned resource: a place with a name and a point, and a
/// row with every column null, which the tool counts as left out.
fn pinned_page(id: &str, columns: [&str; 5]) -> Value {
    let [name, latitude, longitude, venue, category] = columns;
    let mut fields = vec![json!({ "id": "_id", "type": "int" })];
    let mut row = serde_json::Map::from_iter([("_id".to_owned(), json!(1))]);
    let numeric = NUMERIC_COORDINATES.iter().any(|n| id.starts_with(n));
    let coordinate = |text: &str, number: f64| {
        if numeric {
            (json!(number), "numeric")
        } else {
            (json!(text), "text")
        }
    };
    let mut empty = serde_json::Map::from_iter([("_id".to_owned(), json!(2))]);
    for (column, (value, kind)) in [
        (name, (json!("Station Centrale"), "text")),
        (latitude, coordinate("36.80", 36.8)),
        (longitude, coordinate("10.18", 10.18)),
        (venue, (json!("Tunis"), "text")),
        (category, (json!("abri"), "text")),
    ] {
        if !column.is_empty() {
            fields.push(json!({ "id": column, "type": kind }));
            row.insert(column.to_owned(), value);
            empty.insert(column.to_owned(), Value::Null);
        }
    }
    // These maps also name a column of the other language, for a row without a name.
    for (_, other) in [
        ("musse_name_f", "musee_name_a"),
        ("maison_culture_a", "maison_culture_f"),
        ("bibliotheque_a", "bibliotheque_f"),
    ]
    .iter()
    .filter(|(column, _)| *column == name)
    {
        fields.push(json!({ "id": other, "type": "text" }));
        row.insert((*other).to_owned(), Value::Null);
        empty.insert((*other).to_owned(), Value::Null);
    }
    json!({ "fields": fields, "records": [row, empty], "total": 2 })
}

/// Every pinned resource answers.
fn all_places(request: &str) -> Option<Value> {
    PINNED
        .iter()
        .find(|(id, _)| request.contains(id))
        .map(|(id, columns)| pinned_page(id, *columns))
}

/// Only the first resource of each collection answers; the others are a 404, which the tool
/// reports as unavailable.
fn some_places(request: &str) -> Option<Value> {
    ["c7b11fad", "f776cced", "5235f775"]
        .iter()
        .any(|first| request.contains(first))
        .then(|| all_places(request))
        .flatten()
}

/// `package_search` over two agriculture datasets, each with one DataStore resource, and the
/// schema and row count `datastore_search` gives for either.
fn tables(request: &str) -> Option<Value> {
    if request.contains("package_search") {
        let dataset = |n: u32| {
            json!({
                "name": format!("production-{n}"), "title": format!("Production {n}"),
                "organization": { "name": "crda-sfax" },
                "resources": [{
                    "id": format!("00000000-0000-4000-8000-00000000000{n}"),
                    "url": "https://data.example.invalid/r.csv",
                    "datastore_active": true,
                }],
            })
        };
        Some(json!({ "count": 2, "results": [dataset(1), dataset(2)] }))
    } else {
        request.contains("datastore_search").then(|| {
            json!({
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "annee", "type": "text" },
                    { "id": "gouvernorat", "type": "text" },
                    { "id": "production_tonnes", "type": "numeric" },
                ],
                "records": [],
                "total": 12,
            })
        })
    }
}

fn no_datasets(request: &str) -> Option<Value> {
    request
        .contains("package_search")
        .then(|| json!({ "count": 0, "results": [] }))
}

/// One climate station and its long-format rows: one with a unit, one without, and one whose
/// reading is not a number.
fn climate(request: &str) -> Option<Value> {
    if request.contains("package_search") {
        Some(json!({ "count": 1, "results": [{
            "name": "station-climatique-tunis-carthage",
            "title": "Station climatique Tunis Carthage",
            "organization": { "name": "crda-tunis" },
            "resources": [{
                "id": RESOURCE, "url": "https://data.example.invalid/r.csv",
                "datastore_active": true,
            }],
        }]}))
    } else {
        request.contains("datastore_search").then(|| {
            let row = |id: u32, date: &str, unit: Value, value: &str| {
                json!({ "_id": id, "Date": date, "nom_fr": "Température", "unite": unit,
                        "valeur": value })
            };
            json!({
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "Date", "type": "text" },
                    { "id": "nom_fr", "type": "text" },
                    { "id": "unite", "type": "text" },
                    { "id": "valeur", "type": "text" },
                ],
                "records": [
                    row(3, "2026-08-03 12:00:00", json!("°C"), "31,5"),
                    row(2, "2026-08-02 12:00:00", Value::Null, "30"),
                    row(1, "2026-08-01 12:00:00", json!("°C"), "panne"),
                ],
                "total": 3,
            })
        })
    }
}

/// The taxi dataset with one resource naming its governorate and one naming none, and the
/// one-column table of either: the column name is the first line.
fn taxis(request: &str) -> Option<Value> {
    if request.contains("package_show") {
        Some(
            json!({ "name": "taxis-collectifs", "title": "Taxis collectifs", "resources": [
                { "id": RESOURCE, "datastore_active": true,
                  "name": "LIGNES DES TAXIS COLLECTIFS - gouvernorat de Sfax" },
                { "id": DATASET, "datastore_active": true, "name": "Lignes de Djerba" },
            ]}),
        )
    } else {
        request.contains("datastore_search").then(|| {
            json!({
                "fields": [
                    { "id": "_id", "type": "int" },
                    { "id": "Sfax - Gremda", "type": "text" },
                ],
                "records": [{ "_id": 1, "Sfax - Gremda": "Sfax - Sakiet Ezzit" }],
                "total": 1,
            })
        })
    }
}

// ------------------------------------------------------------------------------------- cases

fn fetched(
    shape: &'static str,
    source: Source,
    query: &'static str,
    expect: Vec<(&'static str, Value)>,
) -> Case {
    Case {
        tool: "fetch",
        shape,
        source,
        args: Args::FetchFirstHit(query),
        expect,
    }
}

fn cases_of_this_file() -> Vec<Case> {
    let data_gov = |answers: Answers| Source::Ckan(PortalId::DataGovTn, answers);
    vec![
        case(
            "list_organizations",
            "two publishers",
            data_gov(organizations),
            json!({}),
            vec![("/data/count", json!(2))],
        ),
        case(
            "list_organizations",
            "none",
            data_gov(no_organizations),
            json!({}),
            vec![("/data/count", json!(0))],
        ),
        case(
            "get_resource_schema",
            "a DataStore schema with a described column",
            data_gov(with_schema),
            json!({ "resource_id": RESOURCE }),
            vec![
                ("/data/has_schema", json!(true)),
                ("/data/fields/1/label", json!("Gouvernorat")),
            ],
        ),
        case(
            "get_resource_schema",
            "a plain file, no schema",
            data_gov(without_schema),
            json!({ "resource_id": RESOURCE }),
            vec![
                ("/data/has_schema", json!(false)),
                ("/data/fields", json!([])),
            ],
        ),
        case(
            "query_tabular_dataset",
            "rows with a null, a number and more to page to",
            data_gov(rows),
            json!({ "resource_id": RESOURCE, "limit": 2 }),
            vec![
                ("/data/rows/1/valeur", json!(null)),
                ("/data/total", json!(3)),
            ],
        ),
        case(
            "query_tabular_dataset",
            "no rows",
            data_gov(no_rows),
            json!({ "resource_id": RESOURCE }),
            vec![("/data/rows", json!([]))],
        ),
        case(
            "query_tabular_dataset",
            "a resource with no DataStore table: the other outcome",
            data_gov(without_schema),
            json!({ "resource_id": RESOURCE }),
            vec![("/data/outcome", json!("not_queryable"))],
        ),
        fetched(
            "a dataset of the recorded national catalogue",
            Source::Recorded(Family::Ckan),
            "climat",
            vec![("/metadata/portal", json!("data-gov-tn"))],
        ),
        fetched(
            "a dataset with Arabic text and a resource fetch does not read",
            data_gov(bilingual_dataset),
            "barrages",
            vec![("/title", json!("Barrages"))],
        ),
        fetched(
            "a statistics hit",
            Source::Recorded(Family::Ins),
            "population",
            vec![("/metadata/portal", json!("ins"))],
        ),
        fetched(
            "an environment inventory",
            Source::Recorded(Family::Environment),
            "ANGED",
            vec![("/metadata/portal", json!("environnement"))],
        ),
        fetched(
            "an interior dataset",
            Source::Recorded(Family::Interior),
            "rapport",
            vec![("/metadata/portal", json!("interieur"))],
        ),
        fetched(
            "a yearly budget series",
            Source::Recorded(Family::Publications),
            "dette",
            vec![("/metadata/portal", json!("finances"))],
        ),
        fetched(
            "a governorate",
            Source::Recorded(Family::Geography),
            "Sfax",
            vec![("/metadata/portal", json!("ins"))],
        ),
        case(
            "find_administrative_areas",
            "the delegations of a governorate, one of them created since 2015",
            Source::Recorded(Family::Geography),
            json!({ "within": "Sfax", "limit": 50 }),
            vec![
                ("/data/within/code", json!("34")),
                ("/data/edition", json!(tn_geo::divisions::EDITION)),
            ],
        ),
        case(
            "find_containing_areas",
            "a point in the sea",
            Source::Recorded(Family::Geography),
            json!({ "latitude": 37.9, "longitude": 11.9 }),
            vec![
                ("/data/delegations/0/relation", json!("nearest")),
                ("/data/near_border", json!(false)),
            ],
        ),
        case(
            "find_geographic_features",
            "the schools within a kilometre, one of them far from the governorate its file names",
            Source::Recorded(Family::Geography),
            json!({
                "category": "school",
                "near_latitude": 35.8256,
                "near_longitude": 10.6084,
                "within_km": 1
            }),
            vec![
                ("/data/features/0/source_id", json!("tn-schools")),
                ("/data/features/0/point_kind", json!("published")),
            ],
        ),
        case(
            "read_grid_values",
            "the vegetation of a month that has no file yet, and then the one that has",
            Source::Recorded(Family::Geography),
            json!({
                "layer": "vegetation",
                "latitude": 36.806,
                "longitude": 10.181,
                "from": "2026-11",
                "to": "2026-12"
            }),
            vec![
                ("/data/values/0/period", json!("2026-11")),
                ("/data/values/3/absent", json!("no_file")),
            ],
        ),
        case(
            "find_geographic_sources",
            "an indicator that one source answers, with those that were left out",
            Source::Recorded(Family::Geography),
            json!({ "indicator": "elevation", "latitude": 36.806, "longitude": 10.181 }),
            vec![
                ("/data/plans/0/indicator", json!("elevation")),
                ("/data/next_call/tool", json!("get_geographic_evidence")),
            ],
        ),
        case(
            "get_geographic_evidence",
            "a height from a satellite, set against one that was made from other data",
            Source::Recorded(Family::Geography),
            json!({
                "indicator": "elevation",
                "latitude": 36.806,
                "longitude": 10.181,
                "corroborate": "always"
            }),
            vec![
                ("/data/findings/0/role", json!("primary")),
                ("/data/validation/cross_source_agreement", json!("agree")),
            ],
        ),
    ]
    .into_iter()
    .chain(place_cases())
    .chain(agriculture_cases())
    .chain(taxi_cases())
    .collect()
}

fn place_cases() -> Vec<Case> {
    let mut all = Vec::new();
    for (tool, portal, resources) in [
        ("find_transport_stops", PortalId::Transport, 5),
        ("find_cultural_sites", PortalId::Openculture, 7),
        ("find_cultural_events", PortalId::Openculture, 4),
    ] {
        all.push(case(
            tool,
            "places near a point, every resource read",
            Source::Ckan(portal, all_places),
            json!({ "near_latitude": 36.8, "near_longitude": 10.18 }),
            vec![
                ("/data/places/0/distance_km", json!(0.0)),
                ("/data/matched", json!(resources)),
            ],
        ));
        all.push(case(
            tool,
            "a page cut at one, with the offset of the next",
            Source::Ckan(portal, all_places),
            json!({ "limit": 1 }),
            vec![("/data/next_offset", json!(1))],
        ));
        all.push(case(
            tool,
            "some resources unavailable",
            Source::Ckan(portal, some_places),
            json!({}),
            vec![
                ("/data/places/0/name", json!("Station Centrale")),
                ("/data/matched", json!(1)),
            ],
        ));
        all.push(case(
            tool,
            "nothing matches",
            Source::Ckan(portal, all_places),
            json!({ "query": "zzzz" }),
            vec![("/data/places", json!([]))],
        ));
    }
    all
}

fn agriculture_cases() -> Vec<Case> {
    let agridata = |answers: Answers| Source::Ckan(PortalId::Agridata, answers);
    let mut all = Vec::new();
    for tool in [
        "find_crop_production_data",
        "find_water_resource_data",
        "find_agricultural_cooperatives",
    ] {
        all.push(case(
            tool,
            "two tables",
            agridata(tables),
            json!({}),
            vec![("/data/returned", json!(2))],
        ));
        all.push(case(
            tool,
            "a page cut at one, with the offset of the next",
            agridata(tables),
            json!({ "limit": 1 }),
            vec![("/data/next_offset", json!(1))],
        ));
        all.push(case(
            tool,
            "no dataset",
            agridata(no_datasets),
            json!({}),
            vec![("/data/tables", json!([]))],
        ));
    }
    all.extend([
        case(
            "list_climate_stations",
            "one station and its measurements",
            agridata(climate),
            json!({}),
            vec![(
                "/data/stations/0/measurements/0/unit_not_stated",
                json!(true),
            )],
        ),
        case(
            "list_climate_stations",
            "no station",
            agridata(no_datasets),
            json!({}),
            vec![("/data/stations", json!([]))],
        ),
        case(
            "get_climate_observations",
            "readings, one without a unit and one unreadable",
            agridata(climate),
            json!({ "station": "tunis" }),
            vec![("/data/observations/0/unit", Value::Null)],
        ),
        case(
            "get_climate_observations",
            "one measurement, a window cut at one",
            agridata(climate),
            json!({ "station": "tunis", "measurement": "Température", "limit": 1 }),
            vec![("/data/observations/0/value", json!(30.0))],
        ),
        case(
            "get_climate_observations",
            "a window with no reading",
            agridata(climate),
            json!({ "station": "tunis", "from": "2030" }),
            vec![("/data/observations", json!([]))],
        ),
    ]);
    all
}

fn taxi_cases() -> Vec<Case> {
    let transport = Source::Ckan(PortalId::Transport, taxis);
    vec![
        case(
            "find_taxi_lines",
            "lines of every resource",
            transport,
            json!({}),
            vec![("/data/resources_read", json!(2))],
        ),
        case(
            "find_taxi_lines",
            "one governorate, a page cut at one",
            transport,
            json!({ "governorate": "Sfax", "limit": 1 }),
            vec![("/data/lines/0/governorate", json!("Sfax"))],
        ),
        case(
            "find_taxi_lines",
            "nothing matches",
            transport,
            json!({ "query": "zzzz" }),
            vec![("/data/lines", json!([]))],
        ),
    ]
}

// ------------------------------------------------------------------------------------ running

fn portal_answers(answers: Answers) -> Handler {
    Arc::new(
        move |line, body| match answers(&format!("{line}\n{body}")) {
            Some(result) => (
                200,
                "application/json",
                json!({ "success": true, "result": result })
                    .to_string()
                    .into_bytes(),
            ),
            None => (404, "text/plain", Vec::new()),
        },
    )
}

/// The CKAN server over `portal` alone, on a loopback socket, with a DataStore.
fn ckan_over(address: &str, portal: PortalId) -> CkanMcpServer {
    let mut config =
        tn_ckan_client::CkanClientConfig::new(&format!("http://{address}")).expect("base URL");
    config.allowlist = tn_http::HostAllowlist::from_hosts([address]);
    let capabilities = tn_ckan_client::Capabilities {
        datastore: true,
        ..tn_ckan_client::Capabilities::default()
    };
    let client = tn_ckan_client::CkanClient::over(loopback_http(address), config, capabilities);
    let clients: BTreeMap<_, _> = [(portal, client)].into_iter().collect();
    CkanMcpServer::new(
        "tn-opendata-mcp",
        Arc::new(tn_ckan_server::PortalRegistry::from_clients(clients)),
    )
}

async fn connect(source: Source) -> Connection {
    let (handler, portal) = match source {
        Source::Recorded(family) => (cases::handler(family), None),
        Source::Ckan(portal, answers) => (portal_answers(answers), Some(portal)),
    };
    let address = Portal::start(handler).address;
    let revision = Transport::Stdio.revision();
    match (source, portal) {
        (Source::Recorded(family), _) => run::with_server!(family, address, make => {
            run::connect(make, Transport::Stdio, revision).await
        }),
        (_, portal) => {
            let server = ckan_over(&address, portal.expect("a CKAN case names its portal"));
            run::connect(server, Transport::Stdio, revision).await
        }
    }
}

async fn call(connection: &Connection, tool: &str, args: &Value) -> Value {
    let step = cases::Step {
        tool: "",
        args: args.clone(),
    };
    let mut request = run::request(&step);
    request.name = tool.to_owned().into();
    let result = connection
        .client
        .call_tool(request)
        .await
        .unwrap_or_else(|e| panic!("{tool} was not answered: {e}"));
    serde_json::to_value(&result).expect("a result serialises")
}

/// The answer of the first case that calls `tool`, with `argument` set to `value`: for the
/// checks of what an answer says about its arguments (`argument_bounds.rs`).
pub(crate) async fn an_answered_case(tool: &str, argument: &str, value: Value) -> Value {
    let recorded = cases::tool_cases()
        .into_iter()
        .map(|(family, step)| (step.tool, Source::Recorded(family), step.args));
    let written = cases_of_this_file()
        .into_iter()
        .filter_map(|case| match case.args {
            Args::Given(args) => Some((case.tool, case.source, args)),
            Args::FetchFirstHit(_) => None,
        });
    let (_, source, mut args) = recorded
        .chain(written)
        .find(|(served, _, _)| *served == tool)
        .unwrap_or_else(|| panic!("no case calls {tool}"));
    args[argument] = value;
    let connection = connect(source).await;
    let result = call(&connection, tool, &args).await;
    connection.close().await;
    result
}

async fn check(case: &Case) -> Vec<String> {
    let connection = connect(case.source).await;
    let tools = connection
        .client
        .list_all_tools()
        .await
        .expect("tools/list");
    let args = match &case.args {
        Args::Given(args) => args.clone(),
        Args::FetchFirstHit(query) => {
            let found = call(&connection, "search", &json!({ "query": query })).await;
            let id = found
                .pointer("/structuredContent/results/0/id")
                .unwrap_or_else(|| panic!("search for {query} returned no hit: {found}"));
            json!({ "id": id })
        }
    };
    let result = call(&connection, case.tool, &args).await;
    connection.close().await;

    let tool = tools
        .iter()
        .find(|t| t.name == case.tool)
        .unwrap_or_else(|| panic!("{} is not listed", case.tool));
    let schema = serde_json::to_value(tool.output_schema.as_ref().expect("an output schema"))
        .expect("serialises");
    let mut errors = Vec::new();
    match result.get("structuredContent") {
        Some(structured) if result.get("isError") != Some(&json!(true)) => {
            validate(&schema, structured, &schema, "", &mut errors);
            for (pointer, wanted) in &case.expect {
                if structured.pointer(pointer) != Some(wanted) {
                    errors.push(format!(
                        "the case no longer shows its shape: {pointer} is {:?}, not {wanted}, \
                         in {structured}",
                        structured.pointer(pointer)
                    ));
                }
            }
        }
        _ => errors.push(format!("answered without structured content: {result}")),
    }
    errors
        .into_iter()
        .map(|e| {
            format!(
                "{} {} ({}): {e}",
                case.source.server(),
                case.tool,
                case.shape
            )
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_tools_without_a_recording_return_results_that_match_their_output_schema() {
    let mut errors = Vec::new();
    for case in cases_of_this_file() {
        errors.extend(check(&case).await);
    }
    assert!(
        errors.is_empty(),
        "structured results that do not match their output schema:\n  {}",
        errors.join("\n  ")
    );
}

// ------------------------------------------------------------------------------------- guard

/// The tools `tn-ckan-server` checks in its own crate, read from the `CHECKED_HERE` line of
/// that module, whose test fails unless it checks exactly those. The module has to be
/// declared, or it would not be compiled.
fn checked_in_the_server_crate() -> Vec<String> {
    let read = |path: &str| {
        std::fs::read_to_string(crate::root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let server = read("crates/tn-ckan-server/src/server.rs");
    assert!(
        server.lines().any(|line| line == "mod output_schema;"),
        "server.rs no longer declares the output-schema tests"
    );
    let module = read("crates/tn-ckan-server/src/server/output_schema.rs");
    let list = module
        .split_once("const CHECKED_HERE: &[&str] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("the CHECKED_HERE line");
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Every tool any server serves has a structured result that some test validates: a case of
/// `output_schema.rs` (the harness's `tool_cases`), a case of this file, or one checked inside
/// `tn-ckan-server`. The served tools are read from the servers.
#[tokio::test]
async fn every_served_tool_has_a_structured_result_checked_against_its_schema() {
    let in_the_crate = checked_in_the_server_crate();
    let checked: BTreeSet<(String, String)> = cases::tool_cases()
        .into_iter()
        .map(|(family, step)| (Source::Recorded(family).server(), step.tool))
        .chain(
            cases_of_this_file()
                .iter()
                .map(|c| (c.source.server(), c.tool)),
        )
        .chain(
            in_the_crate
                .iter()
                .map(|tool| ("tn-opendata-mcp", tool.as_str())),
        )
        .map(|(server, tool)| (server.to_owned(), tool.to_owned()))
        .collect();
    let mut served = BTreeSet::new();
    for surface in tn_conformance::surfaces().await {
        for tool in &surface.tools {
            served.insert((surface.server.to_owned(), tool.name.to_string()));
        }
    }
    let unchecked: Vec<_> = served.difference(&checked).collect();
    assert!(
        unchecked.is_empty(),
        "no test validates a structured result of: {unchecked:?}"
    );
    let gone: Vec<_> = checked.difference(&served).collect();
    assert!(gone.is_empty(), "checked but not served: {gone:?}");
}

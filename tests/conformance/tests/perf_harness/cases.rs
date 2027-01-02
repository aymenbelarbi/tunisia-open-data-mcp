//! The workload: which tool is called with which arguments against which recorded bytes.
//!
//! Six families, one fake portal each; the geography program asks its own nothing. A case is one tool call; a workflow is a short
//! sequence a client would make for one question. Every body is a fixture from the
//! repository. Tools with no recorded fixture are listed in [`UNMEASURED`] with the reason,
//! so a gap shows in the report instead of looking like a fast tool.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::portal::{Answer, Handler};

/// A way of reading a portal, which is what the servers are built per.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Family {
    /// `tn-ckan-server`, over the national catalogue's recorded CKAN answers.
    Ckan,
    /// `tn-ins-client`'s server, over the statistics portal's recorded XML.
    Ins,
    /// The environment ministry's page and its recorded workbook.
    Environment,
    /// The interior ministry's recorded listing and detail pages.
    Interior,
    /// The finance ministry's recorded pages and its six workbooks.
    Publications,
    /// The geography program, over the tables compiled into it.
    Geography,
}

impl Family {
    pub(crate) const ALL: [Family; 6] = [
        Family::Ckan,
        Family::Ins,
        Family::Environment,
        Family::Interior,
        Family::Publications,
        Family::Geography,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Family::Ckan => "ckan",
            Family::Ins => "ins",
            Family::Environment => "environment",
            Family::Interior => "interior",
            Family::Publications => "publications",
            Family::Geography => "geography",
        }
    }
}

/// One tool call.
#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub(crate) tool: &'static str,
    pub(crate) args: Value,
}

/// A named sequence of calls on one server, as a client would make them for one question.
#[derive(Debug, Clone)]
pub(crate) struct Workflow {
    pub(crate) name: &'static str,
    pub(crate) family: Family,
    pub(crate) steps: Vec<Step>,
}

fn step(tool: &'static str, args: Value) -> Step {
    Step { tool, args }
}

/// Every measured single-tool case: `(family, tool, arguments)`.
pub(crate) fn tool_cases() -> Vec<(Family, Step)> {
    vec![
        (
            Family::Ckan,
            step("search_tunisian_open_data", json!({"query": "climat"})),
        ),
        (
            Family::Ckan,
            step("get_dataset_metadata", json!({"dataset": DATASET})),
        ),
        (Family::Ckan, step("list_themes", json!({}))),
        (Family::Ckan, step("search", json!({"query": "climat"}))),
        (Family::Ckan, step("list_portals", json!({}))),
        (Family::Ins, step("list_ins_cubes", json!({}))),
        (
            Family::Ins,
            step("describe_ins_cube", json!({"cube": "C_NSO"})),
        ),
        (
            Family::Ins,
            step(
                "search_ins_indicators",
                json!({"query": "population", "cube": "C_NSO"}),
            ),
        ),
        (
            Family::Ins,
            step(
                "get_ins_observations",
                json!({"indicators": [INDICATOR], "region": "0", "from_year": "2000", "to_year": "2014"}),
            ),
        ),
        (Family::Ins, step("search", json!({"query": "population"}))),
        (
            Family::Environment,
            step("list_environment_inventories", json!({})),
        ),
        (
            Family::Environment,
            step("read_environment_inventory", json!({"agency": "ANGED"})),
        ),
        (
            Family::Environment,
            step("search", json!({"query": "ANGED"})),
        ),
        (
            Family::Interior,
            step("search_interior_datasets", json!({})),
        ),
        (
            Family::Interior,
            step("get_interior_dataset", json!({"slug": PLACEHOLDER_SLUG})),
        ),
        (
            Family::Interior,
            step("get_administrative_divisions", json!({})),
        ),
        (Family::Interior, step("search", json!({"query": "eau"}))),
        (Family::Publications, step("list_publications", json!({}))),
        (
            Family::Publications,
            step(
                "list_publication_issues",
                json!({"publication": "finances/monthly-budget"}),
            ),
        ),
        (
            Family::Publications,
            step(
                "read_publication_table",
                json!({"publication": "finances/tax-revenue"}),
            ),
        ),
        (
            Family::Publications,
            step(
                "read_publication_text",
                json!({"publication": "finances/finance-laws"}),
            ),
        ),
        (
            Family::Publications,
            step(
                "get_foreign_trade",
                json!({
                    "publication": "ins/trade",
                    "product": "150920",
                    "partner": "Espagne",
                    "flow": "from_tunisia",
                    "year": 2026
                }),
            ),
        ),
        (
            Family::Publications,
            step(
                "search_public_procurement",
                json!({"publication": "marchespublics/tenders"}),
            ),
        ),
        (
            Family::Publications,
            step("search", json!({"query": "dette"})),
        ),
        (
            Family::Geography,
            step(
                "find_administrative_areas",
                json!({"query": "Sousse Jawhara"}),
            ),
        ),
        (
            Family::Geography,
            step(
                "find_containing_areas",
                json!({"latitude": 36.8, "longitude": 10.18}),
            ),
        ),
        (Family::Geography, step("list_geographic_layers", json!({}))),
        (
            Family::Geography,
            step(
                "find_geographic_features",
                json!({
                    "category": "school",
                    "near_latitude": 35.8256,
                    "near_longitude": 10.6084
                }),
            ),
        ),
        (
            Family::Geography,
            step(
                "read_grid_values",
                json!({
                    "layer": "rainfall",
                    "latitude": 35.678,
                    "longitude": 10.096,
                    "from": "2026-11"
                }),
            ),
        ),
        (
            Family::Geography,
            step(
                "find_geographic_sources",
                json!({"indicator": "rainfall", "within": "Kairouan", "purpose": "trend"}),
            ),
        ),
        (
            Family::Geography,
            step(
                "get_geographic_evidence",
                json!({
                    "indicator": "elevation",
                    "latitude": 36.806,
                    "longitude": 10.181,
                    "corroborate": "always"
                }),
            ),
        ),
        (
            Family::Geography,
            step("search", json!({"query": "Sousse"})),
        ),
    ]
}

/// Tools no case reaches, and why. A name here is not measured, not fast.
pub(crate) const UNMEASURED: &[(&str, &str)] = &[
    (
        "fetch",
        "takes an id another tool issued; its cost is the cost of the tool that issued it",
    ),
    (
        "list_organizations",
        "no recorded `organization_list` answer in fixtures/",
    ),
    (
        "get_resource_schema",
        "no recorded `resource_show` / DataStore schema answer for the national catalogue in fixtures/",
    ),
    (
        "query_tabular_dataset",
        "no recorded `datastore_search` answer for the national catalogue in fixtures/",
    ),
    (
        "read_tabular_resource",
        "the file download is allowed only to the portals' own hosts and cannot be pointed at a loopback socket; the parser is measured directly in the worst-case set",
    ),
    ("read_pdf_resource", "as read_tabular_resource"),
    (
        "find_transport_stops",
        "no recorded DataStore rows for the transport portal in fixtures/",
    ),
    (
        "find_taxi_lines",
        "no recorded DataStore rows for the transport portal in fixtures/",
    ),
    (
        "find_cultural_sites",
        "no recorded DataStore rows for the culture portal in fixtures/",
    ),
    (
        "find_cultural_events",
        "no recorded DataStore rows for the culture portal in fixtures/",
    ),
    (
        "find_crop_production_data",
        "no recorded agridata catalogue rows beyond one `package_search` row",
    ),
    (
        "find_water_resource_data",
        "no recorded agridata catalogue rows beyond one `package_search` row",
    ),
    (
        "find_agricultural_cooperatives",
        "no recorded agridata catalogue rows beyond one `package_search` row",
    ),
    (
        "list_climate_stations",
        "no recorded agridata DataStore rows for the climate stations",
    ),
    (
        "get_climate_observations",
        "no recorded agridata DataStore rows for climate readings",
    ),
];

/// The dataset the recorded `package_show` answer describes.
pub(crate) const DATASET: &str = "987a03fc-e505-4e8a-acd2-5de181daa2d3";
/// An indicator the recorded `GetData` answer has a series for.
const INDICATOR: &str = "27523489";
/// A dataset slug the recorded interior pages answer.
pub(crate) const PLACEHOLDER_SLUG: &str = "secteurs-territoriaux-par-gouvernorat-et-delegation";

/// The representative workflows: what a client does to answer one question.
pub(crate) fn workflows() -> Vec<Workflow> {
    vec![
        Workflow {
            name: "find a dataset and read its record",
            family: Family::Ckan,
            steps: vec![
                step("search_tunisian_open_data", json!({"query": "climat"})),
                step("get_dataset_metadata", json!({"dataset": DATASET})),
            ],
        },
        Workflow {
            name: "from the cube list to a statistical series",
            family: Family::Ins,
            steps: vec![
                step("list_ins_cubes", json!({})),
                step("describe_ins_cube", json!({"cube": "C_NSO"})),
                step(
                    "search_ins_indicators",
                    json!({"query": "population", "cube": "C_NSO"}),
                ),
                step(
                    "get_ins_observations",
                    json!({"indicators": [INDICATOR], "region": "0", "from_year": "2000", "to_year": "2014"}),
                ),
            ],
        },
        Workflow {
            name: "from the inventory list to one agency's workbook",
            family: Family::Environment,
            steps: vec![
                step("list_environment_inventories", json!({})),
                step("read_environment_inventory", json!({"agency": "ANGED"})),
            ],
        },
        Workflow {
            name: "from the dataset listing to one dataset page",
            family: Family::Interior,
            steps: vec![
                step("search_interior_datasets", json!({})),
                step("get_interior_dataset", json!({"slug": PLACEHOLDER_SLUG})),
            ],
        },
        Workflow {
            name: "from the list of months to one table of the newest month",
            family: Family::Publications,
            steps: vec![
                step(
                    "list_publication_issues",
                    json!({"publication": "finances/monthly-budget"}),
                ),
                step(
                    "read_publication_table",
                    json!({"publication": "finances/monthly-budget", "table": "tax-revenue"}),
                ),
            ],
        },
        Workflow {
            name: "from a governorate's name to its delegations",
            family: Family::Geography,
            steps: vec![
                step(
                    "find_administrative_areas",
                    json!({"query": "Sfax", "level": "governorate"}),
                ),
                step(
                    "find_administrative_areas",
                    json!({"within": "34", "limit": 50}),
                ),
            ],
        },
        Workflow {
            name: "from the list of publications to one yearly series",
            family: Family::Publications,
            steps: vec![
                step("list_publications", json!({})),
                step(
                    "read_publication_table",
                    json!({"publication": "finances/tax-revenue"}),
                ),
            ],
        },
    ]
}

// ------------------------------------------------------------------------------ fixtures

/// What the sites after the finance ministry's answer: a part of the path, the type and the file.
const OTHER_PUBLISHERS: [(&str, &str, &str); 4] = [
    (
        "/fr/appels-doffres",
        "application/json",
        "marchespublics/tenders-newest-2027-01-01.json",
    ),
    (
        "/data/commerce_2026.csv",
        "text/csv",
        "ins/commerce_2026-sample.csv",
    ),
    ("/data/nsh.csv", "text/csv", "ins/nsh-sample.csv"),
    ("/data/pays.csv", "text/csv", "ins/pays.csv"),
];

pub(crate) fn bytes(path: &str) -> Vec<u8> {
    std::fs::read(crate::root().join(path)).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

fn text(path: &str) -> Vec<u8> {
    bytes(path)
}

/// The finance ministry's pages, by the start of the last part of their path.
const FINANCES_PAGES: [(&str, &str); 6] = [
    ("/synthese", "page-synthese-2026-12-28.html"),
    ("/ressources", "page-ressources-2026-12-28.html"),
    ("/depenses", "page-depenses-2026-12-28.html"),
    ("target_id=80", "laws-2026-12-28-page-0.html"),
    ("&page=1", "list-2026-12-28-page-1.html"),
    ("/telechargement", "list-2026-12-28-page-0.html"),
];

/// Its workbooks, by a word of the name the page links them under.
const FINANCES_WORKBOOKS: [(&str, &str); 6] = [
    ("indicateurs%20des", "indicateurs-2026-09-01.xls"),
    ("Recettes_fiscales", "recettes-fiscales-2026-07-31.xls"),
    (
        "Recettes_non_fiscales",
        "recettes-non-fiscales-2026-07-31.xls",
    ),
    ("ressources_emprunts", "emprunts-2026-07-31.xls"),
    ("repartition_economique", "depenses-2026-08-04.xls"),
    ("service%20de%20la%20dette", "service-dette-2026-07-31.xls"),
];

/// The fake portal's answers for `family`.
pub(crate) fn handler(family: Family) -> Handler {
    match family {
        Family::Ckan => {
            let search = text("fixtures/ckan/data-gov-tn/package_search_rows1.json");
            let show = text("fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json");
            let groups = text("fixtures/ckan/data-gov-tn/group_list.json");
            let status = text("fixtures/ckan/data-gov-tn/status_show.json");
            Arc::new(move |line, _| {
                let json = |b: &Vec<u8>| -> Answer { (200, "application/json", b.clone()) };
                if line.contains("package_search") {
                    json(&search)
                } else if line.contains("package_show") {
                    json(&show)
                } else if line.contains("group_list") {
                    json(&groups)
                } else if line.contains("status_show") {
                    json(&status)
                } else {
                    (404, "text/plain", Vec::new())
                }
            })
        }
        Family::Ins => {
            let structure = text("fixtures/ins/get_structure.xml");
            let indicators = text("fixtures/ins/dimension_indicators_sample.xml");
            let regions = text("fixtures/ins/dimension_regions.xml");
            let units = text("fixtures/ins/dimension_units.xml");
            let series = text("fixtures/ins/getdata_series.xml");
            let borders = text("fixtures/ins/getdataborders_range.xml");
            Arc::new(move |line, body| {
                let xml = |b: &Vec<u8>| -> Answer { (200, "text/xml", b.clone()) };
                if line.contains("GetStructure") {
                    xml(&structure)
                } else if line.contains("GetDimensionElements") {
                    if body.contains("INDICATORS") {
                        xml(&indicators)
                    } else if body.contains("REGIONS") {
                        xml(&regions)
                    } else {
                        xml(&units)
                    }
                } else if line.contains("GetDataBorders") {
                    xml(&borders)
                } else if line.contains("GetData") {
                    xml(&series)
                } else {
                    (404, "text/plain", Vec::new())
                }
            })
        }
        Family::Environment => {
            let page = text("fixtures/html/environnement_open_data.html");
            let workbook = bytes("fixtures/xlsx/inventaire_ANGED.xlsx");
            Arc::new(move |line, _| {
                if line.contains(".xlsx") {
                    (
                        200,
                        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                        workbook.clone(),
                    )
                } else {
                    (200, "text/html; charset=utf-8", page.clone())
                }
            })
        }
        Family::Publications => {
            let read = |name: &str| bytes(&format!("fixtures/publications/finances/{name}"));
            let pages = FINANCES_PAGES.map(|(path, name)| (path, read(name)));
            let books = FINANCES_WORKBOOKS.map(|(word, name)| (word, read(name)));
            let bulletin = read("bulletin-2025-12.pdf");
            let law = read("loi-2027-pages-1-4.pdf");
            let others = OTHER_PUBLISHERS.map(|(path, kind, name)| {
                (path, kind, bytes(&format!("fixtures/publications/{name}")))
            });
            Arc::new(move |line, _| {
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                if let Some((_, kind, file)) = others.iter().find(|(p, _, _)| path.contains(p)) {
                    return (200, kind, file.clone());
                }
                if let Some((_, book)) = books.iter().find(|(word, _)| path.contains(word)) {
                    return (200, "application/vnd.ms-excel", book.clone());
                }
                if path.ends_with(".pdf") {
                    let file = if path.contains("LF2027") {
                        &law
                    } else {
                        &bulletin
                    };
                    return (200, "application/pdf", file.clone());
                }
                let page = pages.iter().find(|(part, _)| path.contains(part));
                page.map_or((404, "text/plain", Vec::new()), |(_, html)| {
                    (200, "text/html; charset=utf-8", html.clone())
                })
            })
        }
        // The schools of Sousse from the city's map. The ministry's own file is not there, so the
        // program reads the copy it carries, which is the larger of the two. And every grid, as
        // its publisher answered on the day of the recording.
        Family::Geography => {
            let schools = bytes("fixtures/geo/sousse-schools-1.json");
            let grids = crate::grid_recording::recorded();
            Arc::new(move |line, _| {
                if line.contains("C05_Equipements_publics") {
                    return (200, "application/geo+json", schools.clone());
                }
                let mut words = line.split(' ').skip(1);
                let path = words.next().unwrap_or_default().to_owned();
                let range = words
                    .nth(1)
                    .and_then(|range| range.strip_prefix("bytes="))
                    .map(str::to_owned);
                grids
                    .get(&(path, range))
                    .map_or((404, "text/plain", Vec::new()), |grid| {
                        (grid.status, "image/tiff", grid.body.to_vec())
                    })
            })
        }
        Family::Interior => {
            let dir = "crates/tn-html-crawl/fixtures";
            let pages: BTreeMap<&str, Vec<u8>> = [
                "interieur-listing-2026-08-15.html",
                "interieur-detail-2026-08-15.html",
                "interieur-french-placeholder-2026-08-17.html",
                "interieur-delegations-listed-2026-08-17.html",
                "interieur-delegations-counted-2026-08-17.html",
                "interieur-imadas-counted-2026-08-17.html",
                "interieur-capitals-2026-08-17.html",
                "interieur-arabic-imadas-2026-08-17.html",
            ]
            .into_iter()
            .map(|name| (name, text(&format!("{dir}/{name}"))))
            .collect();
            Arc::new(move |line, _| {
                let path = line.split_whitespace().nth(1).unwrap_or_default();
                let html = |name: &str| -> Answer {
                    (
                        200,
                        "text/html; charset=utf-8",
                        pages.get(name).cloned().unwrap_or_default(),
                    )
                };
                if path.starts_with("/fr/datas/index") {
                    // One page: the recorded paginator says 210 datasets, which the crawl
                    // would read as 21 pages. Same cut as `sanitisation_behaviour_others.rs`.
                    let listing = String::from_utf8_lossy(
                        pages
                            .get("interieur-listing-2026-08-15.html")
                            .map_or(&[][..], |v| v),
                    )
                    .replace("<strong>210</strong>", "<strong>10</strong>");
                    return (200, "text/html; charset=utf-8", listing.into_bytes());
                }
                let slug = path.rsplit('/').next().unwrap_or_default();
                if path.starts_with("/ar/") {
                    return html("interieur-arabic-imadas-2026-08-17.html");
                }
                match slug {
                    PLACEHOLDER_SLUG => html("interieur-french-placeholder-2026-08-17.html"),
                    "delegations-par-gouvernorats-de-la-republique" => {
                        html("interieur-delegations-listed-2026-08-17.html")
                    }
                    "nombre-de-delegations-par-gouvernorat" => {
                        html("interieur-delegations-counted-2026-08-17.html")
                    }
                    "nombre-de-secteurs-par-gouvernorat" => {
                        html("interieur-imadas-counted-2026-08-17.html")
                    }
                    "coordonnees-des-chefs-lieux-des-gouvernorats-de-la-republique-tunisienne" => {
                        html("interieur-capitals-2026-08-17.html")
                    }
                    _ => html("interieur-detail-2026-08-15.html"),
                }
            })
        }
    }
}

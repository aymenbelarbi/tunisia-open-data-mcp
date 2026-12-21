//! Offline tests of the branches that say an answer is partial (#306).
//!
//! The messages that tell a caller a source stopped answering, a schema drifted, a
//! vocabulary query failed or rows were never read are the whole defence against a
//! partial answer passing as a complete one. Each is reached here over a loopback portal
//! that fails exactly where the test says, and asserted by the caveat's variant and a
//! stable phrase of it, never by the whole sentence.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;

use tn_ckan_client::CkanClient;
use tn_mcp_common::{Caveat, ResultEnvelope};

use crate::PortalId;
use crate::server::tests::{answering_portal, loopback_client_unpaced, loopback_client_with};

/// A DataStore page as the portal sends it.
fn page(fields: &[(&str, &str)], records: Vec<serde_json::Value>, total: u64) -> String {
    let fields: Vec<serde_json::Value> = fields
        .iter()
        .map(|(id, kind)| serde_json::json!({ "id": id, "type": kind }))
        .collect();
    serde_json::json!({
        "success": true,
        "result": { "fields": fields, "records": records, "total": total },
    })
    .to_string()
}

/// The envelope CKAN sends when it refuses a call.
fn refusal() -> String {
    serde_json::json!({
        "success": false,
        "error": { "__type": "Internal Server Error", "message": "the table is not answering" },
    })
    .to_string()
}

fn datastore(base: &str) -> Arc<CkanClient> {
    Arc::new(loopback_client_with(
        base,
        tn_ckan_client::Capabilities {
            datastore: true,
            ..tn_ckan_client::Capabilities::default()
        },
    ))
}

/// The partial-coverage details of an answer.
fn partial<T>(answer: &ResultEnvelope<T>) -> Vec<String> {
    answer
        .caveats
        .iter()
        .filter_map(|c| match c {
            Caveat::PartialCoverage { detail } => Some(detail.clone()),
            _ => None,
        })
        .collect()
}

fn said<T>(answer: &ResultEnvelope<T>, phrase: &str) -> bool {
    partial(answer).iter().any(|detail| detail.contains(phrase))
}

mod places {
    use super::*;
    use crate::places::{FindArgs, find_in, listing_cache};
    use crate::resource_map::{MappedResource, ResourceMap};

    const RESOURCE: &str = "c7b11fad-3da8-4f67-a8da-c7ef33cd1233";

    fn map() -> ResourceMap {
        ResourceMap {
            portal: "transport".to_owned(),
            surveyed: "2026-08-03".to_owned(),
            validated: "2999-01-01".to_owned(),
            resources: vec![MappedResource {
                collection: "stops".to_owned(),
                dataset: "stops".to_owned(),
                resource_id: RESOURCE.to_owned(),
                title: "Stops".to_owned(),
                rows_when_surveyed: 2_500,
                columns: [("name", "nom"), ("latitude", "lat"), ("longitude", "lon")]
                    .into_iter()
                    .map(|(field, column)| (field.to_owned(), column.to_owned()))
                    .collect(),
                map_file: "test.toml".to_owned(),
            }],
        }
    }

    fn stops(count: u32) -> Vec<serde_json::Value> {
        (0..count)
            .map(|i| {
                serde_json::json!({
                    "_id": i + 1, "nom": format!("Arret {i:04}"),
                    "lat": 36.8 + f64::from(i) * 0.00001, "lon": 10.18,
                })
            })
            .collect()
    }

    const FIELDS: [(&str, &str); 4] = [
        ("_id", "int"),
        ("nom", "text"),
        ("lat", "numeric"),
        ("lon", "numeric"),
    ];

    fn ask() -> FindArgs {
        FindArgs {
            query: None,
            near_latitude: None,
            near_longitude: None,
            within_km: None,
            limit: Some(5),
            offset: None,
        }
    }

    /// The first page of a pinned resource arrives and the second does not: the rows that
    /// did arrive are kept and the answer says how far the read got.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resource_that_stops_after_its_first_page_is_kept_and_said_to_be_short() {
        let first = page(&FIELDS, stops(1_000), 2_500);
        let base = answering_portal(move |line| {
            if line.contains("offset=1000") {
                refusal()
            } else {
                first.clone()
            }
        })
        .await;
        let found = find_in(
            &datastore(&base),
            &map(),
            PortalId::Transport,
            "stops",
            &ask(),
            &listing_cache(),
        )
        .await
        .expect("an answer, not a failure");

        assert_eq!(found.data.matched, 1_000, "the rows that arrived are kept");
        assert!(
            said(&found, "`stops` stopped answering after 1000 rows"),
            "{:?}",
            partial(&found)
        );
        assert!(found.data.resources_unavailable.is_empty(), "it did answer");
        assert_eq!(found.data.resources_read, vec!["stops".to_owned()]);
    }

    /// The first request is refused: the resource is unavailable, in the field and again in
    /// a caveat, and the answer holds no places from it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resource_that_never_answers_is_listed_unavailable_in_a_caveat_too() {
        let base = answering_portal(|_| refusal()).await;
        let found = find_in(
            &datastore(&base),
            &map(),
            PortalId::Transport,
            "stops",
            &ask(),
            &listing_cache(),
        )
        .await
        .expect("an answer, not a failure");

        assert_eq!(found.data.matched, 0);
        assert_eq!(found.data.resources_unavailable.len(), 1);
        let unavailable = found
            .data
            .resources_unavailable
            .first()
            .cloned()
            .unwrap_or_default();
        assert!(
            partial(&found).contains(&unavailable),
            "the unavailable resource is not said where a caveat reader sees it: {:?}",
            partial(&found)
        );
    }

    /// A resource that answers with its columns renamed is drift, not an empty table.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resource_whose_columns_changed_is_unavailable_and_not_empty() {
        let drifted = page(
            &[
                ("_id", "int"),
                ("libelle", "text"),
                ("y", "numeric"),
                ("x", "numeric"),
            ],
            vec![serde_json::json!({ "_id": 1, "libelle": "Arret", "y": 36.8, "x": 10.18 })],
            1,
        );
        let base = answering_portal(move |_| drifted.clone()).await;
        let found = find_in(
            &datastore(&base),
            &map(),
            PortalId::Transport,
            "stops",
            &ask(),
            &listing_cache(),
        )
        .await
        .expect("an answer, not a failure");

        assert_eq!(
            found.data.matched, 0,
            "no place is read through the wrong column"
        );
        assert!(found.data.resources_read.is_empty());
        assert_eq!(
            found.data.resources_unavailable.len(),
            1,
            "{:?}",
            found.data
        );
        assert!(!partial(&found).is_empty(), "drift is said as a caveat");
    }

    /// A read that reached the row ceiling says the remainder is not in the result.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resource_read_to_the_row_ceiling_says_the_rest_is_missing() {
        let full = page(&FIELDS, stops(1_000), 1_000_000);
        let base = answering_portal(move |_| full.clone()).await;
        let found = find_in(
            &datastore(&base),
            &map(),
            PortalId::Transport,
            "stops",
            &ask(),
            &listing_cache(),
        )
        .await
        .expect("an answer");
        assert!(
            said(&found, "-row ceiling, of 1000000 rows"),
            "{:?}",
            partial(&found)
        );
    }
}

mod climate {
    use super::*;
    use crate::climate::{ObservationArgs, StationArgs, list_stations, observations};

    const A: &str = "00000000-0000-4000-8000-00000000000a";
    const B: &str = "00000000-0000-4000-8000-00000000000b";

    fn stations() -> String {
        let station = |name: &str, resource: &str| {
            serde_json::json!({
                "name": format!("station-climatique-{name}"),
                "title": format!("Station climatique {name}"),
                "resources": [{
                    "id": resource, "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                }],
            })
        };
        serde_json::json!({
            "success": true,
            "result": { "count": 2, "results": [station("ariana", A), station("beja", B)] },
        })
        .to_string()
    }

    fn vocabulary() -> String {
        page(
            &[("nom_fr", "text"), ("unite", "text")],
            vec![
                serde_json::json!({ "nom_fr": "Température", "unite": "°C" }),
                serde_json::json!({ "nom_fr": "Humidité", "unite": "%" }),
            ],
            2,
        )
    }

    /// One station's vocabulary query fails: both stations are listed, the failing one
    /// with an empty vocabulary, and the answer names it as one that did not answer.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_station_whose_vocabulary_query_fails_is_listed_empty_and_named() {
        let search = stations();
        let vocabulary = vocabulary();
        let base = answering_portal(move |line| {
            if line.contains("package_search") {
                search.clone()
            } else if line.contains(B) {
                refusal()
            } else {
                vocabulary.clone()
            }
        })
        .await;
        let found = list_stations(
            &datastore(&base),
            &crate::fanout::cache(),
            &StationArgs { query: None },
        )
        .await
        .expect("an answer");

        assert_eq!(
            found.data.matched, 2,
            "a station that did not answer is still listed"
        );
        let by_name = |name: &str| {
            found
                .data
                .stations
                .iter()
                .find(|s| s.name.ends_with(name))
                .unwrap_or_else(|| unreachable!("station {name} is listed"))
        };
        assert_eq!(by_name("ariana").measurements.len(), 2);
        assert!(by_name("beja").measurements.is_empty());
        // #184: the station list joins a catalogue record with rows read from its DataStore.
        let json = serde_json::to_value(&found).expect("serialises");
        let classes = json.get("field_classes").expect("the join is declared");
        assert!(
            classes
                .as_array()
                .expect("a list")
                .contains(&serde_json::json!({"path": "stations[]", "class": "merged"})),
            "{classes}"
        );
        assert!(
            said(&found, "1 of 2 stations did not answer a vocabulary query")
                && said(&found, "station-climatique-beja"),
            "{:?}",
            partial(&found)
        );
    }

    /// And when every station answers there is no such caveat: it must not be said always.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn stations_that_all_answer_carry_no_vocabulary_caveat() {
        let search = stations();
        let vocabulary = vocabulary();
        let base = answering_portal(move |line| {
            if line.contains("package_search") {
                search.clone()
            } else {
                vocabulary.clone()
            }
        })
        .await;
        let found = list_stations(
            &datastore(&base),
            &crate::fanout::cache(),
            &StationArgs {
                query: Some("beja".to_owned()),
            },
        )
        .await
        .expect("an answer");
        assert_eq!(found.data.matched, 1);
        assert!(!said(&found, "vocabulary query"), "{:?}", partial(&found));
    }

    /// A station that answers without the columns this module is built on is refused with
    /// the name of what is missing, not read through the wrong columns.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_station_without_the_climate_columns_is_refused_naming_what_is_missing() {
        let search = stations();
        let drifted = page(
            &[("_id", "int"), ("Date", "text"), ("nom_fr", "text")],
            vec![serde_json::json!({ "_id": 1, "Date": "2026-08-01 00:00:00", "nom_fr": "x" })],
            1,
        );
        let base = answering_portal(move |line| {
            if line.contains("package_search") {
                search.clone()
            } else {
                drifted.clone()
            }
        })
        .await;
        let failure = observations(
            &datastore(&base),
            &ObservationArgs {
                station: "ariana".to_owned(),
                measurement: None,
                from: None,
                to: None,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect_err("a drifted schema is not an answer");
        assert_eq!(
            failure.kind(),
            tn_mcp_common::ToolErrorKind::UpstreamRejected
        );
        assert!(
            failure
                .message()
                .contains("no longer has the climate schema")
                && failure.message().contains("unite")
                && failure.message().contains("valeur"),
            "{failure}"
        );
    }
}

mod agri {
    use super::*;
    use crate::agri::{CROP_PRODUCTION, DataArgs, find_tables};

    fn dataset(i: usize, resources: &[String]) -> serde_json::Value {
        serde_json::json!({
            "name": format!("production-{i:02}"),
            "title": format!("Production {i:02}"),
            "resources": resources.iter().map(|id| serde_json::json!({
                "id": id, "url": "http://example.invalid/r.csv", "datastore_active": true,
            })).collect::<Vec<_>>(),
        })
    }

    fn id(n: usize) -> String {
        format!("00000000-0000-4000-8000-0000000000{n:02}")
    }

    const GRID: [(&str, &str); 4] = [
        ("_id", "int"),
        ("annee", "text"),
        ("gouvernorat", "text"),
        ("production_tonnes", "numeric"),
    ];

    async fn portal(
        catalogue_count: usize,
        datasets: Vec<serde_json::Value>,
        schema_for: impl Fn(&str) -> String + Send + 'static,
    ) -> Arc<CkanClient> {
        let search = serde_json::json!({
            "success": true,
            "result": { "count": catalogue_count, "results": datasets },
        })
        .to_string();
        // The portal reports `catalogue_count` and holds only `datasets`: a later page
        // is empty, which is how a portal that will not paginate to its count looks.
        let later = serde_json::json!({
            "success": true,
            "result": { "count": catalogue_count, "results": [] },
        })
        .to_string();
        let base = answering_portal(move |line| {
            if line.contains("package_search")
                && line.contains("start=")
                && !line.contains("start=0")
            {
                later.clone()
            } else if line.contains("package_search") {
                search.clone()
            } else {
                schema_for(line)
            }
        })
        .await;
        Arc::new(loopback_client_unpaced(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ))
    }

    async fn ask(client: &Arc<CkanClient>) -> ResultEnvelope<crate::agri::DataTables> {
        find_tables(
            client,
            &crate::fanout::cache(),
            CROP_PRODUCTION,
            &DataArgs {
                query: None,
                limit: None,
                offset: None,
            },
        )
        .await
        .expect("an answer")
    }

    /// The catalogue matches more datasets than the call pulled: the caveat says the rest
    /// were never retrieved and that no argument reaches them.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn datasets_the_call_never_pulled_are_counted_and_said_unreachable_by_arguments() {
        let client = portal(
            400,
            vec![dataset(0, &[id(0)]), dataset(1, &[id(1)])],
            |_| page(&GRID, vec![], 12),
        )
        .await;
        // The portal pages: it reports 400 and returns two, then nothing, so the loop stops.
        let found = ask(&client).await;
        assert_eq!(found.data.datasets_matched, 400);
        assert_eq!(found.data.datasets_considered, 2);
        assert!(
            said(&found, "400 datasets match") && said(&found, "The rest were never retrieved"),
            "{:?}",
            partial(&found)
        );
    }

    /// One resource's schema read fails: it is counted with the kind of failure, the other
    /// is still returned.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_resource_whose_schema_read_fails_is_named_beside_the_one_that_answered() {
        let bad = id(1);
        let client = portal(
            2,
            vec![dataset(0, &[id(0)]), dataset(1, std::slice::from_ref(&bad))],
            move |line| {
                if line.contains(&bad) {
                    refusal()
                } else {
                    page(&GRID, vec![], 12)
                }
            },
        )
        .await;
        let found = ask(&client).await;
        assert_eq!(found.data.tables.len(), 1, "{:?}", found.data.tables);
        assert!(
            said(&found, "1 of the 2 resources did not answer a schema query"),
            "{:?}",
            partial(&found)
        );
    }

    /// A resource with no period or area column is dropped and counted, not silently lost.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_table_with_nothing_to_group_by_is_dropped_and_counted() {
        let bare = id(1);
        let client = portal(
            2,
            vec![
                dataset(0, &[id(0)]),
                dataset(1, std::slice::from_ref(&bare)),
            ],
            move |line| {
                if line.contains(&bare) {
                    page(&[("_id", "int"), ("remarque", "text")], vec![], 3)
                } else {
                    page(&GRID, vec![], 12)
                }
            },
        )
        .await;
        let found = ask(&client).await;
        assert_eq!(found.data.tables.len(), 1);
        assert!(
            said(&found, "1 of the 2 resources inspected were dropped"),
            "{:?}",
            partial(&found)
        );
    }
}

mod taxi {
    use super::*;
    use crate::taxi::{TaxiArgs, find_lines};

    const COLUMN: &str = "Ligne Tunis - Ariana";

    async fn portal(
        titles: &[&str],
        rows_for: impl Fn(&str) -> String + Send + 'static,
    ) -> Arc<CkanClient> {
        let listed: Vec<serde_json::Value> = titles
            .iter()
            .enumerate()
            .map(|(i, title)| {
                serde_json::json!({
                    "id": format!("00000000-0000-4000-8000-0000000000{i:02}"),
                    "name": title, "url": "http://example.invalid/r.csv",
                    "datastore_active": true,
                })
            })
            .collect();
        let package = serde_json::json!({
            "success": true,
            "result": { "name": "taxis-collectifs", "title": "Taxis", "resources": listed },
        })
        .to_string();
        let base = answering_portal(move |line| {
            if line.contains("package_show") {
                package.clone()
            } else {
                rows_for(line)
            }
        })
        .await;
        Arc::new(loopback_client_unpaced(
            &base,
            tn_ckan_client::Capabilities {
                datastore: true,
                ..tn_ckan_client::Capabilities::default()
            },
        ))
    }

    fn args() -> TaxiArgs {
        TaxiArgs {
            query: None,
            governorate: None,
            limit: None,
            offset: None,
        }
    }

    /// A resource that holds only its header row contributes the header line and is named;
    /// one that does not answer is counted; neither is read as "no lines exist".
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_empty_resource_and_a_failing_one_are_each_named() {
        let broken = "00000000-0000-4000-8000-000000000002";
        let client = portal(
            &["Taxis Sfax", "Taxis Ariana", "Taxis Gabès"],
            move |line| {
                if line.contains(broken) {
                    refusal()
                } else if line.contains("000000000001") {
                    page(&[("_id", "int"), (COLUMN, "text")], vec![], 0)
                } else {
                    page(
                        &[("_id", "int"), (COLUMN, "text")],
                        vec![serde_json::json!({ "_id": 1, COLUMN: "Sfax - Mahres" })],
                        1,
                    )
                }
            },
        )
        .await;
        let found = find_lines(&client, &crate::fanout::cache(), &args())
            .await
            .expect("an answer");

        assert_eq!(found.data.resources_read, 2, "the failing one is not read");
        assert!(
            said(&found, "1 of the 3 resources attempted hold no rows at all")
                && said(&found, "Taxis Ariana"),
            "{:?}",
            partial(&found)
        );
        assert!(
            said(&found, "1 of the 3 resources did not answer"),
            "{:?}",
            partial(&found)
        );
        // The empty resource still gives its consumed header line.
        assert!(
            found
                .data
                .lines
                .iter()
                .any(|l| l.from_consumed_header && l.source_resource == "Taxis Ariana"),
            "{:?}",
            found.data.lines
        );
    }
}

/// The row, file and format-resolution paths, over recorded and hand-built fixtures served
/// by a loopback portal (`fixtures/offline/README.md` says which is which).
mod rows {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    use super::*;
    use crate::profile::PortalProfile;
    use crate::rows::{
        Downloads, PdfArgs, QueryArgs, QueryOutcome, ReadArgs, parsed_file_cache, pdf_file_cache,
        query_rows, read_pdf, read_tabular,
    };

    const RESOURCE: &str = "c7b11fad-3da8-4f67-a8da-c7ef33cd1233";
    const DATASTORE_PAGE: &str =
        include_str!("../../../fixtures/offline/datastore_search_agridata_sample.json");
    const FACETS: &str =
        include_str!("../../../fixtures/offline/package_search_res_format_facets.json");

    fn profile() -> PortalProfile {
        PortalProfile::of(PortalId::Agridata)
    }

    fn resource(format: &str, datastore_active: bool, url: &str) -> String {
        serde_json::json!({
            "success": true,
            "result": {
                "id": RESOURCE, "name": "mesures", "format": format, "url": url,
                "datastore_active": datastore_active,
            },
        })
        .to_string()
    }

    fn query(limit: Option<u32>, offset: Option<u32>) -> QueryArgs {
        QueryArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            filters: None,
            query: None,
            fields: None,
            sort: None,
            limit,
            offset,
        }
    }

    /// A portal serving a DataStore resource, `page` for every `datastore_search`.
    async fn datastore_portal(page: String) -> Arc<CkanClient> {
        let shown = resource("CSV", true, "https://data.example.invalid/mesures.csv");
        let base = answering_portal(move |line| {
            if line.contains("datastore_search") {
                page.clone()
            } else if line.contains("resource_show") {
                shown.clone()
            } else {
                serde_json::json!({ "success": true, "result": { "name": "d" } }).to_string()
            }
        })
        .await;
        datastore(&base)
    }

    #[allow(clippy::type_complexity)] // a test helper returning the five parts it asserts on
    fn rows_of(
        answer: &ResultEnvelope<crate::rows::QueryResult>,
    ) -> (
        &Vec<crate::rows::QueryColumn>,
        &Vec<serde_json::Map<String, serde_json::Value>>,
        usize,
        Option<u64>,
        Option<u32>,
    ) {
        let QueryOutcome::Rows {
            columns,
            rows,
            returned,
            total,
            next_offset,
        } = &answer.data.outcome
        else {
            unreachable!(
                "a DataStore resource answers with rows: {:?}",
                answer.data.outcome
            )
        };
        (columns, rows, *returned, *total, *next_offset)
    }

    /// The total and the next offset come from the portal's own count; the last page has no
    /// next offset; a page past the total is refused.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn query_rows_reports_the_portals_total_and_the_next_offset() {
        let client = datastore_portal(DATASTORE_PAGE.to_owned()).await;
        let answer = query_rows(&client, &profile(), &query(Some(3), None))
            .await
            .expect("rows");
        let (columns, _, returned, total, next) = rows_of(&answer);
        assert_eq!((returned, total, next), (3, Some(25), Some(3)));
        assert_eq!(
            columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["_id", "Date", "nom_fr", "unite", "valeur"]
        );
        assert!(
            !answer
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::UncertainHeader { .. })),
            "a table with a numeric column is not said to be all text: {:?}",
            answer.caveats
        );

        // The same 3 rows, asked for at offset 22: 22 + 3 reaches the total, so no next page.
        let last = query_rows(&client, &profile(), &query(Some(3), Some(22)))
            .await
            .expect("the last page");
        assert_eq!(rows_of(&last).4, None, "no page after the last");

        let past = query_rows(&client, &profile(), &query(Some(3), Some(25)))
            .await
            .expect_err("an offset at the total");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
    }

    /// A column with a null, a blank or a marker among the returned cells carries a count of
    /// each; a column with none carries nothing, and no cell carries a tag (#358). The rows
    /// are a hand-built file, so this tests the summary and is not evidence of what a portal
    /// writes.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn query_rows_summarises_value_states_per_column_and_never_per_cell() {
        let client = datastore_portal(DATASTORE_PAGE.to_owned()).await;
        let answer = query_rows(&client, &profile(), &query(Some(3), None))
            .await
            .expect("rows");
        let (columns, rows, _, _, _) = rows_of(&answer);
        let summary: Vec<(String, String)> = columns
            .iter()
            .filter_map(|c| {
                let counts = c.value_states.as_ref()?;
                Some((
                    c.name.clone(),
                    serde_json::to_string(counts).expect("counts"),
                ))
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("nom_fr".to_owned(), r#"{"missing":1}"#.to_owned()),
                ("unite".to_owned(), r#"{"empty":1}"#.to_owned()),
                ("valeur".to_owned(), r#"{"missing":1}"#.to_owned()),
            ]
        );
        let wire = serde_json::to_string(rows).expect("serialises");
        assert!(!wire.contains("value_state"), "a per-cell tag: {wire}");
        // #184: the counts are computed here, and the answer says so.
        let json = serde_json::to_value(&answer).expect("serialises");
        assert_eq!(
            json.get("field_classes"),
            Some(&serde_json::json!([
                {"path": "columns[].value_states", "class": "calculated"}
            ]))
        );
    }

    /// Text a portal wrote reaches the caller cleaned and labelled; nulls and empty strings
    /// stay what they were.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn query_rows_cleans_hostile_text_and_keeps_nulls_and_empties() {
        let client = datastore_portal(DATASTORE_PAGE.to_owned()).await;
        let answer = query_rows(&client, &profile(), &query(Some(3), None))
            .await
            .expect("rows");
        let (_, rows, _, _, _) = rows_of(&answer);
        let wire = serde_json::to_string(rows).expect("serialises");
        assert!(
            !wire.contains('\u{202e}'),
            "a right-to-left override reached the caller: {wire}"
        );
        assert!(
            wire.contains("Rayonnement solaire"),
            "the text around it is kept: {wire}"
        );
        let third = rows.get(2).expect("three rows");
        assert_eq!(third.get("nom_fr"), Some(&serde_json::Value::Null));
        assert_eq!(third.get("unite"), Some(&serde_json::json!("")));
        assert!(
            answer
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::PartialCoverage { detail } if detail == tn_mcp_security::Sanitiser::REMOVED)),
            "the removal is said: {:?}",
            answer.caveats
        );
        assert!(
            answer
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::PortalSourcedText)),
            "{:?}",
            answer.caveats
        );
    }

    /// A table whose every column is typed `text` upstream carries the uncertain-header caveat.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn query_rows_says_when_every_column_is_text() {
        let mut page: serde_json::Value = serde_json::from_str(DATASTORE_PAGE).expect("json");
        if let Some(fields) = page
            .pointer_mut("/result/fields")
            .and_then(|f| f.as_array_mut())
        {
            for field in fields {
                field["type"] = serde_json::json!("text");
            }
        }
        let client = datastore_portal(page.to_string()).await;
        let answer = query_rows(&client, &profile(), &query(Some(3), None))
            .await
            .expect("rows");
        assert!(
            answer
                .caveats
                .iter()
                .any(|c| matches!(c, Caveat::UncertainHeader { .. })),
            "{:?}",
            answer.caveats
        );
    }

    /// A portal count of exactly the rows returned is the end: no `next_offset`, no refusal.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn query_rows_without_a_total_offers_no_next_page() {
        let mut page: serde_json::Value = serde_json::from_str(DATASTORE_PAGE).expect("json");
        if let Some(result) = page.pointer_mut("/result").and_then(|r| r.as_object_mut()) {
            result.remove("total");
        }
        let client = datastore_portal(page.to_string()).await;
        let answer = query_rows(&client, &profile(), &query(Some(3), None))
            .await
            .expect("rows");
        let (_, _, returned, total, next) = rows_of(&answer);
        assert_eq!((returned, total, next), (3, None, None));
    }

    /// A counting portal that names `format` for the resource and serves `url`'s bytes
    /// from the process, not the network.
    async fn file_portal(
        format: &str,
        url: &str,
        bytes: &[u8],
    ) -> (Arc<CkanClient>, Arc<Downloads>, Arc<AtomicUsize>) {
        let shown = resource(format, false, url);
        let seen = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&seen);
        let base = answering_portal(move |line| {
            if line.contains("resource_show") {
                counted.fetch_add(1, SeqCst);
                shown.clone()
            } else {
                serde_json::json!({ "success": true, "result": { "name": "d" } }).to_string()
            }
        })
        .await;
        let downloads = Arc::new(Downloads::new(None));
        downloads.serve_canned(url, bytes.to_vec());
        (datastore(&base), downloads, seen)
    }

    fn read(limit: Option<u32>, offset: Option<u32>, sheet: Option<&str>) -> ReadArgs {
        ReadArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            limit,
            offset,
            sheet: sheet.map(str::to_owned),
        }
    }

    /// A CSV is windowed by `limit` and `offset`, reports how many rows it parsed and where
    /// the next window starts, and paging it again does not ask the portal about the
    /// resource again (the parsed file is held).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn read_tabular_windows_a_csv_and_serves_the_next_window_from_the_held_file() {
        let csv = include_bytes!("../../../fixtures/csv/agridata_sample.csv");
        let (client, downloads, asked) =
            file_portal("CSV", "https://data.example.invalid/mesures.csv", csv).await;
        let cache = parsed_file_cache();

        let first = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(Some(2), None, None),
        )
        .await
        .expect("the first window");
        let total = first.data.total_rows_parsed;
        assert!(total > 4, "the sample is longer than the windows: {total}");
        assert_eq!(first.data.returned, 2);
        assert_eq!(first.data.next_offset, Some(2));
        assert_eq!(
            first
                .data
                .columns
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Date", "nom_ar", "nom_fr", "unite", "valeur"],
            "the byte-order mark is not part of the first column's name"
        );
        assert_eq!(first.data.format, "CSV");
        // #184: the column types are inferred here, and the recorded file has no blank cell
        // or marker, so no per-column counts are declared.
        let json = serde_json::to_value(&first).expect("serialises");
        assert_eq!(
            json.get("field_classes"),
            Some(&serde_json::json!([
                {"path": "columns[].inferred_type", "class": "calculated"}
            ]))
        );
        let asked_after_first = asked.load(SeqCst);

        let second = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(Some(2), Some(2), None),
        )
        .await
        .expect("the second window");
        assert_eq!(second.data.returned, 2);
        assert_eq!(second.data.next_offset, Some(4));
        assert_ne!(first.data.rows, second.data.rows, "the windows differ");
        assert_eq!(
            asked.load(SeqCst),
            asked_after_first,
            "the second window came from the held file, not a second look at the resource"
        );

        // The last window ends the paging.
        let tail_offset = u32::try_from(total - 1).expect("small");
        let tail = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(Some(5), Some(tail_offset), None),
        )
        .await
        .expect("the tail");
        assert_eq!((tail.data.returned, tail.data.next_offset), (1, None));

        let past = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(Some(5), Some(u32::try_from(total).expect("small")), None),
        )
        .await
        .expect_err("past the end");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
    }

    /// A workbook of two sheets reads its first sheet by default and says the other
    /// exists; naming a sheet reads that one; a name it does not have is refused.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn read_tabular_selects_a_named_sheet_and_names_the_others() {
        let book = include_bytes!("../../../fixtures/offline/deux_feuilles_synthetique.xlsx");
        let (client, downloads, _) =
            file_portal("XLSX", "https://data.example.invalid/barrages.xlsx", book).await;
        let cache = parsed_file_cache();

        let first = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(None, None, None),
        )
        .await
        .expect("the first sheet");
        assert_eq!(first.data.sheet.as_deref(), Some("Barrages"));
        assert_eq!(first.data.sheets, ["Barrages", "Lacs"]);
        assert_eq!(first.data.total_rows_parsed, 3);
        assert_eq!(
            first.data.columns.first().map(|c| c.name.as_str()),
            Some("Barrage")
        );
        assert!(
            partial(&first).iter().any(|d| d.contains("Lacs")),
            "the unread sheet is named: {:?}",
            first.caveats
        );

        let lacs = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(None, None, Some("Lacs")),
        )
        .await
        .expect("the named sheet");
        assert_eq!(lacs.data.sheet.as_deref(), Some("Lacs"));
        assert_eq!(lacs.data.total_rows_parsed, 2);
        assert_eq!(
            lacs.data
                .columns
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Lac", "Superficie_ha"]
        );
        assert_ne!(first.data.rows, lacs.data.rows);

        let missing = read_tabular(
            &client,
            &profile(),
            &cache,
            &downloads,
            &read(None, None, Some("Absente")),
        )
        .await
        .expect_err("no such sheet");
        assert_eq!(
            missing.kind(),
            tn_mcp_common::ToolErrorKind::UnsupportedResource
        );
        assert!(
            missing.message().contains("`Absente`")
                && missing.message().contains("`Barrages`, `Lacs`"),
            "the refusal names the sheet asked for and the ones the file has: {missing}"
        );
    }

    /// Text in a downloaded file is cleaned like text in a DataStore row, and said to be.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn read_tabular_cleans_hostile_cells_in_a_downloaded_file() {
        let csv = "nom,valeur\nSfax\u{202e}gpj.exe,1\nTunis,2\n";
        let (client, downloads, _) =
            file_portal("CSV", "https://data.example.invalid/h.csv", csv.as_bytes()).await;
        let found = read_tabular(
            &client,
            &profile(),
            &parsed_file_cache(),
            &downloads,
            &read(None, None, None),
        )
        .await
        .expect("read");
        let wire = serde_json::to_string(&found.data.rows).expect("serialises");
        assert!(!wire.contains('\u{202e}'), "{wire}");
        assert!(wire.contains("Sfax"), "{wire}");
        assert!(
            found.caveats.iter().any(|c| matches!(c, Caveat::PartialCoverage { detail } if detail == tn_mcp_security::Sanitiser::REMOVED)),
            "{:?}",
            found.caveats
        );
    }

    /// A PDF is read page by page from the recorded fixture; paging past it is refused; and
    /// a second window does not ask the portal again.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn read_pdf_returns_the_pages_and_holds_the_file() {
        let pdf = include_bytes!("../../../fixtures/pdf/rapport_minimal_2026-12-18.pdf");
        let (client, downloads, asked) =
            file_portal("PDF", "https://data.example.invalid/rapport.pdf", pdf).await;
        let files = pdf_file_cache();
        let args = |from_page: Option<u32>| PdfArgs {
            portal: None,
            resource_id: RESOURCE.to_owned(),
            pages: None,
            from_page,
        };

        let first = read_pdf(&client, &profile(), &files, &downloads, &args(None))
            .await
            .expect("the first page");
        assert_eq!(first.data.from_page, 1);
        assert!(first.data.total_pages >= 1);
        assert!(first.data.returned >= 1);
        assert!(
            first
                .data
                .pages
                .iter()
                .any(|p| p.contains("Rapport annuel de test")),
            "{:?}",
            first.data.pages
        );
        assert_eq!(
            first.data.next_page, None,
            "a one-page report has no next page"
        );
        let after_first = asked.load(SeqCst);

        let again = read_pdf(&client, &profile(), &files, &downloads, &args(Some(1)))
            .await
            .expect("again");
        assert_eq!(again.data.pages, first.data.pages);
        assert_eq!(asked.load(SeqCst), after_first, "the held file was reused");

        let past = read_pdf(
            &client,
            &profile(),
            &files,
            &downloads,
            &args(Some(
                u32::try_from(first.data.total_pages).expect("small") + 1,
            )),
        )
        .await
        .expect_err("past the last page");
        assert_eq!(past.kind(), tn_mcp_common::ToolErrorKind::InvalidArguments);
    }

    // ---- resolve_format, through `search` -----------------------------------------------

    use crate::catalog::{SearchArgs, search};

    fn by_format(format: &str) -> SearchArgs {
        SearchArgs {
            format: Some(format.to_owned()),
            ..SearchArgs::default()
        }
    }

    /// A portal answering the facet probe (`rows=0`) with `facets` and a search with no
    /// results, remembering the request lines it saw.
    async fn facet_portal(facets: String) -> (Arc<CkanClient>, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&lines);
        let empty = serde_json::json!({
            "success": true, "result": { "count": 0, "results": [], "search_facets": {} },
        })
        .to_string();
        let base = answering_portal(move |line| {
            seen.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(line.to_owned());
            if line.contains("rows=0") {
                facets.clone()
            } else {
                empty.clone()
            }
        })
        .await;
        (
            Arc::new(loopback_client_with(
                &base,
                tn_ckan_client::Capabilities::default(),
            )),
            lines,
        )
    }

    fn requests(lines: &Mutex<Vec<String>>) -> Vec<String> {
        lines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// The caller's spelling is matched against the portal's, case-insensitively, and the
    /// filter sent is the portal's own spelling.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_format_is_sent_in_the_spelling_the_portal_stores() {
        let (client, lines) = facet_portal(FACETS.to_owned()).await;
        let found = search(&client, &profile(), &by_format("xlsx"))
            .await
            .expect("search");
        assert!(
            partial(&found).is_empty(),
            "one spelling needs no caveat: {:?}",
            found.caveats
        );
        let sent = requests(&lines);
        let search_line = sent.last().expect("a search was made");
        assert!(
            search_line.contains("res_format") && search_line.contains("XLSX"),
            "{search_line}"
        );
        assert!(
            !search_line.contains("xlsx"),
            "the caller's spelling was sent: {search_line}"
        );
    }

    /// Two spellings of one format are both searched, and the answer says so.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_format_the_portal_spells_two_ways_searches_both_and_says_so() {
        let (client, lines) = facet_portal(FACETS.to_owned()).await;
        let found = search(&client, &profile(), &by_format("Csv"))
            .await
            .expect("search");
        assert!(
            said(&found, "spells that format 2 different ways"),
            "{:?}",
            partial(&found)
        );
        let sent = requests(&lines);
        let search_line = sent.last().expect("a search was made");
        assert!(
            search_line.contains("CSV") && search_line.contains("csv"),
            "{search_line}"
        );
    }

    /// A format the portal does not hold is a not-found naming the ones it does, and no
    /// search is made on the guess.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_format_the_portal_does_not_hold_is_refused_naming_the_ones_it_does() {
        let (client, lines) = facet_portal(FACETS.to_owned()).await;
        let failure = search(&client, &profile(), &by_format("docx"))
            .await
            .expect_err("no such format");
        assert_eq!(failure.kind(), tn_mcp_common::ToolErrorKind::NotFound);
        let suggestion = failure.suggestion().unwrap_or_default().to_owned();
        for held in ["CSV", "PDF", "XLSX"] {
            assert!(suggestion.contains(held), "{suggestion}");
        }
        assert_eq!(requests(&lines).len(), 1, "only the facet probe was sent");
    }

    /// A portal that reports no facets: the caller's spelling is sent as written, and the
    /// answer says the check did not happen.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_portal_without_facets_gets_the_callers_spelling_and_a_caveat() {
        let none = serde_json::json!({
            "success": true, "result": { "count": 0, "results": [], "search_facets": {} },
        })
        .to_string();
        let (client, lines) = facet_portal(none).await;
        let found = search(&client, &profile(), &by_format("shp"))
            .await
            .expect("search");
        assert!(
            said(&found, "did not report which resource formats it holds"),
            "{:?}",
            partial(&found)
        );
        let sent = requests(&lines);
        assert!(sent.last().is_some_and(|l| l.contains("shp")), "{sent:?}");
    }

    /// A format that is not a name at all never reaches the portal.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_implausible_format_is_refused_without_a_request() {
        let (client, lines) = facet_portal(FACETS.to_owned()).await;
        let failure = search(&client, &profile(), &by_format("csv\" OR res_format:\"x"))
            .await
            .expect_err("not a format name");
        assert_eq!(
            failure.kind(),
            tn_mcp_common::ToolErrorKind::InvalidArguments
        );
        assert!(requests(&lines).is_empty());
    }
}

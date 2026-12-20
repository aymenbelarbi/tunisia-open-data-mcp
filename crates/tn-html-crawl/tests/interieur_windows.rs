//! #279: `get_interior_dataset` answers a long table in windows with a continuation marker,
//! and `get_administrative_divisions` leaves out a source whose page changed shape in the
//! same way as one that did not answer, naming the reason.
//!
//! The pages are the recorded fixtures, served from a local socket.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic
)]

use std::io::{Read as _, Write as _};

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{DatasetArgs, DivisionArgs, InterieurClient, InterieurMcpServer};

/// Serve `route(path)` for every request; `None` is a 404.
fn serve(route: impl Fn(&str) -> Option<String> + Send + 'static) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0_u8; 4096];
            let read = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(buf.get(..read).unwrap_or_default());
            let path = request
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_owned();
            let (status, body) = match route(&path) {
                Some(body) => ("200 OK", body),
                None => ("404 Not Found", String::new()),
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    });
    addr
}

fn server_over(route: impl Fn(&str) -> Option<String> + Send + 'static) -> InterieurMcpServer {
    let addr = serve(route);
    let http = tn_http::PortalClient::with_profile(
        tn_http::TlsProfile::PlaintextHttp,
        tn_http::HostAllowlist::from_hosts([addr.to_string()]),
        tn_http::PortalClientConfig {
            retry: tn_http::RetryPolicy::none(),
            refuse_plaintext: false,
            ..tn_http::PortalClientConfig::default()
        },
    )
    .expect("client");
    let client = InterieurClient::over(
        http,
        url::Url::parse(&format!("http://{addr}/")).expect("url"),
    );
    InterieurMcpServer::over(client)
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    )
    .expect("fixture")
}

/// The recorded detail page with `extra` rows added to its data table, so it has `extra + 1`
/// data rows (the recorded table has one below its header).
fn detail_with_rows(extra: usize) -> String {
    let page = fixture("interieur-detail-2026-08-15.html");
    let table = page.find("id=\"datatable\"").expect("the data table");
    let end = table + page[table..].find("</tbody>").expect("its body");
    let rows: String = (0..extra)
        .map(|n| {
            format!(
                "<tr><td>row {n}</td><td>1</td><td>2</td><td>3</td><td>4</td><td>5</td>\
                 <td>6</td></tr>\n"
            )
        })
        .collect();
    format!("{}{rows}{}", &page[..end], &page[end..])
}

fn value(detail: &impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(detail).expect("serialises")
}

fn args(slug: &str) -> DatasetArgs {
    DatasetArgs {
        slug: slug.to_owned(),
        ..DatasetArgs::default()
    }
}

#[tokio::test]
async fn a_long_table_is_returned_in_windows_that_follow_next_offset_to_the_end() {
    let server = server_over(|_| Some(detail_with_rows(2_499)));

    let first = server
        .get_interior_dataset(Parameters(DatasetArgs {
            limit: Some(1_000),
            ..args("a-long-one")
        }))
        .await
        .expect("a window of a long table");
    let json = value(&first.0);
    let table = &json["data"]["tables"][0];
    assert_eq!(table["rows"].as_array().unwrap().len(), 1_000);
    assert_eq!(table["rows_total"], 2_500);
    assert_eq!(json["data"]["next_offset"], 1_000);
    let caveats = json["caveats"].to_string();
    assert!(caveats.contains("truncated"), "{caveats}");
    assert!(caveats.contains("`offset` 1000"), "{caveats}");

    let last = server
        .get_interior_dataset(Parameters(DatasetArgs {
            limit: Some(1_000),
            offset: Some(2_000),
            ..args("a-long-one")
        }))
        .await
        .expect("the last window");
    let json = value(&last.0);
    assert_eq!(
        json["data"]["tables"][0]["rows"].as_array().unwrap().len(),
        500
    );
    assert!(json["data"].get("next_offset").is_none(), "{json}");
}

#[tokio::test]
async fn an_unwindowed_short_table_is_whole_and_has_no_continuation() {
    let server = server_over(|_| Some(detail_with_rows(5)));
    let whole = server
        .get_interior_dataset(Parameters(args("a-short-one")))
        .await
        .expect("a short table");
    let json = value(&whole.0);
    assert_eq!(
        json["data"]["tables"][0]["rows"].as_array().unwrap().len(),
        6
    );
    assert!(json["data"].get("next_offset").is_none());
    assert!(!json["caveats"].to_string().contains("truncated"));
}

#[tokio::test]
async fn an_offset_past_the_end_and_an_unknown_table_are_refused() {
    let server = server_over(|_| Some(detail_with_rows(5)));
    let past = server
        .get_interior_dataset(Parameters(DatasetArgs {
            offset: Some(50),
            ..args("a-short-one")
        }))
        .await;
    assert!(past.is_err(), "an offset past the end starts no window");
    let missing = server
        .get_interior_dataset(Parameters(DatasetArgs {
            table: Some(9),
            ..args("a-short-one")
        }))
        .await;
    let Err(failure) = missing else {
        panic!("there is no table 9");
    };
    assert!(
        failure.to_string().contains("no table with index 9"),
        "{failure}"
    );
}

/// The four division pages, with `imadas` served through `edit`.
fn divisions_over(edit: fn(String) -> String) -> InterieurMcpServer {
    server_over(move |path| {
        let page = |name: &str| fixture(name);
        if path.contains("delegations-par-gouvernorats-de-la-republique") {
            Some(page("interieur-delegations-listed-2026-08-17.html"))
        } else if path.contains("nombre-de-delegations-par-gouvernorat") {
            Some(page("interieur-delegations-counted-2026-08-17.html"))
        } else if path.contains("nombre-de-secteurs-par-gouvernorat") {
            Some(edit(page("interieur-imadas-counted-2026-08-17.html")))
        } else if path.contains("coordonnees-des-chefs-lieux") {
            Some(page("interieur-capitals-2026-08-17.html"))
        } else {
            None
        }
    })
}

async fn divisions(server: &InterieurMcpServer) -> serde_json::Value {
    let answer = server
        .get_administrative_divisions(Parameters(DivisionArgs {
            governorate: None,
            include_delegation_names: None,
        }))
        .await
        .expect("three sources still join");
    value(&answer.0)
}

#[tokio::test]
async fn a_source_whose_shape_changed_is_left_out_like_one_that_did_not_answer() {
    // The imada page keeps answering but loses the column the join reads.
    let changed = divisions_over(|page| page.replace("Nombre", "Quantité"));
    let json = divisions(&changed).await;
    let unavailable = json["data"]["sources_unavailable"].to_string();
    assert!(
        unavailable.contains("nombre-de-secteurs-par-gouvernorat")
            && unavailable.contains("shape changed"),
        "{unavailable}"
    );
    assert_eq!(json["data"]["sources"].as_array().unwrap().len(), 3);
    assert!(json["data"]["imadas_total"].is_null());
    assert_eq!(json["data"]["delegations_counted_total"], 274);

    // The same page not served at all gives the same shape of answer.
    let absent = server_over(|path| {
        if path.contains("nombre-de-secteurs-par-gouvernorat") {
            None
        } else if path.contains("delegations-par-gouvernorats-de-la-republique") {
            Some(fixture("interieur-delegations-listed-2026-08-17.html"))
        } else if path.contains("nombre-de-delegations-par-gouvernorat") {
            Some(fixture("interieur-delegations-counted-2026-08-17.html"))
        } else if path.contains("coordonnees-des-chefs-lieux") {
            Some(fixture("interieur-capitals-2026-08-17.html"))
        } else {
            None
        }
    });
    let json = divisions(&absent).await;
    assert_eq!(json["data"]["sources"].as_array().unwrap().len(), 3);
    assert!(
        json["data"]["sources_unavailable"]
            .to_string()
            .contains("nombre-de-secteurs-par-gouvernorat")
    );
}

#[tokio::test]
async fn delegation_names_that_miss_the_stated_count_are_named_in_a_caveat() {
    let server = server_over(|path| {
        if path.contains("delegations-par-gouvernorats-de-la-republique") {
            Some(
                fixture("interieur-delegations-listed-2026-08-17.html")
                    .replace("Soukra – Raouède", "Soukra / Raouède"),
            )
        } else if path.contains("nombre-de-delegations-par-gouvernorat") {
            Some(fixture("interieur-delegations-counted-2026-08-17.html"))
        } else if path.contains("nombre-de-secteurs-par-gouvernorat") {
            Some(fixture("interieur-imadas-counted-2026-08-17.html"))
        } else if path.contains("coordonnees-des-chefs-lieux") {
            Some(fixture("interieur-capitals-2026-08-17.html"))
        } else {
            None
        }
    });
    let json = divisions(&server).await;
    let caveats = json["caveats"].to_string();
    assert!(
        caveats.contains("do not number the count")
            && caveats.contains("Ariana (states 7, 6 names read)"),
        "{caveats}"
    );
}

#[tokio::test]
async fn a_name_count_mismatch_is_reported_only_for_the_governorate_asked_for() {
    let route = |path: &str| {
        if path.contains("delegations-par-gouvernorats-de-la-republique") {
            Some(
                fixture("interieur-delegations-listed-2026-08-17.html")
                    .replace("Soukra – Raouède", "Soukra / Raouède"),
            )
        } else if path.contains("nombre-de-delegations-par-gouvernorat") {
            Some(fixture("interieur-delegations-counted-2026-08-17.html"))
        } else if path.contains("nombre-de-secteurs-par-gouvernorat") {
            Some(fixture("interieur-imadas-counted-2026-08-17.html"))
        } else if path.contains("coordonnees-des-chefs-lieux") {
            Some(fixture("interieur-capitals-2026-08-17.html"))
        } else {
            None
        }
    };
    let server = server_over(route);
    let ask = |name: &'static str| {
        server.get_administrative_divisions(Parameters(DivisionArgs {
            governorate: Some(name.to_owned()),
            include_delegation_names: None,
        }))
    };
    let sfax = value(&ask("Sfax").await.expect("Sfax").0);
    assert!(
        !sfax["caveats"]
            .to_string()
            .contains("do not number the count"),
        "{}",
        sfax["caveats"]
    );
    let ariana = value(&ask("Ariana").await.expect("Ariana").0);
    assert!(
        ariana["caveats"]
            .to_string()
            .contains("Ariana (states 7, 6 names read)"),
        "{}",
        ariana["caveats"]
    );
}

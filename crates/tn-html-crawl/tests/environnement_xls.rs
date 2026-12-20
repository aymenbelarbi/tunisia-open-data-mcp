//! #294: a workbook the discovery lists is read in the format its link declares.
//!
//! The recorded page plus one link to a legacy `.xls` workbook, served from a local socket
//! together with a real (small) `.xls` file.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::{Read as _, Write as _};

use rmcp::handler::server::wrapper::Parameters;
use tn_html_crawl::{EnvironnementClient, EnvironnementMcpServer, ReadArgs};

fn serve(page: String, xls: Vec<u8>) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0_u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]).into_owned();
            let (kind, body) = if request.contains(".xls ") {
                ("application/vnd.ms-excel", xls.clone())
            } else {
                ("text/html; charset=utf-8", page.clone().into_bytes())
            };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    addr
}

#[tokio::test]
async fn a_listed_xls_workbook_is_read_as_xls() {
    let fixture = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/html/environnement_open_data.html"),
    )
    .expect("fixture");
    let page = fixture.replacen(
        "</ul>",
        "<li><a href=\"/files/inventaire_OLDXLS.xls\">legacy</a></li></ul>",
        1,
    );
    let xls = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/inventaire-legacy.xls"),
    )
    .expect("xls fixture");
    let addr = serve(page, xls);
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
    let client = EnvironnementClient::over(
        http,
        url::Url::parse(&format!("http://{addr}/open-data")).expect("url"),
    );
    let server = EnvironnementMcpServer::over(client);

    let listed = server
        .list_environment_inventories()
        .await
        .expect("listed")
        .0;
    assert!(
        listed
            .data
            .workbooks
            .iter()
            .any(|w| w.file_name == "inventaire_OLDXLS.xls"),
        "the .xls link is listed"
    );

    let read = server
        .read_environment_inventory(Parameters(ReadArgs {
            agency: "OLDXLS".to_owned(),
            limit: None,
            offset: None,
            sheet: None,
        }))
        .await;
    let answer = read.expect("a listed .xls workbook must be readable");
    let columns = &answer.0.data.columns;
    assert!(
        columns.iter().any(|c| c == "Donnee") && columns.iter().any(|c| c == "ANGED"),
        "the workbook's cells are read: {columns:?}"
    );
}

//! #211: a workbook link on the ministry's page that points off the allowlist is not
//! returned by `list_environment_inventories`.
//!
//! The page is the recorded fixture plus one extra link, served from a local socket.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::indexing_slicing)]

use std::io::{Read as _, Write as _};

use tn_html_crawl::{EnvironnementClient, EnvironnementMcpServer};

fn serve(page: String) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buf = [0_u8; 4096];
            let _ = stream.read(&mut buf);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                page.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(page.as_bytes());
        }
    });
    addr
}

#[tokio::test]
async fn an_off_host_workbook_link_is_dropped_and_counted() {
    let fixture = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/html/environnement_open_data.html"),
    )
    .expect("fixture");
    let page = fixture.replacen(
        "</ul>",
        "<li><a href=\"https://evil.example.invalid/dl/inventaire_EVIL.xlsx?token=abc\">x</a></li></ul>",
        1,
    );
    let addr = serve(page);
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
    let json = serde_json::to_string(&listed).expect("json");
    assert!(
        !json.contains("evil.example"),
        "off-host link returned: {json}"
    );
    assert_eq!(listed.data.count, 7, "{json}");
    assert!(
        listed
            .warnings
            .iter()
            .any(|w| w.contains("1 workbook link(s)") && w.contains("left out")),
        "the dropped link is not counted: {:?}",
        listed.warnings
    );

    let hits = server
        .search(rmcp::handler::server::wrapper::Parameters(
            tn_html_crawl::EnvironnementSearchArgs {
                query: String::new(),
            },
        ))
        .await
        .expect("searched")
        .0;
    let json = serde_json::to_string(&hits).expect("json");
    assert!(!json.contains("evil.example"), "search returned it: {json}");
    assert_eq!(hits.results.len(), 7, "{json}");
}

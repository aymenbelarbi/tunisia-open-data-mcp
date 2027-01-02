//! The relay from end to end: a program abroad that cannot reach a site, the relay that can,
//! and the site. All three are real sockets on `127.0.0.1`.
//!
//! The acceptance of #699 is here: a request without a token, by another method, or for a host
//! off the list is refused before the site is asked anything. What a run logs is in `log.rs`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{StandIn, TOKEN, post, refusal_in, relay_to, say};
use tn_http::relay::STATUS_HEADER;
use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, Relay, RelaySettings, RetryPolicy,
    TlsProfile,
};
use tn_observability::{Route, route};
use tn_relay::robots::Rules;
use tokio::net::TcpListener;
use url::Url;

/// A program abroad that knows the relay.
fn program(site: &str, relay: &str) -> PortalClient {
    let settings = RelaySettings::new(&format!("http://{relay}"), TOKEN).expect("settings");
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([site.to_owned()]),
        PortalClientConfig {
            request_timeout: Duration::from_secs(5),
            retry: RetryPolicy::none(),
            refuse_plaintext: false,
            relay: Some(Arc::new(
                Relay::for_sites(&settings, ["127.0.0.1"]).expect("relay"),
            )),
            ..PortalClientConfig::default()
        },
    )
    .expect("client")
}

/// What a program is brought is what the site sent, to the byte, and it knows by which way.
#[tokio::test]
async fn a_program_abroad_gets_the_file_of_a_site_that_is_closed_to_it() {
    let workbook: Vec<u8> = (0..300_000_u32).flat_map(u32::to_le_bytes).collect();
    let site = StandIn::answering(
        "200 OK\r\nContent-Type: application/vnd.ms-excel\r\nSet-Cookie: a=b",
        workbook.clone(),
    )
    .await;
    let relay = relay_to(site.as_a_site(Rules::default(), 32 << 20), 50).await;
    let abroad = program(&site.address, &relay);
    let url = Url::parse(&format!("http://{}/census/2024.xlsx?a=1", site.address)).unwrap();

    let (read, trip) = route::collect(abroad.get_bytes(&url)).await;
    assert!(read.expect("the file") == workbook, "every byte");
    assert_eq!(trip.route, Some(Route::Relay));

    let asked = site.requests();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].starts_with("GET /census/2024.xlsx?a=1 HTTP/1.1"),
        "{}",
        asked[0]
    );
    assert!(
        asked[0].contains("(via relay; +https://example.org/contact)"),
        "{}",
        asked[0]
    );
    assert!(
        !asked[0].to_ascii_lowercase().contains("authorization") && !asked[0].contains(TOKEN),
        "the token stays at the relay: {}",
        asked[0]
    );
}

/// A part of a file, and the edition that names it.
#[tokio::test]
async fn a_part_of_a_file_is_asked_for_as_a_part() {
    let site = StandIn::answering(
        "206 Partial Content\r\nContent-Range: bytes 4-7/40\r\nETag: \"e1\"",
        b"efgh".to_vec(),
    )
    .await;
    let relay = relay_to(site.as_a_site(Rules::default(), 1 << 20), 50).await;
    let url = Url::parse(&format!("http://{}/grid.tif", site.address)).unwrap();
    let part = program(&site.address, &relay)
        .get_part(&url, 4, 4)
        .await
        .expect("the part");
    assert_eq!(
        (part.bytes.as_slice(), part.file_bytes),
        (b"efgh".as_slice(), Some(40))
    );
    assert_eq!(part.edition.as_deref(), Some("\"e1\""));
    assert!(
        site.requests()[0]
            .to_ascii_lowercase()
            .contains("range: bytes=4-7"),
        "{}",
        site.requests()[0]
    );
}

/// A site that sends the whole file where a part was asked for is not read to its end.
#[tokio::test]
async fn a_whole_file_in_place_of_a_part_is_refused_without_carrying_it() {
    let site = StandIn::answering("200 OK", vec![7; 64 << 20]).await;
    let relay = relay_to(site.as_a_site(Rules::default(), 1 << 20), 50).await;
    let url = Url::parse(&format!("http://{}/grid.tif", site.address)).unwrap();
    let refused = program(&site.address, &relay).get_part(&url, 4, 4).await;
    assert!(
        matches!(&refused, Err(HttpError::PartNotServed { answered, .. }) if answered.contains("200")),
        "{refused:?}"
    );
}

/// The statistics portal's queries go by POST. They are the only thing that does.
#[tokio::test]
async fn the_four_queries_of_the_statistics_portal_are_carried_and_no_other_post() {
    let site = StandIn::answering("200 OK", b"<data/>".to_vec()).await;
    let relay = relay_to(site.as_a_site(Rules::default(), 1 << 20), 50).await;
    let abroad = program(&site.address, &relay);
    for path in tn_http::READ_ONLY_POST_PATHS {
        let url = Url::parse(&format!("http://{}{path}", site.address)).unwrap();
        let answer = abroad
            .post_bytes(&url, "application/xml", "<query/>".to_owned())
            .await
            .expect("the query");
        assert_eq!(answer, b"<data/>");
    }
    let asked = site.requests();
    assert_eq!(asked.len(), tn_http::READ_ONLY_POST_PATHS.len());
    assert!(
        asked[0].starts_with("POST ") && asked[0].ends_with("<query/>"),
        "{}",
        asked[0]
    );

    let elsewhere = format!(
        r#"{{"url":"http://{}/admin","query":{{"content_type":"application/xml","body":"<a/>"}}}}"#,
        site.address
    );
    let (head, _) = say(&relay, &post(&elsewhere, Some(TOKEN))).await;
    assert_eq!(refusal_in(&head), Some("not_allowed"), "{head}");
    assert_eq!(site.requests().len(), asked.len());
}

/// Each refusal, and that the site was asked nothing.
#[tokio::test]
async fn what_the_relay_does_not_carry_is_refused_before_the_site_is_asked() {
    let site = StandIn::answering("200 OK", b"data".to_vec()).await;
    let rules = Rules::read("Disallow: /closed/", &[]);
    let relay = relay_to(site.as_a_site(rules, 1 << 20), 50).await;
    let to = |path: &str| format!(r#"{{"url":"http://{}{path}"}}"#, site.address);

    for (what, request, refusal) in [
        ("no token", post(&to("/a"), None), "unauthorised"),
        (
            "another token",
            post(&to("/a"), Some("ffffffffffffffff0000000000000000")),
            "unauthorised",
        ),
        (
            "another method",
            format!(
                "GET /fetch HTTP/1.1\r\nHost: relay\r\nAuthorization: Bearer {TOKEN}\r\nConnection: close\r\n\r\n"
            ),
            "bad_request",
        ),
        (
            "another method for the site",
            post(
                &format!(r#"{{"url":"http://{}/a","method":"DELETE"}}"#, site.address),
                Some(TOKEN),
            ),
            "bad_request",
        ),
        (
            "a host off the list",
            post(r#"{"url":"https://example.org/"}"#, Some(TOKEN)),
            "not_allowed",
        ),
        (
            "another port of the site",
            post(r#"{"url":"http://127.0.0.1:9/"}"#, Some(TOKEN)),
            "not_allowed",
        ),
        (
            "a page its robots rules close",
            post(&to("/closed/a"), Some(TOKEN)),
            "not_allowed",
        ),
        ("no request", post("", Some(TOKEN)), "bad_request"),
        (
            "a request over the limit",
            post(&"a".repeat(300 * 1024), Some(TOKEN)),
            "bad_request",
        ),
        (
            "two ways of asking at once",
            post(
                &format!(
                    r#"{{"url":"http://{}/a","part":{{"first":0,"last":1}},"feed":true}}"#,
                    site.address
                ),
                Some(TOKEN),
            ),
            "not_allowed",
        ),
        (
            "a part that ends before it begins",
            post(
                &format!(
                    r#"{{"url":"http://{}/a","part":{{"first":5,"last":1}}}}"#,
                    site.address
                ),
                Some(TOKEN),
            ),
            "bad_request",
        ),
    ] {
        let (head, body) = say(&relay, &request).await;
        assert_eq!(refusal_in(&head), Some(refusal), "{what}: {head}");
        assert_eq!(body, format!(r#"{{"error":"{refusal}"}}"#), "{what}");
        assert!(site.requests().is_empty(), "{what}: the site was asked");
    }
    let (head, _) = say(&relay, &post(&to("/open"), Some(TOKEN))).await;
    assert!(head.contains(&format!("{STATUS_HEADER}: 200")), "{head}");
}

/// The address that a monitor asks needs no token and asks no site.
#[tokio::test]
async fn the_health_address_asks_no_site() {
    let site = StandIn::answering("200 OK", b"data".to_vec()).await;
    let relay = relay_to(site.as_a_site(Rules::default(), 1 << 20), 50).await;
    let (head, body) = say(
        &relay,
        "GET /healthz HTTP/1.1\r\nHost: relay\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(head.starts_with("http/1.1 200"), "{head}");
    assert_eq!(body, r#"{"status":"ok"}"#);
    let (head, _) = say(
        &relay,
        "GET /fetch/../etc HTTP/1.1\r\nHost: relay\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(head.starts_with("http/1.1 404"), "{head}");
    assert!(site.requests().is_empty());
}

/// One token that asks without pause is slowed down; what it asked for is not lost to others.
#[tokio::test]
async fn a_token_over_its_rate_is_told_when_to_come_back() {
    let site = StandIn::answering("200 OK", b"data".to_vec()).await;
    let relay = relay_to(site.as_a_site(Rules::default(), 1 << 20), 1).await;
    let asked = post(r#"{"url":"https://example.org/"}"#, Some(TOKEN));
    let mut refusals = Vec::new();
    for _ in 0..17 {
        let (head, _) = say(&relay, &asked).await;
        refusals.push((
            refusal_in(&head).map(str::to_owned),
            head.contains("retry-after: "),
        ));
    }
    let limited = (Some("too_many_requests".to_owned()), true);
    assert_eq!(refusals[0], (Some("not_allowed".to_owned()), false));
    assert!(refusals.contains(&limited), "{refusals:?}");
}

/// A site that answers nobody, a file over the limit, and a page that is not there.
#[tokio::test]
async fn what_went_wrong_at_the_site_is_told_apart() {
    let missing = StandIn::answering("404 Not Found", b"no such page".to_vec()).await;
    let relay = relay_to(missing.as_a_site(Rules::default(), 1 << 20), 50).await;
    let url = Url::parse(&format!("http://{}/a", missing.address)).unwrap();
    let answer = program(&missing.address, &relay).get_bytes(&url).await;
    assert!(
        matches!(
            answer,
            Err(HttpError::UpstreamClientError { status: 404, .. })
        ),
        "{answer:?}"
    );

    let large = StandIn::answering("200 OK", vec![0; 4096]).await;
    let relay = relay_to(large.as_a_site(Rules::default(), 1024), 50).await;
    let url = Url::parse(&format!("http://{}/a", large.address)).unwrap();
    let answer = program(&large.address, &relay).get_bytes(&url).await;
    assert!(
        matches!(answer, Err(HttpError::ResponseTooLarge { .. })),
        "{answer:?}"
    );

    let silent = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap().to_string()
    };
    let silent = StandIn {
        address: silent,
        asked: Arc::default(),
    };
    let relay = relay_to(silent.as_a_site(Rules::default(), 1024), 50).await;
    let url = Url::parse(&format!("http://{}/a", silent.address)).unwrap();
    let answer = program(&silent.address, &relay).get_bytes(&url).await;
    assert!(
        matches!(answer, Err(HttpError::UnansweredOnBothWays { .. })),
        "{answer:?}"
    );
}

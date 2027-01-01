//! The three publishers of files, reached with the client the program will use (#564).
//!
//! Offline, `tuntrust_chain.rs` proves the finance ministry's recorded chain verifies. This
//! asks the sites themselves, so it also notices a certificate that was renewed by another
//! authority. The finance certificate runs out on 2027-01-12.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use tn_http::{HostAllowlist, HttpError, PortalClient, RateProfile, TlsProfile};
use url::Url;

/// One page each: the address, and words the page must hold.
const PAGES: &[(&str, &str, &str)] = &[
    (
        "www.finances.gov.tn",
        "/fr/les-indicateurs/ressources",
        "Recettes_fiscales",
    ),
    (
        "www.energiemines.gov.tn",
        "/fr/tc/publications/",
        "Conjoncture",
    ),
    (
        "www.onagri.nat.tn",
        "/Marche-de-gros-bir-el-kasaa/fr/62?limit=100&page=1",
        "Mercuriale",
    ),
    (
        "www.bct.gov.tn",
        "/bct/siteprod/tableau_statistique_q.jsp?params=PL203130",
        "Cours quotidiens",
    ),
    (
        "www.marchespublics.gov.tn",
        "/fr/appels-doffres",
        "Appels d",
    ),
    (
        "www.ins.tn",
        "/sites/default/files-ftp3/files/commerce_exterieur/data/annee.csv",
        "2026",
    ),
    (
        "ec.europa.eu",
        "/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?freq=M&reporter=ES&partner=TN&product=1509&flow=1&indicators=VALUE_IN_EUROS&time=2026-01",
        "Tunisia",
    ),
    (
        "comtradeapi.un.org",
        "/files/v1/app/reference/Reporters.json",
        "Spain",
    ),
];

#[tokio::test]
#[ignore = "opens TLS connections to eight public sites; run deliberately"]
async fn each_publisher_answers_over_verified_https() {
    assert_eq!(
        PAGES.iter().map(|(host, _, _)| *host).collect::<Vec<_>>(),
        tn_http::publisher_hosts(),
        "a publisher was added without a page to try"
    );
    for (host, path, words) in PAGES {
        let client = PortalClient::for_host(
            host,
            HostAllowlist::publishers(),
            RateProfile::config_for_host(host),
        )
        .expect("client builds");
        let url = Url::parse(&format!("https://{host}{path}")).unwrap();
        match client.get_bytes(&url).await {
            Ok(body) => assert!(
                String::from_utf8_lossy(&body).contains(words),
                "{host}: the page does not hold `{words}`"
            ),
            Err(e @ HttpError::CertificateRejected { .. }) => panic!("{host}: {e}"),
            Err(e) => println!("skip: {host} did not answer, which says nothing of trust: {e}"),
        }
    }
}

/// A control: with the ordinary trust store the finance ministry is refused. If this fails,
/// the site changed authority and the special route can go.
#[tokio::test]
#[ignore = "opens a TLS connection to a government site; run deliberately"]
async fn the_finance_ministry_is_refused_by_the_ordinary_trust_store() {
    let host = "www.finances.gov.tn";
    let client = PortalClient::with_profile(
        TlsProfile::Standard,
        HostAllowlist::publishers(),
        RateProfile::config_for_host(host),
    )
    .expect("client builds");
    let url = Url::parse("https://www.finances.gov.tn/fr/les-indicateurs/ressources").unwrap();
    match client.get_bytes(&url).await {
        Err(HttpError::CertificateRejected { .. }) => {}
        Err(e) => println!("skip: {host} did not answer, which says nothing of trust: {e}"),
        Ok(_) => panic!("the ordinary trust store accepted {host}: its special route can go"),
    }
}

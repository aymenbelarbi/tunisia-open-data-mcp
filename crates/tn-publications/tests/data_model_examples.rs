//! `docs/04-ops-reference/DATA-MODEL-REFERENCE.md` shows one real answer of each publisher. They
//! are those of the recorded files (#567), and no publisher needs a field of its own: every table
//! is a `TableRow`, every line of trade a `TradeLine`, every notice a `Notice`, every page a text.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use std::sync::Arc;

use publisher_sites::{Site, recorded_of};
use rmcp::handler::server::wrapper::{Json, Parameters};
use serde_json::{Value, json};
use tn_cache::ManualClock;
use tn_publications::{
    Flow, NoticesArgs, PublicationsMcpServer, Publisher, ReadTableArgs, ReadTextArgs, TradeArgs,
};

const EUROSTAT: &str = "/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?freq=M\
&reporter=ES&partner=TN&product=150920&flow=1&indicators=VALUE_IN_EUROS\
&indicators=QUANTITY_IN_100KG&sinceTimePeriod=2026-01&untilTimePeriod=2026-01";

/// The row of a table whose label holds `label`.
async fn row(
    server: &PublicationsMcpServer,
    publication: &str,
    issue: Option<&str>,
    label: &str,
) -> Value {
    let asked = ReadTableArgs {
        publication: publication.to_owned(),
        issue: issue.map(str::to_owned),
        table: None,
        first_year: None,
        find: None,
        limit: Some(100),
        offset: None,
    };
    let Json(answer) = server
        .read_publication_table(Parameters(asked))
        .await
        .unwrap_or_else(|e| panic!("{publication}: {e:?}"));
    let row = answer.data.rows.iter().find(|r| r.label.contains(label));
    json!({"publication": publication, "row": row.unwrap_or_else(|| panic!("{publication}: {label}"))})
}

async fn trade(server: &PublicationsMcpServer, publication: &str) -> Value {
    let asked = TradeArgs {
        publication: publication.to_owned(),
        product: "150920".to_owned(),
        flow: Flow::FromTunisia,
        year: 2026,
        month: Some(1),
        partner: Some("Spain".to_owned()),
        limit: None,
        offset: None,
    };
    let Json(answer) = server.get_foreign_trade(Parameters(asked)).await.unwrap();
    let data = answer.data;
    json!({"publication": publication, "line": data.lines[0], "quantity_unit": data.quantity_unit,
        "value_unit": data.value_unit})
}

async fn award(server: &PublicationsMcpServer) -> Value {
    let publication = "marchespublics/awards";
    let asked = NoticesArgs {
        publication: publication.to_owned(),
        award: Some("Award-209019".to_owned()),
        query: None,
        published_from: None,
        published_to: None,
        limit: None,
        offset: None,
    };
    let Json(answer) = server
        .search_public_procurement(Parameters(asked))
        .await
        .unwrap();
    json!({"publication": publication, "award": answer.data.award})
}

/// The first line of a text.
async fn text(server: &PublicationsMcpServer) -> Value {
    let publication = "watchwater/monthly-alerts";
    let asked = ReadTextArgs {
        publication: publication.to_owned(),
        issue: Some("2026-11".to_owned()),
        find: None,
        from_page: None,
        pages: None,
    };
    let Json(answer) = server
        .read_publication_text(Parameters(asked))
        .await
        .unwrap();
    let page = &answer.data.pages[0];
    json!({"publication": publication, "page": page.number, "text": page.text.lines().next()})
}

#[tokio::test]
async fn the_examples_of_the_data_model_are_the_files_own() {
    let site = Site::start();
    let data = "/sites/default/files-ftp3/files/commerce_exterieur/data/";
    for (path, publisher, name) in [
        (
            "/bct/siteprod/stat_mens_csv.jsp?pilote=PL203130&cat=%270%27,%27V203130001%27\
,%27V203130002%27,%27V203130003%27,%27V203130004%27&db=20261214&df=20261228&la="
                .to_owned(),
            "bct",
            "daily-rates-2026-12-23.html",
        ),
        (
            format!("{data}commerce_2026.csv"),
            "ins",
            "commerce_2026-sample.csv",
        ),
        (format!("{data}pays.csv"), "ins", "pays.csv"),
        (format!("{data}nsh.csv"), "ins", "nsh-sample.csv"),
        (EUROSTAT.to_owned(), "eurostat", "es-150920-2026-01.json"),
        (
            "/fr/resultats/Award-209019".to_owned(),
            "marchespublics",
            "award-209019.html",
        ),
        (
            "/fr/blog/publications/?page=1".to_owned(),
            "watchwater",
            "list-2027-01-01-page-1.html",
        ),
        (
            "/fr/blog/2026/12/8/193-carte-de-la-soif-novembre-2026/".to_owned(),
            "watchwater",
            "post-2026-11.html",
        ),
    ] {
        site.put(&path, recorded_of(publisher, name));
    }
    // Noon of 31 December 2026: the bank is asked for the days before a day that is over.
    let clock = Arc::new(ManualClock::new(1_798_718_400));
    let clients = Publisher::ALL.map(|publisher| site.client(publisher));
    let server = PublicationsMcpServer::over_with_clock(clients, clock);
    let made = [
        row(
            &server,
            "finances/public-finance-indicators",
            None,
            "Déficit",
        )
        .await,
        row(
            &server,
            "energiemines/monthly-report",
            None,
            "redevance / Balance",
        )
        .await,
        row(&server, "onagri/wholesale-prices", Some("2026-07"), "خوخ").await,
        row(&server, "bct/daily-rates", Some("2026-12-28"), "Euro").await,
        trade(&server, "ins/trade").await,
        trade(&server, "eurostat/trade").await,
        award(&server).await,
        text(&server).await,
    ];
    let page = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/04-ops-reference/DATA-MODEL-REFERENCE.md"),
    )
    .unwrap();
    for example in &made {
        let publication = example["publication"].as_str().unwrap();
        let shown = page
            .split("```json\n")
            .skip(1)
            .filter_map(|block| serde_json::from_str::<Value>(block.split("```").next()?).ok())
            .find(|block| block["publication"] == publication);
        let wanted = serde_json::to_string(example).unwrap();
        assert_eq!(
            shown.as_ref(),
            Some(example),
            "the page should show {wanted}"
        );
    }
}

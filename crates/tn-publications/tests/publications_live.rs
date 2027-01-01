//! The publications, read from the ministries' live sites (#573, #581).
//!
//! The offline tests read recorded files, so they cannot see that the ministry renamed a file,
//! moved a header or published a wrong total. This does, every Monday from
//! `.github/workflows/portal-drift.yml`, and by hand:
//!
//! ```sh
//! cargo test -p tn-publications --features live-tests --test publications_live -- --ignored --nocapture
//! ```
//!
//! It asks for three pages and six files, each page once per series that stands on it, then for
//! the list and the newest monthly bulletin: fourteen requests, one a second. From the energy
//! ministry it reads its page and five documents, the tables of the newest report and the newest
//! yearly balance. The Central Bank, the procurement site and the statistics institute are asked for
//! a table or a list each, and the partner countries' records for a month. A site that does not
//! answer is a skip: those three answer in Tunisia only. A finding that needs someone to act fails the test, and `docs/06-runbooks/smoke-tests.md` says
//! what to do.

#![cfg(feature = "live-tests")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::indexing_slicing
)]

mod publication_watch;

use publication_watch::{Signal, look, look_month};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::ToolErrorKind;
use tn_publications::{
    Flow, ListIssuesArgs, NoticesArgs, PublicationsMcpServer, ReadTableArgs, ReadTextArgs,
    TradeArgs,
};

const PUBLICATIONS: [&str; 6] = [
    "finances/public-finance-indicators",
    "finances/tax-revenue",
    "finances/non-tax-revenue",
    "finances/borrowing",
    "finances/expenditure",
    "finances/debt-service",
];

/// The tables of a publication, by the name a caller passes.
async fn tables_of(server: &PublicationsMcpServer, publication: &str) -> Vec<String> {
    let list = server.list_publications().await.expect("a list").0.data;
    let found = list.publications.into_iter();
    found
        .filter(|p| p.publication == publication)
        .flat_map(|p| p.tables)
        .map(|table| table.table)
        .collect()
}

/// The year now, from the machine's clock.
fn this_year() -> u16 {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock after 1970")
        .as_secs()
        / 86_400;
    // Good to a day or two around New Year, and the finding it feeds is information only.
    u16::try_from(1970 + days * 100 / 36_525).expect("a year")
}

#[tokio::test]
#[ignore = "asks the finance ministry's live site for four pages, six workbooks and a bulletin"]
async fn the_ministry_still_publishes_what_the_reader_knows() {
    let server = PublicationsMcpServer::new().expect("server");
    let mut act = Vec::new();
    for publication in PUBLICATIONS {
        let answer = server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: publication.to_owned(),
                issue: None,
                table: None,
                first_year: None,
                find: None,
                limit: None,
                offset: None,
            }))
            .await
            .map(|Json(envelope)| envelope);
        if let Ok(envelope) = &answer {
            println!(
                "{publication}: {}, {} rows, newest column {}",
                envelope.data.file_name,
                envelope.data.total_rows,
                envelope.data.columns.last().expect("a column").label
            );
        }
        for signal in look(publication, &answer, this_year()) {
            match &signal {
                Signal::NoAnswer(what) => println!("skip: {publication}: {what}"),
                Signal::Late(what) => println!("information: {what}"),
                other => {
                    assert!(other.needs_action());
                    act.push(format!("{publication}: {other:?}"));
                }
            }
        }
    }
    let list = server.list_publications().await.expect("the list").0.data;
    let monthly = list
        .publications
        .iter()
        .find(|p| p.publication == "finances/monthly-budget")
        .expect("listed");
    for named in &monthly.tables {
        let answer = server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: monthly.publication.clone(),
                issue: None,
                table: Some(named.table.clone()),
                first_year: None,
                find: None,
                limit: None,
                offset: None,
            }))
            .await
            .map(|Json(envelope)| envelope);
        if let Ok(envelope) = &answer {
            println!(
                "{}: the bulletin to {}, {}, {} rows",
                named.table,
                envelope.data.issue.as_ref().expect("an issue").period_end,
                envelope.data.sheet,
                envelope.data.total_rows
            );
        }
        for signal in look_month(&answer) {
            match &signal {
                Signal::NoAnswer(what) => println!("skip: {}: {what}", named.table),
                other => act.push(format!("{}: {other:?}", named.table)),
            }
        }
    }
    assert!(
        act.is_empty(),
        "the ministry changed something:\n{}",
        act.join("\n")
    );
}

/// The newest report, two older ones, and the newest and the oldest balance: that the page still
/// lists them, that their addresses open, and that their text is still the ministry's. Then the
/// tables of the newest report and the newest balance.
#[tokio::test]
#[ignore = "asks the energy ministry's live site for a page and seven files of up to 5 MB"]
async fn the_energy_ministry_still_publishes_its_reports() {
    let server = PublicationsMcpServer::new().expect("server");
    let mut act = Vec::new();
    for (publication, issue, word) in [
        ("energiemines/monthly-report", None, "ktep"),
        ("energiemines/monthly-report", Some("2022-06"), "ktep"),
        ("energiemines/monthly-report", Some("2017-09"), "ktep"),
        ("energiemines/annual-balance", None, "ktep"),
        ("energiemines/annual-balance", Some("2010"), "ktep"),
    ] {
        let answer = server
            .read_publication_text(Parameters(ReadTextArgs {
                publication: publication.to_owned(),
                issue: issue.map(str::to_owned),
                find: Some(word.to_owned()),
                from_page: None,
                pages: Some(1),
            }))
            .await;
        match answer {
            Ok(Json(envelope)) => {
                let data = envelope.data;
                let found = data.found_on.unwrap_or_default();
                println!(
                    "{publication}: {} to {}, {} pages, {word} on {} of them",
                    data.issue.issue,
                    data.issue.period_end,
                    data.total_pages,
                    found.len()
                );
                if found.is_empty() {
                    act.push(format!("{}: no page says {word}", data.issue.file));
                }
            }
            Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
                println!("skip: {publication} {issue:?}: the site did not answer");
            }
            Err(failure) => act.push(format!("{publication} {issue:?}: {failure:?}")),
        }
    }
    let mut tables = Vec::new();
    for publication in ["energiemines/monthly-report", "energiemines/annual-balance"] {
        let named = tables_of(&server, publication).await;
        tables.extend(named.into_iter().map(|table| (publication, table)));
    }
    assert_eq!(tables.len(), 11);
    for (publication, table) in tables {
        let answer = server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: publication.to_owned(),
                issue: None,
                table: Some(table.clone()),
                first_year: None,
                find: None,
                limit: None,
                offset: None,
            }))
            .await;
        match answer {
            Ok(Json(envelope)) => {
                let data = envelope.data;
                let issue = data.issue.map(|issue| issue.issue).unwrap_or_default();
                println!(
                    "{publication} {issue}, {table}: {}, {} rows",
                    data.sheet, data.total_rows
                );
                for row in &data.left_out.rows {
                    act.push(format!("{table}: `{}`: {}", row.label, row.why));
                }
                // The ministry's own misprint, not a change of its layout.
                for value in &data.left_out.values {
                    println!("  note: {} {}: {}", value.label, value.printed, value.why);
                }
            }
            Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
                println!("skip: {table}: the site did not answer");
            }
            Err(failure) => act.push(format!("{table}: {failure:?}")),
        }
    }
    assert!(
        act.is_empty(),
        "the energy ministry changed something:\n{}",
        act.join("\n")
    );
}

/// The newest month, one that is linked from a page of its own, and the oldest that is read: that
/// the list still names them, that their files open, and that the files still have their layout.
#[tokio::test]
#[ignore = "asks the agriculture observatory's live site for six pages of up to 184 kB"]
async fn the_observatory_still_publishes_its_prices() {
    let server = PublicationsMcpServer::new().expect("server");
    let mut act = Vec::new();
    for issue in [None, Some("2025-07"), Some("2021-07")] {
        let answer = server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: "onagri/wholesale-prices".to_owned(),
                issue: issue.map(str::to_owned),
                table: None,
                first_year: None,
                find: None,
                limit: None,
                offset: None,
            }))
            .await;
        match answer {
            Ok(Json(envelope)) => {
                let data = envelope.data;
                let of = data.issue.map(|issue| issue.issue).unwrap_or_default();
                println!("prices of {of}: {} rows", data.total_rows);
                for row in &data.left_out.rows {
                    act.push(format!("{of}: `{}`: {}", row.label, row.why));
                }
                if data.total_rows < 30 {
                    act.push(format!("{of}: {} rows only", data.total_rows));
                }
            }
            Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
                println!("skip: prices {issue:?}: the site did not answer");
            }
            Err(failure) => act.push(format!("prices {issue:?}: {failure:?}")),
        }
    }
    assert!(
        act.is_empty(),
        "the observatory changed something:\n{}",
        act.join("\n")
    );
}

/// The search still finds a report by its day, whatever the year, and names the nearest days when
/// there is none.
#[tokio::test]
#[ignore = "asks the agriculture observatory's live site for four lists and up to ten reports of up to 450 kB"]
async fn the_observatory_still_publishes_its_rain() {
    let server = PublicationsMcpServer::new().expect("server");
    let read = async |issue: Option<&str>| {
        server
            .read_publication_text(Parameters(ReadTextArgs {
                publication: "onagri/daily-rainfall".to_owned(),
                issue: issue.map(str::to_owned),
                find: None,
                from_page: None,
                pages: None,
            }))
            .await
            .map(|Json(envelope)| envelope.data)
    };
    let mut act = Vec::new();
    for issue in [
        Some("2014-11-03"),
        Some("2020-02-29"),
        Some("2026-12-25"),
        None,
    ] {
        match read(issue).await {
            Ok(report) => {
                let of = &report.issue.issue;
                println!("rain of {of}: {} pages", report.total_pages);
                let page = &report.pages[0].text;
                if issue.is_some() && !(page.contains("جندوبة") && page.contains("الساعة"))
                {
                    act.push(format!("{of}: no line of Jendouba"));
                }
            }
            Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
                println!("skip: rain {issue:?}: the site did not answer");
            }
            // The newest report is often a list whose stations cannot be read.
            Err(failure)
                if issue.is_none() && failure.kind() == ToolErrorKind::UnsupportedResource =>
            {
                println!("rain, the newest: {}", failure.message());
            }
            Err(failure) => act.push(format!("rain {issue:?}: {failure:?}")),
        }
    }
    // The newest report that has the table, which may be some days old.
    let table = server
        .read_publication_table(Parameters(ReadTableArgs {
            publication: "onagri/daily-rainfall".to_owned(),
            issue: None,
            table: Some("stations".to_owned()),
            first_year: None,
            find: None,
            limit: Some(200),
            offset: None,
        }))
        .await
        .map(|Json(envelope)| envelope.data);
    match table {
        Ok(table) => {
            let of = table.issue.map(|issue| issue.issue).unwrap_or_default();
            let (values, rows) = (table.left_out.values.len(), table.left_out.rows.len());
            println!(
                "rain, the newest table: {of}, {} rows; left out: {values} figures, {rows} rows",
                table.total_rows
            );
            for row in &table.left_out.rows {
                act.push(format!("{of}: {}: {}", row.label, row.why));
            }
        }
        Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
            println!("skip: the rainfall table: the site did not answer");
        }
        // Six lists in a row happen: six of the 65 days before 28 December 2026 were such.
        Err(failure) if failure.message().contains("last 24 hours") => {
            println!("rain, the newest table: {}", failure.message());
        }
        Err(failure) => act.push(format!("the rainfall table: {failure:?}")),
    }
    match read(Some("2026-12-26")).await {
        Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {}
        Err(failure) if failure.kind() == ToolErrorKind::NotFound => {
            let near = failure.suggestion().unwrap_or_default();
            println!("26 December 2026: {near}");
            if !near.contains("2026-12-25") {
                act.push(format!("26 December 2026: {near}"));
            }
        }
        other => act.push(format!("26 December 2026: {other:?}")),
    }
    assert!(
        act.is_empty(),
        "the observatory changed something:\n{}",
        act.join("\n")
    );
}

/// The Central Bank, the procurement site and the statistics institute, which answer in Tunisia
/// only, and the two records of partner countries. A skip from abroad is no finding.
#[tokio::test]
#[ignore = "asks six live sites for one table, one list, some pages and one record each"]
async fn the_sources_of_2027_still_answer_as_they_did() {
    let server = PublicationsMcpServer::new().expect("server");
    let mut act = Vec::new();
    for publication in ["bct/yearly-rates", "bct/external-debt"] {
        let answer = server
            .read_publication_table(Parameters(ReadTableArgs {
                publication: publication.to_owned(),
                issue: None,
                table: None,
                first_year: Some(2026),
                find: None,
                limit: None,
                offset: None,
            }))
            .await;
        judge(publication, answer, &mut act, |data| data.total_rows > 0);
    }
    for publication in ["marchespublics/tenders", "marchespublics/awards"] {
        let answer = server
            .search_public_procurement(Parameters(NoticesArgs {
                publication: publication.to_owned(),
                query: None,
                published_from: None,
                published_to: None,
                award: None,
                limit: Some(5),
                offset: None,
            }))
            .await;
        judge(publication, answer, &mut act, |data| {
            data.notices.len() == 5
        });
    }
    for publication in ["ins/census-2024", "ins/household-survey-2021"] {
        let answer = server
            .list_publication_issues(Parameters(ListIssuesArgs {
                publication: publication.to_owned(),
                year: None,
                limit: None,
                offset: None,
            }))
            .await;
        judge(publication, answer, &mut act, |data| {
            !data.issues.is_empty()
        });
    }
    for (issue, word) in [
        (None, "alertes"),
        (Some("2024-07"), "alertes"),
        (Some("2025"), "3 064"),
    ] {
        let answer = server
            .read_publication_text(Parameters(ReadTextArgs {
                publication: "watchwater/monthly-alerts".to_owned(),
                issue: issue.map(str::to_owned),
                find: None,
                from_page: None,
                pages: None,
            }))
            .await;
        judge("watchwater/monthly-alerts", answer, &mut act, |data| {
            data.pages.iter().any(|page| page.text.contains(word))
        });
    }
    // Spain bought Tunisian olive oil in every month of 2024.
    for (publication, partner) in [
        ("ins/trade", "Spain"),
        ("eurostat/trade", "Spain"),
        ("comtrade/trade", "Spain"),
    ] {
        let answer = server
            .get_foreign_trade(Parameters(TradeArgs {
                publication: publication.to_owned(),
                product: "1509".to_owned(),
                partner: Some(partner.to_owned()),
                flow: Flow::FromTunisia,
                year: 2024,
                month: Some(3),
                limit: Some(5),
                offset: None,
            }))
            .await;
        judge(publication, answer, &mut act, |data| !data.lines.is_empty());
    }
    assert!(act.is_empty(), "a source changed:\n{}", act.join("\n"));
}

/// Whether an answer holds what it held; a site that does not answer is passed over.
fn judge<T>(
    publication: &str,
    answer: Result<Json<tn_mcp_common::ResultEnvelope<T>>, tn_mcp_common::ToolFailure>,
    act: &mut Vec<String>,
    holds: impl Fn(&T) -> bool,
) {
    match answer {
        Ok(Json(envelope)) if holds(&envelope.data) => println!("{publication}: answered"),
        Ok(_) => act.push(format!("{publication}: an answer without its lines")),
        Err(failure) if failure.kind() == ToolErrorKind::PortalUnavailable => {
            println!("skip: {publication}: the site did not answer");
        }
        Err(failure) => act.push(format!("{publication}: {failure:?}")),
    }
}

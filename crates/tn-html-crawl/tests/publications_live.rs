//! The budget and debt publications, read from the ministry's live site (#573).
//!
//! The offline tests read recorded files, so they cannot see that the ministry renamed a file,
//! moved a header or published a wrong total. This does, every Monday from
//! `.github/workflows/portal-drift.yml`, and by hand:
//!
//! ```sh
//! cargo test -p tn-html-crawl --features live-tests --test publications_live -- --ignored --nocapture
//! ```
//!
//! It asks for three pages and six files, each page once per series that stands on it, then for
//! the list and the newest monthly bulletin: fourteen requests, one a second. A site that does not answer is a skip. A finding that needs someone
//! to act fails the test, and `docs/06-runbooks/smoke-tests.md` says what to do.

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
use tn_html_crawl::publications::{PublicationsMcpServer, ReadTableArgs};

const PUBLICATIONS: [&str; 6] = [
    "finances/public-finance-indicators",
    "finances/tax-revenue",
    "finances/non-tax-revenue",
    "finances/borrowing",
    "finances/expenditure",
    "finances/debt-service",
];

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

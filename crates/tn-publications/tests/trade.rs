//! Tunisia's foreign trade, line by line: the statistics institute's own file (#595) and what
//! partner countries recorded (#612). The institute's files are samples recorded in Tunis on
//! 2027-01-01, Eurostat's are whole answers of that day, and UN Comtrade's were made for these tests
//! in the shape of its answers: its terms do not allow its data to be passed on.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing
)]

mod publisher_sites;

use publisher_sites::{Site, ceiling, recorded_of, said};
use rmcp::handler::server::wrapper::{Json, Parameters};
use tn_mcp_common::{ResultEnvelope, ToolErrorKind, ToolFailure};
use tn_publications::{Flow, PublicationsMcpServer, TradeArgs, TradeLines};

const INS: &str = "ins/trade";
const EUROSTAT: &str = "eurostat/trade";
const COMTRADE: &str = "comtrade/trade";
const DATA: &str = "/sites/default/files-ftp3/files/commerce_exterieur/data/";

fn of(publication: &str, product: &str, flow: Flow, year: u16) -> TradeArgs {
    TradeArgs {
        publication: publication.to_owned(),
        product: product.to_owned(),
        partner: None,
        flow,
        year,
        month: None,
        limit: None,
        offset: None,
    }
}

async fn ask(
    server: &PublicationsMcpServer,
    args: TradeArgs,
) -> Result<ResultEnvelope<TradeLines>, ToolFailure> {
    let answer = server.get_foreign_trade(Parameters(args)).await;
    answer.map(|Json(envelope)| envelope)
}

/// A copy of the three sites.
fn trade() -> (Site, PublicationsMcpServer) {
    let site = Site::start();
    for (path, publisher, name) in [
        (
            format!("{DATA}commerce_2026.csv"),
            "ins",
            "commerce_2026-sample.csv",
        ),
        (format!("{DATA}pays.csv"), "ins", "pays.csv"),
        (format!("{DATA}nsh.csv"), "ins", "nsh-sample.csv"),
        (
            eurostat("ES", "150920", "2026-01", "2026-01"),
            "eurostat",
            "es-150920-2026-01.json",
        ),
        (
            eurostat("ES", "999998", "2026-01", "2026-01"),
            "eurostat",
            "es-999998-2026-01.json",
        ),
        (
            eurostat("EU27_2020", "150920", "2026-01", "2026-12"),
            "eurostat",
            "eu27-150920-2026.json",
        ),
        (
            comtrade("A", "reporterCode=380&", "2024"),
            "comtrade",
            "made-it-150920-2024.json",
        ),
        (
            comtrade("A", "", "2024"),
            "comtrade",
            "made-all-150920-2024.json",
        ),
        (
            comtrade("M", "reporterCode=842&", "202601"),
            "comtrade",
            "made-us-150920-2026-01.json",
        ),
        (
            comtrade("A", "reporterCode=380&", "2026"),
            "comtrade",
            "made-it-150920-2026.json",
        ),
    ] {
        site.put(&path, recorded_of(publisher, name));
    }
    let server = site.server();
    (site, server)
}

fn eurostat(reporter: &str, product: &str, from: &str, to: &str) -> String {
    format!(
        "/eurostat/api/comext/dissemination/statistics/1.0/data/DS-045409?freq=M&reporter={reporter}\
         &partner=TN&product={product}&flow=1&indicators=VALUE_IN_EUROS&indicators=QUANTITY_IN_100KG\
         &sinceTimePeriod={from}&untilTimePeriod={to}"
    )
}

fn comtrade(often: &str, reporter: &str, period: &str) -> String {
    format!(
        "/public/v1/preview/C/{often}/HS?{reporter}period={period}&partnerCode=788&cmdCode=150920\
         &flowCode=M"
    )
}

/// `150920;724;Export;1;12891978;145686938,854` in the file.
#[tokio::test]
async fn a_line_of_the_institute_is_given_as_it_stands() {
    let (site, server) = trade();
    for partner in ["Spain", "Espagne", "إسبانيا", "724"] {
        let asked = TradeArgs {
            partner: Some(partner.to_owned()),
            month: Some(1),
            ..of(INS, "1509.20", Flow::FromTunisia, 2026)
        };
        let answer = ask(&server, asked).await.expect(partner).data;
        assert_eq!(answer.lines.len(), 1, "{partner}");
        let line = &answer.lines[0];
        assert_eq!((line.partner.as_str(), line.partner_code), ("ESPAGNE", 724));
        assert_eq!(line.period, "2026-01");
        assert_eq!(line.quantity, Some(12_891_978.0));
        assert_eq!(line.value, Some(145_686_938.854));
        assert_eq!(answer.quantity_unit, "kg");
        assert_eq!(answer.value_unit, "TND");
        assert!(answer.product_name.expect("a name").contains("olive"));
    }
    assert!(site.asked() <= ceiling("get_foreign_trade"));
}

/// 100 lines picked from the file by a fixed step, each asked for by its four keys (#595).
#[tokio::test]
async fn a_hundred_lines_are_those_of_the_file() {
    let (_site, server) = trade();
    let file = String::from_utf8(recorded_of("ins", "commerce_2026-sample.csv")).unwrap();
    let lines: Vec<Vec<&str>> = file
        .lines()
        .skip(1)
        .map(|l| l.split(';').collect())
        .collect();
    let number = |text: &str| text.replace(',', ".").parse::<f64>().unwrap();
    let mut compared = 0;
    for line in lines.iter().step_by(lines.len() / 100) {
        let flow = if line[2] == "Export" {
            Flow::FromTunisia
        } else {
            Flow::ToTunisia
        };
        let asked = TradeArgs {
            partner: Some(line[1].to_owned()),
            month: Some(line[3].parse().unwrap()),
            limit: Some(200),
            ..of(INS, line[0], flow, 2026)
        };
        let answer = ask(&server, asked)
            .await
            .unwrap_or_else(|e| panic!("{line:?}: {e:?}"));
        let same = answer.data.lines.iter().any(|found| {
            found.quantity == Some(number(line[4])) && found.value == Some(number(line[5]))
        });
        assert!(same, "{line:?} {:?}", answer.data.lines);
        compared += 1;
    }
    assert!(compared >= 100, "{compared}");
}

/// No total is given: the institute prints none in this file.
#[tokio::test]
async fn all_partners_are_lines_and_no_total() {
    let (_site, server) = trade();
    let asked = TradeArgs {
        limit: Some(5),
        ..of(INS, "150920", Flow::FromTunisia, 2026)
    };
    let answer = ask(&server, asked).await.expect("read").data;
    assert_eq!((answer.returned, answer.next_offset), (5, Some(5)));
    assert!(answer.total_lines > 30);
    let note = answer.note.expect("a note");
    assert!(note.contains("no total"), "{note}");
}

#[tokio::test]
async fn what_the_file_does_not_know_is_refused_with_what_it_knows() {
    let (_site, server) = trade();
    for (product, partner, month, says) in [
        ("150999", None, None, "150990"),
        ("1509", None, None, "150920"),
        ("15092000", None, None, "150920"),
        ("huile d'olive vierge", None, None, "150920"),
        ("wheelbarrow", None, None, "French"),
        ("150920", Some("Atlantis"), None, "Atlantis"),
        ("150920", Some("Congo"), None, "Congo"),
        ("150920", Some("Spain"), Some(13), "month"),
    ] {
        let asked = TradeArgs {
            partner: partner.map(str::to_owned),
            month,
            ..of(INS, product, Flow::FromTunisia, 2026)
        };
        let refused = ask(&server, asked).await.expect_err(product);
        assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments, "{product}");
        assert!(
            said(&refused).contains(says),
            "{product}: {}",
            said(&refused)
        );
    }
}

#[tokio::test]
async fn a_line_that_is_not_there_is_not_found() {
    let (_site, server) = trade();
    let asked = TradeArgs {
        partner: Some("Japan".into()),
        month: Some(11),
        ..of(INS, "150920", Flow::ToTunisia, 2026)
    };
    let refused = ask(&server, asked).await.expect_err("no line");
    assert_eq!(refused.kind(), ToolErrorKind::NotFound);
    assert!(said(&refused).contains("no line"), "{}", said(&refused));
}

#[tokio::test]
async fn a_year_before_the_files_is_refused() {
    let (site, server) = trade();
    for publication in [INS, EUROSTAT, COMTRADE] {
        let refused = ask(&server, of(publication, "150920", Flow::FromTunisia, 1950)).await;
        let refused = refused.expect_err(publication);
        assert_eq!(refused.kind(), ToolErrorKind::InvalidArguments);
    }
    assert_eq!(site.asked(), 0);
}

/// Spain's own record of January 2026: 63,793.80 hundreds of kilograms and 23,799,855 euros.
#[tokio::test]
async fn a_member_state_s_record_is_given_with_why_it_differs() {
    let (_site, server) = trade();
    let asked = TradeArgs {
        partner: Some("Spain".into()),
        month: Some(1),
        ..of(EUROSTAT, "150920", Flow::FromTunisia, 2026)
    };
    let answer = ask(&server, asked).await.expect("read").data;
    assert_eq!(answer.lines.len(), 1);
    assert_eq!(answer.lines[0].partner, "Spain");
    assert_eq!(answer.lines[0].quantity, Some(63_793.80));
    assert_eq!(answer.lines[0].value, Some(23_799_855.0));
    assert_eq!(answer.quantity_unit, "100 kg");
    assert_eq!(answer.value_unit, "EUR");
    let note = answer.note.expect("a note");
    for reason in ["freight", "later", "third country"] {
        assert!(note.contains(reason), "{note}");
    }
}

#[tokio::test]
async fn without_a_partner_eurostat_gives_the_union() {
    let (_site, server) = trade();
    let answer = ask(&server, of(EUROSTAT, "150920", Flow::FromTunisia, 2026))
        .await
        .expect("read")
        .data;
    assert_eq!(answer.lines.len(), 10, "November and December are not out");
    assert_eq!(answer.lines[9].period, "2026-10");
    assert_eq!(answer.lines[9].value, Some(11_766_300.0));
    assert_eq!(answer.lines[0].partner, "European Union (27)");
}

#[tokio::test]
async fn comtrade_gives_a_year_or_a_month_of_one_country_or_all() {
    let (_site, server) = trade();
    let italy = TradeArgs {
        partner: Some("Italy".into()),
        ..of(COMTRADE, "150920", Flow::FromTunisia, 2024)
    };
    let answer = ask(&server, italy).await.expect("read").data;
    assert_eq!(answer.lines[0].quantity, Some(1000.0));
    assert_eq!(answer.lines[0].value, Some(5000.5));
    assert_eq!(
        (answer.value_unit.as_str(), answer.lines[0].period.as_str()),
        ("USD", "2024")
    );

    let america = TradeArgs {
        partner: Some("USA".into()),
        month: Some(1),
        ..of(COMTRADE, "150920", Flow::FromTunisia, 2026)
    };
    let answer = ask(&server, america).await.expect("read").data;
    assert_eq!(answer.lines[0].partner, "United States");
    assert_eq!(answer.lines[0].period, "2026-01");
}

/// A country's whole is one line. Its parts, by way of transport or by a second partner, are not
/// given beside it, or someone would add them up.
#[tokio::test]
async fn comtrade_s_parts_of_a_whole_are_left_out() {
    let (_site, server) = trade();
    let all = of(COMTRADE, "150920", Flow::FromTunisia, 2024);
    let lines = ask(&server, all).await.expect("read").data.lines;
    let given: Vec<(u16, Option<f64>, Option<f64>, bool)> = lines
        .iter()
        .map(|l| (l.partner_code, l.quantity, l.value, l.quantity_estimated))
        .collect();
    assert_eq!(
        given,
        [
            (36, Some(10.0), Some(101.5), false),
            (250, Some(20.0), Some(202.25), false),
            (380, Some(1000.0), Some(5000.5), false),
            (724, None, Some(300.0), false),
            (840, Some(40.0), Some(404.75), true),
        ]
    );
}

#[tokio::test]
async fn partners_without_a_record_are_not_found_and_others_are_refused() {
    let (_site, server) = trade();
    let with = |partner: &str, args: TradeArgs| TradeArgs {
        partner: Some(partner.to_owned()),
        ..args
    };
    let none = with("Italy", of(COMTRADE, "150920", Flow::FromTunisia, 2026));
    assert_eq!(
        ask(&server, none).await.expect_err("none").kind(),
        ToolErrorKind::NotFound
    );

    let none = TradeArgs {
        month: Some(1),
        ..with("Spain", of(EUROSTAT, "999998", Flow::FromTunisia, 2026))
    };
    assert_eq!(
        ask(&server, none).await.expect_err("none").kind(),
        ToolErrorKind::NotFound
    );

    let libya = with("Libya", of(EUROSTAT, "150920", Flow::FromTunisia, 2026));
    let refused = ask(&server, libya).await.expect_err("not in the Union");
    assert!(said(&refused).contains(COMTRADE), "{}", said(&refused));

    let words = of(COMTRADE, "olive oil", Flow::FromTunisia, 2024);
    let refused = ask(&server, words).await.expect_err("words");
    assert!(said(&refused).contains("digits"), "{}", said(&refused));
}

#[tokio::test]
async fn another_file_than_the_known_one_is_refused() {
    let (site, server) = trade();
    site.put(
        &format!("{DATA}commerce_2026.csv"),
        b"NSH6;Pays;Flux;Mois;Valeur;Quantite\n150920;724;Export;1;2;3\n".to_vec(),
    );
    let refused = ask(&server, of(INS, "150920", Flow::FromTunisia, 2026))
        .await
        .expect_err("moved");
    assert_eq!(
        refused.kind(),
        ToolErrorKind::UpstreamRejected,
        "{}",
        said(&refused)
    );
}

/// Without a key UN Comtrade refuses after a few questions and says when it takes more.
#[tokio::test]
async fn a_refusal_for_the_day_s_quota_says_when_to_ask_again() {
    let (site, server) = trade();
    let body = r#"{ "statusCode": 403, "message": "Out of call volume quota. Quota will be replenished in 00:22:31." }"#;
    site.put(
        &comtrade("A", "", "2024"),
        format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes(),
    );
    let refused = ask(&server, of(COMTRADE, "150920", Flow::FromTunisia, 2024)).await;
    let refused = refused.expect_err("no quota left");
    assert_eq!(refused.kind(), ToolErrorKind::PortalUnavailable);
    assert!(said(&refused).contains("00:22:31"), "{}", said(&refused));
    assert!(said(&refused).contains(EUROSTAT), "{}", said(&refused));
}

#[tokio::test]
async fn a_year_whose_file_is_not_out_is_not_found() {
    let (site, server) = trade();
    site.put(
        &format!("{DATA}commerce_2025.csv"),
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
    );
    let refused = ask(&server, of(INS, "150920", Flow::FromTunisia, 2025))
        .await
        .expect_err("none");
    assert_eq!(
        refused.kind(),
        ToolErrorKind::NotFound,
        "{}",
        said(&refused)
    );
    assert!(said(&refused).contains("2024"), "{}", said(&refused));
}

/// An assistant that is asked what Spain imported from Tunisia sends the word `import`. When that
/// word meant what Tunisia imports, it was given what Spain sells to Tunisia and took it for the
/// answer: in four of five questions on 2027-01-01. So the direction is named by where the goods
/// go, and the words that depend on the speaker are refused.
#[test]
fn the_direction_cannot_be_read_from_the_other_side() {
    let asked = |flow: &str| {
        serde_json::from_value::<TradeArgs>(serde_json::json!({
            "publication": EUROSTAT, "product": "150920", "partner": "ES", "flow": flow, "year": 2026,
        }))
    };
    asked("from_tunisia").expect("out of Tunisia");
    asked("to_tunisia").expect("into Tunisia");
    for word in ["export", "import"] {
        let refused = asked(word).expect_err(word).to_string();
        assert!(refused.contains("from_tunisia"), "{refused}");
    }
}

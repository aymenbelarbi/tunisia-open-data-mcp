//! The rule the live INS suite uses to decide between skipping and failing, held to real
//! error values with no network and without the `live-tests` feature.
//!
//! The `IncorrectRequest` value is what the client's own parser returns for the body the
//! portal sent on 2026-12-21. The refused connection is a closed loopback port, so the
//! `Transport` value is the one the client builds.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

#[path = "support/no_answer.rs"]
mod no_answer;

use no_answer::skip_line;
use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
};
use tn_ins_client::{InsError, parse_structure};

async fn a_refused_connection() -> InsError {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    let url = url::Url::parse(&format!("http://{address}/Structure")).expect("url");
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([address.to_string()]),
        PortalClientConfig {
            retry: RetryPolicy::none(),
            ..PortalClientConfig::default()
        },
    )
    .expect("client")
    .get_bytes(&url)
    .await
    .expect_err("nothing listens there")
    .into()
}

#[tokio::test]
async fn a_portal_that_did_not_answer_skips_with_the_line_the_drift_report_counts() {
    let error = a_refused_connection().await;
    let line = skip_line(&error).expect("a transport failure is a skip");
    assert!(
        line.starts_with("127.0.0.1 did not answer")
            && line.contains("did not answer (transport failure contacting 127.0.0.1 after")
            && line.ends_with("skipping rather than failing"),
        "{line}"
    );
}

#[test]
fn a_certificate_that_ran_out_skips_with_the_other_line_the_drift_report_counts() {
    let error = InsError::Http(HttpError::CertificateExpired {
        host: "dataportal.ins.tn".to_owned(),
        detail: "invalid peer certificate: certificate expired".to_owned(),
    });
    let line = skip_line(&error).expect("an outage is a skip");
    assert!(
        line.contains("(the certificate of dataportal.ins.tn has run out: "),
        "{line}"
    );
}

#[test]
fn incorrect_request_for_get_structure_skips_and_names_the_host_without_counting_it_dark() {
    let error = parse_structure(
        r#"<?xml version="1.0" encoding="utf-8"?><Structure Status="IncorrectRequest"/>"#,
    )
    .expect_err("the portal refused the query");
    let line = skip_line(&error).expect("the sibling test already treats this as a skip");
    assert_eq!(
        line,
        "dataportal.ins.tn answered GetStructure with IncorrectRequest; skipping rather than failing"
    );
    assert!(!line.contains("transport failure"), "{line}");
}

#[test]
fn every_other_error_is_judged() {
    let answered = [
        // The same status for another operation is not the sibling's rule.
        InsError::PortalStatus {
            operation: "GetData",
            status: "IncorrectRequest".to_owned(),
        },
        // Another failure status for GetStructure.
        InsError::PortalStatus {
            operation: "GetStructure",
            status: "InternalError".to_owned(),
        },
        InsError::Http(HttpError::UpstreamServerError {
            host: "dataportal.ins.tn".to_owned(),
            status: 503,
            attempts: 5,
        }),
        InsError::Http(HttpError::UpstreamClientError {
            host: "dataportal.ins.tn".to_owned(),
            status: 404,
            body_excerpt: String::new(),
        }),
        // A certificate refused for another reason may be this project's to repair.
        InsError::Http(HttpError::CertificateRejected {
            host: "dataportal.ins.tn".to_owned(),
            detail: "UnknownIssuer".to_owned(),
        }),
        InsError::Http(HttpError::RetryBudgetExhausted {
            host: "dataportal.ins.tn".to_owned(),
            budget_secs: 60,
            attempts: 3,
        }),
        InsError::Malformed {
            operation: "GetStructure",
            detail: "no root".to_owned(),
        },
        InsError::DtdRefused {
            operation: "GetStructure",
        },
    ];
    for error in &answered {
        assert_eq!(skip_line(error), None, "{error}");
    }
}

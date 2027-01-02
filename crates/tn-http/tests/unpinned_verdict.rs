//! The rule behind the live control `without_the_pin_the_broken_chain_is_rejected`, held to
//! real error values with no network and without the `live-tests` feature.
//!
//! "The portal did not answer" skips; every other answer is judged. The connection that
//! fails here is a closed loopback port, so the `Transport` value is the one the client
//! builds, not a stand-in.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

#[path = "support/unpinned_verdict.rs"]
mod unpinned_verdict;

use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
};
use unpinned_verdict::{Verdict, verdict};

/// The error a refused connection produces, from the client itself.
async fn a_refused_connection() -> HttpError {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    let url = url::Url::parse(&format!("http://{address}/api/3/action/status_show")).expect("url");
    PortalClient::with_profile(
        TlsProfile::PlaintextHttp,
        HostAllowlist::from_hosts([address.to_string()]),
        PortalClientConfig {
            retry: RetryPolicy::none(),
            ..PortalClientConfig::default()
        },
    )
    .expect("client")
    .get_json::<serde_json::Value>(&url)
    .await
    .expect_err("nothing listens there")
}

fn rejected(detail: &str) -> HttpError {
    HttpError::CertificateRejected {
        host: "catalog.data.gov.tn".to_owned(),
        detail: detail.to_owned(),
    }
}

#[tokio::test]
async fn a_portal_that_did_not_answer_skips_with_the_line_the_drift_report_counts() {
    let error = a_refused_connection().await;
    assert!(matches!(error, HttpError::Transport { .. }), "{error:?}");
    let Verdict::DidNotAnswer(line) = verdict::<()>(&Err(error)) else {
        panic!("a transport failure is not a verdict about the pin");
    };
    assert!(
        line.contains("transport failure contacting 127.0.0.1 after") && line.contains("skipping"),
        "{line}"
    );
}

#[test]
fn the_expected_refusal_confirms_the_pin() {
    assert_eq!(
        verdict::<()>(&Err(rejected("invalid peer certificate: UnknownIssuer"))),
        Verdict::Rejected
    );
}

#[test]
fn a_refusal_for_another_reason_is_judged_not_skipped() {
    let Verdict::Differs(message) = verdict::<()>(&Err(rejected("BadSignature"))) else {
        panic!("a different refusal must fail the control");
    };
    assert!(message.contains("BadSignature"), "{message}");
}

/// The chain of a certificate that has run out is not judged at all, so it says nothing about
/// the pin.
#[test]
fn a_certificate_that_ran_out_is_skipped_not_judged() {
    let Verdict::DidNotAnswer(line) = verdict::<()>(&Err(HttpError::CertificateExpired {
        host: "catalog.data.gov.tn".to_owned(),
        detail: "invalid peer certificate: certificate expired".to_owned(),
    })) else {
        panic!("a certificate that ran out is no verdict on the pin");
    };
    assert!(
        line.contains("(the certificate of catalog.data.gov.tn has run out: "),
        "{line}"
    );
}

#[test]
fn a_certificate_that_verifies_without_the_pin_is_judged_not_skipped() {
    let Verdict::Differs(message) = verdict(&Ok(serde_json::json!({"success": true}))) else {
        panic!("a verified chain must fail the control");
    };
    assert!(
        message.contains("WITHOUT the pinned intermediate"),
        "{message}"
    );
}

#[test]
fn an_answer_that_is_not_a_certificate_refusal_is_judged_not_skipped() {
    let answered = [
        HttpError::UpstreamServerError {
            host: "catalog.data.gov.tn".to_owned(),
            status: 503,
            attempts: 5,
        },
        HttpError::UpstreamClientError {
            host: "catalog.data.gov.tn".to_owned(),
            status: 404,
            body_excerpt: String::new(),
        },
        HttpError::RetryBudgetExhausted {
            host: "catalog.data.gov.tn".to_owned(),
            budget_secs: 60,
            attempts: 3,
        },
    ];
    for error in answered {
        let shown = error.to_string();
        let Verdict::Differs(message) = verdict::<()>(&Err(error)) else {
            panic!("`{shown}` is not the portal failing to answer");
        };
        assert!(message.contains(&shown), "{message}");
    }
}

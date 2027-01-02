//! The rule the live CKAN suite uses to decide between skipping and failing, held to real
//! error values with no network and without the `live-tests` feature.
//!
//! "The portal did not answer" skips with the line the drift report counts. Every other
//! error is judged. The refused connection is a closed loopback port, so the `Transport`
//! value is the one the client builds.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

#[path = "support/no_answer.rs"]
mod no_answer;

use no_answer::{answered_or_skip, skip_line};
use tn_ckan_client::CkanError;
use tn_http::{
    HostAllowlist, HttpError, PortalClient, PortalClientConfig, RetryPolicy, TlsProfile,
};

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

#[tokio::test]
async fn a_portal_that_did_not_answer_skips_with_the_line_the_drift_report_counts() {
    let error = CkanError::from(a_refused_connection().await);
    let line = skip_line("transport", &error).expect("a transport failure is a skip");
    assert!(
        line.starts_with("transport did not answer (transport failure contacting 127.0.0.1 after")
            && line.ends_with("skipping rather than failing"),
        "{line}"
    );
    assert_eq!(
        answered_or_skip::<()>("transport", "connect", Err(error)),
        None
    );
}

/// A certificate that has run out is the operator's to renew, and the host is out of service
/// until then. The line names it in the words the drift report counts.
#[test]
fn a_certificate_that_ran_out_skips_with_the_other_line_the_drift_report_counts() {
    let error = CkanError::Http(HttpError::CertificateExpired {
        host: "catalog.agridata.tn".to_owned(),
        detail: "invalid peer certificate: certificate expired".to_owned(),
    });
    let line = skip_line("agridata", &error).expect("an outage is a skip");
    assert!(
        line.starts_with(
            "agridata did not answer (the certificate of catalog.agridata.tn has run out: "
        ),
        "{line}"
    );
}

#[test]
fn every_error_that_is_an_answer_is_judged() {
    let answered = [
        CkanError::Http(HttpError::UpstreamClientError {
            host: "catalog.agridata.tn".to_owned(),
            status: 404,
            body_excerpt: String::new(),
        }),
        CkanError::Http(HttpError::UpstreamServerError {
            host: "catalog.agridata.tn".to_owned(),
            status: 503,
            attempts: 5,
        }),
        CkanError::Http(HttpError::CertificateRejected {
            host: "catalog.agridata.tn".to_owned(),
            detail: "UnknownIssuer".to_owned(),
        }),
        CkanError::Http(HttpError::RetryBudgetExhausted {
            host: "catalog.agridata.tn".to_owned(),
            budget_secs: 60,
            attempts: 3,
        }),
        CkanError::Api {
            portal: "agridata".to_owned(),
            action: "package_show".to_owned(),
            message: "Not found".to_owned(),
            error_type: Some("Not Found Error".to_owned()),
        },
        CkanError::MissingResult {
            portal: "agridata".to_owned(),
            action: "package_show".to_owned(),
        },
        CkanError::Unsupported {
            portal: "transport".to_owned(),
            capability: "dcat json interface",
        },
    ];
    for error in &answered {
        assert_eq!(skip_line("agridata", error), None, "{error}");
    }
}

#[test]
#[should_panic(
    expected = "agridata: the recorded resource answers: catalog.agridata.tn returned HTTP 404"
)]
fn an_answer_that_is_an_error_fails_the_test_that_asked() {
    let error = CkanError::Http(HttpError::UpstreamClientError {
        host: "catalog.agridata.tn".to_owned(),
        status: 404,
        body_excerpt: String::new(),
    });
    let _ = answered_or_skip::<()>("agridata", "the recorded resource answers", Err(error));
}

#[test]
fn a_value_passes_through() {
    assert_eq!(
        answered_or_skip("agridata", "connect", Ok::<_, CkanError>(7)),
        Some(7)
    );
}

//! What `without_the_pin_the_broken_chain_is_rejected` makes of the answer it got.
//!
//! The test is a control: without the pin, `catalog.data.gov.tn` must fail on its
//! certificate. Three outcomes are possible and only one of them is a verdict about the
//! pin. A refusal for the expected reason confirms the pin is still needed. A portal that
//! did not answer says nothing about the pin, so the test skips and prints the line
//! `scripts/drift-unreachable.sh` counts. Everything else is a real difference and fails:
//! a certificate that verifies, a refusal for another reason, an HTTP answer.
//!
//! The decision is a pure function so that `tests/unpinned_verdict.rs` can hold it to real
//! error values in the ordinary test run, without the network and without `live-tests`.

use tn_http::HttpError;

/// The outcome of the control request.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The chain was refused because the intermediate is missing: the pin is still needed.
    Rejected,
    /// The portal did not answer. Carries the skip line to print.
    DidNotAnswer(String),
    /// Anything else. Carries the failure message.
    Differs(String),
}

/// Judge the result of the unpinned request.
pub(crate) fn verdict<T>(result: &Result<T, HttpError>) -> Verdict {
    match result {
        Ok(_) => Verdict::Differs(
            "catalog.data.gov.tn verified WITHOUT the pinned intermediate. The portal appears \
             to have fixed its chain: retire TlsProfile::Pinned and update \
             docs/07-reference/RECON-2026-08.md section 2.2."
                .to_owned(),
        ),
        // `UnknownIssuer`, not merely "something failed": a refusal for another reason is
        // not evidence the intermediate is the missing piece.
        Err(HttpError::CertificateRejected { detail, .. }) if detail.contains("UnknownIssuer") => {
            Verdict::Rejected
        }
        Err(HttpError::CertificateRejected { detail, .. }) => Verdict::Differs(format!(
            "the chain should fail because the intermediate is missing, not for some other \
             reason: {detail}"
        )),
        // Display is one of the two wordings the drift report reads as out of service:
        // `transport failure contacting <host>`, `the certificate of <host> has run out`.
        Err(
            error
            @ (HttpError::Transport { host, .. } | HttpError::CertificateExpired { host, .. }),
        ) => Verdict::DidNotAnswer(format!(
            "{host} did not answer ({error}); skipping rather than failing"
        )),
        Err(other) => Verdict::Differs(format!(
            "expected the certificate to be refused, got: {other}"
        )),
    }
}

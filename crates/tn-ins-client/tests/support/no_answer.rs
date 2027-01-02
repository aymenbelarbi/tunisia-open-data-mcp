//! When a live INS test skips, and when it fails.
//!
//! The portal is slow and rate-sensitive, and from some networks it either does not answer
//! or answers `GetStructure` with `IncorrectRequest`. Both leave the suite with no
//! catalogue to test against, so both skip. Nothing else does: any other error is an
//! answer the test is about to judge.
//!
//! - **Did not answer.** No connection, or a certificate that has run out. The skip line carries the client's own wording, by which
//!   `scripts/drift-unreachable.sh` counts the host.
//! - **`IncorrectRequest` for `GetStructure`.** The portal answered, so the line names the
//!   host without that wording and the drift report does not count the host as dark.
//!
//! The decision is a pure function so that `tests/no_answer_rule.rs` can hold it to real
//! error values in the ordinary test run, without the network and without `live-tests`.

// Each test binary uses the part it needs.
#![allow(dead_code)]

use tn_http::HttpError;
use tn_ins_client::InsError;

/// The portal's host, for lines that cannot take it from the error.
pub(crate) const HOST: &str = "dataportal.ins.tn";

/// The skip line for a failed `GetStructure`, or `None` when the error is a result to judge.
pub(crate) fn skip_line(error: &InsError) -> Option<String> {
    match error {
        InsError::Http(
            HttpError::Transport { host, .. } | HttpError::CertificateExpired { host, .. },
        ) => Some(format!(
            "{host} did not answer ({error}); skipping rather than failing"
        )),
        InsError::PortalStatus {
            operation: "GetStructure",
            status,
        } if status == "IncorrectRequest" => Some(format!(
            "{HOST} answered GetStructure with {status}; skipping rather than failing"
        )),
        _ => None,
    }
}

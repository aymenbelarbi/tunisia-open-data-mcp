//! When a live CKAN test skips, and when it fails.
//!
//! A live suite skips when the portal did not answer, and only then. The drift run reads
//! the skip line to record which host was dark (`scripts/drift-unreachable.sh` counts
//! `transport failure contacting <host>` and `the certificate of <host> has run out`), so the
//! line carries the client's own wording. Every other error is an answer, and the test judges
//! it: a 4xx, a `success: false`, a certificate refused for any other reason, a capability
//! that contradicts the detected one.
//!
//! The decision is a pure function so that `tests/no_answer_rule.rs` can hold it to real
//! error values in the ordinary test run, without the network and without `live-tests`.

// Each test binary uses the part it needs.
#![allow(dead_code, clippy::panic, clippy::print_stdout)]

use tn_ckan_client::CkanError;

/// The skip line for `error`, or `None` when the portal answered and the error is a result.
///
/// "Did not answer" is `HttpError::is_outage`: no connection, or a certificate that has run
/// out. A certificate refused for another reason, a 4xx or 5xx, a response over the size cap,
/// a `success: false` envelope and a client-side refusal are all answers.
pub(crate) fn skip_line(portal: &str, error: &CkanError) -> Option<String> {
    match error {
        CkanError::Http(http) if http.is_outage() => Some(format!(
            "{portal} did not answer ({error}); skipping rather than failing"
        )),
        _ => None,
    }
}

/// The value of `result`; `None` after printing the skip line when the portal did not
/// answer; a panic naming `what` for any other error.
pub(crate) fn answered_or_skip<T>(
    portal: &str,
    what: &str,
    result: Result<T, CkanError>,
) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => match skip_line(portal, &error) {
            Some(line) => {
                println!("{line}");
                None
            }
            None => panic!("{portal}: {what}: {error}"),
        },
    }
}

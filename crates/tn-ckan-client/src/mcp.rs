//! Mapping CKAN failures onto the MCP tool-error taxonomy.
//!
//! Enabled by the `mcp` feature, off by default. See `tn_http::mcp` for why the
//! mapping lives in the client crate rather than in `tn-mcp-common`.

use tn_mcp_common::{ToolErrorKind, ToolFailure};
use tn_mcp_security::{Budget, Sanitiser};

use crate::error::CkanError;

/// CKAN error classes that mean "no such thing", as opposed to "no".
///
/// # This list did not classify anything on either portal that could be measured
///
/// It used to be introduced by *"CKAN reports a missing dataset as `success: false` with
/// HTTP 200, so the status code cannot be used to tell absence from rejection."* That is
/// the documented CKAN Action API convention and it is **false for both portals in this
/// family that answer from a TLS-intercepting network.** Fourteen probes on 2026-08-21,
/// seven actions each against `catalog.agridata.tn` and `catalogue-data.transport.tn`,
/// returned a 4xx every time: 404 for a missing dataset, resource, organisation or
/// DataStore table, 409 for a bad `limit`, a repeated `fq` and a malformed SQL query. Not
/// one answered 200.
///
/// A 4xx never reaches this list. `HttpClient::get_json` fails on the status before the
/// envelope is deserialised, so [`CkanError::Api`] is never constructed and what classifies
/// a missing dataset is `tn_http::mcp`'s `404 => NotFound`, which gets the same answer by a
/// different route.
///
/// # So why is it still here
///
/// Because "unreachable from this network" is not "unreachable". Five of the seven portals
/// cannot be measured from here at all — `catalog.data.gov.tn`, the national catalog and
/// the largest CKAN deployment in the family, is among them — and 200-with-`success: false`
/// is what the CKAN documentation specifies, so a deployment that follows it is exactly
/// what this handles. Deleting a defensive branch on two portals' worth of evidence would
/// be the wrong trade in the wrong direction: the cost of keeping it is a few lines, and
/// the cost of removing it is a missing dataset reported as an unexplained rejection.
///
/// `live_ckan.rs::a_missing_dataset_is_a_4xx_not_a_two_hundred` records the measurement, so
/// a portal that starts answering 200 shows up as a test failure rather than as this
/// comment quietly going stale again.
const NOT_FOUND_TYPES: &[&str] = &["Not Found Error", "NotFound", "ObjectNotFound"];

impl From<CkanError> for ToolFailure {
    fn from(error: CkanError) -> Self {
        // Transport failures already have a mapping; do not duplicate it.
        if let CkanError::Http(http) = error {
            return http.into();
        }

        // Cleaned, because `CkanError::Api`'s `Display` is
        // `"{portal} rejected {action}: {message}"` and `message` is the portal's own
        // string. It goes into a `ToolFailure`, which `mcp.rs` hands to the model — so a
        // portal able to control its own error text could put control characters and
        // instructions into a string the model reads, on any call it chose to reject.
        //
        // The sanitisation conformance suite could not see this: that suite checks result
        // *assemblers*, and this is the error path. `tn-http` had the identical gap in its
        // 4xx `body_excerpt`, found the same day. The sibling crate `tn-ckan-server`
        // sanitises exactly this class of string on every success path.
        let message = Sanitiser::new(Budget::default()).text(&error.to_string());
        let kind = match &error {
            CkanError::Api { error_type, .. } => {
                let is_missing = error_type
                    .as_deref()
                    .is_some_and(|t| NOT_FOUND_TYPES.contains(&t));
                if is_missing {
                    ToolErrorKind::NotFound
                } else {
                    ToolErrorKind::UpstreamRejected
                }
            }
            // A portal that answers `success: true` with no result is broken,
            // not misconfigured here — the model should hear about it.
            CkanError::MissingResult { .. } => ToolErrorKind::UpstreamRejected,
            CkanError::Unsupported { .. } => ToolErrorKind::UnsupportedResource,
            CkanError::InvalidArgument { .. } => ToolErrorKind::InvalidArguments,
            CkanError::OutOfScope { .. } => ToolErrorKind::NotFound,
            CkanError::UrlBuild { .. } | CkanError::Recorded { .. } => ToolErrorKind::Internal,
            // Handled above; the compiler cannot see that.
            CkanError::Http(_) => ToolErrorKind::PortalUnavailable,
        };

        let failure = Self::new(kind, message);
        match &error {
            CkanError::Unsupported { capability, .. } => {
                failure.suggesting(unsupported_suggestion(capability))
            }
            _ => failure,
        }
    }
}

/// What to do instead, per missing capability: a suggestion that fits the feature the
/// portal lacks rather than one sentence for all of them (#255).
fn unsupported_suggestion(capability: &str) -> String {
    if capability.starts_with("datastore_search") {
        "This portal has no DataStore, so its rows cannot be queried. Read the file itself \
         with `read_tabular_resource` using the same resource_id, or give the user the \
         resource's download URL."
            .to_owned()
    } else if capability == crate::client::DISTINCT_OVER_COMMA_COLUMN {
        "Ask again without `distinct`, or project only columns whose names contain no \
         comma; the rows themselves are still readable."
            .to_owned()
    } else {
        format!(
            "This portal does not have {capability}. Fall back to paginated \
             `package_search`, which every portal in the family supports."
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    #[test]
    fn a_missing_dataset_is_not_found_despite_arriving_as_http_200() {
        // CKAN signals absence in the body, not the status line.
        let failure: ToolFailure = CkanError::Api {
            portal: "catalog.data.gov.tn".to_owned(),
            action: "package_show".to_owned(),
            message: "Not found".to_owned(),
            error_type: Some("Not Found Error".to_owned()),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::NotFound);
        assert!(!failure.kind().is_protocol_error());
    }

    #[test]
    fn other_api_rejections_are_distinguished_from_absence() {
        let failure: ToolFailure = CkanError::Api {
            portal: "catalog.data.gov.tn".to_owned(),
            action: "datastore_search".to_owned(),
            message: "Bad query".to_owned(),
            error_type: Some("ValidationError".to_owned()),
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
    }

    /// #255: each missing capability gets a suggestion that fits it, and the `distinct`
    /// refusal reads on one line and does not send the model to `package_search`.
    #[test]
    fn unsupported_suggestions_fit_the_missing_feature() {
        let rows = unsupported_suggestion("datastore_search");
        assert!(rows.contains("read_tabular_resource"), "{rows}");
        assert!(!rows.contains("package_search"), "{rows}");

        let failure: ToolFailure = CkanError::Unsupported {
            portal: "p".to_owned(),
            capability: crate::client::DISTINCT_OVER_COMMA_COLUMN,
        }
        .into();
        let shown = failure.to_string();
        assert!(!shown.contains("     "), "a run of spaces in {shown:?}");
        let distinct = unsupported_suggestion(crate::client::DISTINCT_OVER_COMMA_COLUMN);
        assert!(!distinct.contains("package_search"), "{distinct}");
        assert!(distinct.contains("without `distinct`"), "{distinct}");

        assert!(unsupported_suggestion("dcat json interface").contains("package_search"));
    }

    #[test]
    fn a_missing_capability_tells_the_model_what_to_do_instead() {
        // transport lacks `dcat_json_interface`. Saying only "unsupported"
        // leaves the model with nowhere to go.
        let failure: ToolFailure = CkanError::Unsupported {
            portal: "data.transport.tn".to_owned(),
            capability: "dcat_json_interface",
        }
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::UnsupportedResource);
        assert!(!failure.kind().is_retryable());

        let response = failure.into_tool_response().expect("a tool error");
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            panic!("expected a completed result");
        };
        let structured = tn_mcp_common::failure_payload(&result).expect("structured payload");
        assert!(
            structured
                .get("suggestion")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|s| s.contains("package_search")),
            "the fallback path must be named"
        );
    }

    #[test]
    fn transport_failures_keep_their_http_classification() {
        let failure: ToolFailure = CkanError::Http(tn_http::HttpError::UpstreamServerError {
            host: "registre.data.gov.tn".to_owned(),
            status: 502,
            attempts: 5,
        })
        .into();
        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
        assert!(failure.kind().is_retryable());
    }
}

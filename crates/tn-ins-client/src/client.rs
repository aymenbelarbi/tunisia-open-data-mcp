//! Talking to the INS WebApi.

use tn_http::{HostAllowlist, PortalClient, PortalClientConfig};
use tn_mcp_common::off_the_workers_keeping;
use url::Url;

use crate::catalogue::Catalogue;
use crate::elements::DimensionElements;
use crate::error::InsError;
use crate::observations::{DataBorders, Selection, Series};

/// The portal's base URL.
///
/// **Plain HTTP.** Port 443 resets the connection, so there is no HTTPS to
/// prefer. `tn_http::TlsProfile::for_host` classifies this host as
/// `PlaintextHttp` for exactly that reason, and a caller must surface it —
/// `tn_mcp_common::Caveat::PlaintextTransport` exists for this.
pub const BASE_URL: &str = "http://dataportal.ins.tn";

/// Content type the WCF endpoint requires. Not negotiable.
const XML_CONTENT_TYPE: &str = "text/xml; charset=UTF-8";

/// A WebApi operation.
///
/// A closed set rather than a free string: the endpoint answers
/// `Endpoint not found` — with HTTP 200 — for anything else, which is a silent
/// failure a typo would otherwise buy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// The cube catalogue.
    GetStructure,
    /// One dimension's elements.
    GetDimensionElements,
    /// Observations. Schema in `crate::observations`.
    GetData,
    /// The period a selection has data for.
    ///
    /// The only way to tell "no data in your window" from "that selection does
    /// not exist" — `GetData` returns the same empty document for both.
    GetDataBorders,
}

impl Operation {
    /// Path segment under `/WebApi/`.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::GetStructure => "GetStructure",
            Self::GetDimensionElements => "GetDimensionElements",
            Self::GetData => "GetData",
            Self::GetDataBorders => "GetDataBorders",
        }
    }
}

/// Client for the INS statistics portal.
#[derive(Debug, Clone)]
pub struct InsClient {
    http: PortalClient,
    base: Url,
}

impl InsClient {
    /// The HTTP client underneath, for tests that check what it reports to.
    #[cfg(test)]
    pub(crate) fn portal_client(&self) -> &PortalClient {
        &self.http
    }

    /// Transport settings tuned for this portal specifically.
    ///
    /// The workspace defaults are wrong here in both directions, and both were
    /// measured rather than guessed:
    ///
    /// - **Slower.** 5 rps took the portal from one-second responses to timing
    ///   out on every operation, needing minutes to recover
    ///   (`RECON-2026-08.md` §5.6). 2 rps with a burst of 3 respects a service
    ///   that is plainly not sized for concurrent clients.
    /// - **More patient.** The indicator dimension is a single 2.3 MB XML
    ///   response, and the 60-second default expires mid-download — then
    ///   retries, four more times, turning one slow call into five minutes of
    ///   load. Three minutes lets it finish on the first attempt.
    ///
    /// The 32 MiB response cap is left alone: 2.3 MB sits comfortably inside it.
    #[must_use]
    pub fn portal_config() -> PortalClientConfig {
        // The numbers live in `tn_http::RateProfile::for_host`, beside every
        // other portal's, rather than here. They were stated in two places
        // once `for_host` began deriving the rate from the host, and two
        // statements of the same limit are one that can drift.
        tn_http::RateProfile::config_for_host("dataportal.ins.tn")
    }

    /// Build a client against the live portal.
    ///
    /// # Errors
    ///
    /// [`InsError::Http`] if the underlying client cannot be built, which in
    /// practice means the host is not on the allowlist.
    pub fn new() -> Result<Self, InsError> {
        Self::with_config(Self::portal_config())
    }

    /// Build a client with explicit transport settings.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn with_config(config: PortalClientConfig) -> Result<Self, InsError> {
        let base = Url::parse(BASE_URL).map_err(|e| InsError::Malformed {
            operation: "config",
            detail: format!("base URL is unusable: {e}"),
        })?;
        let host = base.host_str().unwrap_or("dataportal.ins.tn").to_owned();
        let http = PortalClient::for_host(&host, HostAllowlist::portal_family(), config)?;
        Ok(Self { http, base })
    }

    /// Build a client over an HTTP client and base URL the caller chose.
    ///
    /// [`Self::with_config`] derives both from [`BASE_URL`], which is what the server
    /// wants. This is for a test that serves the portal from a local socket in plain
    /// HTTP, as `CkanClient::over` is for the CKAN servers. Requests go to
    /// `{base}/WebApi/{operation}` exactly as they would against the portal.
    #[must_use]
    pub fn over(http: PortalClient, base: Url) -> Self {
        Self { http, base }
    }

    /// Send a `QueryMessage` and return the response body as text.
    ///
    /// Goes through [`PortalClient`], so it is rate limited, retried with
    /// backoff, size capped and allowlisted. That matters here more than
    /// elsewhere: about fifteen unthrottled probes during reconnaissance took
    /// this portal from one-second responses to timing out on everything, and
    /// it needed several minutes to recover.
    ///
    /// # Errors
    ///
    /// [`InsError::Http`] on transport failure, or [`InsError::Malformed`] if
    /// the response is not valid UTF-8.
    pub async fn call(&self, operation: Operation, query: &str) -> Result<String, InsError> {
        let url = self
            .base
            .join(&format!("/WebApi/{}", operation.path()))
            .map_err(|e| InsError::Malformed {
                operation: "url",
                detail: e.to_string(),
            })?;

        let bytes = self
            .http
            .post_bytes(&url, XML_CONTENT_TYPE, query.to_owned())
            .await?;

        String::from_utf8(bytes).map_err(|e| InsError::Malformed {
            operation: "response",
            detail: format!("response was not valid UTF-8: {e}"),
        })
    }

    /// Fetch the cube catalogue.
    ///
    /// # Errors
    ///
    /// See [`InsError`].
    pub async fn structure(&self) -> Result<Catalogue, InsError> {
        let body = self
            .call(Operation::GetStructure, "<QueryMessage></QueryMessage>")
            .await?;
        off_the_workers_keeping("parsing the INS catalogue", move || {
            crate::catalogue::parse_structure(&body)
        })
        .await
        .map_err(InsError::NotParsed)?
    }

    /// Fetch one dimension's elements.
    ///
    /// Ids are placed in **child elements**; the attribute form the original
    /// spec used returns an empty dimension with a success status.
    ///
    /// # Errors
    ///
    /// See [`InsError`]. Note that an unknown dimension id is *not* an error
    /// upstream — it yields an empty result — so callers should check
    /// [`DimensionElements::is_empty`].
    pub async fn dimension_elements(
        &self,
        cube_id: &str,
        dimension_id: &str,
    ) -> Result<DimensionElements, InsError> {
        let query = format!(
            "<QueryMessage><SourceId>{}</SourceId><DimensionId>{}</DimensionId></QueryMessage>",
            escape(cube_id),
            escape(dimension_id),
        );
        let body = self.call(Operation::GetDimensionElements, &query).await?;
        off_the_workers_keeping("parsing an INS dimension", move || {
            crate::elements::parse_dimension_elements(&body)
        })
        .await
        .map_err(InsError::NotParsed)?
    }

    /// The period a selection has data for.
    ///
    /// Worth calling *before* [`Self::data`], not after: it is the only way to
    /// tell "no data in the window you asked for" from "that selection does not
    /// exist", because `GetData` returns the same empty `<Series/>` for both.
    ///
    /// # Errors
    ///
    /// See [`InsError`]. A selection with no data is **not** an error — it is
    /// reported as [`DataBorders::is_empty`].
    pub async fn data_borders(&self, selection: &Selection) -> Result<DataBorders, InsError> {
        let body = self
            .call(
                Operation::GetDataBorders,
                &selection.get_data_borders_request(),
            )
            .await?;
        off_the_workers_keeping("parsing INS data borders", move || {
            crate::observations::parse_borders(&body)
        })
        .await
        .map_err(InsError::NotParsed)?
    }

    /// Fetch observations.
    ///
    /// `period` is `(from, to)` in the portal's format — `yyyy` for annual data,
    /// `m.yyyy` for monthly. `None` asks for everything the selection has.
    ///
    /// # Errors
    ///
    /// See [`InsError`]. An empty result is **not** an error; pair it with
    /// [`Self::data_borders`] through [`Series::interpret`] to learn which kind
    /// of nothing it is.
    ///
    /// # Panics
    ///
    /// Never. The dimension check below returns an error rather than panicking.
    pub async fn data(
        &self,
        selection: &Selection,
        period: Option<(&str, &str)>,
    ) -> Result<Series, InsError> {
        let body = self
            .call(Operation::GetData, &selection.get_data_request(period))
            .await?;
        // Up to 32 MiB of XML: the whole cube, when a selection names a dimension the
        // cube does not have.
        off_the_workers_keeping("parsing INS observations", move || {
            crate::observations::parse_series(&body)
        })
        .await
        .map_err(InsError::NotParsed)?
    }

    /// [`Self::data`], with the selection checked against the cube first.
    ///
    /// **Prefer this.** An unrecognised `<Dimension Id>` is not rejected by the
    /// portal — the constraint is silently dropped and the whole cube is
    /// returned. Measured on `C_NSO`: one mistyped dimension id turned a
    /// 15-observation request into 251,141 observations and 29 MB, with
    /// `State="Success"` throughout.
    ///
    /// This costs one extra request for the catalogue, which the caller will
    /// usually have cached anyway.
    ///
    /// # Errors
    ///
    /// [`InsError::NotFound`] if the cube does not exist or the selection names
    /// a dimension it does not have; otherwise as [`Self::data`].
    pub async fn checked_data(
        &self,
        catalogue: &Catalogue,
        selection: &Selection,
        period: Option<(&str, &str)>,
    ) -> Result<Series, InsError> {
        let cube = catalogue
            .cubes
            .iter()
            .find(|c| c.id == selection.cube)
            .ok_or_else(|| InsError::NotFound {
                kind: "cube",
                query: selection.cube.clone(),
                suggestions: catalogue
                    .cubes
                    .iter()
                    .take(5)
                    .map(|c| c.id.clone())
                    .collect(),
            })?;

        let available: Vec<String> = cube.dimensions.iter().map(|d| d.id.clone()).collect();
        selection.validate_against(&available)?;
        self.data(selection, period).await
    }
}

/// Escape a value for inclusion in an XML element.
///
/// Ids come from the catalogue rather than from a user, but they are still
/// interpolated into a document sent to a remote service, and an unescaped `<`
/// would silently reshape the request rather than fail.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_client_builds_against_the_plaintext_host() {
        // The allowlist has to permit it and the TLS profile has to expect no
        // TLS; either being wrong makes every call fail.
        let client = InsClient::new().expect("dataportal.ins.tn must be reachable in principle");
        assert_eq!(client.base.scheme(), "http");
        assert!(client.http.tls_profile().is_plaintext());
    }

    #[test]
    fn the_portal_config_is_slower_and_more_patient_than_the_default() {
        // Both directions were measured, and getting either wrong is costly:
        // too fast took the portal down, too impatient turned one 2.3 MB
        // download into five minutes of retries.
        let ins = InsClient::portal_config();
        let default = PortalClientConfig::default();
        assert!(ins.requests_per_second < default.requests_per_second);
        assert!(ins.request_timeout > default.request_timeout);
        assert_eq!(ins.max_response_bytes, default.max_response_bytes);
    }

    #[test]
    fn every_operation_is_a_post_the_http_client_permits() {
        for operation in [
            Operation::GetStructure,
            Operation::GetDimensionElements,
            Operation::GetData,
            Operation::GetDataBorders,
        ] {
            let path = format!("/WebApi/{}", operation.path());
            assert!(
                tn_http::READ_ONLY_POST_PATHS.contains(&path.as_str()),
                "{path} would be refused by the HTTP client"
            );
        }
    }

    #[test]
    fn operation_paths_are_the_measured_ones() {
        assert_eq!(Operation::GetStructure.path(), "GetStructure");
        assert_eq!(
            Operation::GetDimensionElements.path(),
            "GetDimensionElements"
        );
        assert_eq!(Operation::GetData.path(), "GetData");
        assert_eq!(Operation::GetDataBorders.path(), "GetDataBorders");
    }

    #[test]
    fn interpolated_ids_cannot_reshape_the_request() {
        let injected = escape("C_NSO</SourceId><Evil>x</Evil><SourceId>");
        assert!(!injected.contains('<'), "{injected}");
        assert!(injected.contains("&lt;"), "{injected}");
        // And a plain id is untouched.
        assert_eq!(escape("RDS_DICT_INDICATORS_NSO"), "RDS_DICT_INDICATORS_NSO");
    }
}

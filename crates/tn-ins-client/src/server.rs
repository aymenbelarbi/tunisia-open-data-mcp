//! The INS MCP server.
//!
//! Four tools over all four WebApi operations: discovery — which of the 78
//! cubes exists, what each measures, and the exact key and attribution for any
//! of 7,361 indicators — and the observations themselves.
//!
//! `GetData` went unmapped for a long time because the portal answers `Success`
//! with an empty document for any request it does not understand, so eight
//! guessed schemas were indistinguishable from eight empty results. The schema
//! came in the end from the portal's own API page; see [`crate::observations`].
//!
//! Two consequences shape `get_ins_observations`:
//!
//! - An empty result is paired with `GetDataBorders`, because that is the only
//!   way to tell "no data in your window" from "that selection does not exist".
//! - The indicator and region dimensions are resolved from the cube rather than
//!   accepted as arguments. An unrecognised dimension id is not rejected by the
//!   portal — it drops the filter and returns the whole cube, 29 MB on `C_NSO`.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerInfo;
use rmcp::{tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tn_cache::{Cache, CachePolicy, Clock as _, SystemClock, policy::presets};
use tn_mcp_common::{
    Caveat, Provenance, ResultEnvelope, ServerIdentity, ToolErrorKind, ToolFailure,
};
use tn_mcp_security::{Budget, validate};

use crate::catalogue::Catalogue;
use crate::client::{BASE_URL, InsClient};
use crate::elements::{DimensionElements, Match};
use crate::error::InsError;

/// Guidance for the model before its first call.
const INSTRUCTIONS: &str = "\
The National Institute of Statistics (INS) publishes 78 statistical cubes through a \
Prognoz BI platform. This server exposes their catalogue and indicator dictionary.

Three things to know:

1. Indicators are organised as a tree, seven levels deep, and names repeat across \
branches. Always read the `path` on a match — a bare name does not identify an indicator.
2. Every indicator carries its own source attribution, which is returned with it. Quote it \
alongside any figure; some indicators state no source and say so explicitly.
3. get_ins_observations returns the actual figures. An empty result is never ambiguous: \
it says either that the selection has data outside the years you asked for — with the \
years that do exist — or that the selection does not exist at all.

The portal serves no HTTPS, so every response carries a plaintext-transport caveat.";

/// A cube in `list_ins_cubes`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CubeSummary {
    /// Stable id to pass to `describe_ins_cube`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Description as published — **not** repaired, so it may contain mojibake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Dimension ids.
    pub dimensions: Vec<String>,
}

/// The catalogue listing.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CubeList {
    /// How many cubes the portal publishes.
    pub count: usize,
    /// The cubes.
    pub cubes: Vec<CubeSummary>,
}

/// One cube in detail.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CubeDetail {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Published description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Dimensions, with what each is for.
    pub dimensions: Vec<DimensionSummary>,
    /// What can and cannot be done with this cube today.
    pub availability: String,
}

/// A dimension of a cube.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DimensionSummary {
    /// Id, for `search_ins_indicators`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// `indicator`, `region`, `calendar` or `custom`.
    pub kind: String,
    /// When the portal last updated it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_updated: Option<String>,
}

/// A search hit.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IndicatorMatch {
    /// Numeric key.
    pub key: String,
    /// Name.
    pub name: String,
    /// Full path from the top-level theme — what makes the hit identifiable.
    pub path: String,
    /// Whether it is a leaf that plausibly carries numbers.
    pub measurable: bool,
    /// Attribution, as one line.
    pub attribution: String,
    /// Unit of measure, when stated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

impl From<Match> for IndicatorMatch {
    fn from(m: Match) -> Self {
        Self {
            key: m.key,
            name: m.name,
            path: m.path,
            measurable: m.measurable,
            attribution: m.attribution.describe(),
            unit: m.attribution.unit.clone(),
        }
    }
}

/// Indicator search results.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IndicatorSearch {
    /// Cube searched.
    pub cube: String,
    /// Dimension searched.
    pub dimension: String,
    /// Nodes in that dimension.
    pub dimension_size: usize,
    /// Hits, best first.
    pub matches: Vec<IndicatorMatch>,
}

/// Arguments naming a cube.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CubeArgs {
    /// Cube id, such as `C_NSO`. Get one from `list_ins_cubes`.
    pub cube: String,
}

/// Arguments for indicator search.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// Cube id. Defaults to `C_NSO`, the main socio-economic cube.
    #[serde(default)]
    pub cube: Option<String>,
    /// Dimension id. Defaults to the cube's indicator dimension.
    #[serde(default)]
    pub dimension: Option<String>,
    /// What to look for. Accents are ignored, so `irriguee` matches `irriguée`.
    pub query: String,
    /// How many hits to return, 1–50. Defaults to 10.
    #[serde(default)]
    pub limit: Option<u32>,
}

/// Arguments for `get_ins_observations`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ObservationArgs {
    /// Cube id. Defaults to `C_NSO`, the main socio-economic cube.
    #[serde(default)]
    pub cube: Option<String>,
    /// Indicator keys, from `search_ins_indicators`. At least one.
    ///
    /// Keys, not names: names repeat across branches of a seven-level tree, so
    /// a name does not identify an indicator.
    pub indicators: Vec<String>,
    /// Region element key, from `search_ins_indicators` on the region
    /// dimension. Omit for the national total.
    #[serde(default)]
    pub region: Option<String>,
    /// First year, as `yyyy`. Both bounds or neither.
    #[serde(default)]
    pub from_year: Option<String>,
    /// Last year, as `yyyy`. Both bounds or neither.
    #[serde(default)]
    pub to_year: Option<String>,
}

/// What `get_ins_observations` returns.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ObservationResult {
    /// Cube queried.
    pub cube: String,
    /// The dimension the indicator keys were matched against.
    pub indicator_dimension: String,
    /// Whether there is data, and if not, which kind of nothing.
    pub outcome: crate::observations::Outcome,
    /// How many observations the portal returned, before any truncation.
    pub count: usize,
    /// The values.
    pub observations: Vec<crate::observations::Observation>,
}

/// The INS MCP server.
#[derive(Clone)]
pub struct InsMcpServer {
    client: Arc<InsClient>,
    catalogue: Arc<Cache<Catalogue>>,
    dimensions: Arc<Cache<DimensionElements>>,
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
}

impl std::fmt::Debug for InsMcpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InsMcpServer").finish_non_exhaustive()
    }
}

#[tool_router]
impl InsMcpServer {
    /// Build a server.
    ///
    /// # Errors
    ///
    /// [`InsError`] if the HTTP client cannot be built.
    pub fn new() -> Result<Self, InsError> {
        Ok(Self {
            client: Arc::new(InsClient::new()?),
            // The catalogue changes on the scale of months; the runbook allows
            // 24 hours with a long grace period, and this portal's flakiness is
            // exactly what a grace period is for.
            catalogue: Arc::new(Cache::in_memory(presets::ins_catalogue())),
            // Dimensions are large — 2.3 MB for the indicator tree — and just
            // as stable, so they get the same policy rather than being refetched.
            dimensions: Arc::new(Cache::in_memory(CachePolicy::new(
                std::time::Duration::from_secs(24 * 60 * 60),
                std::time::Duration::from_secs(12 * 60 * 60),
            ))),
            metrics: Arc::new(tn_observability::Metrics::new()),
            tool_router: Self::tool_router(),
        })
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// List the statistical cubes.
    #[tool(
        name = "list_ins_cubes",
        description = "List the 78 statistical cubes published by Tunisia's National \
                       Institute of Statistics, with what each one covers. Start here, then \
                       use describe_ins_cube for a cube's dimensions and \
                       search_ins_indicators to find a specific indicator's key."
    )]
    pub async fn list_ins_cubes(&self) -> Result<Json<ResultEnvelope<CubeList>>, ToolFailure> {
        let catalogue = self.catalogue().await?;
        let cubes: Vec<CubeSummary> = catalogue
            .cubes
            .iter()
            .map(|c| CubeSummary {
                id: c.id.clone(),
                name: c.name.clone(),
                description: c.description.clone(),
                dimensions: c.dimensions.iter().map(|d| d.id.clone()).collect(),
            })
            .collect();

        Ok(Json(self.envelope(CubeList {
            count: cubes.len(),
            cubes,
        })))
    }

    /// Describe one cube.
    #[tool(
        name = "describe_ins_cube",
        description = "Describe one INS cube: its dimensions, what each dimension is for, \
                       and what can currently be retrieved from it. Accepts a cube id from \
                       list_ins_cubes; an unknown id returns suggestions rather than an \
                       arbitrary near match."
    )]
    pub async fn describe_ins_cube(
        &self,
        Parameters(args): Parameters<CubeArgs>,
    ) -> Result<Json<ResultEnvelope<CubeDetail>>, ToolFailure> {
        let catalogue = self.catalogue().await?;
        let cube = catalogue.resolve_cube(&args.cube).map_err(to_failure)?;

        let detail = CubeDetail {
            id: cube.id.clone(),
            name: cube.name.clone(),
            description: cube.description.clone(),
            dimensions: cube
                .dimensions
                .iter()
                .map(|d| DimensionSummary {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    kind: format!("{:?}", d.kind).to_lowercase(),
                    last_updated: d.last_updated.clone(),
                })
                .collect(),
            availability: "Fully queryable: search_ins_indicators for keys and attribution, \
                           then get_ins_observations for the values."
                .to_owned(),
        };

        Ok(Json(self.envelope(detail)))
    }

    /// Search a dimension for an indicator.
    #[tool(
        name = "search_ins_indicators",
        description = "Search an INS cube's indicator dictionary by name, ignoring accents. \
                       Returns each hit with its numeric key, its full path through the \
                       indicator tree — names repeat across branches, so the path is what \
                       identifies it — and the source attribution the portal states for it."
    )]
    pub async fn search_ins_indicators(
        &self,
        Parameters(args): Parameters<SearchArgs>,
    ) -> Result<Json<ResultEnvelope<IndicatorSearch>>, ToolFailure> {
        let cube_id = args.cube.as_deref().unwrap_or("C_NSO");
        let catalogue = self.catalogue().await?;
        let cube = catalogue.resolve_cube(cube_id).map_err(to_failure)?;

        let dimension_id = match args.dimension.as_deref() {
            Some(id) => id.to_owned(),
            None => cube
                .indicator_dimension()
                .map(|d| d.id.clone())
                .ok_or_else(|| {
                    ToolFailure::new(
                        ToolErrorKind::UnsupportedResource,
                        format!(
                            "cube `{}` has no indicator dimension; its dimensions are {}",
                            cube.id,
                            cube.dimensions
                                .iter()
                                .map(|d| d.id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )
                })?,
        };

        let elements = self.dimension(&cube.id, &dimension_id).await?;
        let limit = args.limit.unwrap_or(10).clamp(1, 50) as usize;
        let matches: Vec<IndicatorMatch> = elements
            .search(&args.query, limit)
            .into_iter()
            .map(Into::into)
            .collect();

        let mut envelope = self.envelope(IndicatorSearch {
            cube: cube.id.clone(),
            dimension: dimension_id,
            dimension_size: elements.len(),
            matches,
        });

        if envelope.data.matches.is_empty() {
            let size = envelope.data.dimension_size;
            envelope = envelope.with_caveat(Caveat::PartialCoverage {
                detail: format!(
                    "nothing in the {size} nodes of this dimension matched `{}`; the search \
                     is substring-based, so try a shorter or more common term",
                    args.query
                ),
            });
        }
        Ok(Json(envelope))
    }

    /// Return the actual numbers.
    #[tool(
        name = "get_ins_observations",
        description = "Fetch observation values for one or more INS indicators, optionally \
                       narrowed to a region and a range of years. Get the indicator key from \
                       search_ins_indicators first. An empty result is never ambiguous: it \
                       reports either that data exists outside the years requested — naming \
                       the years that do exist — or that the selection has no data at all."
    )]
    pub async fn get_ins_observations(
        &self,
        Parameters(args): Parameters<ObservationArgs>,
    ) -> Result<Json<ResultEnvelope<ObservationResult>>, ToolFailure> {
        let catalogue = self.catalogue().await?;
        let cube_id = args.cube.as_deref().unwrap_or("C_NSO");
        let cube = catalogue
            .cubes
            .iter()
            .find(|c| c.id == cube_id)
            .ok_or_else(|| {
                ToolFailure::new(ToolErrorKind::NotFound, format!("no cube `{cube_id}`"))
                    .suggesting("Call `list_ins_cubes` for the 78 real cube ids.")
            })?;

        // The indicator dimension is resolved from the cube rather than taken
        // from the caller: an unrecognised dimension id is not rejected by the
        // portal, it drops the filter and returns the whole cube — 29 MB on
        // C_NSO. Not something a tool argument should be able to reach.
        let indicator_dimension = cube
            .indicator_dimension()
            .map(|d| d.id.clone())
            .ok_or_else(|| {
                ToolFailure::new(
                    ToolErrorKind::UnsupportedResource,
                    format!("cube `{cube_id}` has no indicator dimension"),
                )
            })?;

        let mut selection = crate::observations::Selection::new(&cube.id);
        for indicator in &args.indicators {
            selection = selection.with(&indicator_dimension, indicator);
        }
        if let Some(region) = args.region.as_deref().filter(|r| !r.is_empty()) {
            let region_dimension = cube
                .dimensions
                .iter()
                .find(|d| matches!(d.kind, crate::catalogue::DimensionKind::Region))
                .map(|d| d.id.clone())
                .ok_or_else(|| {
                    ToolFailure::new(
                        ToolErrorKind::UnsupportedResource,
                        format!("cube `{cube_id}` has no region dimension to filter on"),
                    )
                })?;
            selection = selection.with(region_dimension, region);
        }

        // Belt and braces: the dimensions above came from the cube, so this
        // cannot fail today. It is here because the consequence of it ever
        // failing is a 29 MB response, and a check that costs nothing is worth
        // keeping between the caller and that.
        let available: Vec<String> = cube.dimensions.iter().map(|d| d.id.clone()).collect();
        selection.validate_against(&available).map_err(to_failure)?;

        let period = match (args.from_year.as_deref(), args.to_year.as_deref()) {
            (Some(from), Some(to)) => Some((from, to)),
            // A half-open range is a request for everything: sending only one
            // bound would silently become a point query.
            _ => None,
        };

        let series = self
            .client
            .data(&selection, period)
            .await
            .map_err(to_failure)?;

        // One extra request, and only when there is nothing to report. It buys
        // the difference between "widen your window" and "that indicator does
        // not exist", which the model cannot infer from an empty result.
        let outcome = if series.is_empty() {
            let borders = self
                .client
                .data_borders(&selection)
                .await
                .map_err(to_failure)?;
            series.interpret(&borders)
        } else {
            crate::observations::Outcome::Data
        };

        let budget = Budget::default();
        let returned = series.observations.len().min(budget.max_rows);
        let truncated = returned < series.observations.len();

        let result = ObservationResult {
            cube: cube.id.clone(),
            indicator_dimension,
            outcome: outcome.clone(),
            count: series.observations.len(),
            observations: series.observations.into_iter().take(returned).collect(),
        };

        let mut envelope = self.envelope(result);
        match &outcome {
            crate::observations::Outcome::Data => {}
            crate::observations::Outcome::OutsideRange {
                available_from,
                available_to,
            } => {
                envelope = envelope.with_caveat(Caveat::PartialCoverage {
                    detail: format!(
                        "this selection has data from {available_from} to {available_to}, \
                         which does not overlap the years requested"
                    ),
                });
            }
            crate::observations::Outcome::NoSuchSelection => {
                envelope = envelope.with_caveat(Caveat::PartialCoverage {
                    detail: "this selection has no data at any period; the indicator key may \
                             be a grouping node rather than a measurable leaf"
                        .to_owned(),
                });
            }
        }
        if truncated {
            envelope = envelope.with_caveat(Caveat::Truncated {
                returned,
                limit: budget.max_rows,
            });
        }
        Ok(Json(envelope))
    }

    /// The catalogue, fetched once and cached.
    async fn catalogue(&self) -> Result<Catalogue, ToolFailure> {
        let key = validate::cache_key("ins-catalogue")
            .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, e.to_string()))?;
        let client = Arc::clone(&self.client);
        let hit = self
            .catalogue
            .get_or_refresh(&key, || async move { client.structure().await })
            .await
            .map_err(to_failure)?;
        Ok(hit.value)
    }

    /// One dimension's elements, fetched once and cached.
    async fn dimension(
        &self,
        cube_id: &str,
        dimension_id: &str,
    ) -> Result<DimensionElements, ToolFailure> {
        // Ids come from the catalogue, but they become a cache filename, so
        // they are validated rather than trusted.
        let key = validate::cache_key(&format!("ins-dim-{cube_id}-{dimension_id}"))
            .map_err(|e| ToolFailure::new(ToolErrorKind::InvalidArguments, e.to_string()))?;

        let client = Arc::clone(&self.client);
        let (cube, dim) = (cube_id.to_owned(), dimension_id.to_owned());
        let hit = self
            .dimensions
            .get_or_refresh(&key, || async move {
                client.dimension_elements(&cube, &dim).await
            })
            .await
            .map_err(to_failure)?;

        // An unknown dimension id is not an upstream error — it returns an
        // empty dimension with a success status. Saying so beats returning
        // "no matches" for a dimension that does not exist.
        if hit.value.is_empty() {
            return Err(ToolFailure::new(
                ToolErrorKind::NotFound,
                format!(
                    "dimension `{dimension_id}` on cube `{cube_id}` returned no elements; \
                     the portal reports success for unknown dimension ids, so this usually \
                     means the id is wrong"
                ),
            )
            .suggesting("Call `describe_ins_cube` for this cube's real dimension ids."));
        }
        Ok(hit.value)
    }

    /// Wrap a result with provenance and the caveats every INS answer carries.
    fn envelope<T>(&self, data: T) -> ResultEnvelope<T> {
        ResultEnvelope::new(
            data,
            Provenance::new("ins", SystemClock.now_unix()).from_url(BASE_URL),
        )
        .with_caveat(Caveat::PlaintextTransport {
            host: "dataportal.ins.tn".to_owned(),
        })
    }
}

/// Map a client error onto the tool taxonomy.
fn to_failure(error: InsError) -> ToolFailure {
    let message = error.to_string();
    let kind = match &error {
        InsError::Http(_) => ToolErrorKind::PortalUnavailable,
        InsError::NotFound { .. } => ToolErrorKind::NotFound,
        InsError::PortalStatus { .. } | InsError::Malformed { .. } => {
            ToolErrorKind::UpstreamRejected
        }
        // A DTD from this portal means it is compromised or re-platformed.
        // Neither is the caller's problem, and neither is retryable.
        InsError::DtdRefused { .. } => ToolErrorKind::UpstreamRejected,
    };

    let failure = ToolFailure::new(kind, message);
    if matches!(error, InsError::Http(_)) {
        failure.suggesting(
            "The INS portal is intermittently slow and rate-sensitive. Wait and retry \
             rather than repeating immediately.",
        )
    } else {
        failure
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for InsMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerIdentity::new("tn-ins-mcp", env!("CARGO_PKG_VERSION"))
            .with_title("Tunisia statistics (INS)")
            .with_instructions(INSTRUCTIONS)
            .into_server_info()
    }

    /// Defined by hand so the call is timed, counted and correlated; see
    /// [`tn_mcp_common::dispatch`]. `#[tool_handler]` skips generating this
    /// when the impl already has it.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        tn_mcp_common::dispatch("tn-ins-mcp", &self.metrics, &self.tool_router, call).await
    }
}

impl InsMcpServer {
    /// The tools this server advertises, for introspection and conformance tests.
    ///
    /// Sorted by name, because `ToolRouter::list_all` sorts — a property the
    /// conformance suite pins rather than assumes.
    #[must_use]
    pub fn tool_router_surface(&self) -> Vec<rmcp::model::Tool> {
        self.tool_router.list_all()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_tool_catalog_is_sorted_and_every_tool_has_a_schema() {
        let server = InsMcpServer::new().expect("server");
        let tools = server.tool_router.list_all();

        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "tools/list must be sorted");

        for tool in &tools {
            assert!(
                tool.output_schema.is_some(),
                "{} has no output schema",
                tool.name
            );
        }
    }

    #[test]
    fn the_observation_tool_is_advertised() {
        // It was deliberately absent while `GetData` was unmapped, on the
        // grounds that a tool which always returns nothing is worse than none.
        // Now that the schema is known, its absence would be the bug.
        let server = InsMcpServer::new().expect("server");
        let names: Vec<String> = server
            .tool_router
            .list_all()
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        assert!(
            names.iter().any(|n| n == "get_ins_observations"),
            "expected an observation tool, got {names:?}"
        );
        assert_eq!(names.len(), 4, "{names:?}");
    }

    #[test]
    fn the_instructions_teach_the_three_traps_before_the_first_call() {
        let info = InsMcpServer::new().expect("server").get_info();
        let instructions = info.instructions.expect("instructions");
        assert!(instructions.contains("path"), "paths identify indicators");
        assert!(
            instructions.contains("attribution"),
            "attribution is required"
        );
        // The trap that replaced "observations are unavailable": an empty
        // result has two meanings, and a model that assumes the wrong one
        // reports missing data where there is none.
        assert!(
            instructions.contains("never ambiguous"),
            "the model must be told an empty result is diagnosable"
        );
    }

    #[test]
    fn transport_errors_are_readable_and_retryable() {
        let failure = to_failure(InsError::Http(tn_http::HttpError::UpstreamServerError {
            host: "dataportal.ins.tn".to_owned(),
            status: 503,
            attempts: 5,
        }));
        assert_eq!(failure.kind(), ToolErrorKind::PortalUnavailable);
        assert!(failure.kind().is_retryable());
        assert!(!failure.kind().is_protocol_error());
    }

    #[test]
    fn a_dtd_is_reported_as_an_upstream_problem_and_not_retried() {
        let failure = to_failure(InsError::DtdRefused {
            operation: "GetStructure",
        });
        assert_eq!(failure.kind(), ToolErrorKind::UpstreamRejected);
        assert!(!failure.kind().is_retryable());
    }
}

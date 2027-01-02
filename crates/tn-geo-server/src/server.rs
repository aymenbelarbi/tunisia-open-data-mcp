//! The geography MCP server: its tools, and what it tells a client about itself.

use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use tn_cache::{Clock, SystemClock};
use tn_mcp_common::{FieldClass, ResultEnvelope, ServerIdentity, ToolFailure};

use crate::areas::{self, AreasFound, FindAreasArgs};
use crate::containing::{self, ContainingAreas, ContainingArgs};
use crate::documents::{self, AreaFetchArgs, AreaSearchArgs};
use crate::features::{self, FeaturesFound, FindFeaturesArgs};
use crate::grids::{self, GridValues, ReadGridArgs};
use crate::layers::{self, LayerList, ListLayersArgs};
use crate::publishers::{Publishers, StandIn};

/// The program's name.
pub(crate) const SERVER: &str = "tn-geo-mcp";

const INSTRUCTIONS: &str = "\
The geography of Tunisia: its governorates, delegations and sectors by name or code, the unit a \
point is in, and places and zones that public bodies map.

`find_administrative_areas` turns a name into the statistics institute's code, and lists what is \
inside a governorate or a delegation. Names are in French and Arabic: translate an English one \
first. Codes are two digits for a governorate, four for a delegation and six for a sector, and \
begin with the code of the unit above. ISO 3166-2 numbers the governorates differently: the digits \
of `TN-61`, Sfax, are those of Gafsa in the institute's list. Many sectors share a name; when \
`ambiguous` is true, ask which is meant.

`find_containing_areas` takes a latitude and a longitude. Within 1 km of a border it lists the units \
on both sides: name them all.

`find_geographic_features` finds schools, hill lakes, oil and gas permits, earthquakes and other \
things of one category near a point, inside a unit or by name. It reads every layer of the category \
and merges nothing, so one place can come twice. A layer without a record of a place does not show \
that nothing is there.

`read_grid_values` reads one layer at one point: height, rain by month, vegetation, water, land \
cover, soil and others. It gives the value of a single cell, whose side is `cell_metres`, and works \
out no total, mean or trend. `absent` means that there is no value, and never 0.

`list_geographic_layers` says what this server reads, from whom, of what date and where it has \
records.

Each record names its source in `source_id`, and `sources` gives the publisher, the edition and the \
line to cite. `national` means that a Tunisian public body answers for the content, `external` that \
somebody else does. `evidence` says how it was obtained: a register, a measurement, a satellite, a \
model. The outlines of the units are `external`: say that they are the World Bank's.

This server does not turn an address into a point, does not plan a route and knows nothing of land \
parcels or their owners. Give any count with its edition or date.

Current view only: each answer holds what the publisher gives today or the edition it names. There \
are no revision, validity-period or as-known-at queries; keep the answer envelope if you need to \
reproduce a result.";

/// The fields of an answer that are not the publisher's own values, per tool, for the inventory of
/// the conformance suite.
#[must_use]
pub fn derived_field_inventory() -> Vec<(&'static str, &'static str, FieldClass)> {
    let of = |tool: &'static str, fields: &'static [(&'static str, FieldClass)]| {
        fields
            .iter()
            .map(move |(path, class)| (tool, *path, *class))
    };
    of("find_administrative_areas", areas::FIELD_CLASSES)
        .chain(of("find_containing_areas", containing::FIELD_CLASSES))
        .chain(of("find_geographic_features", features::FIELD_CLASSES))
        .chain(of("read_grid_values", grids::FIELD_CLASSES))
        .collect()
}

/// The server.
#[derive(Debug, Clone)]
pub struct GeoMcpServer {
    metrics: Arc<tn_observability::Metrics>,
    /// The publishers' services and files of places and zones.
    features: features::store::Store,
    /// The publishers' grids.
    grids: grids::store::Store,
    tool_router: ToolRouter<Self>,
    /// The tools as clients see them, built once.
    surface: tn_mcp_common::surface::AdvertisedTools,
}

impl Default for GeoMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl GeoMcpServer {
    /// The server. Its tables are part of the program, and nothing is asked of a publisher until
    /// a tool needs it, so nothing can fail here.
    #[must_use]
    pub fn new() -> Self {
        Self::assemble(Arc::new(SystemClock), None)
    }

    /// The server with one address in place of every publisher, such as a copy of their answers
    /// on a local socket, and with its caches aging on `clock`.
    #[doc(hidden)]
    #[must_use]
    pub fn over(stand_in: url::Url, clock: Arc<dyn Clock>) -> Self {
        Self::over_with_relay(stand_in, None, clock)
    }

    /// As [`Self::over`], with a relay to ask when that address does not answer.
    #[doc(hidden)]
    #[must_use]
    pub fn over_with_relay(
        address: url::Url,
        relay: Option<Arc<tn_http::Relay>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::assemble(clock, Some(StandIn { address, relay }))
    }

    fn assemble(clock: Arc<dyn Clock>, stand_in: Option<StandIn>) -> Self {
        let metrics = Arc::new(tn_observability::Metrics::new());
        let publishers = Publishers::new(Arc::clone(&metrics), stand_in);
        Self {
            features: features::store::Store::new(publishers.clone(), &metrics, Arc::clone(&clock)),
            grids: grids::store::Store::new(publishers, &metrics, clock),
            metrics,
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
        }
    }

    /// This server's counters.
    #[must_use]
    pub fn metrics(&self) -> &Arc<tn_observability::Metrics> {
        &self.metrics
    }

    /// Units by name or code.
    #[tool(
        name = "find_administrative_areas",
        title = "Find a governorate, delegation or sector by name or code",
        annotations(
            title = "Find a governorate, delegation or sector by name or code",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Finds a governorate, a delegation or a sector of Tunisia by its name, in \
            French or Arabic, or by its code, and lists the delegations of a governorate or the \
            sectors of a delegation. Gives the code of the statistics institute, both names, the \
            units above it and, for a delegation created since 2015, the decree. The list is that \
            of the 2024 census. Not for figures about a place, and not for a point: the unit that \
            holds a latitude and longitude is found with `find_containing_areas`."
    )]
    pub async fn find_administrative_areas(
        &self,
        Parameters(args): Parameters<FindAreasArgs>,
    ) -> Result<Json<ResultEnvelope<AreasFound>>, ToolFailure> {
        areas::find(&args).map(Json)
    }

    /// The units a point is in.
    #[tool(
        name = "find_containing_areas",
        title = "Find the governorate and delegation a point is in",
        annotations(
            title = "Find the governorate and delegation a point is in",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Says which governorate and delegation of Tunisia hold a point given by \
            latitude and longitude, according to outlines that the World Bank publishes. Within 1 \
            km of a border it lists the units on both sides and picks none; a point at sea gets \
            the nearest one, named as such. Not for an address or the name of a place, which it \
            does not turn into a point, and not for a legal limit. The unit behind a name or a \
            code is found with `find_administrative_areas`."
    )]
    pub async fn find_containing_areas(
        &self,
        Parameters(args): Parameters<ContainingArgs>,
    ) -> Result<Json<ResultEnvelope<ContainingAreas>>, ToolFailure> {
        containing::find(&args).map(Json)
    }

    /// What a publisher maps.
    #[tool(
        name = "find_geographic_features",
        title = "Find mapped places and zones near a point, in a unit or by name",
        annotations(
            title = "Find mapped places and zones near a point, in a unit or by name",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Finds what public bodies map in Tunisia, one `category` at a time: near a \
            point, inside a governorate or a delegation, or by words of a name. Schools, hill \
            lakes, rainfall stations, libraries, oil and gas permits, sea zones, earthquakes, \
            burnt areas; for the city of Sousse also streets, quarters and public facilities. \
            Gives the name, a position, the distance, what the publisher says of it, and the \
            source. Every layer of the category is read and nothing is merged. Not for an \
            address, a route or a land parcel. The unit a point is in is found with \
            `find_containing_areas`, and what each layer lacks with `list_geographic_layers`."
    )]
    pub async fn find_geographic_features(
        &self,
        Parameters(args): Parameters<FindFeaturesArgs>,
    ) -> Result<Json<ResultEnvelope<FeaturesFound>>, ToolFailure> {
        features::find(&self.features, &args).await.map(Json)
    }

    /// What a grid holds at a point.
    #[tool(
        name = "read_grid_values",
        title = "Read height, rain, land cover and other values at a point",
        annotations(
            title = "Read height, rain, land cover and other values at a point",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = true
        ),
        description = "Reads one layer at one point of Tunisia, from the publisher's own grid: \
            height of the ground, depth of the sea, monthly rain since 1981, vegetation, water, \
            land cover, tree loss, evapotranspiration, soil or modelled population. \
            Gives the value of the one cell that holds the point, its unit or class, the month or \
            year, and the file it is from; an empty cell is `absent` and never 0. Not a total or \
            a mean of an area, not a picture, and nothing outside Tunisia. The size of a cell is \
            not its accuracy. Places and zones are found with `find_geographic_features`, and \
            what each layer holds is said by `list_geographic_layers`."
    )]
    pub async fn read_grid_values(
        &self,
        Parameters(args): Parameters<ReadGridArgs>,
    ) -> Result<Json<ResultEnvelope<GridValues>>, ToolFailure> {
        grids::values_at(&self.grids, &args).await.map(Json)
    }

    /// What this server holds.
    #[tool(
        name = "list_geographic_layers",
        title = "List the geographic layers this server reads",
        annotations(
            title = "List the geographic layers this server reads",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Lists the geographic layers of this server: what each holds, where it has \
            records and how many, who publishes it, its edition, the terms its publisher states, \
            what it cannot tell, and the tool that answers from it. Asks no publisher. Not a \
            catalogue of every map of Tunisia, and not the records themselves: the places and \
            zones of a layer are found with `find_geographic_features`."
    )]
    pub async fn list_geographic_layers(
        &self,
        Parameters(args): Parameters<ListLayersArgs>,
    ) -> Result<Json<ResultEnvelope<LayerList>>, ToolFailure> {
        Ok(Json(layers::list(&args, self.features.now())))
    }

    /// The units that answer to a name, for a client that can call nothing richer.
    #[tool(
        name = "search",
        title = "Search the units of Tunisia",
        annotations(
            title = "Search the units of Tunisia",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Use this one-argument search only if your client can call just `search` and \
            `fetch`; otherwise use `find_administrative_areas`, which returns more. Finds the \
            governorates, delegations and sectors of Tunisia that carry a French or Arabic name or \
            a code, and returns them with ids that `fetch` reads. Not for data about a place."
    )]
    pub async fn search(
        &self,
        Parameters(args): Parameters<AreaSearchArgs>,
    ) -> Result<Json<tn_mcp_common::SearchHits>, ToolFailure> {
        Ok(Json(documents::search(&args)))
    }

    /// One unit that `search` found.
    #[tool(
        name = "fetch",
        title = "Fetch a unit that `search` found",
        annotations(
            title = "Fetch a unit that `search` found",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Reads one governorate, delegation or sector returned by `search`, as text: \
            its names, its codes, the units above it, those inside it and, for a delegation \
            created since 2015, the decree. Takes an `id` from a `search` result, copied exactly. \
            Not for a name or a code: an id that was guessed is refused."
    )]
    pub async fn fetch(
        &self,
        Parameters(args): Parameters<AreaFetchArgs>,
    ) -> Result<Json<tn_mcp_common::FetchedDocument>, ToolFailure> {
        documents::fetch(&args).map(Json)
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for GeoMcpServer {
    /// Written by hand, as in every program of the family: a client is served the schemas the
    /// conformance suite checks, with cache hints that say the list does not change.
    async fn list_tools(
        &self,
        request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        // One page and no cursor issued, so any cursor is invalid (#529).
        rmcp::handler::server::common::reject_cursor(request.as_ref())?;
        Ok(tn_mcp_common::named(
            tn_mcp_common::tool_list(self.tool_router_surface()),
            context.protocol_version().as_ref(),
            || self.get_info(),
        ))
    }

    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        self.advertised_tools()
            .iter()
            .find(|tool| tool.name == name)
            .cloned()
    }

    /// With the cache hints of `tools/list`, so a client does not ask again on each connection.
    async fn discover(
        &self,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::DiscoverResult, rmcp::ErrorData> {
        Ok(tn_mcp_common::discovery(
            self.supported_protocol_versions(),
            self.get_info(),
        ))
    }

    /// The empty filter, whatever was asked for: nothing changes while this runs (ADR-0020).
    fn accepted_subscription_filter(
        &self,
        _requested: &rmcp::model::SubscriptionFilter,
    ) -> Option<rmcp::model::SubscriptionFilter> {
        Some(rmcp::model::SubscriptionFilter::default())
    }

    /// Nothing will be sent, so the subscription is ended at once (ADR-0020, #541).
    async fn listen(
        &self,
        context: rmcp::service::SubscriptionContext,
    ) -> Result<(), rmcp::ErrorData> {
        tn_mcp_common::announce_end(&context).await;
        Ok(())
    }

    fn get_info(&self) -> ServerConfig {
        ServerIdentity::new(SERVER, env!("CARGO_PKG_VERSION"))
            .with_title("Geography of Tunisia")
            .with_description(
                "Read-only access to the geography of Tunisia: governorates, delegations and sectors \
                 by name or code, the unit a point is in, and places and zones that public bodies \
                 map, each answer with its sources.",
            )
            .with_instructions(INSTRUCTIONS)
            .into_server_info()
    }

    /// Through [`tn_mcp_common::dispatch`], which times, counts and bounds every call.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let revision = context.protocol_version();
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        let answered =
            tn_mcp_common::dispatch(SERVER, &self.metrics, &self.tool_router, call).await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

impl GeoMcpServer {
    /// The tools as a client receives them, sorted by name.
    #[must_use]
    pub fn tool_router_surface(&self) -> Vec<rmcp::model::Tool> {
        self.advertised_tools().to_vec()
    }

    /// Built on first use and shared by every clone: a list costs too much to build per call
    /// (#479).
    fn advertised_tools(&self) -> &[rmcp::model::Tool] {
        self.surface.get_or_build(|| {
            self.tool_router
                .list_all()
                .into_iter()
                .map(tn_mcp_common::advertised)
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    /// The three words each claim more than a World Bank outline supports (#747).
    #[test]
    fn the_description_of_containment_claims_no_more_than_the_outlines_support() {
        let tools = GeoMcpServer::new().tool_router_surface();
        let tool = tools
            .iter()
            .find(|t| t.name == "find_containing_areas")
            .expect("the tool");
        let said = serde_json::to_string(tool)
            .expect("a tool serialises")
            .to_lowercase();
        for word in ["geocod", "official boundar", "current"] {
            assert!(!said.contains(word), "the tool says `{word}`");
        }
    }

    /// A tool that asks a publisher says so in its hints, and every description says what its
    /// tool is not for.
    #[test]
    fn the_tools_say_whether_they_ask_a_publisher_and_what_they_are_not_for() {
        for tool in GeoMcpServer::new().tool_router_surface() {
            let hints = tool.annotations.as_ref().expect("annotations");
            let asks =
                ["find_geographic_features", "read_grid_values"].contains(&tool.name.as_ref());
            assert_eq!(hints.open_world_hint, Some(asks), "{}", tool.name);
            let description = tool.description.as_deref().unwrap_or_default();
            assert!(description.contains("Not "), "{}", tool.name);
        }
    }
}

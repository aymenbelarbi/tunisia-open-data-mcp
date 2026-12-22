//! `tn-conformance-fixture`: the diagnostic tools the official conformance suite calls,
//! served by the shared code the eight programs are built on. Test-only, never shipped.
//!
//! # Why it exists
//!
//! The official suite (`@modelcontextprotocol/conformance`) checks tool calls by calling
//! tools with fixed names: `test_simple_text`, `test_error_handling`,
//! `test_tool_with_progress` and, at the 2026-07-28 revision, `test_logging_tool`. The
//! eight programs serve Tunisian open data and have no such tools, so against them those
//! checks can only report that the tool is missing. This program has those tools and
//! nothing else of its own, so the same checks run against the code paths the programs
//! share:
//!
//! - start-up and both transports through [`tn_mcp_remote::run`], as every program's `main`;
//! - `tools/list` and `server/discover` through [`tn_mcp_common::tool_list`],
//!   [`tn_mcp_common::advertised`] and [`tn_mcp_common::discovery()`];
//! - every call through the shared dispatch, [`tn_mcp_common::dispatch_paced`]: the
//!   argument checks, the call counters, the response budget and the progress heartbeat;
//! - the error result through [`tn_mcp_common::ToolFailure`].
//!
//! `tests/official-conformance/run.sh` starts it beside the eight programs, and
//! `docs/07-reference/OFFICIAL-CONFORMANCE-RUN.md` records what the suite reported.
//!
//! # What it serves, and what it leaves out
//!
//! Only what the eight programs also have: a text result, an error result and progress
//! notifications. It declares the `tools` capability alone. It has no prompts, no
//! resources, no logging, no completions, no sampling, no elicitation and no image or
//! audio content, because no program has them, and a fixture that had them would say
//! nothing about the programs.
//!
//! # Where it differs from the suite's own description of the tools
//!
//! The suite's scenario descriptions give each tool's answer. Two answers here keep the
//! family's form instead, since that form is what is under test, and both pass the checks:
//!
//! - `test_error_handling` answers with `isError: true` and one text block holding the
//!   family's error object, whose `message` is the sentence the suite names. The suite
//!   describes the bare sentence as the text.
//! - `test_tool_with_progress` sends the family's heartbeat: one notification per
//!   interval, `progress` counting 1, 2, 3 and a `message`, with no `total`. The suite
//!   describes 0, 50 and 100 of a total of 100. Its check asks for at least three
//!   notifications carrying the token, whose values do not decrease.
//!
//! # Why it cannot ship or be counted
//!
//! It is a binary of `tn-conformance`, which is `publish = false` and is not under
//! `servers/`. `scripts/package-release.sh` packages the programs it finds in
//! `servers/*/Cargo.toml`, so this one is in no archive. It is not in `surfaces()`, so its
//! tools are not in `tests/conformance/golden/tool-surface.txt` and the tool and program
//! counts do not see it. `tests/conformance/tests/official_conformance.rs` holds each of
//! those statements.

use std::sync::Arc;
use std::time::Duration;

use rmcp::ServerHandler;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::ServerConfig;
use rmcp::{tool, tool_handler, tool_router};
use tn_mcp_common::{Pacing, ServerIdentity, ToolErrorKind, ToolFailure};

/// The name this program logs, counts calls under and answers `--version` with.
const NAME: &str = "tn-conformance-fixture";

/// The text `test_simple_text` returns: the sentence the suite's scenario gives.
const SIMPLE_TEXT: &str = "This is a simple text response for testing.";

/// The message of the failure `test_error_handling` returns: the sentence the suite's
/// scenario gives.
const INTENTIONAL_ERROR: &str = "This tool intentionally returns an error for testing";

/// How often `test_tool_with_progress` reports: the 50 ms the suite's scenario waits
/// between two notifications. The programs report every five seconds
/// ([`tn_mcp_common::progress::PROGRESS_EVERY`]) through the same heartbeat.
const PROGRESS_EVERY: Duration = Duration::from_millis(50);

/// How long `test_tool_with_progress` runs: eight intervals, where the suite's check needs
/// three notifications. The margin is for a machine that is busy, since a heartbeat that
/// is late is delayed, not doubled.
const PROGRESS_RUN: Duration = Duration::from_millis(400);

/// What a model is told before it calls anything.
const INSTRUCTIONS: &str = "A test fixture for the official MCP conformance suite. It serves \
    the suite's diagnostic tools and no data. It is not part of any release.";

/// The fixture server: the suite's diagnostic tools over the family's shared dispatch.
#[derive(Clone)]
struct ConformanceFixture {
    metrics: Arc<tn_observability::Metrics>,
    tool_router: ToolRouter<Self>,
    /// The advertised tools, computed once and shared by every clone, as in the programs.
    surface: tn_mcp_common::surface::AdvertisedTools,
}

impl std::fmt::Debug for ConformanceFixture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConformanceFixture").finish_non_exhaustive()
    }
}

#[tool_router]
impl ConformanceFixture {
    /// Build the fixture. Nothing can fail: it has no client and no cache.
    fn new() -> Self {
        Self {
            metrics: Arc::new(tn_observability::Metrics::new()),
            tool_router: Self::tool_router(),
            surface: tn_mcp_common::surface::AdvertisedTools::default(),
        }
    }

    /// The text result of the suite's `tools-call-simple-text` scenario.
    #[tool(
        name = "test_simple_text",
        title = "Return a fixed text",
        annotations(
            title = "Return a fixed text",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Conformance fixture. Takes no arguments and returns one fixed sentence as text."
    )]
    async fn test_simple_text(&self) -> String {
        SIMPLE_TEXT.to_owned()
    }

    /// The error result of the suite's `tools-call-error` scenario.
    ///
    /// A tool error, shaped by [`ToolFailure`] like every failure a program reports. The
    /// kind is one of the kinds the family answers as a result with `isError: true`, all
    /// of which take the same path; this one is not retryable and names no portal.
    #[tool(
        name = "test_error_handling",
        title = "Return a tool error",
        annotations(
            title = "Return a tool error",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Conformance fixture. Takes no arguments and always answers with a tool error (`isError: true`)."
    )]
    async fn test_error_handling(&self) -> Result<String, ToolFailure> {
        Err(ToolFailure::new(
            ToolErrorKind::UnsupportedResource,
            INTENTIONAL_ERROR,
        ))
    }

    /// The running call of the suite's `tools-call-with-progress` scenario.
    ///
    /// It only waits. The notifications are the shared heartbeat's, sent by the dispatch
    /// to a request that carried a progress token and to no other.
    #[tool(
        name = "test_tool_with_progress",
        title = "Run long enough to report progress",
        annotations(
            title = "Run long enough to report progress",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Conformance fixture. Takes no arguments, runs for 400 ms and returns text. A request \
            that carries a progress token is sent a progress notification every 50 ms while it runs."
    )]
    async fn test_tool_with_progress(&self) -> String {
        tn_mcp_common::progress::phase("Waiting, as the conformance scenario asks");
        tokio::time::sleep(PROGRESS_RUN).await;
        format!(
            "Ran for {} ms. Progress was reported every {} ms to a request that carried a progress token.",
            PROGRESS_RUN.as_millis(),
            PROGRESS_EVERY.as_millis()
        )
    }

    /// The call the suite's `server-stateless` scenario makes to see that no log message
    /// is sent to a request that set no log level.
    ///
    /// It returns text and sends nothing else: no program in this family sends
    /// `notifications/message`, whatever the request asks.
    #[tool(
        name = "test_logging_tool",
        title = "Return text and send no log message",
        annotations(
            title = "Return text and send no log message",
            read_only_hint = true,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        ),
        description = "Conformance fixture. Takes no arguments and returns text. It sends no log notification: \
            this server never sends `notifications/message`."
    )]
    async fn test_logging_tool(&self) -> String {
        "Done. No log notification was sent: this server never sends `notifications/message`."
            .to_owned()
    }

    /// The tools as a client is shown them: the router's list through
    /// [`tn_mcp_common::advertised`], built on first use and kept, as in the programs.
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

#[tool_handler(router = self.tool_router)]
impl ServerHandler for ConformanceFixture {
    /// The advertised tools with the cache hints [`tn_mcp_common::tool_list`] adds, as
    /// every program answers `tools/list`.
    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        Ok(tn_mcp_common::named(
            tn_mcp_common::tool_list(self.advertised_tools().to_vec()),
            context.protocol_version().as_ref(),
            || self.get_info(),
        ))
    }

    /// One advertised tool, for a client that fetches a tool instead of listing.
    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        self.advertised_tools()
            .iter()
            .find(|tool| tool.name == name)
            .cloned()
    }

    /// `server/discover` with the same cache hints as `tools/list`, as in the programs.
    async fn discover(
        &self,
        _context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::DiscoverResult, rmcp::ErrorData> {
        Ok(tn_mcp_common::discovery(
            self.supported_protocol_versions(),
            self.get_info(),
        ))
    }

    /// The `tools` capability and nothing else, through [`ServerIdentity`].
    fn get_info(&self) -> ServerConfig {
        ServerIdentity::new(NAME, env!("CARGO_PKG_VERSION"))
            .with_title("Conformance fixture")
            .with_description(
                "A test-only server with the diagnostic tools of the official MCP conformance suite.",
            )
            .with_instructions(INSTRUCTIONS)
            .into_server_info()
    }

    /// Every call through the shared dispatch, so it is checked, timed, counted and
    /// bounded as a program's is. The one difference is the heartbeat's interval: 50 ms
    /// here, through the parameter [`tn_mcp_common::dispatch_paced`] has for it.
    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        let revision = context.protocol_version();
        let call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        let pacing = Pacing {
            progress_every: PROGRESS_EVERY,
            ..Pacing::default()
        };
        let answered =
            tn_mcp_common::dispatch_paced(NAME, &self.metrics, &self.tool_router, call, pacing)
                .await?;
        Ok(tn_mcp_common::named(answered, revision.as_ref(), || {
            self.get_info()
        }))
    }
}

/// Start as the programs start: answer `--version` or `--help`, install logging, then
/// serve over stdio, or over Streamable HTTP when `TN_MCP_TRANSPORT=http`.
#[tokio::main]
async fn main() -> Result<(), tn_mcp_remote::StartupError> {
    if tn_mcp_remote::answer_info_flag(
        NAME,
        "A test-only MCP server with the diagnostic tools of the official conformance suite. \
         It serves no data and is not part of any release.",
        &[],
    ) {
        return Ok(());
    }
    tn_observability::init();

    let server = ConformanceFixture::new();
    let metrics = Arc::clone(&server.metrics);
    tn_mcp_remote::run(NAME, server, metrics, tn_mcp_remote::PortalReporter::none()).await
}

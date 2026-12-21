//! What a server advertises about itself, and for how long a client may keep it.
//!
//! # The surface does not change while a process runs
//!
//! Every server in this family compiles its tools in. `tools/list` returns the same
//! names, schemas and descriptions to every caller for as long as the process lives,
//! and `server/discover` returns the same versions, capabilities and instructions. The
//! 2026-07-28 revision gives both results two fields that say so: `ttlMs`, how long the
//! result may be reused, and `cacheScope`, whether it may be shared between callers.
//!
//! The SDK fills both when a server leaves them out, with the most conservative values
//! it can: zero milliseconds, private. That is correct for a server whose tool list
//! depends on who is asking or changes at runtime, and wrong for this one. It made a
//! modern client fetch a server's whole tool list again on every connection — twenty
//! schemas for the bundled server — and told every cache between client and server that
//! a list identical for all callers was per-user.
//!
//! # Five minutes, because a deploy can change it and nothing can say so
//!
//! The list cannot change while a process runs, but it can change across a deploy: a
//! hosted server restarted with an argument renamed or removed serves a new list, and a
//! client still holding the old one sends arguments the new server refuses. Nothing
//! here can tell that client to drop its copy. No server declares
//! `tools.listChanged`, and in the stateless 2026-07-28 lifecycle a restarted process
//! has no subscription through which to send `notifications/tools/list_changed` to a
//! client of the process it replaced. So the TTL is the whole bound on how long a client
//! may act on a replaced surface, and it is set to what that should cost: five minutes,
//! not the hour this first said — an hour justified by a notification that could not be
//! sent (M11 review). Five minutes still saves a client the list on every call of a
//! working session.
//!
//! **Public** because nothing in either result depends on the caller: the hosted server
//! authenticates requests, but it shows every authenticated caller the same surface.
//!
//! A peer that negotiated an older revision never sees either field: rmcp strips them
//! from results sent to legacy peers, so this costs them nothing.
//!
//! # One body instead of four
//!
//! Each server used to write the same `ListToolsResult` literal by hand, field by field,
//! with both hints `None`. Four copies of a struct literal are four places for the next
//! field to be forgotten in (CODE-23), so the servers now call [`tool_list`] and
//! [`discovery`], and what a client is told about caching is decided in this file.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use rmcp::model::{
    CacheScope, DiscoverResult, ListToolsResult, ProtocolVersion, ServerConfig, Tool,
};

use crate::portable::portable;

/// How long a client may reuse `tools/list` and `server/discover`: five minutes.
///
/// See the module documentation for why it is not longer.
pub const SURFACE_TTL_MS: u64 = 5 * 60 * 1000;

/// One tool as a client is shown it: schemas in the subset every client reads.
///
/// Each server's `tool_router_surface` and `ServerHandler::get_tool` both go through
/// this, so the list and a single lookup cannot disagree about a tool's schema.
#[must_use]
pub fn advertised(tool: Tool) -> Tool {
    let mut tool = portable(tool);
    // A tool whose answer carries source terms says so in its description, from the one
    // place every tool passes through, so no tool's description can forget it (#178).
    let carries_terms = tool.output_schema.as_ref().is_some_and(|schema| {
        serde_json::Value::Object((**schema).clone())
            .to_string()
            .contains("\"source_updated_at\"")
    });
    if carries_terms {
        let base = tool.description.take().unwrap_or_default();
        tool.description = Some(Cow::Owned(format!("{base} {TERMS_SENTENCE}")));
    }
    tool
}

/// The tools a server advertises, computed once and shared by every clone of the server.
///
/// [`advertised`] flattens a tool's schemas, and a server used to run it over every tool on
/// every `tools/list`. For twenty tools that took 4.5 ms, 1.7 to 1.9 times as long as a
/// reference server on the official Python SDK, and a quarter of that server's rate when
/// eight callers arrived together, because each call allocated enough to queue the others
/// (#479). A server's tools are fixed when it is built, so each server keeps one of these
/// and builds the list on first use.
#[derive(Clone, Debug, Default)]
pub struct AdvertisedTools(Arc<OnceLock<Vec<Tool>>>);

impl AdvertisedTools {
    /// The list: from `build` the first time, from memory after that.
    ///
    /// Callers that arrive together before the list exists wait for one build.
    #[must_use]
    pub fn get_or_build(&self, build: impl FnOnce() -> Vec<Tool>) -> &[Tool] {
        self.0.get_or_init(build)
    }
}

/// What a description says about the `terms` block.
///
/// The block holds the producer, the licence exactly as the source publishes it (or a
/// marker that it publishes none), the id of the entry in the reuse-conditions register,
/// and the source's own last-update date. It states what the source says. It does not say
/// what may be done with the data.
pub const TERMS_SENTENCE: &str = "Answers carry `terms`: producer, licence as the source publishes it (or `stated: false`), \
     register id and `source_updated_at`. These state what the source says, not what is permitted.";

/// The answer to `tools/list`: every tool, complete, cacheable by anyone for
/// [`SURFACE_TTL_MS`].
///
/// `tools` are served as given: pass a server's `tool_router_surface`, which is
/// already [`advertised`], so the list served is the list the conformance suite
/// certifies, not a second computation of it.
#[must_use]
pub fn tool_list(tools: Vec<Tool>) -> ListToolsResult {
    // `with_all_items` sets `resultType: complete` and no cursor: a server's whole
    // list is one page, and the 2026-07-28 revision requires the discriminator.
    ListToolsResult::with_all_items(tools)
        .with_ttl_ms(SURFACE_TTL_MS)
        .with_cache_scope(CacheScope::Public)
}

/// The answer to `server/discover`, with the same cache hints as [`tool_list`].
#[must_use]
pub fn discovery(versions: Cow<'static, [ProtocolVersion]>, info: ServerConfig) -> DiscoverResult {
    DiscoverResult::from_server_info(versions.into_owned(), info)
        .with_ttl_ms(SURFACE_TTL_MS)
        .with_cache_scope(CacheScope::Public)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use super::*;
    use rmcp::model::{Implementation, ResultType, ServerCapabilities};

    #[test]
    fn a_tool_list_is_complete_and_public_for_five_minutes() {
        let list = tool_list(Vec::new());
        assert_eq!(list.ttl_ms, Some(300_000));
        assert_eq!(list.cache_scope, Some(CacheScope::Public));
        assert_eq!(list.result_type, Some(ResultType::COMPLETE));
        assert!(list.next_cursor.is_none());
    }

    #[test]
    fn the_advertised_tools_are_built_once_and_shared_by_every_clone() {
        let tools = AdvertisedTools::default();
        let clone = tools.clone();
        let mut builds = 0;
        let first = tools.get_or_build(|| {
            builds += 1;
            vec![Tool::new(
                "probe",
                "A probe.",
                Arc::new(rmcp::model::JsonObject::new()),
            )]
        });
        let again = clone.get_or_build(|| {
            builds += 1;
            Vec::new()
        });
        assert_eq!(builds, 1, "the second caller must not build again");
        assert_eq!(again.len(), 1);
        assert!(std::ptr::eq(first, again), "a clone reads the same list");
    }

    #[test]
    fn discovery_carries_the_same_hints_and_the_server_info() {
        let info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("probe", "0.0.0"));
        let found = discovery(Cow::Borrowed(ProtocolVersion::KNOWN_VERSIONS), info);
        assert_eq!(found.ttl_ms, SURFACE_TTL_MS);
        assert_eq!(found.cache_scope, CacheScope::Public);
        assert_eq!(
            found.server_info().map(|i| i.name),
            Some("probe".to_owned())
        );
        assert_eq!(found.supported_versions, ProtocolVersion::KNOWN_VERSIONS);
    }
}

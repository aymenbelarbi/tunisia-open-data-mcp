//! What a server advertises about itself, and for how long a client may keep it.
//!
//! # The surface does not change while a binary runs
//!
//! Every server in this family compiles its tools in. `tools/list` returns the same
//! names, schemas and descriptions to every caller for as long as the process lives,
//! and `server/discover` returns the same versions, capabilities and instructions. The
//! 2026-07-28 revision gives both results two fields that say so: `ttlMs`, how long the
//! result may be reused, and `cacheScope`, whether it may be shared between callers.
//!
//! The SDK fills both when a server leaves them out, with the most conservative values
//! it can: zero milliseconds, private. That is correct for a server whose tool list
//! depends on who is asking or changes at runtime, and wrong for this one. It made every
//! modern client re-fetch thirty-five schemas on every connection, and told every cache
//! between client and server that a list identical for all callers was per-user.
//!
//! So both are set here, once, for all four servers: an hour, public. An hour because a
//! deployment that adds a tool restarts the process, and a client that reconnects within
//! the hour can still be told about it by `notifications/tools/list_changed` if one is
//! ever sent; nothing in this family sends one, because nothing changes. Public because
//! nothing in either result depends on the caller: the hosted server authenticates
//! requests, but it shows every authenticated caller the same surface.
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

use rmcp::model::{
    CacheScope, DiscoverResult, ListToolsResult, ProtocolVersion, ServerConfig, Tool,
};

use crate::portable::portable;

/// How long a client may reuse `tools/list` and `server/discover`: one hour.
pub const SURFACE_TTL_MS: u64 = 60 * 60 * 1000;

/// One tool as a client is shown it: schemas in the subset every client reads.
///
/// [`portable`] is applied here rather than at each call site, so `tools/list` and
/// `ServerHandler::get_tool` cannot disagree about a tool's schema.
#[must_use]
pub fn advertised(tool: Tool) -> Tool {
    portable(tool)
}

/// The answer to `tools/list`: every tool, complete, cacheable for an hour by anyone.
#[must_use]
pub fn tool_list(tools: Vec<Tool>) -> ListToolsResult {
    // `with_all_items` sets `resultType: complete` and no cursor: thirty-five tools are
    // one page, and the 2026-07-28 revision requires the discriminator.
    ListToolsResult::with_all_items(tools.into_iter().map(advertised).collect())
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
    fn a_tool_list_is_complete_and_public_for_an_hour() {
        let list = tool_list(Vec::new());
        assert_eq!(list.ttl_ms, Some(3_600_000));
        assert_eq!(list.cache_scope, Some(CacheScope::Public));
        assert_eq!(list.result_type, Some(ResultType::COMPLETE));
        assert!(list.next_cursor.is_none());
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

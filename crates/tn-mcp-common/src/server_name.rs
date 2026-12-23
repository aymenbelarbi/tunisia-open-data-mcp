//! The server's name and version in every result, at the revision that asks for it (#540).
//!
//! Revision 2026-07-28 has no session, so it asks a server to identify itself in the `_meta`
//! of every result, under `io.modelcontextprotocol/serverInfo`. The SDK writes it on the
//! answers to `server/discover` and `subscriptions/listen` and nowhere else. Its HTTP service
//! takes a `ServerHandler` and nothing that wraps one, so there is no single place between a
//! server and the transport to add it: each handler passes its result through [`named`].
//!
//! `ping` has no result at that revision (the revision removed the method), and a JSON-RPC
//! error is not a result. Results at earlier revisions carry nothing: a client of those has
//! the name from `initialize`.

use rmcp::model::{
    CallToolResponse, ListResourceTemplatesResult, ListResourcesResult, ListToolsResult,
    MetaObject, ProtocolVersion, ReadResourceResult, ServerConfig,
};

/// Where the protocol puts the server's name and version in a result's `_meta`.
pub const SERVER_INFO_META_KEY: &str = "io.modelcontextprotocol/serverInfo";

/// A result [`named`] can write to.
pub trait HasMeta {
    /// The result's `_meta`, or `None` for an answer that carries none.
    fn meta_slot(&mut self) -> Option<&mut Option<MetaObject>>;
}

macro_rules! has_meta {
    ($($result:ty),+) => {
        $(impl HasMeta for $result {
            fn meta_slot(&mut self) -> Option<&mut Option<MetaObject>> {
                Some(&mut self.meta)
            }
        })+
    };
}

has_meta!(
    ListToolsResult,
    ListResourcesResult,
    ListResourceTemplatesResult,
    ReadResourceResult
);

impl HasMeta for CallToolResponse {
    fn meta_slot(&mut self) -> Option<&mut Option<MetaObject>> {
        match self {
            Self::Complete(complete) => Some(&mut complete.meta),
            // An unfinished call: these servers never answer with one.
            _ => None,
        }
    }
}

/// `result`, naming the server when the request is at revision 2026-07-28 or later.
///
/// `revision` is the request's own (`RequestContext::protocol_version`). `info` is asked for
/// only when the name is written; it is what `server/discover` answers from, so the two
/// objects are the same. Whatever else `_meta` holds is kept.
#[must_use]
pub fn named<R: HasMeta>(
    mut result: R,
    revision: Option<&ProtocolVersion>,
    info: impl FnOnce() -> ServerConfig,
) -> R {
    // Revisions are dates, so they compare as text; the SDK shapes results by the same rule.
    let asks = revision.is_some_and(|at| at.as_str() >= ProtocolVersion::V_2026_07_28.as_str());
    if asks
        && let Some(meta) = result.meta_slot()
        && let Ok(server) = serde_json::to_value(info().server_info)
    {
        meta.get_or_insert_with(MetaObject::new)
            .insert(SERVER_INFO_META_KEY.to_owned(), server);
    }
    result
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use rmcp::model::{CallToolResult, Implementation, ServerCapabilities};

    use super::*;

    fn info() -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("probe", "1.2.3"))
    }

    #[test]
    fn a_tool_error_is_named_and_keeps_its_own_metadata() {
        let failed = crate::ToolFailure::invalid_arguments("no")
            .into_tool_response()
            .expect("a tool error");
        let CallToolResponse::Complete(complete) =
            named(failed, Some(&ProtocolVersion::V_2026_07_28), info)
        else {
            panic!("a completed result")
        };
        assert!(crate::failure_payload(&complete).is_some());
        let meta = complete.meta.expect("metadata");
        let server = meta.get(SERVER_INFO_META_KEY).expect("the name");
        assert_eq!(server.get("name"), Some(&"probe".into()));
        assert_eq!(server.get("version"), Some(&"1.2.3".into()));
    }

    #[test]
    fn an_earlier_revision_or_none_gets_no_name_and_is_not_asked_for_one() {
        for revision in [None, Some(ProtocolVersion::V_2025_11_25)] {
            let result = named(
                CallToolResponse::Complete(CallToolResult::success(vec![])),
                revision.as_ref(),
                || panic!("not needed"),
            );
            let CallToolResponse::Complete(complete) = result else {
                panic!("a completed result")
            };
            assert!(complete.meta.is_none(), "{revision:?}");
        }
    }
}

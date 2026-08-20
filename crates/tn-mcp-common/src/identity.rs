//! What a server says about itself.

use rmcp::model::{Implementation, ProtocolVersion, ServerCapabilities, ServerInfo};

/// Builder for a server's `get_info` response.
///
/// # The protocol version is not the default
///
/// `rmcp::model::ProtocolVersion::LATEST` is **`2025-11-25`**, not the
/// `2026-07-28` revision this project targets, and `InitializeResult::new`
/// uses `LATEST`. A server that does not set the version explicitly therefore
/// advertises the older revision while its documentation claims the newer one.
///
/// [`ServerIdentity`] pins `2026-07-28`. That is only the *preferred* version:
/// rmcp's default `supported_protocol_versions` returns every known revision,
/// so older clients still negotiate successfully — which they must, since most
/// deployed clients are on `2025-11-25` or earlier.
///
/// # Example
///
/// ```
/// use tn_mcp_common::ServerIdentity;
///
/// let info = ServerIdentity::new("tn-opendata-mcp", env!("CARGO_PKG_VERSION"))
///     .with_instructions("Read-only access to Tunisian government open data.")
///     .into_server_info();
///
/// assert_eq!(info.protocol_version.as_str(), "2026-07-28");
/// ```
#[derive(Debug, Clone)]
pub struct ServerIdentity {
    name: String,
    version: String,
    title: Option<String>,
    instructions: Option<String>,
}

impl ServerIdentity {
    /// Name and version, both of which appear in client UIs.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            title: None,
            instructions: None,
        }
    }

    /// A human-facing display name.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Guidance shown to the model before it calls anything.
    ///
    /// Worth spending words on. Eight servers in this family are read-only over
    /// portals of very uneven quality, and a model that knows that up front
    /// asks better questions than one that discovers it through failures.
    #[must_use]
    pub fn with_instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Build the `get_info` response.
    ///
    /// Declares the tools capability and nothing else: this family exposes no
    /// prompts, no resources and no subscriptions, and advertising capabilities
    /// a server does not implement is how a client ends up calling a method
    /// that returns `method not found`.
    #[must_use]
    pub fn into_server_info(self) -> ServerInfo {
        let mut implementation = Implementation::new(self.name, self.version);
        implementation.title = self.title;

        let mut info = ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(implementation)
            .with_protocol_version(ProtocolVersion::V_2026_07_28);
        info.instructions = self.instructions;
        info
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_advertised_version_is_the_one_the_docs_target_not_latest() {
        // `ProtocolVersion::LATEST` is 2025-11-25 at rmcp 3.1. If this ever
        // starts matching LATEST it is because the SDK moved, not because the
        // pin stopped mattering.
        let info = ServerIdentity::new("t", "0.1.0").into_server_info();
        assert_eq!(info.protocol_version, ProtocolVersion::V_2026_07_28);
        assert_ne!(
            ProtocolVersion::LATEST,
            ProtocolVersion::V_2026_07_28,
            "the SDK default changed; re-read the pin's justification"
        );
    }

    #[test]
    fn only_the_tools_capability_is_declared() {
        let info = ServerIdentity::new("t", "0.1.0").into_server_info();
        assert!(info.capabilities.tools.is_some());
        assert!(info.capabilities.prompts.is_none());
        assert!(info.capabilities.resources.is_none());
    }

    #[test]
    fn name_version_and_instructions_survive() {
        let info = ServerIdentity::new("tn-agridata-mcp", "0.1.0")
            .with_title("Tunisia agridata")
            .with_instructions("Read-only.")
            .into_server_info();

        assert_eq!(info.server_info.name, "tn-agridata-mcp");
        assert_eq!(info.server_info.version, "0.1.0");
        assert_eq!(info.server_info.title.as_deref(), Some("Tunisia agridata"));
        assert_eq!(info.instructions.as_deref(), Some("Read-only."));
    }
}

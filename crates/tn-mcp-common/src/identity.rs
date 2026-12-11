//! What a server says about itself.

use rmcp::model::{Implementation, ProtocolVersion, ServerCapabilities, ServerConfig};

/// Builder for a server's `get_info` response.
///
/// # The protocol version is pinned, not inherited
///
/// [`ServerIdentity`] pins `2026-07-28`. Up to rmcp 3.1 that pin was load-bearing:
/// `ProtocolVersion::LATEST`, which `ServerConfig::new` uses, was `2025-11-25`, so
/// a server that did not set the version advertised an older revision than its
/// documentation claimed. From rmcp 3.12, `LATEST` *is* `2026-07-28`. The pin is
/// kept anyway, so that the version this family claims moves when this file
/// does, not when the SDK does.
///
/// It is the *preferred* version, not a floor. A client on a revision with an
/// `initialize` handshake (`2025-11-25` and earlier, which is most deployed
/// clients) is answered at its own revision; a `2026-07-28` client probes with
/// `server/discover`, because that revision is stateless.
/// `tests/conformance/tests/client_simulation.rs` connects one of each.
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
    description: Option<String>,
    instructions: Option<String>,
}

/// The project's home, given to clients as every server's `websiteUrl` (MCP-11): a
/// client's server picker, a registry and an MCPB manifest link back to it.
pub const PROJECT_URL: &str = "https://github.com/aymenbelarbi/tn-gov-data-mcp";

impl ServerIdentity {
    /// Name and version, both of which appear in client UIs.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            title: None,
            description: None,
            instructions: None,
        }
    }

    /// One sentence saying what the server serves, for a client's server picker.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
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
    pub fn into_server_info(self) -> ServerConfig {
        let mut implementation = Implementation::new(self.name, self.version);
        implementation.title = self.title;
        implementation.description = self.description;
        implementation.website_url = Some(PROJECT_URL.to_owned());

        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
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

    /// A client can say what the server is and link to it (MCP-11).
    #[test]
    fn the_server_says_what_it_is_and_where_it_lives() {
        let info = ServerIdentity::new("t", "0.1.0")
            .with_description("Reads a portal.")
            .into_server_info();
        assert_eq!(info.server_info.website_url.as_deref(), Some(PROJECT_URL));
        assert_eq!(
            info.server_info.description.as_deref(),
            Some("Reads a portal.")
        );
    }

    #[test]
    fn the_advertised_version_is_the_one_the_docs_target() {
        // Pinned explicitly. It happens to equal `ProtocolVersion::LATEST` from
        // rmcp 3.12 on; the assertion is on the pin, so an SDK that moves LATEST
        // again does not move this family's claimed revision with it.
        let info = ServerIdentity::new("t", "0.1.0").into_server_info();
        assert_eq!(info.protocol_version, ProtocolVersion::V_2026_07_28);
        assert!(
            !info.protocol_version.has_initialize(),
            "the pinned revision is the stateless one; if it gained an initialize \
             handshake, the client_simulation split between initialize and \
             server/discover needs re-reading"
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

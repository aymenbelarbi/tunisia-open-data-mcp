//! A call of a tool of this server that goes on from an answer, ready to be made (#775).
//!
//! An assistant that reads an answer should not have to work out how the next question is
//! written. Where one call follows from what was found, the answer carries it.

use schemars::JsonSchema;
use serde::Serialize;
use tn_mcp_common::ToolFailure;

/// A call of a tool of this server, ready to be made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReadyCall {
    /// The tool.
    pub tool: String,
    /// Its arguments, as they are.
    #[schemars(with = "serde_json::Map<String, serde_json::Value>")]
    pub arguments: serde_json::Value,
}

impl ReadyCall {
    /// A call of `tool` with the arguments that it takes itself.
    ///
    /// # Errors
    ///
    /// An `internal` failure when they cannot be written as JSON.
    pub(crate) fn of(tool: &str, arguments: &impl Serialize) -> Result<Self, ToolFailure> {
        let arguments = serde_json::to_value(arguments)
            .map_err(|error| ToolFailure::internal(format!("a call of {tool}: {error}")))?;
        Ok(Self {
            tool: tool.to_owned(),
            arguments,
        })
    }
}

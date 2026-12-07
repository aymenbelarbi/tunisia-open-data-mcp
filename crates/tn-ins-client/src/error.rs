//! Failures talking to the INS portal.

/// Anything that can go wrong.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InsError {
    /// The request never completed, or the portal returned an HTTP failure.
    #[error(transparent)]
    Http(#[from] tn_http::HttpError),

    /// The response was not well-formed XML, or was not the shape expected.
    #[error("could not read the {operation} response: {detail}")]
    Malformed {
        /// Which WebApi operation was called.
        operation: &'static str,
        /// What went wrong.
        detail: String,
    },

    /// The response carried a non-success status.
    ///
    /// The portal answers **HTTP 200 with a failure status in the body**, so
    /// the status line says nothing. `IncorrectRequest` is what a malformed
    /// `QueryMessage` produces.
    #[error("{operation} returned status `{status}`")]
    PortalStatus {
        /// Which operation.
        operation: &'static str,
        /// The `Status`/`State` attribute value.
        status: String,
    },

    /// The XML declared a DTD.
    ///
    /// Refused outright rather than parsed. This is untrusted XML arriving over
    /// plaintext HTTP, and a DTD is the entry point for entity expansion and
    /// external-entity attacks. The portal has never sent one.
    #[error("refusing to parse {operation} response: it declares a DTD")]
    DtdRefused {
        /// Which operation.
        operation: &'static str,
    },

    /// The response could not be parsed in time, or at all: no parsing slot came free, the
    /// parse outran its deadline, or the parser panicked. Carries the answer the model
    /// reads, from `tn_mcp_common::off_the_workers`.
    #[error("{0}")]
    NotParsed(tn_mcp_common::ToolFailure),

    /// A cube, dimension or element was asked for and does not exist.
    #[error("no {kind} matching `{query}`{}", suggestions_tail(.suggestions))]
    NotFound {
        /// What was being looked for.
        kind: &'static str,
        /// What the caller asked for.
        query: String,
        /// Close matches, so the caller can retry with a real one.
        suggestions: Vec<String>,
    },
}

/// Render suggestions as a trailing clause, or nothing when there are none.
fn suggestions_tail(suggestions: &[String]) -> String {
    if suggestions.is_empty() {
        String::new()
    } else {
        format!("; did you mean: {}", suggestions.join(", "))
    }
}

impl InsError {
    /// Whether a later attempt might succeed.
    ///
    /// The portal returned a transient DNS failure during reconnaissance that
    /// worked on retry, so this matters more here than elsewhere.
    #[must_use]
    pub fn is_transient(&self) -> bool {
        match self {
            Self::Http(e) => e.is_transient(),
            // No parsing slot came free in time: over once one does.
            Self::NotParsed(failure) => failure.is_retryable(),
            _ => false,
        }
    }
}

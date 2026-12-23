//! The error taxonomy, and the single place it meets the SDK.
//!
//! # Why this exists
//!
//! `ServerHandler::call_tool` returns `Result<CallToolResponse, ErrorData>`,
//! and the two arms are not two ways of saying the same thing. rmcp's own
//! documentation is blunt about it: an `Err(ErrorData)` is a JSON-RPC protocol
//! error, *"MCP clients typically render protocol errors opaquely; **the caller
//! will not see your message**"*. Only `Ok(CallToolResult::error(...))` carries
//! text the model can read and act on.
//!
//! Getting that backwards is silent and expensive. Return a portal outage as a
//! protocol error and the model is told "tool result missing due to internal
//! error" — it cannot learn that agridata is down, so it cannot try the
//! national catalog instead.
//!
//! So the decision is made once, here, by [`ToolErrorKind::is_protocol_error`],
//! and every server routes through [`ToolFailure::into_tool_response`].
//!
//! # Arguments the tool refused are the model's to fix
//!
//! [`ToolErrorKind::InvalidArguments`] used to be a protocol error, on the theory
//! that a model told about a bad argument would retry the same call. The
//! 2026-07-28 revision says the opposite, and the code had already proved it: input
//! validation — a date in the wrong format, a value out of range — is listed under
//! *tool execution errors*, which clients "SHOULD provide to language models" so they
//! can correct the call. Eight sites wrote a remedy with `.suggesting(…)` for exactly
//! that — an ambiguous station name and its candidates, one coordinate without the
//! other, an unknown governorate, an empty list of indicators — and every one was
//! dropped, because a
//! JSON-RPC `-32602` carries a message and nothing else, and many clients do not show
//! the model even that (MCP-06). `retryable: false` is what stops the identical call.
//!
//! A request so malformed the SDK cannot deserialise it never reaches a tool, and rmcp
//! answers it itself; what is left on the protocol side is a tool that does not exist
//! and an invariant this server broke — neither of which the model can act on.
//!
//! # A tool error carries text, not structured content
//!
//! Every tool in this family declares an output schema, and the specification says a
//! server that declares one MUST return structured results conforming to it. An error
//! payload — `{error, message, retryable, suggestion}` — conforms to none of them, and
//! at least one client, Cursor, validates the structured content of an error result
//! against the tool's schema and replaces the whole failure with its own validation
//! message (MCP-05; a bug report its staff confirmed in May 2026, not reproduced
//! here). The model then never learns that a portal is down.
//!
//! So a tool error is a text block holding that same JSON, which every client shows
//! the model, and a copy of the object under the result's `_meta`, at
//! [`ERROR_META_KEY`], for code that wants fields rather than text. Neither is checked
//! against an output schema. [`failure_payload`] reads it back.

use rmcp::ErrorData;
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::model::{CallToolResponse, CallToolResult, ContentBlock, JsonObject, MetaObject};

/// Where a tool error's fields are put in the result's `_meta`.
///
/// Prefixed with a reverse-DNS name, as the specification asks of keys a server defines, so
/// it cannot collide with one the protocol reserves or with another server's (#539).
pub const ERROR_META_KEY: &str = "io.github.aymenbelarbi/error";

/// The earlier name of [`ERROR_META_KEY`], written beside it with the same value.
///
/// Deprecated since 1.4.0; it leaves in the next major version. Not marked
/// `#[deprecated]`: the servers still have to write it.
pub const DEPRECATED_ERROR_META_KEY: &str = "tn-gov-data/error";

/// Put `value` in `meta` under `key` and under the `deprecated` name it replaces.
///
/// The one place either pair of keys is written, so no result can carry one without the
/// other. Dropping the deprecated names in the next major version is a change here.
pub(crate) fn insert_under_both(
    meta: &mut MetaObject,
    key: &str,
    deprecated: &str,
    value: serde_json::Value,
) {
    meta.insert(deprecated.to_owned(), value.clone());
    meta.insert(key.to_owned(), value);
}

/// What went wrong, and — implicitly — who needs to hear about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ToolErrorKind {
    // ---- protocol errors: the caller made an impossible request, or we broke
    /// No such tool.
    UnknownTool,
    /// An invariant in this server was violated. A bug, not a condition.
    Internal,

    // ---- tool errors: something the model can read and act on
    /// Arguments failed validation: the model can correct them.
    ///
    /// A tool error, not a protocol error; see the module documentation.
    InvalidArguments,
    /// The portal could not be reached, or returned a server error.
    ///
    /// Three portals in this family are measurably flaky, so this is the most
    /// common tool error and the one the model most needs to read: the right
    /// response is often to try a sibling portal.
    PortalUnavailable,
    /// The dataset, resource or organisation does not exist.
    NotFound,
    /// The resource exists but cannot be read in a useful form.
    ///
    /// A format no tool here reads, or a scanned PDF with no text layer, which
    /// `read_pdf_resource` refuses with the reason. No amount of retrying will change
    /// either. A PDF with text is not this: `read_pdf_resource` reads it.
    UnsupportedResource,
    /// The URL pointed somewhere outside the portal family.
    HostNotAllowed,
    /// The answer would exceed what a single tool call may return.
    BudgetExceeded,
    /// The portal answered, and said no.
    UpstreamRejected,
}

impl ToolErrorKind {
    /// Whether this failure is the protocol's problem rather than the model's.
    ///
    /// Protocol errors are opaque to the caller by design; everything else is
    /// information the model should act on, a refused argument included.
    #[must_use]
    pub const fn is_protocol_error(self) -> bool {
        matches!(self, Self::UnknownTool | Self::Internal)
    }

    /// Whether retrying the identical call could plausibly succeed.
    ///
    /// Reported to the model so it does not hammer a resource that will never
    /// be readable, nor give up on a portal that is merely flaky.
    #[must_use]
    pub const fn is_retryable(self) -> bool {
        matches!(self, Self::PortalUnavailable)
    }

    /// Stable machine-readable tag, included in tool-error payloads.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidArguments => "invalid_arguments",
            Self::UnknownTool => "unknown_tool",
            Self::Internal => "internal",
            Self::PortalUnavailable => "portal_unavailable",
            Self::NotFound => "not_found",
            Self::UnsupportedResource => "unsupported_resource",
            Self::HostNotAllowed => "host_not_allowed",
            Self::BudgetExceeded => "budget_exceeded",
            Self::UpstreamRejected => "upstream_rejected",
        }
    }
}

/// A tool call that did not produce an answer.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct ToolFailure {
    kind: ToolErrorKind,
    message: String,
    /// What the model could try instead. Omitted when there is nothing useful
    /// to suggest — an empty platitude costs context and teaches nothing.
    suggestion: Option<String>,
    /// Set when retrying can succeed although the kind says otherwise. See
    /// [`ToolFailure::retryable`].
    retryable: bool,
    /// Portals that answered their last check, which the model can try instead.
    alternative_portals: Vec<String>,
    /// The delay the portal itself asked for, in whole seconds (#155).
    retry_after_seconds: Option<u64>,
}

/// What ends a message or suggestion cut at the character budget (#155): the same words
/// that end a cut result text, defined once in `tn-mcp-security` (#319).
pub use tn_mcp_security::TRUNCATION_MARKER;

impl ToolFailure {
    /// Build a failure.
    pub fn new(kind: ToolErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            suggestion: None,
            retryable: false,
            alternative_portals: Vec::new(),
            retry_after_seconds: None,
        }
    }

    /// Name the portals that are reachable and could stand in, as machine-readable ids.
    ///
    /// Reaches the caller as `alternative_portals` in the error payload; omitted when the
    /// list is empty, because an empty field says nothing a missing one does not.
    #[must_use]
    pub fn with_alternative_portals(
        mut self,
        portals: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.alternative_portals = portals.into_iter().map(Into::into).collect();
        self
    }

    /// Record the delay the portal asked for, rounded up to whole seconds.
    ///
    /// Reaches the caller as `retry_after_seconds`. Call it only for a delay the portal
    /// stated, never for a default this server chose.
    #[must_use]
    pub const fn with_retry_after_seconds(mut self, seconds: u64) -> Self {
        self.retry_after_seconds = Some(seconds);
        self
    }

    /// The portals offered as alternatives.
    #[must_use]
    pub fn alternative_portals(&self) -> &[String] {
        &self.alternative_portals
    }

    /// The delay the portal asked for, in seconds, when it stated one.
    #[must_use]
    pub const fn retry_after_seconds(&self) -> Option<u64> {
        self.retry_after_seconds
    }

    /// Add a concrete alternative for the model to try.
    #[must_use]
    pub fn suggesting(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Mark a failure as worth retrying, whatever its kind.
    ///
    /// The kind decides `retryable` for every failure but one: no parsing slot came free
    /// in time. That is a [`ToolErrorKind::BudgetExceeded`], because the server's budget
    /// ran out, but it is over once a slot frees, and the file itself was never read. It
    /// told the model `retryable: false` beside "try again in a minute", and a client that
    /// trusts the flag gave the file up as unreadable.
    #[must_use]
    pub const fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }

    /// Whether retrying the identical call could plausibly succeed.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        self.retryable || self.kind.is_retryable()
    }

    /// The classification.
    #[must_use]
    pub const fn kind(&self) -> ToolErrorKind {
        self.kind
    }

    /// The human-readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The next step offered to the model, when there is one.
    ///
    /// `kind` and `message` had accessors and this did not, so a `.suggesting(…)` was
    /// **unverifiable from outside the crate that wrote it** — and the suggestion is the
    /// half of a failure that decides what the model does next. A test could assert that a
    /// call was refused and not that the refusal was useful.
    #[must_use]
    pub fn suggestion(&self) -> Option<&str> {
        self.suggestion.as_deref()
    }

    /// Arguments failed validation.
    pub fn invalid_arguments(message: impl Into<String>) -> Self {
        Self::new(ToolErrorKind::InvalidArguments, message)
    }

    /// A portal is unreachable or erroring.
    pub fn portal_unavailable(message: impl Into<String>) -> Self {
        Self::new(ToolErrorKind::PortalUnavailable, message)
    }

    /// Something was asked for that does not exist.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ToolErrorKind::NotFound, message)
    }

    /// An invariant broke.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ToolErrorKind::Internal, message)
    }

    /// Turn this failure into whatever `call_tool` should return.
    ///
    /// This is the only place in the workspace that decides between the two
    /// arms, which is the point: the distinction is invisible at the call site
    /// and catastrophic to get wrong.
    ///
    /// # Errors
    ///
    /// [`ErrorData`] when — and only when — [`ToolErrorKind::is_protocol_error`]
    /// is true for this failure's kind.
    pub fn into_tool_response(self) -> Result<CallToolResponse, ErrorData> {
        // Cleaned here, once, for every error any tool returns (SEC-10). A failure's
        // message quotes what went wrong, and what went wrong is often the portal's own
        // words: a format it declared, a CKAN error message, a 4xx body. Each site used
        // to decide whether to clean what it quoted, and several did not.
        // A text cut at the budget ends in a marker, so a model does not read it as whole
        // (#155).
        let clean = |text: &str| {
            tn_mcp_security::Budget::default().sanitize_text_marking_cut(text, TRUNCATION_MARKER)
        };
        let message = clean(&self.message);
        let suggestion = self.suggestion.as_deref().map(clean);
        let retryable = self.is_retryable();

        if self.kind.is_protocol_error() {
            return Err(match self.kind {
                // `-32602`, as rmcp answers an unknown name itself and as the
                // specification's own example does; `-32600` says the request was
                // malformed, which it was not (MCP-22).
                ToolErrorKind::UnknownTool => ErrorData::invalid_params(message, None),
                _ => ErrorData::internal_error(message, None),
            });
        }

        let mut payload = JsonObject::new();
        payload.insert("error".to_owned(), self.kind.as_str().into());
        payload.insert("message".to_owned(), message.into());
        payload.insert("retryable".to_owned(), retryable.into());
        if let Some(suggestion) = suggestion {
            payload.insert("suggestion".to_owned(), suggestion.into());
        }
        if !self.alternative_portals.is_empty() {
            payload.insert(
                "alternative_portals".to_owned(),
                self.alternative_portals.clone().into(),
            );
        }
        if let Some(seconds) = self.retry_after_seconds {
            payload.insert("retry_after_seconds".to_owned(), seconds.into());
        }

        // Text the model reads — the same JSON rmcp used to mirror out of the
        // structured content, so a client that only reads `content` sees no
        // change — and the object under `_meta` for code. Never
        // `structured_content`: see the module documentation (MCP-05).
        let text = serde_json::Value::Object(payload.clone()).to_string();
        let mut meta = MetaObject::new();
        insert_under_both(
            &mut meta,
            ERROR_META_KEY,
            DEPRECATED_ERROR_META_KEY,
            serde_json::Value::Object(payload),
        );
        let mut result = CallToolResult::error(vec![ContentBlock::text(text)]);
        result.meta = Some(meta);
        Ok(result.into())
    }
}

/// Let a tool body return `Result<_, ToolFailure>` directly.
///
/// This is what makes the taxonomy unavoidable rather than merely available:
/// with it, a tool written as
///
/// ```ignore
/// #[tool] async fn search(&self, ...) -> Result<Json<Envelope>, ToolFailure>
/// ```
///
/// routes every failure through [`ToolFailure::into_tool_response`] with no
/// call-site decision at all. Writing `-> Result<Json<T>, ErrorData>` instead
/// would silently make *every* failure a protocol error, which is the exact
/// mistake this module exists to prevent.
impl IntoCallToolResult for ToolFailure {
    fn into_call_tool_result(self) -> Result<CallToolResponse, ErrorData> {
        self.into_tool_response()
    }
}

/// A tool error's fields, read back from a result this crate built.
///
/// `None` for a success, and for an error some other code produced — rmcp's own answer
/// to arguments it could not deserialise is one.
#[must_use]
pub fn failure_payload(result: &CallToolResult) -> Option<&JsonObject> {
    if result.is_error != Some(true) {
        return None;
    }
    result.meta.as_ref()?.get(ERROR_META_KEY)?.as_object()
}

/// Render a failure as plain content, for callers that want to embed it.
#[must_use]
pub fn failure_content(failure: &ToolFailure) -> Vec<ContentBlock> {
    vec![ContentBlock::text(failure.message.clone())]
}

/// An error and everything underneath it, as one sentence.
///
/// # Why this exists
///
/// `thiserror`'s `Display` prints **only the outermost message**. A `#[source]`
/// chain is captured and then silently dropped by the `e.to_string()` that
/// turns an error into a diagnostic — which is precisely where the cause was
/// needed.
///
/// The case that produced this: two portals became unreachable and
/// `list_portals` — the tool whose entire job is answering *why* a portal
/// cannot be reached — said:
///
/// ```text
/// transport failure contacting catalog.agridata.tn after 5 attempt(s)
/// ```
///
/// The real cause was three levels down and named the problem exactly:
///
/// ```text
/// invalid peer certificate: Other(OtherError(NameConstraintViolation))
/// ```
///
/// One is a shrug; the other tells an operator behind an intercepting proxy
/// what to fix. Diagnosing it without the chain took two wrong hypotheses about
/// the TLS stack, both refuted by reading vendored source that had nothing to
/// do with it.
///
/// Causes are joined with `: `, each appearing once — a chain that repeats its
/// parent's text (common when a wrapper adds no information) is deduplicated,
/// because `a: a: b` reads as two problems.
///
/// ```
/// # use tn_mcp_common::describe_with_causes;
/// #[derive(Debug, thiserror::Error)]
/// #[error("outer")]
/// struct Outer(#[source] Inner);
/// #[derive(Debug, thiserror::Error)]
/// #[error("inner detail")]
/// struct Inner;
///
/// assert_eq!(describe_with_causes(&Outer(Inner)), "outer: inner detail");
/// ```
#[must_use]
pub fn describe_with_causes(error: &(dyn std::error::Error + 'static)) -> String {
    // Bounded: a cyclic or pathologically deep chain must not produce an
    // unbounded string that then travels to a model's context.
    const MAX_DEPTH: usize = 8;

    let mut parts: Vec<String> = Vec::new();
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);

    while let Some(err) = current {
        if parts.len() >= MAX_DEPTH {
            parts.push("…".to_owned());
            break;
        }
        let text = err.to_string();
        // A wrapper whose Display repeats its source adds nothing.
        if !parts.contains(&text) {
            parts.push(text);
        }
        current = err.source();
    }

    parts.join(": ")
}

/// Build a validated cache key, failing as an internal error.
///
/// # Why a named helper and not a `From` impl
///
/// Seven sites wrote `validate::cache_key(&format!(…)).map_err(…)` by hand, and
/// they did not agree. Five said [`ToolErrorKind::Internal`] with `e.to_string()`,
/// `tn-ckan-server`'s `rows.rs` said `Internal` with a different sentence, and
/// `tn-ins-client` said [`ToolErrorKind::InvalidArguments`].
///
/// `Internal` is the right one, and the outlier was not a close call. Every one
/// of those keys is built from a literal, from a value this crate already
/// validated, or — in the `InvalidArguments` case — from a **catalogue** id,
/// which its own comment says: *"Ids come from the catalogue"*. A caller who is
/// told their arguments were invalid will try to fix arguments they did not get
/// wrong, and the model has no way to reach the value that actually failed.
///
/// A blanket `impl From<SecurityError> for ToolFailure` was the obvious move and
/// is the wrong one. `discovery.rs` runs `validate::ckan_name` and
/// `validate::ckan_uuid` over values the caller *did* supply, where
/// `InvalidArguments` is correct and useful — and with a blanket impl in scope a
/// bare `?` would silently relabel those as internal bugs. The distinction is
/// load-bearing: it decides whether the model sees the message at all, via
/// [`ToolErrorKind::is_protocol_error`]. A named function keeps the choice at
/// the call site while removing the chance to write it differently.
///
/// # Errors
///
/// When `key` is not a safe cache key — it would escape the cache directory,
/// collide with the owner lock, or exceed the length a filename may take.
pub fn cache_key(key: &str) -> Result<tn_mcp_security::SafeKey, ToolFailure> {
    tn_mcp_security::validate::cache_key(key)
        .map_err(|e| ToolFailure::new(ToolErrorKind::Internal, format!("cache key rejected: {e}")))
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use super::*;

    /// #539: a tool error carries its fields under the reverse-DNS key and, until the next
    /// major version, under the deprecated one.
    #[test]
    fn a_tool_error_carries_its_fields_under_both_keys() {
        let rmcp::model::CallToolResponse::Complete(result) =
            ToolFailure::invalid_arguments("no such column")
                .into_tool_response()
                .expect("a tool error")
        else {
            panic!("a tool error is a complete result")
        };
        let meta = result.meta.as_ref().expect("metadata");
        let fields = meta.get("io.github.aymenbelarbi/error").expect("the key");
        assert_eq!(fields["error"], "invalid_arguments");
        assert_eq!(meta.get("tn-gov-data/error"), Some(fields));
    }

    fn payload_of(failure: ToolFailure) -> JsonObject {
        let rmcp::model::CallToolResponse::Complete(result) =
            failure.into_tool_response().expect("a tool error")
        else {
            panic!("a tool error is a complete result")
        };
        failure_payload(&result).expect("a payload").clone()
    }

    /// #155: a message cut at the 4,000-character budget ends in the marker, within the
    /// budget; a long message that fits, and a short one, are unchanged.
    #[test]
    fn a_message_cut_at_the_budget_ends_in_the_marker_and_a_whole_one_is_unchanged() {
        let budget = tn_mcp_security::Budget::default().max_text_chars;
        let long = "x".repeat(budget + 500);
        let fields = payload_of(ToolFailure::portal_unavailable(long.clone()).suggesting(long));
        for key in ["message", "suggestion"] {
            let text = fields[key].as_str().expect("text");
            assert!(text.ends_with(TRUNCATION_MARKER), "{key}");
            assert_eq!(
                text.chars().count(),
                budget,
                "{key} stays within the budget"
            );
        }

        let exact = "y".repeat(budget);
        let fields = payload_of(ToolFailure::portal_unavailable(exact.clone()));
        assert_eq!(fields["message"].as_str(), Some(exact.as_str()));
        let fields = payload_of(ToolFailure::portal_unavailable("short"));
        assert_eq!(fields["message"], "short");
    }

    /// #155: the recovery fields are optional and absent when there is nothing to say.
    #[test]
    fn recovery_fields_appear_only_when_set() {
        let bare = payload_of(ToolFailure::portal_unavailable("down"));
        assert!(!bare.contains_key("alternative_portals"));
        assert!(!bare.contains_key("retry_after_seconds"));

        let rich = payload_of(
            ToolFailure::portal_unavailable("down")
                .with_alternative_portals(["data-gov-tn"])
                .with_retry_after_seconds(20),
        );
        assert_eq!(
            rich["alternative_portals"],
            serde_json::json!(["data-gov-tn"])
        );
        assert_eq!(rich["retry_after_seconds"], 20);
    }

    /// SEC-10: a failure's message quotes the portal — a declared format, CKAN's own
    /// error — and each site decided whether to clean what it quoted. Now every error is
    /// cleaned once, on its way out, whichever side of the protocol line it lands on.
    #[test]
    fn a_failures_words_are_cleaned_on_the_way_out() {
        let hostile = "resource is `\u{202E}fdp.exe\u{E0049}\u{E0047}`, not a PDF";
        let tool_error = ToolFailure::new(ToolErrorKind::UnsupportedResource, hostile)
            .suggesting("try \u{2066}another\u{2069} resource")
            .into_tool_response()
            .expect("a tool error");
        let rmcp::model::CallToolResponse::Complete(tool_error) = tool_error else {
            panic!("a tool error is a complete result")
        };
        let text = serde_json::to_string(&tool_error).expect("serialises");
        let protocol = ToolFailure::new(ToolErrorKind::Internal, hostile)
            .into_tool_response()
            .expect_err("a protocol error")
            .message
            .to_string();
        for out in [&text, &protocol] {
            assert!(
                !out.chars().any(tn_mcp_security::is_hidden_format),
                "a hidden character reached the model: {out:?}"
            );
            assert!(out.contains("fdp.exe"), "the words are kept: {out:?}");
        }
        assert!(text.contains("try another resource"), "{text}");
    }

    // ------------------------------------------------------ cause chains

    /// The exact shape that lost the diagnosis: three levels, with the only
    /// useful text at the bottom.
    #[derive(Debug, thiserror::Error)]
    #[error("transport failure contacting {host} after 5 attempt(s)")]
    struct Transport {
        host: &'static str,
        #[source]
        source: Connect,
    }
    #[derive(Debug, thiserror::Error)]
    #[error("client error (Connect)")]
    struct Connect(#[source] Tls);
    #[derive(Debug, thiserror::Error)]
    #[error("invalid peer certificate: NameConstraintViolation")]
    struct Tls;

    #[test]
    fn the_cause_a_reader_needs_survives_to_the_diagnostic() {
        let error = Transport {
            host: "catalog.agridata.tn",
            source: Connect(Tls),
        };

        // What `to_string()` gives, and why it is not an answer: it restates
        // the question `list_portals` was asked.
        assert_eq!(
            error.to_string(),
            "transport failure contacting catalog.agridata.tn after 5 attempt(s)"
        );

        let described = describe_with_causes(&error);
        assert!(
            described.contains("NameConstraintViolation"),
            "the actionable cause was dropped: {described}"
        );
        assert_eq!(
            described,
            "transport failure contacting catalog.agridata.tn after 5 attempt(s): \
             client error (Connect): invalid peer certificate: NameConstraintViolation"
        );
    }

    #[test]
    fn a_wrapper_that_repeats_its_source_is_not_printed_twice() {
        #[derive(Debug, thiserror::Error)]
        #[error("same text")]
        struct Outer(#[source] Inner);
        #[derive(Debug, thiserror::Error)]
        #[error("same text")]
        struct Inner;

        // `same text: same text` reads as two problems.
        assert_eq!(describe_with_causes(&Outer(Inner)), "same text");
    }

    #[test]
    fn a_deep_chain_is_bounded_rather_than_unbounded() {
        // This string can reach a model's context. A pathological chain must
        // not be able to fill it.
        #[derive(Debug)]
        struct Deep(usize);
        impl std::fmt::Display for Deep {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "level {}", self.0)
            }
        }
        impl std::error::Error for Deep {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                // Deliberately unbounded: 0 never terminates downward.
                Some(Box::leak(Box::new(Deep(self.0 + 1))))
            }
        }

        let described = describe_with_causes(&Deep(0));
        assert!(described.ends_with('…'), "not truncated: {described}");
        assert!(described.len() < 200, "{} chars", described.len());
    }

    /// Every kind, and which side of `call_tool`'s return type it must land on.
    ///
    /// Table-driven on purpose: a new variant added without a decision here
    /// fails to compile the match in `as_str`, and a variant classified wrongly
    /// fails this test rather than degrading eight servers silently.
    const EXPECTED: &[(ToolErrorKind, bool)] = &[
        (ToolErrorKind::InvalidArguments, false),
        (ToolErrorKind::UnknownTool, true),
        (ToolErrorKind::Internal, true),
        (ToolErrorKind::PortalUnavailable, false),
        (ToolErrorKind::NotFound, false),
        (ToolErrorKind::UnsupportedResource, false),
        (ToolErrorKind::HostNotAllowed, false),
        (ToolErrorKind::BudgetExceeded, false),
        (ToolErrorKind::UpstreamRejected, false),
    ];

    #[test]
    fn every_kind_lands_on_the_intended_side() {
        for (kind, is_protocol) in EXPECTED {
            let response = ToolFailure::new(*kind, "boom").into_tool_response();
            assert_eq!(
                response.is_err(),
                *is_protocol,
                "{} was routed to the wrong arm of call_tool",
                kind.as_str()
            );
            assert_eq!(kind.is_protocol_error(), *is_protocol);
        }
    }

    #[test]
    fn a_portal_outage_reaches_the_model_with_its_message_intact() {
        // The failure this taxonomy exists to prevent: reporting a 502 as a
        // protocol error, where the client shows "tool result missing due to
        // internal error" and the model never learns the portal is down.
        let response = ToolFailure::portal_unavailable("registre.data.gov.tn returned HTTP 502")
            .suggesting("try catalog.data.gov.tn, which harvests the same datasets")
            .into_tool_response()
            .expect("a portal outage must not be a protocol error");

        let CallToolResponse::Complete(result) = response else {
            panic!("expected a completed result");
        };
        assert_eq!(result.is_error, Some(true), "it is still a failure");

        let structured = failure_payload(&result).expect("the fields under `_meta`");
        assert_eq!(
            structured.get("error").and_then(|v| v.as_str()),
            Some("portal_unavailable")
        );
        assert_eq!(
            structured.get("retryable").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(
            structured
                .get("message")
                .and_then(|v| v.as_str())
                .is_some_and(|m| m.contains("502")),
            "the model must be able to read what happened"
        );
        assert!(structured.get("suggestion").is_some());

        // And the same fields are in `content`, as the text every client shows
        // the model.
        let text = result
            .content
            .iter()
            .find_map(|c| c.as_text().map(|t| t.text.clone()))
            .expect("a text block");
        let parsed: serde_json::Value = serde_json::from_str(&text).expect("the text is JSON");
        assert_eq!(parsed.as_object(), Some(structured));
    }

    /// MCP-05: every tool here declares an output schema, and an error payload
    /// matches none of them. A client that validates an error's structured content
    /// against the schema — Cursor does — replaces the failure with its own
    /// complaint, and the model never learns what went wrong.
    #[test]
    fn a_tool_error_carries_no_structured_content() {
        for (kind, is_protocol) in EXPECTED {
            if *is_protocol {
                continue;
            }
            let response = ToolFailure::new(*kind, "boom")
                .suggesting("try this")
                .into_tool_response()
                .expect("a tool error");
            let CallToolResponse::Complete(result) = response else {
                panic!("expected a completed result");
            };
            assert!(
                result.structured_content.is_none(),
                "{} put its error payload where an output schema is checked",
                kind.as_str()
            );
            assert_eq!(result.is_error, Some(true));
            assert_eq!(
                failure_payload(&result)
                    .and_then(|p| p.get("error"))
                    .and_then(|v| v.as_str()),
                Some(kind.as_str())
            );
        }
    }

    /// MCP-06: a refused argument used to be a JSON-RPC `-32602`, which carries a
    /// message and nothing else — so the remedy eight sites wrote with `.suggesting`
    /// never left the process, and many clients do not show the model the message
    /// either. It is a tool error now, remedy included, and not retryable as it is.
    #[test]
    fn a_refused_argument_reaches_the_model_with_its_remedy() {
        let response = ToolFailure::invalid_arguments("`Tunis` matches two stations")
            .suggesting("Did you mean one of: Tunis-Carthage, Tunis-Manar?")
            .into_tool_response()
            .expect("a refused argument is the model's to fix, so it is a tool error");
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a completed result");
        };
        assert_eq!(result.is_error, Some(true));
        let text = result
            .content
            .iter()
            .find_map(|c| c.as_text().map(|t| t.text.clone()))
            .expect("a text block");
        assert!(text.contains("Did you mean one of"), "{text}");
        assert!(text.contains("invalid_arguments"), "{text}");
        let payload = failure_payload(&result).expect("fields");
        assert_eq!(
            payload.get("retryable").and_then(|v| v.as_bool()),
            Some(false),
            "the identical call will be refused again"
        );
    }

    #[test]
    fn an_unknown_tool_is_answered_as_rmcp_and_the_specification_answer_it() {
        let error = ToolFailure::new(ToolErrorKind::UnknownTool, "no tool `x`")
            .into_tool_response()
            .expect_err("a protocol error");
        assert_eq!(error.code, rmcp::model::ErrorCode::INVALID_PARAMS);
    }

    #[test]
    fn a_success_has_no_failure_payload() {
        let ok = CallToolResult::success(vec![ContentBlock::text("fine")]);
        assert!(failure_payload(&ok).is_none());
    }

    #[test]
    fn only_transport_flakiness_is_advertised_as_retryable() {
        // A PDF will not become readable on the second attempt, and saying so
        // stops the model burning calls on it.
        assert!(ToolErrorKind::PortalUnavailable.is_retryable());
        assert!(!ToolErrorKind::UnsupportedResource.is_retryable());
        assert!(!ToolErrorKind::NotFound.is_retryable());
        assert!(!ToolErrorKind::HostNotAllowed.is_retryable());
    }

    #[test]
    fn a_failure_without_a_suggestion_does_not_invent_one() {
        let response = ToolFailure::not_found("no dataset named `nope`")
            .into_tool_response()
            .unwrap();
        let CallToolResponse::Complete(result) = response else {
            panic!("expected a completed result");
        };
        let structured = failure_payload(&result).unwrap();
        assert!(
            structured.get("suggestion").is_none(),
            "an empty platitude costs context and teaches nothing"
        );
    }

    #[test]
    fn a_rejected_cache_key_is_an_internal_error_not_the_callers_fault() {
        // `..` escapes the cache directory, so it is refused. The verdict is
        // the point: seven sites wrote this conversion by hand and one called
        // it `InvalidArguments`, which tells a model to fix arguments it did
        // not get wrong — the key there is built from a catalogue id.
        let failure = cache_key("../etc/passwd").expect_err("a traversal key is refused");
        assert_eq!(failure.kind(), ToolErrorKind::Internal);
        assert!(
            failure.kind().is_protocol_error(),
            "an invariant this server broke is not something the model can act on"
        );
        assert!(
            failure.message().contains("cache key rejected"),
            "the one message all seven sites now share: {}",
            failure.message()
        );
    }

    #[test]
    fn a_safe_cache_key_passes_through_unchanged() {
        // The helper must not be a validator that quietly rewrites its input:
        // the returned key becomes a filename, and a key that differs from the
        // one the caller composed would read a different cache entry.
        let key = cache_key("interieur-index").expect("a plain key is safe");
        assert_eq!(key.as_str(), "interieur-index");
    }

    #[test]
    fn tags_are_stable_and_distinct() {
        // These strings reach the model and may end up in user-visible logs.
        let mut seen = std::collections::BTreeSet::new();
        for (kind, _) in EXPECTED {
            assert!(
                seen.insert(kind.as_str()),
                "duplicate tag {}",
                kind.as_str()
            );
        }
        assert_eq!(seen.len(), EXPECTED.len());
    }
}

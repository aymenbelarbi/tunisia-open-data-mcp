//! One instrumented `call_tool`, shared by every server.
//!
//! # Why this is not in `tn-observability`
//!
//! It needs `rmcp` types — `ToolRouter`, `ToolCallContext`, `CallToolResponse` —
//! and `tn-observability` is deliberately free of them so that `tn-http` and
//! `tn-cache` can report retries and cache outcomes without linking an MCP SDK.
//! This crate already depends on `rmcp` and on nothing portal-specific, so the
//! bridge belongs here.
//!
//! # Why it is not written out three times
//!
//! `#[tool_handler]` generates `call_tool` only when the impl does not already
//! define one, so instrumenting means writing it by hand. Written by hand in
//! three servers, the outcome classification would drift — and the one thing
//! that must not drift is which side of the protocol/tool error line a failure
//! lands on, because that decides whether the model can read it.

use rmcp::ErrorData;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::CallToolResponse;
use tn_observability::{CallId, Metrics, Outcome, tool_call_span};
use tracing::Instrument as _;

/// Dispatch a tool call through `router`, recording timing and outcome.
///
/// Wraps the whole call in a correlated span so that every upstream request,
/// cache decision and warning logged underneath carries the same `call_id`.
/// Without that, two concurrent calls interleave and the log stops answering
/// "which tool was slow".
///
/// # Errors
///
/// Propagates whatever the router returns. Nothing here converts one kind of
/// failure into another — an instrumentation layer that changed the response
/// would be the worst possible place for that to happen.
pub async fn dispatch<S>(
    server: &str,
    metrics: &Metrics,
    router: &ToolRouter<S>,
    context: ToolCallContext<'_, S>,
) -> Result<CallToolResponse, ErrorData>
where
    S: Send + Sync + 'static,
{
    let tool = context.name().to_owned();
    // Asked *before* dispatch, and used to keep unrecognised names out of the
    // metrics map — see `Metrics::record_call`. A caller looping over random
    // tool names would otherwise grow it without bound.
    let known = router.get(&tool).is_some();

    let call = CallId::next();
    let span = tool_call_span(server, &tool, call);
    let started = std::time::Instant::now();

    let result = router.call(context).instrument(span.clone()).await;
    let elapsed = started.elapsed();
    let outcome = classify(&result);

    metrics.record_call(&tool, known, outcome, elapsed);

    let _entered = span.enter();
    let duration_ms = elapsed.as_millis();
    match outcome {
        Outcome::Ok => tracing::info!(outcome = outcome.as_str(), duration_ms, "tool call"),
        // Both failure arms are logged at `warn` rather than `error`: neither
        // is a fault of this process, and an unreachable portal is a normal
        // Tuesday for this corpus. Reserving `error` for our own bugs keeps it
        // meaningful.
        Outcome::ToolError | Outcome::ProtocolError => {
            tracing::warn!(outcome = outcome.as_str(), duration_ms, "tool call failed");
        }
    }

    result
}

/// Which side of the taxonomy a dispatch result landed on.
///
/// `Err(ErrorData)` never reaches the model — rmcp renders it opaquely — so it
/// is a *protocol* error by construction. `Ok(..)` carrying `is_error: true` is
/// the arm the model reads, and is a *tool* error. Counting them together would
/// hide a broken client behind ordinary portal flakiness.
fn classify(result: &Result<CallToolResponse, ErrorData>) -> Outcome {
    match result {
        Err(_) => Outcome::ProtocolError,
        Ok(CallToolResponse::Complete(complete)) if complete.is_error == Some(true) => {
            Outcome::ToolError
        }
        Ok(_) => Outcome::Ok,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use rmcp::model::CallToolResult;

    use super::*;

    #[test]
    fn an_err_is_a_protocol_error_because_the_model_never_sees_it() {
        let result = Err(ErrorData::invalid_params("bad", None));
        assert_eq!(classify(&result), Outcome::ProtocolError);
    }

    #[test]
    fn an_ok_error_result_is_a_tool_error_because_the_model_reads_it() {
        // The distinction the whole taxonomy rests on. Getting it backwards
        // here would misreport every portal outage as a client bug.
        let result = Ok(CallToolResult::error(vec![]).into());
        assert_eq!(classify(&result), Outcome::ToolError);
    }

    #[test]
    fn a_successful_result_is_success() {
        let result = Ok(CallToolResult::success(vec![]).into());
        assert_eq!(classify(&result), Outcome::Ok);
    }

    #[test]
    fn an_absent_is_error_flag_is_success_not_ambiguity() {
        // `is_error` is optional on the wire and older protocol versions omit
        // it. Treating absence as failure would count every legacy success as
        // an error.
        let mut complete = CallToolResult::success(vec![]);
        complete.is_error = None;
        assert_eq!(classify(&Ok(complete.into())), Outcome::Ok);
    }

    #[test]
    fn an_explicit_false_is_error_flag_is_success() {
        let mut complete = CallToolResult::success(vec![]);
        complete.is_error = Some(false);
        assert_eq!(classify(&Ok(complete.into())), Outcome::Ok);
    }
}

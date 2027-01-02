//! One `call_tool` for the whole family: instrumented, and bounded.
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
//!
//! # Why the response budget is enforced here too
//!
//! `Budget::max_response_bytes` — one megabyte — existed from the first week
//! and `check_response_bytes` had **never been called** by anything, in any
//! server, until 2026-08-04. Twenty-three tools each decided their own row
//! caps and none of them decided the total.
//!
//! It belongs here for the same reason the outcome classification does: this is
//! the only place that sees every tool's serialized result. A budget applied
//! per tool is a budget a twenty-fourth tool will not have, and this project
//! has now watched that exact failure happen three times — the accent fold, the
//! sanitiser, the tool-count guard.
//!
//! This does mean dispatch can turn a success into a failure, which the
//! previous version of this file promised it would not do. That promise was
//! about *instrumentation*: a layer that measures must not alter what it
//! measures. A budget is not a measurement, it is a limit, and a limit that
//! politely declines to apply is not a limit. The rule that remains is
//! narrower and still holds — **nothing here converts one kind of failure into
//! another.** A protocol error stays one, and a tool error stays one.
//!
//! # Why arguments are checked here
//!
//! Every input schema declares `additionalProperties: false` (see `portable`), and
//! this is where it is made true: an argument the tool does not take is refused
//! before the tool runs, naming it and the arguments the tool does take (TOOL-08).
//! Until then `{"organisation": "x"}` and `{"limt": 3}` were dropped by `serde`
//! without a word, and the answer came back as if the filter had been applied. Here
//! rather than as `deny_unknown_fields` on twenty-seven argument structs because a
//! twenty-eighth would not have it, and because the three tools that take no
//! arguments have no struct to put it on.
//!
//! rmcp's own refusal of arguments it cannot deserialise — "invalid type: integer
//! `2019`, expected a string" — is a tool error in its own words. It is reshaped
//! into this family's `invalid_arguments` failure, with the same message, so every
//! failure a model reads has the one shape the README documents. Reshaped, not
//! reclassified: it was a tool error and it still is.
//!
//! # Why a panic is caught here
//!
//! A tool that panicked unwound out of the request's task, and nothing answered
//! the request: the client waited for ever and no counter moved (CODE-05). The
//! parsers this family runs on portal files are exactly the code that panics on
//! hostile input, and catching it per tool is a guard the next tool would not
//! have. So the unwind stops here, once, and becomes an
//! [`ToolErrorKind::Internal`] failure, which is a bug in this process and is
//! logged at `error`.
//!
//! # Why the call races a deadline and the client's cancellation
//!
//! rmcp cancels a request's token when the client sends
//! `notifications/cancelled` — over stdio; over the stateless HTTP transport, when the
//! client closes the connection, since a notification there cannot be tied to a call —
//! but it never drops the handler: a cancelled call
//! ran to its end, downloads and parses included, for a client that had gone
//! (CODE-07). Nothing bounded a call that never ended either. So the call is
//! raced against both, and the losing future is dropped, which drops whatever
//! it was waiting on — except a refresh of a shared cache, which `tn-cache` runs as a
//! task of its own so that the other callers waiting on it are answered, and which runs
//! to its end within the HTTP client's own bounds.
//!
//! The deadline is [`TOOL_DEADLINE`], ten minutes: a backstop, not a promise.
//! Most portal requests may take five minutes under the retry policy (five
//! attempts of up to 60 s), and ten leaves room for a call that makes two. It
//! does not cover the slowest hosts. INS allows 180 s an attempt, so one INS
//! request may retry for fifteen minutes, and `registre.data.gov.tn` makes eight
//! attempts: a call still retrying either after ten minutes is answered as
//! unavailable, and the retry policy loses. Holding a client for fifteen minutes
//! would be worse. What a client can rely on is an owner decision (#68).
//!
//! # Why a long call reports progress
//!
//! A client that sent a progress token is told every five seconds that its call is still
//! running, and what it is doing, until the call is answered (MCP-09). The heartbeat is the
//! fourth arm of the same race: when a notification is due it is sent inside that arm, with
//! nothing else polled, so it is written before the answer can be. The write is bounded by
//! [`PROGRESS_WRITE_BOUND`]: a client that sent a token and stopped reading holds a call at
//! most that long past its deadline or its cancellation, and then gets no more notifications
//! (#180). Why the write is not a task of its own, and how a tool names its phase, is in
//! [`crate::progress`].

use std::time::Duration;

use futures::FutureExt as _;
use rmcp::ErrorData;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{CallToolResponse, CallToolResult};
use tn_mcp_security::Budget;
use tn_observability::{CallId, Metrics, Outcome, tool_call_span};
use tracing::{Instrument as _, Span};

use crate::error::{ToolErrorKind, ToolFailure};
use crate::progress;

/// Dispatch a tool call through `router`, recording timing and outcome and
/// refusing a result that exceeds the response budget.
///
/// Wraps the whole call in a correlated span so that every upstream request,
/// cache decision and warning logged underneath carries the same `call_id`.
/// Without that, two concurrent calls interleave and the log stops answering
/// "which tool was slow".
///
/// # Errors
///
/// Propagates whatever the router returns; **nothing here converts one kind of
/// failure into another.** A successful result larger than
/// [`Budget::max_response_bytes`] is replaced with a readable
/// [`ToolErrorKind::BudgetExceeded`] failure — see the module docs for why that
/// decision lives at this boundary rather than in each tool.
pub async fn dispatch<S>(
    server: &str,
    metrics: &Metrics,
    router: &ToolRouter<S>,
    context: ToolCallContext<'_, S>,
) -> Result<CallToolResponse, ErrorData>
where
    S: Send + Sync + 'static,
{
    dispatch_within(server, metrics, router, context, TOOL_DEADLINE).await
}

/// The longest a tool call runs before it is answered as too slow. See the module docs.
pub const TOOL_DEADLINE: Duration = Duration::from_secs(600);

/// [`dispatch`] with the deadline as a parameter, for tests that cannot wait ten minutes.
///
/// # Errors
///
/// As [`dispatch`].
pub async fn dispatch_within<S>(
    server: &str,
    metrics: &Metrics,
    router: &ToolRouter<S>,
    context: ToolCallContext<'_, S>,
    deadline: Duration,
) -> Result<CallToolResponse, ErrorData>
where
    S: Send + Sync + 'static,
{
    let pacing = Pacing {
        deadline,
        ..Pacing::default()
    };
    dispatch_paced(server, metrics, router, context, pacing).await
}

/// How long a call may run, and how often it says it still is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pacing {
    /// The longest a call runs before it is answered as too slow. [`TOOL_DEADLINE`].
    pub deadline: Duration,
    /// How often a running call that came with a progress token reports.
    /// [`PROGRESS_EVERY`](crate::progress::PROGRESS_EVERY).
    pub progress_every: Duration,
    /// The longest one progress notification may take to be written. A client that has
    /// stopped reading makes the write wait, and while it waits the call, its deadline and
    /// its cancellation are not polled (#180). [`PROGRESS_WRITE_BOUND`].
    pub progress_write_bound: Duration,
}

/// The longest one progress notification may take to be written, two seconds.
///
/// A healthy client takes the write at once. A call is held at most this long past its
/// deadline or its cancellation by a client that does not read; the heartbeat then stops,
/// because a client that does not drain gains nothing from more notifications.
pub const PROGRESS_WRITE_BOUND: Duration = Duration::from_secs(2);

impl Default for Pacing {
    fn default() -> Self {
        Self {
            deadline: TOOL_DEADLINE,
            progress_every: crate::progress::PROGRESS_EVERY,
            progress_write_bound: PROGRESS_WRITE_BOUND,
        }
    }
}

/// [`dispatch`] with its [`Pacing`] as a parameter, for tests that cannot wait for the
/// real one.
///
/// # Errors
///
/// As [`dispatch`].
pub async fn dispatch_paced<S>(
    server: &str,
    metrics: &Metrics,
    router: &ToolRouter<S>,
    context: ToolCallContext<'_, S>,
    pacing: Pacing,
) -> Result<CallToolResponse, ErrorData>
where
    S: Send + Sync + 'static,
{
    dispatch_admitted(
        server,
        metrics,
        router,
        context,
        pacing,
        crate::admission::process(),
    )
    .await
}

/// [`dispatch_paced`] with the admission controller as a parameter, for tests that need
/// limits of their own.
///
/// # Errors
///
/// As [`dispatch`].
pub async fn dispatch_admitted<S>(
    server: &str,
    metrics: &Metrics,
    router: &ToolRouter<S>,
    context: ToolCallContext<'_, S>,
    pacing: Pacing,
    admission: &crate::admission::Admission,
) -> Result<CallToolResponse, ErrorData>
where
    S: Send + Sync + 'static,
{
    let deadline = pacing.deadline;
    let tool = context.name().to_owned();
    // Asked *before* dispatch, and used to keep unrecognised names out of the
    // metrics map — see `Metrics::record_call`. A caller looping over random
    // tool names would otherwise grow it without bound.
    let declared = router.get(&tool);
    let known = declared.is_some();
    let accepted = declared.map(accepted_arguments).unwrap_or_default();
    let validation_began = std::time::Instant::now();
    let mut context = context;
    let mut adjusted = Vec::new();
    let refused = declared.and_then(|declared| {
        unknown_arguments(&tool, &accepted, context.arguments.as_ref()).or_else(|| {
            match within_limits(declared, context.arguments.as_ref())
                .and_then(|()| into_range(declared, context.arguments.as_mut()))
            {
                Ok(notes) => {
                    adjusted = notes;
                    None
                }
                Err(failure) => Some(failure),
            }
        })
    });

    // A call over the in-flight cap, or over its portal's share, is refused here, before the
    // tool runs and so before any request is made. Taken after the argument checks, so a
    // call that was going to be refused anyway takes no place, and held until the answer
    // is built (#161).
    let portal = context
        .arguments
        .as_ref()
        .and_then(|arguments| arguments.get("portal"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let mut _place = None;
    let refused = match refused {
        Some(refused) => Some(refused),
        None if known => match admission.try_enter(portal.as_deref()) {
            Ok(permit) => {
                _place = Some(permit);
                None
            }
            Err(busy) => Some(busy),
        },
        None => None,
    };

    let unlogged = coordinates_in(context.arguments.as_ref());
    let call = CallId::next();
    let span = tool_call_span(server, &tool, call);
    // The checks above ran before the span existed; reported as its child all the same.
    span.in_scope(|| {
        tn_observability::stage_in(&Span::current(), "validate", None, validation_began).finish();
    });
    let mut in_flight = metrics.begin_call(&tool, known);
    let started = std::time::Instant::now();

    let cancelled = context.request_context.ct.clone();
    // Taken before `context` is handed to the router, which consumes it.
    let phase = progress::new_phase();
    let mut heartbeat = progress::Heartbeat::for_call(
        &context.request_context.peer,
        context.request_context.meta.get_progress_token(),
        &tool,
        pacing.progress_every,
        &phase,
    );
    // `AssertUnwindSafe` is sound here because nothing observes the call's state
    // after a panic: the future is dropped, and the response is built fresh.
    // With it comes how the sources were read: by which route (ADR-0039), and which of them
    // without encryption (ADR-0037).
    let call = std::panic::AssertUnwindSafe(progress::with_phase(
        phase,
        tn_observability::route::collect(router.call(context).instrument(span.clone())),
    ))
    .catch_unwind();
    let mut call = std::pin::pin!(call);
    let too_late = tokio::time::sleep(deadline);
    let mut too_late = std::pin::pin!(too_late);
    let mut withdrawn = false;
    let mut trip = tn_observability::Trip::default();
    let result = if let Some(refused) = refused {
        // The tool never runs: `call` is dropped unpolled.
        refused.into_tool_response()
    } else {
        loop {
            tokio::select! {
                // A client that has said it no longer wants the answer is not made to
                // wait for it, and neither is anything the call was doing.
                biased;
                () = cancelled.cancelled() => {
                    withdrawn = true;
                    // rmcp sends nothing for a cancelled request, so this answer goes nowhere;
                    // it exists only to give the handler something to return.
                    break Err(ErrorData::internal_error(
                        format!("the call to `{tool}` was cancelled"),
                        None,
                    ));
                }
                () = &mut too_late => break too_slow(&tool, deadline),
                caught = &mut call => {
                    break match caught {
                        Ok((answered, came_by)) => {
                            trip = came_by;
                            answered
                        }
                        Err(payload) => panicked(&tool, payload.as_ref(), &span),
                    };
                }
                // Never ready without a progress token. Sent here, with nothing else polled,
                // so a notification is written before the call's answer can be.
                () = progress::Heartbeat::due(&mut heartbeat) => {
                    if let Some(beat) = heartbeat.as_mut() {
                        // Bounded, so a client that stopped reading cannot hold the loop
                        // that polls the call, the deadline and the cancellation (#180).
                        // The write is dropped unfinished and the heartbeat ends: nothing
                        // half-written can follow the answer, because the future that
                        // held it is gone.
                        if tokio::time::timeout(pacing.progress_write_bound, beat.send())
                            .await
                            .is_err()
                        {
                            tracing::debug!(
                                tool = %tool,
                                "a client is not reading progress notifications; stopping them"
                            );
                            heartbeat = None;
                        }
                    }
                }
            }
        }
    };
    let result = in_family_shape(result, &tool, &accepted);
    let result = noting(result, &adjusted);
    let result = naming_the_route(result, trip.route);
    let result = naming_plain_http(result, &trip.in_the_clear);
    // The backstop of #335: whatever the tool did, no hidden or control character leaves
    // in a successful result.
    let result = result.map(|mut response| {
        if crate::backstop::scrub(&mut response) {
            metrics.record_result_scrubbed();
            tracing::warn!(
                tool = %tool,
                "the dispatch-level scrub changed a tool result; the tool did not clean all of its portal text"
            );
        }
        response
    });
    // Before the outcome is classified, so a refused oversize result is counted
    // as the tool error it becomes rather than as the success it was.
    let (result, response_bytes) =
        span.in_scope(|| within_budget_measured(result, &tool, &accepted, &Budget::default()));
    let elapsed = started.elapsed();
    // A cancelled call is not a protocol error: the client did nothing wrong, and no
    // error reached it. Counted as one, it read on the dashboard as a broken client.
    let outcome = if withdrawn {
        Outcome::Cancelled
    } else {
        classify(&result)
    };

    in_flight.recorded();
    metrics.record_call_sized(&tool, known, outcome, elapsed, response_bytes);

    let _entered = span.enter();
    let duration_ms = elapsed.as_millis();
    match outcome {
        Outcome::Ok => tracing::info!(outcome = outcome.as_str(), duration_ms, "tool call"),
        // rmcp cancels a call both when the client sends `notifications/cancelled` and
        // when its connection closes, and the handler cannot tell which.
        Outcome::Cancelled => tracing::info!(
            outcome = outcome.as_str(),
            duration_ms,
            "tool call withdrawn by the client, or its connection closed; its work was dropped"
        ),
        // Both failure arms are logged at `warn` rather than `error`: neither
        // is a fault of this process, and an unreachable portal is a normal
        // Tuesday for this corpus. Reserving `error` for our own bugs keeps it
        // meaningful.
        //
        // With the kind and the reason. Until 2026-12-08 the line said only "tool call
        // failed", so an operator could not tell a portal timing out from a bad
        // argument without asking the model what it had been told (CODE-10).
        Outcome::ToolError | Outcome::ProtocolError => {
            let (kind, reason) = described(&result, &unlogged);
            tracing::warn!(
                outcome = outcome.as_str(),
                duration_ms,
                kind,
                reason,
                "tool call failed"
            );
        }
    }

    result
}

/// The longest reason a failure log line carries, in characters.
///
/// A reason is a sentence this server wrote, but it can quote a portal's URL or a
/// value the model sent, and a log line is not the place for either at length.
const REASON_CHARS: usize = 300;

/// A failed answer's kind and reason, as its log line reports them: the tag and
/// message a model reads for a tool error, the JSON-RPC code and message for a
/// protocol error, without the texts in `unlogged`.
///
/// A tool error without the family's structured payload is reported as
/// `unstructured`, with its text as the reason. rmcp 3.12 answers arguments it
/// cannot deserialise that way — "failed to deserialize parameters: unknown
/// variant …" — before any tool of ours runs, but [`in_family_shape`] reshapes that
/// one before it gets here; `unstructured` is for whatever else a future SDK says.
fn described(
    result: &Result<CallToolResponse, ErrorData>,
    unlogged: &[String],
) -> (String, String) {
    let (kind, reason) = match result {
        Err(error) => (
            format!("protocol_{}", error.code.0),
            error.message.to_string(),
        ),
        Ok(CallToolResponse::Complete(complete)) => {
            let field = |name: &str| {
                crate::error::failure_payload(complete)
                    .and_then(|payload| payload.get(name))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            let text = || {
                complete
                    .content
                    .iter()
                    .find_map(|content| content.as_text().map(|text| text.text.clone()))
                    .unwrap_or_default()
            };
            match field("error") {
                Some(kind) => (kind, field("message").unwrap_or_default()),
                None => ("unstructured".to_owned(), text()),
            }
        }
        Ok(_) => ("unstructured".to_owned(), String::new()),
    };
    (kind, clipped(&without(&reason, unlogged), REASON_CHARS))
}

/// The coordinates among a call's arguments, in each text a refusal can quote them in: as the
/// client wrote them and as this server prints a number.
///
/// A point a caller asks about can be where the caller stands. A refusal quotes it back to the
/// caller, and the log line of that refusal does not (ADR-0030).
fn coordinates_in(arguments: Option<&rmcp::model::JsonObject>) -> Vec<String> {
    let mut texts: Vec<String> = arguments
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.contains("latitude") || name.contains("longitude"))
        .flat_map(|(_, value)| match value {
            serde_json::Value::String(text) => vec![text.clone()],
            serde_json::Value::Number(number) => number
                .as_f64()
                .map(|degrees| degrees.to_string())
                .into_iter()
                .chain([number.to_string()])
                .collect(),
            _ => Vec::new(),
        })
        .filter(|text| !text.is_empty())
        .collect();
    // The longest first, so that a text holding another is taken out whole.
    texts.sort_by_key(|text| std::cmp::Reverse(text.len()));
    texts
}

/// `text` with every whole occurrence of each of `taken` replaced by an ellipsis. An occurrence
/// inside a longer number is that other number, and stays.
fn without(text: &str, taken: &[String]) -> String {
    let in_number = |c: char| c.is_ascii_digit() || c == '.' || c == '-';
    let mut text = text.to_owned();
    for gone in taken {
        let mut kept = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some((before, after)) = rest.split_once(gone.as_str()) {
            kept.push_str(before);
            let whole = !kept.ends_with(in_number)
                && !after
                    .strip_prefix('.')
                    .unwrap_or(after)
                    .starts_with(in_number);
            kept.push_str(if whole { "…" } else { gone });
            rest = after;
        }
        kept.push_str(rest);
        text = kept;
    }
    text
}

/// `text`, cut to `limit` characters with an ellipsis if it was longer.
pub(crate) fn clipped(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((cut, _)) => format!("{}…", text.get(..cut).unwrap_or(text)),
        None => text.to_owned(),
    }
}

/// The answer to a tool call that outran the deadline: a tool error the model can read.
/// The arguments a tool declares, in its schema's order.
fn accepted_arguments(tool: &rmcp::model::Tool) -> Vec<String> {
    tool.input_schema
        .get("properties")
        .and_then(serde_json::Value::as_object)
        .map(|properties| properties.keys().cloned().collect())
        .unwrap_or_default()
}

/// How many refused names a failure quotes, and how much of each.
///
/// The names are the caller's own words, so they are echoed — that is the point — but
/// a model looping on a hallucinated argument list should not be able to make the
/// refusal the longest thing in its context.
const QUOTED_NAMES: usize = 5;
const QUOTED_NAME_CHARS: usize = 64;

/// "It takes `a`, `b` and `c`", or that it takes none.
fn takes(accepted: &[String]) -> String {
    match accepted {
        [] => "It takes no arguments: call it with `{}`.".to_owned(),
        [only] => format!("It takes one argument, `{only}`."),
        _ => format!(
            "It takes {}.",
            accepted
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// A refusal of every argument `tool` does not declare, or `None` when there is none.
fn unknown_arguments(
    tool: &str,
    accepted: &[String],
    arguments: Option<&rmcp::model::JsonObject>,
) -> Option<crate::ToolFailure> {
    let unknown: Vec<&String> = arguments?
        .keys()
        .filter(|name| !accepted.contains(name))
        .collect();
    if unknown.is_empty() {
        return None;
    }
    let quoted: Vec<String> = unknown
        .iter()
        .take(QUOTED_NAMES)
        .map(|name| {
            format!(
                "`{}`",
                name.chars().take(QUOTED_NAME_CHARS).collect::<String>()
            )
        })
        .collect();
    let more = unknown.len().saturating_sub(QUOTED_NAMES);
    let listed = if more == 0 {
        quoted.join(", ")
    } else {
        format!("{} and {more} more", quoted.join(", "))
    };
    Some(
        crate::ToolFailure::invalid_arguments(format!(
            "`{tool}` does not take {listed}; nothing was run. An argument it does not \
             declare would otherwise be ignored, and the answer would not reflect it."
        ))
        .suggesting(takes(accepted)),
    )
}

/// Strings, lists and maps over the size their schema declares are refused before the
/// tool runs (#213); see [`crate::limits`].
fn within_limits(
    tool: &rmcp::model::Tool,
    arguments: Option<&rmcp::model::JsonObject>,
) -> Result<(), crate::ToolFailure> {
    let (Some(arguments), Some(properties)) = (
        arguments,
        tool.input_schema
            .get("properties")
            .and_then(serde_json::Value::as_object),
    ) else {
        return Ok(());
    };
    crate::limits::check(properties, arguments)
}

/// A schema keyword's number, if the property states one.
fn bound(property: &serde_json::Value, keyword: &str) -> Option<f64> {
    property.get(keyword).and_then(serde_json::Value::as_f64)
}

/// Whether a property's `type` admits integers only (with or without `null`).
fn is_integer(property: &serde_json::Value) -> bool {
    match property.get("type") {
        Some(serde_json::Value::String(kind)) => kind == "integer",
        Some(serde_json::Value::Array(kinds)) => {
            kinds.iter().any(|k| k == "integer") && !kinds.iter().any(|k| k == "number")
        }
        _ => false,
    }
}

/// 2^63: a float of this size or more does not fit an `i64`, so it is not rewritten as one.
/// It is left as it was sent and refused when the arguments are read (#538).
const I64_REACH: f64 = 9_223_372_036_854_775_808.0;

/// Whether a property is a count: a whole number whose schema states a window, a `maximum`
/// *and* a `default`, as `Window::schema` writes it. [`into_range`] brings a count into
/// range, and [`crate::surface::advertised`] publishes the range in words instead of as a
/// bound (#538).
pub(crate) fn is_count(property: &serde_json::Value) -> bool {
    is_integer(property)
        && bound(property, "maximum").is_some()
        && property
            .get("default")
            .is_some_and(|default| !default.is_null())
}

/// Numbers outside the range their schema declares, dealt with before the tool runs
/// (TOOL-11, TOOL-12).
///
/// - **A count** ([`is_count`]: every `limit` and `pages`) is brought inside the range, and
///   the note this returns becomes a caveat on the answer. A model that asks for a thousand
///   rows from a tool that returns five hundred gets the five hundred and is told why.
/// - **Any other number out of range is refused**: a latitude, a distance, a negative
///   `offset`. Latitude 95 is not "90, roughly", and offset −5 is not "the first page":
///   each is a mistake, and an answer to the nearest valid question would be a wrong one
///   that looks right.
/// - **An integer argument takes a whole number.** `50.0` is fifty, and is passed on as
///   `50`, in range or not — `serde` refused it in range while the clamp accepted it out
///   of range. `2.5` is refused.
///
/// Every bound comes from the schema the tool was declared with, so a tool's limits are
/// stated once, where its argument is declared, and enforced here for every tool alike. The
/// schema a client is shown leaves a count's bounds out and says in words what happens.
fn into_range(
    tool: &rmcp::model::Tool,
    arguments: Option<&mut rmcp::model::JsonObject>,
) -> Result<Vec<String>, crate::ToolFailure> {
    let mut notes = Vec::new();
    let Some(arguments) = arguments else {
        return Ok(notes);
    };
    let Some(properties) = tool
        .input_schema
        .get("properties")
        .and_then(serde_json::Value::as_object)
    else {
        return Ok(notes);
    };
    for (name, value) in arguments.iter_mut() {
        let (Some(property), Some(given)) = (properties.get(name), value.as_f64()) else {
            continue;
        };
        let integer = is_integer(property);
        if integer && given.fract() != 0.0 {
            return Err(crate::ToolFailure::invalid_arguments(format!(
                "`{name}` is {given}; it must be a whole number. Nothing was run."
            )));
        }
        let (minimum, maximum) = (bound(property, "minimum"), bound(property, "maximum"));
        let below = minimum.filter(|min| given < *min);
        let above = maximum.filter(|max| given > *max);
        let is_count = is_count(property);
        match below.or(above) {
            None => {
                // In range. An integral float is passed on as the integer it is.
                if integer && !value.is_i64() && !value.is_u64() && given.abs() < I64_REACH {
                    *value = serde_json::Value::from(given as i64);
                }
            }
            Some(limit) if is_count => {
                // A schema bound on a count is a small integer; `as` saturates
                // rather than wraps if one ever is not.
                let used = limit as i64;
                let which = if below.is_some() {
                    "below this tool's minimum"
                } else {
                    "above this tool's maximum"
                };
                notes.push(format!(
                    "`{name}` was {given}, {which} of {used}, so {used} was used."
                ));
                *value = serde_json::Value::from(used);
            }
            Some(_) => {
                let range = match (minimum, maximum) {
                    (Some(min), Some(max)) => format!("between {min} and {max}"),
                    (Some(min), None) => format!("at least {min}"),
                    (None, Some(max)) => format!("at most {max}"),
                    (None, None) => "in range".to_owned(),
                };
                return Err(crate::ToolFailure::invalid_arguments(format!(
                    "`{name}` is {given}; it must be {range}. Nothing was run."
                )));
            }
        }
    }
    Ok(notes)
}

/// Where the notes `into_range` made are put in the `_meta` of a successful result that is
/// not an envelope: a JSON array of sentences. Prefixed like [`crate::ERROR_META_KEY`].
pub const NOTES_META_KEY: &str = "io.github.aymenbelarbi/notes";

/// The earlier name of [`NOTES_META_KEY`], written beside it with the same value.
///
/// Deprecated since 1.4.0; it leaves in the next major version, with
/// [`crate::DEPRECATED_ERROR_META_KEY`].
pub const DEPRECATED_NOTES_META_KEY: &str = "tn-gov-data/notes";

/// The notes [`into_range`] made, added to a successful answer's caveats.
///
/// Added to the envelope's `caveats` and `warnings` both, and to the text copy, which
/// is the same JSON: a client reading either half is told. An answer that is not an
/// envelope has no caveats, so its notes go under `_meta` at [`NOTES_META_KEY`]; a failure
/// is left as it is — it says what went wrong itself.
fn noting(
    result: Result<CallToolResponse, ErrorData>,
    notes: &[String],
) -> Result<CallToolResponse, ErrorData> {
    if notes.is_empty() {
        return result;
    }
    let Ok(CallToolResponse::Complete(mut complete)) = result else {
        return result;
    };
    let is_envelope = complete
        .structured_content
        .as_ref()
        .and_then(serde_json::Value::as_object)
        .is_some_and(|object| object.contains_key("data") && object.contains_key("source"));
    if complete.is_error == Some(true) {
        return Ok(CallToolResponse::Complete(complete));
    }
    if !is_envelope {
        // No `caveats` to add to, so the notes ride in `_meta`, where a client that wants
        // them can read them and the answer itself is not changed (#308).
        let meta = complete
            .meta
            .get_or_insert_with(rmcp::model::MetaObject::new);
        let mut all = match meta.remove(NOTES_META_KEY) {
            Some(serde_json::Value::Array(already)) => already,
            _ => Vec::new(),
        };
        all.extend(notes.iter().cloned().map(serde_json::Value::String));
        crate::error::insert_under_both(
            meta,
            NOTES_META_KEY,
            DEPRECATED_NOTES_META_KEY,
            serde_json::Value::Array(all),
        );
        return Ok(CallToolResponse::Complete(complete));
    }
    if let Some(serde_json::Value::Object(envelope)) = complete.structured_content.as_mut() {
        for note in notes {
            let caveat = crate::Caveat::PartialCoverage {
                detail: note.clone(),
            };
            let sentence = serde_json::Value::String(caveat.describe());
            if let Ok(tagged) = serde_json::to_value(&caveat) {
                append(envelope, "caveats", tagged);
            }
            append(envelope, "warnings", sentence);
        }
    }
    if let Some(structured) = complete.structured_content.as_ref() {
        complete.content = vec![rmcp::model::ContentBlock::text(structured.to_string())];
    }
    Ok(CallToolResponse::Complete(complete))
}

/// Where the route is put in the `_meta` of a successful result that is not an envelope.
pub const ROUTE_META_KEY: &str = "io.github.aymenbelarbi/route";

/// The field of an envelope's `source` that holds the route.
pub const ROUTE_FIELD: &str = "route";

/// Say by which route the sources were read: `direct`, `relay` or `copy`.
///
/// In the envelope's `source` and in the text copy, which is the same JSON. An answer that is
/// not an envelope carries it in `_meta`, as it carries its notes. `None`, which is every
/// answer while no relay is configured and no dated copy was read, leaves the answer as it is.
///
/// Written here and not by each tool, because no tool knows it: the HTTP client chose the
/// route, for a request made by this call or by an earlier one whose value is still cached.
fn naming_the_route(
    result: Result<CallToolResponse, ErrorData>,
    route: Option<tn_observability::Route>,
) -> Result<CallToolResponse, ErrorData> {
    let Some(route) = route else {
        return result;
    };
    let Ok(CallToolResponse::Complete(mut complete)) = result else {
        return result;
    };
    if complete.is_error == Some(true) {
        return Ok(CallToolResponse::Complete(complete));
    }
    let named = serde_json::json!(crate::envelope::Route::from(route));
    let source = complete
        .structured_content
        .as_mut()
        .filter(|structured| structured.get("data").is_some())
        .and_then(|structured| structured.get_mut("source"))
        .and_then(serde_json::Value::as_object_mut);
    if let Some(source) = source {
        source.insert(ROUTE_FIELD.to_owned(), named);
        if let Some(structured) = complete.structured_content.as_ref() {
            complete.content = vec![rmcp::model::ContentBlock::text(structured.to_string())];
        }
    } else {
        complete
            .meta
            .get_or_insert_with(rmcp::model::MetaObject::new)
            .insert(ROUTE_META_KEY.to_owned(), named);
    }
    Ok(CallToolResponse::Complete(complete))
}

/// The field of an envelope's `source` that says a source was read without encryption.
pub const TRANSPORT_FIELD: &str = "transport";

/// What [`TRANSPORT_FIELD`] says. An answer whose sources were all read over HTTPS has no such
/// field.
const UNENCRYPTED: crate::envelope::Transport = crate::envelope::Transport::Unencrypted;

/// Where the same is put in the `_meta` of a successful result that is not an envelope.
pub const TRANSPORT_META_KEY: &str = "io.github.aymenbelarbi/transport";

/// Say that a source was read over a connection that was not encrypted, so that its data can
/// have been changed on the way (ADR-0037).
///
/// `in_the_clear` is the sites that the HTTP client read so because they serve no HTTPS. Each
/// becomes a caveat of its own with its sentence, as the two portals that never served HTTPS
/// have from their tools. An envelope with such a caveat, whoever wrote it, then says
/// `"transport": "unencrypted"` in its `source`, where a program looks for it.
fn naming_plain_http(
    result: Result<CallToolResponse, ErrorData>,
    in_the_clear: &std::collections::BTreeSet<String>,
) -> Result<CallToolResponse, ErrorData> {
    let Ok(CallToolResponse::Complete(mut complete)) = result else {
        return result;
    };
    if complete.is_error == Some(true) {
        return Ok(CallToolResponse::Complete(complete));
    }
    let envelope = complete
        .structured_content
        .as_mut()
        .and_then(serde_json::Value::as_object_mut)
        .filter(|object| object.contains_key("data") && object.contains_key("source"));
    let Some(envelope) = envelope else {
        if !in_the_clear.is_empty() {
            complete
                .meta
                .get_or_insert_with(rmcp::model::MetaObject::new)
                .insert(
                    TRANSPORT_META_KEY.to_owned(),
                    serde_json::json!(UNENCRYPTED),
                );
        }
        return Ok(CallToolResponse::Complete(complete));
    };
    let warned_about = |envelope: &rmcp::model::JsonObject, host: Option<&str>| {
        envelope
            .get("caveats")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|caveats| {
                caveats.iter().any(|caveat| {
                    caveat.get("caveat").and_then(serde_json::Value::as_str)
                        == Some("plaintext_transport")
                        && host.is_none_or(|host| {
                            caveat.get("host").and_then(serde_json::Value::as_str) == Some(host)
                        })
                })
            })
    };
    for host in in_the_clear {
        if warned_about(envelope, Some(host)) {
            continue;
        }
        let caveat = crate::Caveat::PlaintextTransport { host: host.clone() };
        let sentence = serde_json::Value::String(caveat.describe());
        if let Ok(tagged) = serde_json::to_value(&caveat) {
            append(envelope, "caveats", tagged);
        }
        append(envelope, "warnings", sentence);
    }
    if !warned_about(envelope, None) {
        return Ok(CallToolResponse::Complete(complete));
    }
    if let Some(source) = envelope
        .get_mut("source")
        .and_then(serde_json::Value::as_object_mut)
    {
        source.insert(TRANSPORT_FIELD.to_owned(), serde_json::json!(UNENCRYPTED));
    }
    if let Some(structured) = complete.structured_content.as_ref() {
        complete.content = vec![rmcp::model::ContentBlock::text(structured.to_string())];
    }
    Ok(CallToolResponse::Complete(complete))
}

/// Push onto an envelope's list, creating it: `caveats` and `warnings` are left out
/// of an envelope that has none.
fn append(envelope: &mut rmcp::model::JsonObject, key: &str, value: serde_json::Value) {
    if let serde_json::Value::Array(items) = envelope
        .entry(key)
        .or_insert_with(|| serde_json::Value::Array(Vec::new()))
    {
        items.push(value);
    }
}

/// rmcp's words, before any tool runs, for arguments it could not deserialise.
const RMCP_DESERIALIZE_PREFIX: &str = "failed to deserialize parameters:";

/// rmcp's refusal of arguments it could not read, in the family's failure shape.
///
/// Only that one refusal is touched: a tool error that is not rmcp's deserialisation
/// message, or that already carries the family's fields, passes through unchanged.
fn in_family_shape(
    result: Result<CallToolResponse, ErrorData>,
    tool: &str,
    accepted: &[String],
) -> Result<CallToolResponse, ErrorData> {
    let Ok(CallToolResponse::Complete(complete)) = &result else {
        return result;
    };
    if complete.is_error != Some(true) || crate::error::failure_payload(complete).is_some() {
        return result;
    }
    let Some(reason) = complete
        .content
        .iter()
        .find_map(|block| block.as_text())
        .and_then(|text| text.text.strip_prefix(RMCP_DESERIALIZE_PREFIX))
        .map(str::trim)
    else {
        return result;
    };
    crate::ToolFailure::invalid_arguments(format!(
        "`{tool}` could not read its arguments: {}",
        in_plain_words(reason)
    ))
    .suggesting(takes(accepted))
    .into_tool_response()
}

/// serde's wording for arguments it refused, without the Rust vocabulary.
///
/// A model reads this message to correct its call, so "unknown variant" becomes "is not
/// a value it accepts" and a type name such as `u32` becomes what it means. Every fact
/// stays: the value that was sent, the values or the type that are accepted, and the
/// argument's name where serde gives it. Wording outside these five refusals passes
/// through unchanged.
fn in_plain_words(reason: &str) -> String {
    if let Some((value, accepted)) = reason
        .strip_prefix("unknown variant ")
        .and_then(|rest| rest.rsplit_once(", expected "))
    {
        let accepted = accepted.strip_prefix("one of ").unwrap_or(accepted);
        return format!("{value} is not a value it accepts; it accepts {accepted}");
    }
    if let Some(rest) = reason.strip_prefix("unknown field ") {
        let name = rest.split_once(", ").map_or(rest, |(name, _)| name);
        return format!("it has no argument named {name}");
    }
    if let Some(name) = reason.strip_prefix("missing field ") {
        return format!("the argument {name} is required");
    }
    for (prefix, what) in [
        ("invalid type: ", "an argument has the wrong type"),
        (
            "invalid value: ",
            "an argument has a value it does not accept",
        ),
    ] {
        if let Some((sent, takes)) = reason
            .strip_prefix(prefix)
            .and_then(|rest| rest.rsplit_once(", expected "))
        {
            return format!(
                "{what}: it was sent {} and takes {}",
                plain_value(sent),
                plain_type(takes)
            );
        }
    }
    reason.to_owned()
}

/// serde's name for what was sent, in JSON's terms.
fn plain_value(sent: &str) -> String {
    for (theirs, ours) in [
        ("floating point ", "number "),
        ("unit value", "null"),
        ("Option value", "null"),
        ("sequence", "a list"),
        ("map", "an object"),
    ] {
        if let Some(rest) = sent.strip_prefix(theirs) {
            return format!("{ours}{rest}");
        }
    }
    sent.to_owned()
}

/// serde's name for what is accepted, in JSON's terms.
fn plain_type(takes: &str) -> String {
    let integer = |sign: char| {
        takes.strip_prefix(sign).is_some_and(|width| {
            width == "size" || (!width.is_empty() && width.bytes().all(|b| b.is_ascii_digit()))
        })
    };
    if integer('u') {
        "a whole number that is not negative".to_owned()
    } else if integer('i') {
        "a whole number".to_owned()
    } else if matches!(takes, "f32" | "f64") {
        "a number".to_owned()
    } else if takes == "a sequence" {
        "a list".to_owned()
    } else if takes == "a map" || takes.starts_with("struct ") {
        "an object".to_owned()
    } else {
        takes.to_owned()
    }
}

fn too_slow(tool: &str, deadline: Duration) -> Result<CallToolResponse, ErrorData> {
    ToolFailure::new(
        ToolErrorKind::PortalUnavailable,
        format!(
            "`{tool}` did not finish within {} s and was stopped",
            deadline.as_secs()
        ),
    )
    .suggesting(
        "A portal is answering very slowly. Try again later, or ask for less: fewer rows, \
         one portal rather than several.",
    )
    .into_tool_response()
}

/// The answer to a tool call whose future panicked.
///
/// The panic message is logged, at `error` because this is a bug in this process,
/// and is **not** sent to the caller: it can quote whatever the panicking code was
/// looking at, which for a parser is the portal's file.
fn panicked(
    tool: &str,
    payload: &(dyn std::any::Any + Send),
    span: &tracing::Span,
) -> Result<CallToolResponse, ErrorData> {
    let detail = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("a panic with a non-string payload");
    let _entered = span.enter();
    tracing::error!(
        panic = detail,
        "tool panicked; answered as an internal error"
    );
    ToolFailure::new(
        ToolErrorKind::Internal,
        format!("the tool `{tool}` failed unexpectedly; this is a bug in the server"),
    )
    .into_tool_response()
}

/// Refuse a successful result that would not fit in one tool call.
///
/// Errors are returned untouched: a failure has already cost the caller
/// nothing, and re-labelling it here would destroy the diagnosis.
///
/// Truncation is deliberately not attempted. Half of a JSON document is not a
/// smaller answer, it is an unparseable one — which is why
/// [`Budget::check_response_bytes`] is a hard error while
/// `Budget::limit_rows` is a flag. The tools that *can* return less already do,
/// per row, and say so with `Caveat::Truncated`; this is the backstop for the
/// case none of them anticipated.
#[cfg(test)]
fn within_budget(
    result: Result<CallToolResponse, ErrorData>,
    tool: &str,
    budget: &Budget,
) -> Result<CallToolResponse, ErrorData> {
    let accepted = ["limit", "query"].map(str::to_owned);
    within_budget_measured(result, tool, &accepted, budget).0
}

/// What a caller can narrow with, from the arguments this tool declares.
///
/// The refusal used to advise "a smaller `limit`, a `query` or a date range" for every tool,
/// including tools with none of those (#279). Only arguments the tool takes are named.
fn narrowing_advice(accepted: &[String]) -> String {
    let has = |name: &str| accepted.iter().any(|a| a == name);
    let mut ways: Vec<String> = Vec::new();
    if has("limit") {
        ways.push("a smaller `limit`".to_owned());
    }
    if has("query") {
        ways.push("a `query`".to_owned());
    }
    if accepted
        .iter()
        .any(|a| a.contains("date") || a.contains("year") || a.contains("period"))
    {
        ways.push("a date range".to_owned());
    }
    let how = match ways.as_slice() {
        [] => "Ask for less, using the arguments this tool takes".to_owned(),
        [only] => format!("Narrow the request with {only}"),
        [head @ .., last] => format!("Narrow the request with {} or {last}", head.join(", ")),
    };
    format!(
        "{how}, and call again. A partial JSON document is not a smaller answer, so this is \
         refused rather than cut."
    )
}

/// [`within_budget`] and the answer's serialised size in bytes, as the metrics record it:
/// 0 for a protocol error or an answer that cannot be measured, the refusal's own size
/// for a result that was too large.
fn within_budget_measured(
    result: Result<CallToolResponse, ErrorData>,
    tool: &str,
    accepted: &[String],
    budget: &Budget,
) -> (Result<CallToolResponse, ErrorData>, u64) {
    let Ok(response) = result else {
        return (result, 0);
    };

    // Only the completed arm carries a payload. `InputRequired` and `Task` are
    // the SEP-2662/2663 extensions, which no server in this family returns and
    // which hold a handle rather than data — there is nothing to bound.
    let CallToolResponse::Complete(ref complete) = response else {
        return (Ok(response), 0);
    };

    let serialising = tn_observability::stage("serialise");
    let measured = serialized_len(complete, budget.max_response_bytes);
    serialising.finish();
    let Some(bytes) = measured else {
        // Not measurable, which means not serializable, which means the
        // transport is about to fail on it anyway. Passing it through leaves
        // that failure where it can be diagnosed rather than disguising it as a
        // budget problem.
        return (Ok(response), 0);
    };

    let checking = tn_observability::stage("size_check");
    let within = budget.check_response_bytes(bytes).is_ok();
    checking.finish();
    if within {
        return (Ok(response), bytes as u64);
    }

    tracing::warn!(
        tool,
        bytes,
        limit = budget.max_response_bytes,
        "refused a tool result larger than the response budget"
    );
    let refused = ToolFailure::new(
        ToolErrorKind::BudgetExceeded,
        // Not `bytes`: counting stops at the first write past the limit, so it is where the
        // walk was cut, not how large the result is. A result several times the limit would
        // read as barely over it, and a caller would narrow too little (#308). The true size
        // would cost serialising all of it, which the sink exists to avoid.
        format!(
            "`{tool}` produced a result of more than {} bytes, the limit for one tool call",
            budget.max_response_bytes
        ),
    )
    .suggesting(narrowing_advice(accepted))
    .into_tool_response();
    let refusal_bytes = match &refused {
        Ok(CallToolResponse::Complete(complete)) => serialized_len(complete, usize::MAX),
        _ => None,
    };
    (refused, refusal_bytes.unwrap_or(0) as u64)
}

/// Serialized size of a completed result, or `None` if it cannot be serialized.
///
/// Counts into a sink rather than building the bytes, so measuring never
/// allocates a second copy of the result — `serde_json` hands the sink slices
/// of data that already exists.
///
/// The sink also refuses once `ceiling` is passed, which stops the walk part way
/// through a result made of **many** pieces: five hundred rows over budget stop
/// at whichever row crossed the line. It does *not* shorten a single oversize
/// string, because `serde_json` emits an unescaped string in one `write` — but
/// that case costs no copy either, so the bound that matters is the one on
/// allocation and it holds in both.
///
/// The returned length is the true one up to where counting stopped, which is
/// all the caller needs: everything past the ceiling is over budget by
/// definition.
fn serialized_len(result: &CallToolResult, ceiling: usize) -> Option<usize> {
    let mut sink = CountingSink {
        written: 0,
        ceiling,
    };
    match serde_json::to_writer(&mut sink, result) {
        Ok(()) => Some(sink.written),
        // Either the value is not serializable, or the sink stopped early. The
        // second is the interesting case and is distinguished by having already
        // passed the ceiling.
        Err(_) if sink.written > ceiling => Some(sink.written),
        Err(_) => None,
    }
}

/// A `Write` that counts and refuses to keep counting past a ceiling.
struct CountingSink {
    written: usize,
    ceiling: usize,
}

impl std::io::Write for CountingSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.written = self.written.saturating_add(buf.len());
        if self.written > self.ceiling {
            // Stops `serde_json` walking the rest of a result that is already
            // over budget. The error is the signal, not a fault.
            return Err(std::io::Error::other("over the response budget"));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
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
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::panic,
        clippy::indexing_slicing
    )]

    use rmcp::model::CallToolResult;

    use super::*;

    fn object(pairs: &[(&str, serde_json::Value)]) -> rmcp::model::JsonObject {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn an_argument_the_tool_does_not_declare_is_refused_by_name() {
        let accepted = names(&["portal", "query", "limit"]);
        let sent = object(&[("query", "eau".into()), ("organisation", "x".into())]);
        let failure = unknown_arguments("search_tunisian_open_data", &accepted, Some(&sent))
            .expect("refused");
        assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments);
        assert!(
            failure.message().contains("`organisation`"),
            "{}",
            failure.message()
        );
        assert!(
            !failure.message().contains("`query`"),
            "a declared argument is not blamed: {}",
            failure.message()
        );
        let suggestion = failure.suggestion().unwrap_or_default();
        assert!(
            suggestion.contains("`portal`, `query`, `limit`"),
            "{suggestion}"
        );
    }

    #[test]
    fn declared_arguments_and_none_at_all_pass() {
        let accepted = names(&["portal"]);
        assert!(unknown_arguments("t", &accepted, None).is_none());
        assert!(unknown_arguments("t", &accepted, Some(&object(&[]))).is_none());
        assert!(
            unknown_arguments(
                "t",
                &accepted,
                Some(&object(&[("portal", "agridata".into())]))
            )
            .is_none()
        );
    }

    #[test]
    fn a_tool_with_no_arguments_says_so() {
        let failure = unknown_arguments("list_portals", &[], Some(&object(&[("x", 1.into())])))
            .expect("refused");
        assert!(
            failure
                .suggestion()
                .unwrap_or_default()
                .contains("takes no arguments"),
            "{failure:?}"
        );
    }

    #[test]
    fn a_flood_of_invented_names_is_quoted_briefly() {
        let long = "n".repeat(10_000);
        let mut sent = rmcp::model::JsonObject::new();
        for i in 0..50 {
            sent.insert(format!("{long}{i}"), serde_json::Value::Null);
        }
        let failure = unknown_arguments("t", &[], Some(&sent)).expect("refused");
        assert!(
            failure.message().len() < 1_000,
            "{}",
            failure.message().len()
        );
        assert!(
            failure.message().contains("and 45 more"),
            "{}",
            failure.message()
        );
    }

    fn tool_with(properties: serde_json::Value) -> rmcp::model::Tool {
        let schema = serde_json::json!({"type": "object", "properties": properties});
        let serde_json::Value::Object(schema) = schema else {
            unreachable!("built as an object")
        };
        rmcp::model::Tool::new("t", "d", std::sync::Arc::new(schema))
    }

    #[test]
    fn only_a_count_is_clamped_and_every_other_bound_refuses() {
        let tool = tool_with(serde_json::json!({
            "limit": {"type": ["integer", "null"], "minimum": 1, "maximum": 50, "default": 10},
            "offset": {"type": ["integer", "null"], "minimum": 0, "maximum": 4_294_967_295_u64},
            "near": {"type": ["number", "null"], "minimum": -90.0, "maximum": 90.0}
        }));
        let mut asked = object(&[("limit", 500.into())]);
        let notes = into_range(&tool, Some(&mut asked)).expect("clamped");
        assert_eq!(asked["limit"], 50);
        assert_eq!(notes.len(), 1, "{notes:?}");

        let mut asked = object(&[("limit", 0.into())]);
        into_range(&tool, Some(&mut asked)).expect("clamped");
        assert_eq!(asked["limit"], 1, "below the minimum is raised to it");

        for (name, value) in [
            ("offset", serde_json::json!(-1)),
            ("near", serde_json::json!(91.5)),
        ] {
            let mut asked = object(&[(name, value.clone())]);
            let failure = into_range(&tool, Some(&mut asked)).expect_err(name);
            assert_eq!(failure.kind(), ToolErrorKind::InvalidArguments, "{name}");
            assert_eq!(
                asked[name], value,
                "{name}: a refused value is not rewritten"
            );
        }
    }

    #[test]
    fn an_integer_argument_takes_a_whole_number_however_written() {
        let tool = tool_with(serde_json::json!({
            "limit": {"type": "integer", "minimum": 1, "maximum": 50, "default": 10}
        }));
        let mut asked = object(&[("limit", serde_json::json!(20.0))]);
        assert!(into_range(&tool, Some(&mut asked)).expect("ok").is_empty());
        assert!(
            asked["limit"].is_i64(),
            "20.0 is passed on as 20: {:?}",
            asked["limit"]
        );
        // One past the largest `usize`, which JSON readers hold as a float: not an index
        // that happens to be `i64::MAX`.
        let open = tool_with(serde_json::json!({"table": {"type": "integer", "minimum": 0}}));
        let past = serde_json::json!(18_446_744_073_709_551_616.0);
        let mut asked = object(&[("table", past.clone())]);
        into_range(&open, Some(&mut asked)).expect("left to the reader of the arguments");
        assert_eq!(asked["table"], past);
        let mut asked = object(&[("limit", serde_json::json!(2.5))]);
        assert!(
            into_range(&tool, Some(&mut asked)).is_err(),
            "a fraction is refused"
        );
        // A number type is not an integer type.
        assert!(!is_integer(
            &serde_json::json!({"type": ["number", "null"]})
        ));
        assert!(is_integer(
            &serde_json::json!({"type": ["integer", "null"]})
        ));
    }

    #[test]
    fn rmcps_deserialisation_refusal_is_reshaped_and_nothing_else_is() {
        let rmcp_said = Ok(CallToolResponse::Complete(CallToolResult::error(vec![
            rmcp::model::ContentBlock::text(
                "failed to deserialize parameters: invalid type: integer `2019`, expected a string",
            ),
        ])));
        let reshaped = in_family_shape(rmcp_said, "query_tabular_dataset", &names(&["filters"]));
        let Ok(CallToolResponse::Complete(result)) = &reshaped else {
            panic!("still a tool error")
        };
        let payload = crate::error::failure_payload(result).expect("the family's fields");
        assert_eq!(payload["error"], "invalid_arguments");
        let message = payload["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("integer `2019`") && message.contains("a string"),
            "what was sent and what is accepted are kept: {payload:?}"
        );
        assert!(
            !message.contains("invalid type"),
            "serde's vocabulary is not sent to a model: {payload:?}"
        );

        // Any other unstructured tool error, a success, or a protocol error: untouched.
        let other = CallToolResult::error(vec![rmcp::model::ContentBlock::text("something")]);
        let kept = in_family_shape(Ok(CallToolResponse::Complete(other.clone())), "t", &[]);
        assert!(matches!(kept, Ok(CallToolResponse::Complete(r)) if r == other));
        let protocol = in_family_shape(Err(ErrorData::internal_error("x", None)), "t", &[]);
        assert!(protocol.is_err());
    }

    #[test]
    fn a_refused_argument_is_explained_without_rust_vocabulary() {
        for (serde_said, plain) in [
            (
                "unknown variant `atlantis`, expected one of `data-gov-tn`, `agridata`",
                "`atlantis` is not a value it accepts; it accepts `data-gov-tn`, `agridata`",
            ),
            (
                "unknown variant `x`, expected `asc` or `desc`",
                "`x` is not a value it accepts; it accepts `asc` or `desc`",
            ),
            (
                "unknown field `colour`, expected one of `query`, `limit`",
                "it has no argument named `colour`",
            ),
            ("missing field `query`", "the argument `query` is required"),
            (
                "invalid type: integer `2019`, expected a string",
                "an argument has the wrong type: it was sent integer `2019` and takes a string",
            ),
            (
                "invalid type: floating point `1.5`, expected u32",
                "an argument has the wrong type: it was sent number `1.5` and takes a whole \
                 number that is not negative",
            ),
            (
                "invalid type: map, expected a sequence",
                "an argument has the wrong type: it was sent an object and takes a list",
            ),
            (
                "invalid value: integer `-1`, expected usize",
                "an argument has a value it does not accept: it was sent integer `-1` and \
                 takes a whole number that is not negative",
            ),
            (
                "something serde does not say",
                "something serde does not say",
            ),
        ] {
            assert_eq!(in_plain_words(serde_said), plain);
        }
    }

    #[test]
    fn a_failure_is_described_by_its_kind_and_its_reason() {
        let tool_error = ToolFailure::new(
            ToolErrorKind::PortalUnavailable,
            "portal `transport` did not answer: operation timed out",
        )
        .into_tool_response();
        assert_eq!(
            described(&tool_error, &[]),
            (
                "portal_unavailable".to_owned(),
                "portal `transport` did not answer: operation timed out".to_owned()
            )
        );

        let protocol_error = Err(ErrorData::invalid_params("missing field `query`", None));
        let (kind, reason) = described(&protocol_error, &[]);
        assert_eq!(kind, "protocol_-32602");
        assert_eq!(reason, "missing field `query`");
    }

    #[test]
    fn a_long_reason_is_clipped_on_a_character_boundary() {
        let arabic = "ب".repeat(REASON_CHARS + 50);
        let clipped = clipped(&arabic, REASON_CHARS);
        assert_eq!(
            clipped.chars().count(),
            REASON_CHARS + 1,
            "the cut plus an ellipsis"
        );
        assert!(clipped.ends_with('…'));
        assert_eq!(super::clipped("short", REASON_CHARS), "short");
    }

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

    // ----------------------------------------------------- response budget

    /// A budget small enough to exercise without allocating a megabyte.
    fn tiny() -> Budget {
        Budget {
            max_response_bytes: 256,
            ..Budget::default()
        }
    }

    /// A successful result carrying `bytes` worth of text.
    fn result_of_size(bytes: usize) -> Result<CallToolResponse, ErrorData> {
        Ok(
            CallToolResult::success(vec![rmcp::model::ContentBlock::text("x".repeat(bytes))])
                .into(),
        )
    }

    /// #279: the refusal names only the narrowing arguments the tool declares.
    #[test]
    fn the_budget_refusal_names_only_arguments_the_tool_takes() {
        let names = |list: &[&str]| list.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let both = narrowing_advice(&names(&["limit", "query", "from_date"]));
        assert!(
            both.contains("`limit`") && both.contains("`query`") && both.contains("date range")
        );
        let only_limit = narrowing_advice(&names(&["slug", "limit", "offset"]));
        assert!(only_limit.contains("`limit`"), "{only_limit}");
        assert!(!only_limit.contains("`query`"), "{only_limit}");
        assert!(!only_limit.contains("date range"), "{only_limit}");
        let none = narrowing_advice(&names(&["slug"]));
        assert!(
            !none.contains("`limit`") && !none.contains("`query`"),
            "{none}"
        );
    }

    #[test]
    fn a_result_inside_the_budget_passes_through_untouched() {
        let original = result_of_size(16);
        let kept = within_budget(original, "search_tunisian_open_data", &tiny());
        assert_eq!(classify(&kept), Outcome::Ok, "a small result is a success");
    }

    /// The route is in the envelope's `source` and in the text copy, in `_meta` of an answer
    /// that is not an envelope, and nowhere in a failure or when nobody noted one.
    #[test]
    fn the_route_is_named_in_every_shape_of_answer_and_only_when_there_is_one() {
        use tn_observability::Route;

        let envelope = serde_json::json!({ "data": [1], "source": { "portal": "ins" } });
        let answer = || {
            let mut answer = CallToolResult::success(vec![rmcp::model::ContentBlock::text(
                envelope.to_string(),
            )]);
            answer.structured_content = Some(envelope.clone());
            answer
        };
        let complete = |result| match result {
            Ok(CallToolResponse::Complete(complete)) => complete,
            other => panic!("expected a completed result, got {other:?}"),
        };

        let unchanged = complete(naming_the_route(Ok(answer().into()), None));
        assert_eq!(unchanged.structured_content, Some(envelope.clone()));
        assert!(unchanged.meta.is_none());

        let named = complete(naming_the_route(Ok(answer().into()), Some(Route::Relay)));
        let structured = named.structured_content.expect("structured");
        assert_eq!(
            structured,
            serde_json::json!({ "data": [1], "source": { "portal": "ins", "route": "relay" } })
        );
        let text = named
            .content
            .first()
            .and_then(|block| block.as_text())
            .expect("a text copy");
        assert_eq!(text.text, structured.to_string());

        let mut plain = CallToolResult::success(Vec::new());
        plain.structured_content = Some(serde_json::json!({ "rows": [] }));
        let named = complete(naming_the_route(Ok(plain.into()), Some(Route::Copy)));
        assert_eq!(
            named.structured_content,
            Some(serde_json::json!({ "rows": [] }))
        );
        assert_eq!(
            named.meta.and_then(|mut meta| meta.remove(ROUTE_META_KEY)),
            Some(serde_json::json!("copy"))
        );

        let mut failed = answer();
        failed.is_error = Some(true);
        let failed = complete(naming_the_route(Ok(failed.into()), Some(Route::Relay)));
        assert_eq!(failed.structured_content, Some(envelope));
        assert!(failed.meta.is_none());
    }

    /// A source read without encryption is named once, by a caveat, its sentence and the
    /// field of `source`, whether the client noted it or the tool had said so itself (#691).
    #[test]
    fn an_answer_read_in_the_clear_says_so_in_every_shape() {
        let sites = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        let answer = |structured: &serde_json::Value| {
            let mut answer = CallToolResult::success(vec![rmcp::model::ContentBlock::text(
                structured.to_string(),
            )]);
            answer.structured_content = Some(structured.clone());
            answer
        };
        let complete = |result| match result {
            Ok(CallToolResponse::Complete(complete)) => complete,
            other => panic!("expected a completed result, got {other:?}"),
        };
        let caveat = serde_json::json!({ "caveat": "plaintext_transport", "host": "a.example" });
        let sentence = "Fetched from a.example over plain HTTP; that portal serves no HTTPS, so \
                        the content was not authenticated in transit.";
        let envelope = serde_json::json!({ "data": [1], "source": { "portal": "ins" } });
        let said = serde_json::json!({
            "data": [1],
            "source": { "portal": "ins", "transport": "unencrypted" },
            "caveats": [caveat],
            "warnings": [sentence],
        });

        let silent = complete(naming_plain_http(Ok(answer(&envelope).into()), &sites(&[])));
        assert_eq!(silent.structured_content, Some(envelope.clone()));

        let noted = complete(naming_plain_http(
            Ok(answer(&envelope).into()),
            &sites(&["a.example"]),
        ));
        assert_eq!(noted.structured_content, Some(said.clone()));
        let text = noted.content.first().and_then(|block| block.as_text());
        assert_eq!(text.expect("a text copy").text, said.to_string());

        // The tool said it already, as the tools of the two old portals do: nothing twice.
        let mut by_the_tool = said.clone();
        by_the_tool["source"]
            .as_object_mut()
            .expect("an object")
            .remove("transport");
        for noted in [sites(&[]), sites(&["a.example"])] {
            let once = complete(naming_plain_http(Ok(answer(&by_the_tool).into()), &noted));
            assert_eq!(once.structured_content, Some(said.clone()));
        }

        let plain = serde_json::json!({ "rows": [] });
        let outside = complete(naming_plain_http(
            Ok(answer(&plain).into()),
            &sites(&["a.example"]),
        ));
        assert_eq!(outside.structured_content, Some(plain));
        assert_eq!(
            outside
                .meta
                .and_then(|mut meta| meta.remove(TRANSPORT_META_KEY)),
            Some(serde_json::json!("unencrypted"))
        );

        let mut failed = answer(&envelope);
        failed.is_error = Some(true);
        let failed = complete(naming_plain_http(Ok(failed.into()), &sites(&["a.example"])));
        assert_eq!(failed.structured_content, Some(envelope));
    }

    #[test]
    fn a_result_over_the_budget_becomes_a_readable_tool_error() {
        // Not a protocol error: the model has to be able to read this and
        // narrow its request, which is the whole reason `BudgetExceeded` is on
        // the tool side of the taxonomy.
        let refused = within_budget(result_of_size(4_096), "find_taxi_lines", &tiny());
        assert_eq!(classify(&refused), Outcome::ToolError);

        let CallToolResponse::Complete(complete) = refused.expect("a tool error is `Ok`") else {
            panic!("expected a completed result");
        };
        let payload = serde_json::Value::Object(
            crate::error::failure_payload(&complete)
                .expect("the failure is structured")
                .clone(),
        );
        let field = |name: &str| -> String {
            payload
                .get(name)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(field("error"), "budget_exceeded");
        assert!(
            field("message").contains("find_taxi_lines"),
            "the failure names the tool that produced it: {payload}"
        );
        assert!(
            field("suggestion").contains("Narrow"),
            "the model is told what to do next: {payload}"
        );
    }

    /// #308: a result several times over the budget is counted only up to the point it
    /// crossed the line. The refusal must not present that stop point as its size.
    #[test]
    fn the_budget_refusal_does_not_present_the_stop_point_as_the_size() {
        let many = CallToolResult::success(
            (0..2_000)
                .map(|_| rmcp::model::ContentBlock::text("y".repeat(64)))
                .collect(),
        );
        let stop = serialized_len(&many, 256).expect("measurable");
        let total = serialized_len(&many, usize::MAX).expect("measurable");
        assert!(
            total > 100 * stop,
            "the fixture is far over: {stop} of {total}"
        );

        let refused = within_budget(Ok(many.into()), "find_taxi_lines", &tiny());
        let CallToolResponse::Complete(complete) = refused.expect("a tool error") else {
            panic!("expected a completed result");
        };
        let payload = crate::error::failure_payload(&complete).expect("structured");
        let message = payload
            .get("message")
            .and_then(serde_json::Value::as_str)
            .expect("a message");
        assert!(
            !message.contains(&stop.to_string()),
            "the stop point {stop} is stated as the size: {message}"
        );
        assert!(message.contains("more than 256 bytes"), "{message}");
    }

    /// #308: a clamped limit on a result that is not an envelope reaches the caller, in the
    /// result's `_meta`, and not as a partial-coverage caveat.
    #[test]
    fn a_clamp_note_on_a_result_that_is_not_an_envelope_is_put_in_meta() {
        let note = "`limit` was 900, above this tool's maximum of 500, so 500 was used.".to_owned();
        let mut plain = CallToolResult::success(vec![rmcp::model::ContentBlock::text("[]")]);
        plain.structured_content = Some(serde_json::json!({ "rows": [] }));
        let noted = noting(Ok(plain.into()), std::slice::from_ref(&note));
        let CallToolResponse::Complete(complete) = noted.expect("still a result") else {
            panic!("expected a completed result");
        };
        let notes = complete
            .meta
            .as_ref()
            .and_then(|meta| meta.get(NOTES_META_KEY))
            .and_then(serde_json::Value::as_array)
            .expect("the notes are in `_meta`");
        assert_eq!(notes, &[serde_json::Value::String(note)]);
        assert_eq!(NOTES_META_KEY, "io.github.aymenbelarbi/notes");
        let meta = complete.meta.as_ref().expect("metadata");
        assert_eq!(
            meta.get("tn-gov-data/notes"),
            meta.get(NOTES_META_KEY),
            "the deprecated key carries the same notes until the next major version (#539)"
        );
        assert_eq!(
            complete.structured_content,
            Some(serde_json::json!({ "rows": [] })),
            "the answer itself is untouched"
        );

        // An error keeps its own diagnosis and gets no notes.
        let failed = noting(
            Ok(CallToolResult::error(vec![]).into()),
            &["a note".to_owned()],
        );
        let CallToolResponse::Complete(failed) = failed.expect("still a result") else {
            panic!("expected a completed result");
        };
        assert!(failed.meta.is_none());
    }

    #[test]
    fn a_failure_is_never_relabelled_as_a_budget_problem() {
        // The rule that survived from the version of this module that did no
        // budgeting: an error keeps its diagnosis.
        let original = Err(ErrorData::invalid_params("bad `limit`", None));
        let kept = within_budget(original, "query_tabular_dataset", &tiny());
        let error = kept.expect_err("still an error");
        assert!(error.message.contains("bad `limit`"));
    }

    #[test]
    fn measuring_a_many_piece_result_stops_near_the_ceiling() {
        // The shape a runaway result actually has: many rows, not one enormous
        // cell. `find_taxi_lines` over twenty resources is two hundred
        // descriptions, and a portal that doubled every one of them should not
        // cost a full walk to refuse.
        let many = CallToolResult::success(
            (0..4_000)
                .map(|_| rmcp::model::ContentBlock::text("y".repeat(64)))
                .collect(),
        );
        let total = serialized_len(&many, usize::MAX).expect("measurable");
        let measured = serialized_len(&many, 1_024).expect("measurable");

        assert!(measured > 1_024, "it did pass the ceiling");
        assert!(
            measured < total / 10,
            "counting walked {measured} of {total} bytes; it should have stopped near 1024"
        );
    }

    #[test]
    fn one_oversize_string_is_still_measured_and_still_refused() {
        // The case the sink cannot cut short, stated rather than glossed:
        // `serde_json` writes an unescaped string in a single call, so the
        // whole thing is counted. Nothing is copied to do it, and the verdict
        // is the same.
        let huge = CallToolResult::success(vec![rmcp::model::ContentBlock::text(
            "y".repeat(4 * 1024 * 1024),
        )]);
        let measured = serialized_len(&huge, 1_024).expect("measurable");
        assert!(measured > 4 * 1024 * 1024);
        assert!(tiny().check_response_bytes(measured).is_err());
    }

    #[test]
    fn the_default_budget_is_the_one_dispatch_actually_applies() {
        // `dispatch` hardcodes `Budget::default()`, so a change to that
        // constant changes every tool's ceiling. Pinning it here means the
        // change is deliberate rather than incidental.
        assert_eq!(Budget::default().max_response_bytes, 1024 * 1024);
    }

    #[test]
    fn an_explicit_false_is_error_flag_is_success() {
        let mut complete = CallToolResult::success(vec![]);
        complete.is_error = Some(false);
        assert_eq!(classify(&Ok(complete.into())), Outcome::Ok);
    }

    /// #718: the caller reads the value that was refused, and the log line does not hold it.
    #[test]
    fn a_coordinate_is_taken_out_of_a_logged_reason() {
        let arguments = serde_json::json!({
            "near_latitude": 136.25, "near_longitude": "10,1815", "latitude": 9, "query": "9",
        });
        let unlogged = coordinates_in(arguments.as_object());
        assert_eq!(unlogged, ["10,1815", "136.25", "136.25", "9", "9"]);
        for (said, logged) in [
            (
                "`near_latitude` is 136.25; it must be between -90 and 90. Nothing was run.",
                "`near_latitude` is …; it must be between -90 and 90. Nothing was run.",
            ),
            (
                "invalid type: string \"10,1815\"",
                "invalid type: string \"…\"",
            ),
            ("got 9.", "got …."),
            (
                "got 1136.25, 136.254, 9.5 and -9",
                "got 1136.25, 136.254, 9.5 and -9",
            ),
        ] {
            assert_eq!(without(said, &unlogged), logged);
        }
        assert!(coordinates_in(None).is_empty());
    }
}

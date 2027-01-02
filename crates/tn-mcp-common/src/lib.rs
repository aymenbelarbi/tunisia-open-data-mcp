//! Protocol glue shared by every server in the family.
//!
//! Domain logic must not depend on [`rmcp`] directly — it goes through this
//! crate — so the SDK stays replaceable. This crate has no domain dependencies
//! of its own in return: it knows nothing about CKAN, HTTP or spreadsheets.
//!
//! Two rules from the 2026-07-28 specification shape it:
//!
//! - **Stateless core.** No hidden per-connection business state. Where a
//!   workflow needs continuity, mint an explicit handle with a documented
//!   expiry and require it back on the next call. rmcp 3.x has machinery for
//!   exactly this (SEP-2322 multi-round-trip, `CallToolResponse::InputRequired`
//!   and `requestState`); nothing in this family needs a second round yet, so
//!   it is deliberately unused. When something does, note that `requestState`
//!   is echoed back by the client **verbatim** and must be verified before it
//!   is trusted.
//! - **Deterministic catalogs.** `tools/list` must return the same order every
//!   time, so client-side and prompt caches stay stable.
//!
//! # What this crate does *not* do
//!
//! It does not wrap `rmcp::handler::server::router::tool::ToolRouter`.
//!
//! That was the original plan, until reading the SDK showed the requirement was
//! already met: `ToolRouter` stores routes in a `HashMap`, but `list_all()`
//! sorts by name before returning them. Wrapping it would have added a layer
//! that fights the `#[tool_router]` and `#[tool]` macros — which also generate
//! `ServerHandler::get_tool`, whose absence silently disables argument
//! validation — in exchange for a property the SDK already guarantees.
//!
//! So ordering is *verified* rather than reimplemented; see
//! `tests/tool_surface.rs`, which fails if a future SDK version stops sorting.
//!
//! # What it does do
//!
//! - [`ToolFailure`] — the error taxonomy, and the one place that decides
//!   between `Err(ErrorData)` (opaque to the caller) and
//!   `Ok(CallToolResult::error(...))` (read by the model). Getting this
//!   backwards is silent and expensive; see [`error`] for the reasoning.
//! - [`ResultEnvelope`] — every successful result in one shape: the answer, its
//!   provenance, and what is wrong with it. The corpus is full of results that
//!   are correct and misleading at once, so [`Caveat`] is a first-class part of
//!   the return type rather than a note in a description.
//! - [`Window`] — how many rows a tool returns when the caller does not say.
//!   Ten tools wrote `unwrap_or(d).clamp(1, m)` by hand, six distinct literal
//!   pairs; the numbers should differ per tool, the arithmetic should not.
//! - [`ServerIdentity`] — `get_info`, with the protocol version pinned to
//!   `2026-07-28`, set explicitly so the claimed revision moves with this crate
//!   rather than with the SDK.

/// The MCP SDK, re-exported.
///
/// Server crates depend on this crate rather than on `rmcp` directly, so
/// "domain logic must not depend on the SDK" is something the dependency graph
/// can be checked against instead of something a reviewer has to remember. It
/// also pins one SDK version for the whole family: two crates on different
/// `rmcp` minors would fail to exchange `ErrorData` at all.
pub use rmcp;

pub mod admission;
pub mod backstop;
pub mod blocking;
pub mod date;

pub mod discovery;
pub mod error;
pub mod filters;
pub mod id;
pub mod instrument;
pub mod limits;
pub mod number;
pub mod portable;
pub mod progress;
pub mod routing;
pub mod surface;
pub mod terms;
pub mod value_state;

mod envelope;
mod governorates;
mod identity;
mod reading_order;
mod server_name;
mod subscription;
mod text;
mod unreadable;
mod window;

pub use blocking::{off_the_workers, off_the_workers_keeping};
pub use discovery::{
    DocumentMetadata, FetchedDocument, FetchedParts, SearchCaveat, SearchHit, SearchHits,
    SourceState, SourceStatus, UNTRUSTED_TEXT_NOTICE,
};
pub use envelope::{
    CacheAge, Caveat, FieldClass, FieldClassEntry, Provenance, ResultEnvelope, Route, Transport,
    page, rfc3339_utc, truncate, unsteady_listing,
};
pub use error::{
    DEPRECATED_ERROR_META_KEY, ERROR_META_KEY, ToolErrorKind, ToolFailure, cache_key,
    describe_with_causes, failure_payload,
};
pub use governorates::{
    Governorate, MatchKind, NOT_ESTABLISHED, PlaceMatch, Resolution, gazetteer_edition,
    governorate, governorate_by_ins_code, governorates, match_place, place_key, resolve_in,
    resolve_place, same_place,
};
pub use id::{DocumentId, DocumentKind};
pub use identity::{PROJECT_URL, ServerIdentity};
pub use instrument::{
    DEPRECATED_NOTES_META_KEY, NOTES_META_KEY, Pacing, ROUTE_FIELD, ROUTE_META_KEY, TOOL_DEADLINE,
    TRANSPORT_FIELD, TRANSPORT_META_KEY, dispatch, dispatch_admitted, dispatch_paced,
    dispatch_within,
};
pub use portable::portable;
pub use reading_order::{facing_brackets, reading_order, signs_in_arabic};
pub use server_name::{HasMeta, SERVER_INFO_META_KEY, named};
pub use subscription::{NOTHING_TO_SEND, announce_end};
pub use surface::{SURFACE_TTL_MS, advertised, discovery, tool_list};
pub use text::{
    CATALOGUE_SPELLINGS, accent_variants, catalogue_spellings, fold, has_arabic_letters,
    lacks_arabic_letters, no_arabic_letters_caveat, no_match_caveat, no_match_hint, script_label,
    text_caveats,
};
pub use unreadable::{MISSING_LETTER, Readable, UNREADABLE, letters_out_of_place, readable};
pub use window::{
    PastTheEnd, Window, cell_rows, check_offset, documented, next_offset, slice_page,
};

/// Shorthand for a tool body that may fail.
pub type ToolResult<T> = Result<T, ToolFailure>;

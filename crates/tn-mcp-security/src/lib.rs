//! Security controls applied at trust boundaries.
//!
//! Every portal response is untrusted input until validated, and security
//! decisions are made here rather than delegated to the model.
//!
//! # What is *not* here
//!
//! The **host allowlist lives in [`tn-http`]**, not in this crate, despite what
//! an earlier draft of this file said. It has to: an allowlist is only worth
//! anything if it sits on the code path that opens the connection, and that is
//! `tn_http::PortalClient`. A second copy here would be advisory, and an
//! advisory allowlist is a comment. (The subtlety it has to handle is still
//! real — resource download URLs legitimately point at *sibling* portals,
//! because the national catalog harvests them — but it is handled there.)
//!
//! Transport byte caps belong to `tn_http::PortalClientConfig` and parser
//! limits to `tn_tabular::IngestLimits`, for the same reason: enforcement
//! belongs where the bytes are.
//!
//! # What is here
//!
//! The two boundaries nothing else covers.
//!
//! **Caller input that becomes something else.** A tool argument that ends up
//! as a filename or as a segment of an upstream URL is the classic traversal
//! vector, and this repository has a real instance of it: `tn-cache` names
//! files after cache keys. [`validate::cache_key`] returns a [`SafeKey`] that
//! `tn-cache` demands, so traversal is a type error rather than a review
//! comment.
//!
//! **Portal text that reaches the model.** [`Budget`] bounds how much of it a
//! single tool call may return and neutralises the characters that let a string
//! render differently from how it reads. It deliberately does not try to detect
//! prompt injection — see [`Budget::sanitize_text`] for why, and for the
//! Arabic-shaping characters it must leave alone.
//!
//! [`tn-http`]: https://docs.rs/tn-http

mod budget;
mod cluster;
mod error;
mod hidden;
mod redact;
mod sanitise;
pub mod validate;

pub use budget::{Budget, TRUNCATION_MARKER};
pub use error::SecurityError;
pub use hidden::{is_hidden_format, is_unicode_line_break, strip_hidden};
pub use redact::{Redacted, redact_url};
pub use sanitise::Sanitiser;
pub use validate::SafeKey;

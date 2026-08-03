//! Client for the INS statistics portal (Prognoz on WCF).
//!
//! Plain XML over HTTP. Not SOAP, not REST, not JSON, not OData, and there is
//! no WSDL. **HTTP only** — port 443 resets the connection.
//!
//! # Verified request shapes
//!
//! Measured against the live portal, 2026-08. Parameters are **child elements**,
//! not attributes — an earlier draft of this file guessed attributes and was
//! wrong:
//!
//! ```text
//! POST http://dataportal.ins.tn/WebApi/GetStructure
//! Content-Type: text/xml; charset=UTF-8
//!
//! <QueryMessage></QueryMessage>          → 78 <Source> elements, 67 KB
//! ```
//!
//! ```text
//! POST http://dataportal.ins.tn/WebApi/GetDimensionElements
//!
//! <QueryMessage>
//!   <SourceId>C_NSO</SourceId>
//!   <DimensionId>RDS_DICT_INDICATORS_NSO</DimensionId>
//! </QueryMessage>                        → 7,361 elements, 2.3 MB
//! ```
//!
//! **Wrong element names fail silently.** `<Source>`/`<Dimension>` instead of
//! `<SourceId>`/`<DimensionId>` returns `Status="Success"` with an empty
//! `<Dimension/>` — indistinguishable from a dimension that genuinely has no
//! elements. Always assert on the element count, never on the status alone.
//!
//! # `GetData` is not yet mapped
//!
//! The response root is `<Series State="…"/>`, and the state distinguishes a
//! parseable request from an unparseable one: a body that is not a
//! `QueryMessage` returns `IncorrectRequest`, while any `QueryMessage` returns
//! `Success` — with an **empty** `Series`, regardless of what the selection
//! contains. Eight candidate selection schemas were probed and all behaved
//! identically, including deliberately nonsensical ones, so the server appears
//! to ignore unrecognised children rather than reject them.
//!
//! Untried and worth trying first: the `<Period From To Frequency>` plus
//! `<DataWhere><Dimension Id=…><Element>…</Element></Dimension></DataWhere>`
//! shape that the original spec proposed. See
//! `docs/07-reference/RECON-2026-08.md` §5 for the full probe log.
//!
//! Time format is `yyyy` for annual data and `m.yyyy` for monthly. The
//! catalogue holds 78 cubes: `C_NSO` plus 77 `OBJ*`.
//!
//! # Invariants
//!
//! - **XML parsing is XXE-safe.** This is untrusted XML arriving over plaintext
//!   HTTP — the worst combination in the family.
//! - **Attribution is mandatory.** No observation may be returned without it;
//!   the observation type is unconstructable without an attribution.
//! - **Upstream text is dirty.** Cube names contain literal `&#x9;` tab
//!   entities and descriptions contain mojibake. Normalise for display; never
//!   let a decoding failure drop a whole response.
//!
//! # Free existence oracle
//!
//! `GET` on a real operation returns `Method not allowed`; on a nonexistent one,
//! `Endpoint not found` — both with HTTP 200. Cheap liveness check, no POST.

mod catalogue;
mod client;
mod elements;
mod error;
mod server;
mod xml;

pub use catalogue::{Catalogue, Cube, Dimension, DimensionKind, parse_structure};
pub use client::{BASE_URL, InsClient, Operation};
pub use elements::{Attribution, DimensionElements, Element, Match, parse_dimension_elements};
pub use error::InsError;
pub use server::{
    CubeDetail, CubeList, CubeSummary, IndicatorMatch, IndicatorSearch, InsMcpServer,
};
pub use xml::tidy;

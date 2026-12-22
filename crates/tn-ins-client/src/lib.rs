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
//! # `GetData`, and where its schema came from
//!
//! Not from guessing. The response root is `<Series State="…"/>`, and the state
//! distinguishes a parseable request from an unparseable one: a body that is
//! not a `QueryMessage` returns `IncorrectRequest`, while any `QueryMessage`
//! returns `Success`. Eight candidate selection schemas were probed and all
//! behaved identically, including deliberately nonsensical ones — the server
//! ignores unrecognised children rather than rejecting them, so a wrong schema
//! and an empty result are the same document.
//!
//! The portal documents its own API at `http://dataportal.ins.tn/en/Api`, and
//! the 79-page user guide points there. Transcribing that page ended the hunt:
//!
//! ```xml
//! <QueryMessage SourceId='C_NSO'>
//!   <Period From='2000' To='2014' Frequency='Y|M'></Period>
//!   <DataWhere>
//!     <Dimension Id='RDS_DICT_INDICATORS_NSO'><Element>27523489</Element></Dimension>
//!   </DataWhere>
//! </QueryMessage>                        → 15 annual observations
//! ```
//!
//! Note `SourceId` is an **attribute** here, unlike `GetDimensionElements`
//! where the parameters are child elements. Time format is `yyyy` for annual
//! data and `m.yyyy` for monthly; `Frequency` is a mask, `'Y|M'`.
//!
//! See `observations` for the response shape, how the two kinds of "nothing"
//! are told apart, and the unknown-dimension footgun that returns 29 MB.
//!
//! # When the portal refuses everything
//!
//! Everything above is what the portal did in August 2026. On 2026-12-11 and 2026-12-21 it
//! answered `IncorrectRequest` to every request this project sent, well-formed or not, and on
//! 2026-12-21 its web pages answered 403 or 404
//! (`docs/07-reference/REVERIFY-2026-12-21.md`, section 11). The server then answers what
//! it can from [`recorded`]: the catalogue as the portal sent it on a day it answered,
//! shipped inside the program (ADR-0017). With no catalogue cached, the portal gets 20
//! seconds to serve one, and a failure is remembered for a minute. Element lists and
//! observations are never shipped.
//!
//! The catalogue holds 78 cubes: `C_NSO` plus 77 `OBJ*`.
//!
//! # Invariants
//!
//! - **XML parsing is XXE-safe.** This is untrusted XML arriving over plaintext
//!   HTTP — the worst combination in the family.
//! - **Attribution is mandatory.** No observation may be returned without it;
//!   attribution is enforced where a series is built
//!   (`AttributedSeries::build`) and by the schema test
//!   `no_tool_can_emit_an_observation_without_attribution`.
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
mod observations;
pub mod recorded;
mod server;
mod xml;

pub use catalogue::{Catalogue, Cube, DeclaredPeriod, Dimension, DimensionKind, parse_structure};
pub use client::{BASE_URL, InsClient, Operation};
pub use elements::{Attribution, DimensionElements, Element, Match, parse_dimension_elements};
pub use error::InsError;
pub use observations::{
    AttributedLine, AttributedSeries, CoordinateLabels, DataBorders, Frequency,
    IndicatorAttribution, Observation, Outcome, Period, Point, Selection, Series, parse_borders,
    parse_series,
};
/// `fetch`'s argument, named apart from the other servers' own.
pub use server::DeepFetchArgs as InsFetchArgs;
pub use server::derived_field_inventory as ins_field_inventory;
pub use server::{
    CubeDetail, CubeList, CubeSummary, IndicatorMatch, IndicatorSearch, InsMcpServer,
    NO_ATTRIBUTION_OUTSIDE_INDICATORS, ObservationArgs, ObservationResult, StratifyingDimension,
};
pub use xml::tidy;

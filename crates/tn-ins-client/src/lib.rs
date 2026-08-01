//! Client for the INS statistics portal (Prognoz on WCF).
//!
//! Plain XML over HTTP. Not SOAP, not REST, not JSON, not OData, and there is
//! no WSDL. **HTTP only** — port 443 resets the connection.
//!
//! ```text
//! POST http://dataportal.ins.tn/WebApi/GetStructure
//! Content-Type: text/xml; charset=UTF-8
//!
//! <QueryMessage SourceId='C_NSO'>
//!   <Period From='2015' To='2016' Frequency='Y'></Period>
//!   <DataWhere>
//!     <Dimension Id='RDS_DICT_REGIONS_NSO'><Element>9999</Element></Dimension>
//!   </DataWhere>
//! </QueryMessage>
//! ```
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

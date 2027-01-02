//! The relay: a small service for a machine in Tunisia.
//!
//! Many Tunisian public sites answer only inside the country (ADR-0039). A program of this
//! family that runs abroad, and gets no answer from such a site, can ask this service to read
//! the page for it. `tn_http::relay` is the program's side and defines what the two say to
//! each other.
//!
//! It is a gateway to a fixed list of sites. It is not a proxy:
//!
//! - It reads the Tunisian sites of the recorded lists and no other host
//!   ([`tn_http::relay::relayed_hosts`]).
//! - It sends GET, and the four read-only queries that the statistics portal takes by POST.
//! - It keeps to each site's robots rules as they were read ([`robots`]).
//! - It answers only a caller with a token, and limits each token and each site.
//! - It logs the time, the token's label, the site, the status, the size and the duration. It
//!   never logs a path, a query or a caller's address.
//! - It keeps nothing: no copy of an answer, on disk or in memory.
//!
//! The requests go out through `tn-http`, so certificates, redirects, addresses and sizes are
//! checked by the code the programs themselves use.
//!
//! [`sites`] holds the list with one client for each site, [`service`] answers the callers,
//! and [`settings`] reads the environment.

pub mod robots;
pub mod service;
pub mod settings;
pub mod sites;

pub use service::{Service, serve_until};
pub use settings::{Settings, SettingsError};
pub use sites::Sites;

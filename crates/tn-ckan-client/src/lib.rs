//! CKAN Action API client for the four live portals.
//!
//! # Why capability detection, not version detection
//!
//! The family spans three CKAN releases — 2.5.3 (openculture, 2016-era),
//! 2.9.7 (data.gov.tn) and 2.10.4 (agridata) — and **two of the four portals
//! omit `ckan_version` from `status_show` entirely**. Behaviour therefore keys
//! off the `extensions` list observed at startup, never off a version number.
//!
//! # `datastore_search_sql` is not implemented
//!
//! On data.gov.tn it returns HTTP 500 with a 39 KB HTML error page rather than
//! a JSON error. There is no SQL surface to guard, so there is no SQL guard.
//! Row access is via `datastore_search` filters, which is also the safer shape.
//!
//! # DataStore coverage is a per-resource question
//!
//! Measured: 73 of 971 sampled resources on data.gov.tn are `datastore_active`
//! (7.5%), against 62% on agridata. "Not queryable" is the common answer on the
//! national catalog, so it is modelled as a normal result carrying a download
//! link — not as an error.

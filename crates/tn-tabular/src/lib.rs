//! Tabular file ingestion — XLSX, XLS and CSV.
//!
//! This crate is what makes the family useful. The national catalog is
//! dominated by files (XLSX 1,212 · CSV 1,203 · XLS 492 · PDF 419) while only
//! 7.5% of its resources are DataStore-queryable, so a DataStore-only design
//! reaches under a tenth of the datasets.
//!
//! # Every file is hostile until parsed
//!
//! Files are downloaded from government portals, two of them over plaintext
//! HTTP. Therefore: a strict format allowlist, hard size caps before and during
//! decompression (XLSX is a zip container), and **no macro or formula
//! evaluation** — cached values only.
//!
//! # Upstream data is not tidy
//!
//! Transport's `taxis-collectifs` table consumed its header row as a column
//! name: the field id is the literal string
//! `"LIGNE:ARIANA- X20 -CITE ELBASATIN BELM'NIHLA-CENTRE COMMERCIAL"`, making
//! it a single-column dump. Header detection is heuristic and reports low
//! confidence rather than presenting garbage as structured data.
//!
//! Encoding detection matters too — French and Arabic content is common.

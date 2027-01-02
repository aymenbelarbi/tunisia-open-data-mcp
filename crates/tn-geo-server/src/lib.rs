//! The tools of the geography program (ADR-0033).
//!
//! What a point, a distance, a unit and an outline are is in `tn-geo`, which knows no protocol.
//! This crate turns those functions into tools: what a caller may ask, what an answer holds, and
//! where each record of it comes from ([`sources`], ADR-0035).
//!
//! | Tool | Module | Reads |
//! |---|---|---|
//! | `find_administrative_areas` | [`areas`] | the recorded census table |
//! | `find_containing_areas` | [`containing`] | the recorded outlines |
//! | `find_geographic_features` | [`features`] | a publisher's file or service, or a dated copy |
//! | `read_grid_values` | [`grids`] | a few bytes of a publisher's grid, or its service for a point |
//! | `find_geographic_sources` | [`evidence::plan`] | the tables of sources and indicators |
//! | `get_geographic_evidence` | [`evidence::answer`] | what the plan says, through the functions of the tools above |
//! | `list_geographic_layers` | [`layers`] | the heads of the recorded files, and the tables of layers |
//! | `search`, `fetch` | [`documents`] | the recorded census table |

pub mod areas;
pub mod containing;
pub mod documents;
pub mod evidence;
pub mod features;
pub mod grids;
pub mod layers;
pub mod next;
mod offers;
mod point;
mod publishers;
pub mod server;
pub mod sources;

pub use server::{GeoMcpServer, derived_field_inventory};

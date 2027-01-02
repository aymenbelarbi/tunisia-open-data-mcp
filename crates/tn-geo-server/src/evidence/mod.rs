//! Answers that bring several sources together: which ones, why, and what they say (#769 to
//! #776).
//!
//! | Module | What it does |
//! |---|---|
//! | [`question`] | checks what a caller asks |
//! | [`plan`] | `find_geographic_sources`: which source answers, without reading one |
//! | `reading` | how a step of a plan is read |
//! | `gather` | reads the steps, and plans again when a publisher does not answer |
//! | [`findings`] | turns what was read into values, counts and places |
//! | [`answer`] | `get_geographic_evidence`: the findings with comparisons, sources and gaps |
//! | `summary` | writes the text of an answer from its fields |
//!
//! The rules are in `tn_geo`: [`tn_geo::route`] chooses, [`tn_geo::normalise`] brings values to
//! one unit, [`tn_geo::compare`] sets two side by side and [`tn_geo::confidence`] gives the word.

pub mod answer;
pub mod findings;
pub(crate) mod gather;
pub mod plan;
pub mod question;
mod reading;
mod summary;

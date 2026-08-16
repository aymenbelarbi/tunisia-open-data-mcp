//! What every live suite against a CKAN portal needs before it can start.
//!
//! # Five copies of one function
//!
//! `climate_live.rs`, `culture_live.rs`, `transport_live.rs`,
//! `agridata_survey.rs` and `openculture_survey.rs` each opened a client and
//! skipped when the portal did not answer. `transport_live.rs` had already
//! written the general version — it takes a `PortalId` — and the other four were
//! that same function with the argument frozen and the portal's name typed into
//! the message by hand. `TUNIS` was byte-identical, doc comment included, in two
//! of them.
//!
//! Each file under `tests/` is its own binary, which is why this is a `mod`
//! rather than a crate: `mod common;` costs one line and needs no manifest
//! entry.
//!
//! # Skipping is not passing
//!
//! Every caller here returns `None` on failure and the test returns early
//! **green**, which is a deliberate and slightly uncomfortable choice: these
//! portals are ministry websites that go down, and a suite that fails whenever
//! one does is a suite people stop running. The cost is that a skip looks
//! exactly like a pass in CI output, so the message goes to stdout under
//! `--nocapture` and every caller's module doc says the same thing —
//! **a skip is not evidence the tools work.**

// Not every suite uses every helper, and each is its own compilation unit, so
// anything one file leaves alone is dead code from that file's point of view.
#![allow(dead_code)]
#![allow(clippy::expect_used, clippy::print_stdout)]

use std::sync::Arc;

use tn_ckan_client::CkanClient;
use tn_ckan_server::{PortalId, PortalProfile};

/// Tunis, for radius searches.
pub(crate) const TUNIS: (f64, f64) = (36.8065, 10.1815);

/// Connect to `portal`, or report why not and let the caller skip.
///
/// The portal is named from [`PortalId::as_str`] rather than typed into the
/// message, which is how the five copies of this could each name a different
/// portal correctly and still be the same function.
pub(crate) async fn connect(portal: PortalId) -> Option<CkanClient> {
    let profile = PortalProfile::of(portal);
    match CkanClient::connect(profile.client_config().expect("config")).await {
        Ok(client) => Some(client),
        Err(e) => {
            println!(
                "{} is not answering ({e}); skipping rather than failing",
                portal.as_str()
            );
            None
        }
    }
}

/// As [`connect`], shared. The tool entry points take `&Arc<CkanClient>`.
pub(crate) async fn client(portal: PortalId) -> Option<Arc<CkanClient>> {
    connect(portal).await.map(Arc::new)
}

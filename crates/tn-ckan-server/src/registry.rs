//! Connecting to the portals, and surviving the ones that are down.
//!
//! `OPERATIONS.md` asks for upstream-reachability checks at startup. The
//! important half is what happens when one fails: three of these portals are
//! measurably flaky, so a server that refuses to start unless all four answer
//! is a server that is frequently down for no reason.

use std::collections::BTreeMap;

use tn_ckan_client::{Capabilities, CkanClient};
use tn_mcp_common::{ToolErrorKind, ToolFailure};

use crate::profile::{PortalId, PortalProfile};

/// Whether a portal answered at startup.
#[derive(Debug, Clone)]
pub enum PortalStatus {
    /// Connected, with capabilities detected from `status_show`.
    Available(Box<Capabilities>),
    /// Not reachable. The reason is kept verbatim so an operator — or the
    /// model — can tell "portal is down" from "we are misconfigured".
    Unavailable(String),
}

impl PortalStatus {
    /// Whether this portal can serve requests.
    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Available(_))
    }

    /// Detected capabilities, if the portal answered.
    #[must_use]
    pub fn capabilities(&self) -> Option<&Capabilities> {
        match self {
            Self::Available(caps) => Some(caps),
            Self::Unavailable(_) => None,
        }
    }
}

/// One portal's connection, or the reason there isn't one.
#[derive(Debug)]
struct Entry {
    profile: PortalProfile,
    client: Option<CkanClient>,
    status: PortalStatus,
}

/// The connected portals.
///
/// Built once at startup and read-only thereafter — there is no per-connection
/// state here, which is what the 2026-07-28 stateless core requires.
#[derive(Debug)]
pub struct PortalRegistry {
    entries: BTreeMap<PortalId, Entry>,
}

impl PortalRegistry {
    /// [`connect`](Self::connect) over every portal — a convenience, nothing more.
    ///
    /// The degradation this family relies on is `connect`'s, not this function's:
    /// the per-portal match, the warning, and [`PortalStatus::Unavailable`] with
    /// the reason kept verbatim are all there. This adds `PortalId::ALL` and no
    /// behaviour.
    ///
    /// Kept because it is a reasonable thing for a downstream caller to want —
    /// these crates are published — but nothing in this workspace uses it. The
    /// bundled binary passes `&PortalId::ALL` to `connect` directly and the four
    /// single-portal binaries pass a one-element slice, so if you are reading
    /// this to find out how the servers start, read `connect`.
    pub async fn connect_all() -> Self {
        Self::connect(&PortalId::ALL).await
    }

    /// Connect to a chosen subset. Used by the per-portal binaries.
    pub async fn connect(ids: &[PortalId]) -> Self {
        let attempts = ids.iter().map(|id| async move {
            let profile = PortalProfile::of(*id);
            (*id, profile, connect_one(&profile).await)
        });

        let mut entries = BTreeMap::new();
        for (id, profile, outcome) in futures::future::join_all(attempts).await {
            let entry = match outcome {
                Ok(client) => {
                    let capabilities = client.capabilities().clone();
                    tracing::info!(
                        portal = %id,
                        ckan_version = capabilities.ckan_version.as_deref().unwrap_or("unreported"),
                        datastore = capabilities.datastore,
                        "portal available"
                    );
                    Entry {
                        profile,
                        client: Some(client),
                        status: PortalStatus::Available(Box::new(capabilities)),
                    }
                }
                Err(reason) => {
                    // Warn, not error: one portal being down is an expected
                    // operating condition in this family, not an incident.
                    tracing::warn!(portal = %id, reason, "portal unavailable; continuing without it");
                    Entry {
                        profile,
                        client: None,
                        status: PortalStatus::Unavailable(reason),
                    }
                }
            };
            entries.insert(id, entry);
        }

        let available = entries.values().filter(|e| e.status.is_available()).count();
        tracing::info!(available, total = entries.len(), "portal registry ready");

        Self { entries }
    }

    /// Profiles and statuses, in [`PortalId::ALL`] order.
    ///
    /// Fixed order, not `BTreeMap` order, so the listing a model sees is
    /// stable and matches the documented sequence.
    pub fn entries(&self) -> impl Iterator<Item = (&PortalProfile, &PortalStatus)> {
        PortalId::ALL
            .into_iter()
            .filter_map(|id| self.entries.get(&id))
            .map(|e| (&e.profile, &e.status))
    }

    /// How many portals answered.
    #[must_use]
    pub fn available_count(&self) -> usize {
        self.entries
            .values()
            .filter(|e| e.status.is_available())
            .count()
    }

    /// The client for a portal.
    ///
    /// # Errors
    ///
    /// [`ToolFailure`] with [`ToolErrorKind::PortalUnavailable`] carrying the
    /// startup reason, and — when other portals are up — naming them. A model
    /// told only "unavailable" gives up; one told "unavailable, but
    /// data-gov-tn harvests this portal" does not.
    pub fn client(&self, id: PortalId) -> Result<&CkanClient, ToolFailure> {
        let entry = self.entries.get(&id).ok_or_else(|| {
            ToolFailure::new(
                ToolErrorKind::InvalidArguments,
                format!("portal `{id}` is not configured on this server"),
            )
        })?;

        match (&entry.client, &entry.status) {
            (Some(client), _) => Ok(client),
            (None, PortalStatus::Unavailable(reason)) => Err(self.unavailable_failure(id, reason)),
            // Unreachable in practice: a portal is Available exactly when it
            // has a client. Reported rather than asserted so a future edit that
            // breaks the pairing surfaces as an error, not a panic.
            (None, PortalStatus::Available(_)) => Err(ToolFailure::new(
                ToolErrorKind::Internal,
                format!("portal `{id}` is marked available but has no client"),
            )),
        }
    }

    /// The profile for a portal, whether or not it is reachable.
    #[must_use]
    pub fn profile(&self, id: PortalId) -> Option<&PortalProfile> {
        self.entries.get(&id).map(|e| &e.profile)
    }

    fn unavailable_failure(&self, id: PortalId, reason: &str) -> ToolFailure {
        let failure = ToolFailure::new(
            ToolErrorKind::PortalUnavailable,
            format!("portal `{id}` was unreachable at startup: {reason}"),
        );

        // The national catalog harvests the sector portals, so it is a genuine
        // alternative rather than a consolation.
        let harvester_up = self
            .entries
            .get(&PortalId::DataGovTn)
            .is_some_and(|e| e.status.is_available());
        if harvester_up && id != PortalId::DataGovTn {
            return failure.suggesting(
                "Try portal `data-gov-tn`: the national catalog harvests the sector portals, \
                 so it usually holds a copy of the same datasets.",
            );
        }

        let others: Vec<&str> = PortalId::ALL
            .into_iter()
            .filter(|other| *other != id)
            .filter(|other| {
                self.entries
                    .get(other)
                    .is_some_and(|e| e.status.is_available())
            })
            .map(PortalId::as_str)
            .collect();
        if others.is_empty() {
            failure
        } else {
            failure.suggesting(format!("Portals still reachable: {}.", others.join(", ")))
        }
    }
}

/// Connect to one portal, flattening every failure into a readable reason.
async fn connect_one(profile: &PortalProfile) -> Result<CkanClient, String> {
    // `describe_with_causes`, not `to_string()`. This string is what
    // `list_portals` reports as `unavailable_reason`, and that tool exists to
    // answer *why* a portal cannot be reached. `to_string()` on a `thiserror`
    // type prints only the outermost message, so the answer used to be
    // "transport failure contacting catalog.agridata.tn after 5 attempt(s)" —
    // a restatement of the question — while the captured `#[source]` said
    // "invalid peer certificate: NameConstraintViolation", which is actionable.
    let config = profile
        .client_config()
        .map_err(|e| tn_mcp_common::describe_with_causes(&e))?;
    CkanClient::connect(config)
        .await
        .map_err(|e| tn_mcp_common::describe_with_causes(&e))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    /// A registry with hand-set statuses, so the degradation logic can be
    /// tested without a network.
    fn registry(states: &[(PortalId, bool)]) -> PortalRegistry {
        let entries = states
            .iter()
            .map(|(id, up)| {
                let status = if *up {
                    PortalStatus::Available(Box::default())
                } else {
                    PortalStatus::Unavailable("connection reset".to_owned())
                };
                (
                    *id,
                    Entry {
                        profile: PortalProfile::of(*id),
                        client: None,
                        status,
                    },
                )
            })
            .collect();
        PortalRegistry { entries }
    }

    #[test]
    fn a_down_portal_points_at_the_harvester_that_has_a_copy() {
        let reg = registry(&[(PortalId::DataGovTn, true), (PortalId::Transport, false)]);
        let err = reg.client(PortalId::Transport).unwrap_err();

        assert_eq!(err.kind(), ToolErrorKind::PortalUnavailable);
        assert!(
            err.message().contains("connection reset"),
            "{}",
            err.message()
        );

        let response = err.into_tool_response().expect("a readable tool error");
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            unreachable!("tool errors complete")
        };
        let suggestion = result
            .structured_content
            .and_then(|v| {
                v.get("suggestion")
                    .and_then(|s| s.as_str())
                    .map(str::to_owned)
            })
            .expect("a suggestion");
        assert!(suggestion.contains("data-gov-tn"), "{suggestion}");
    }

    #[test]
    fn when_the_harvester_itself_is_down_the_remaining_portals_are_named() {
        let reg = registry(&[
            (PortalId::DataGovTn, false),
            (PortalId::Agridata, true),
            (PortalId::Openculture, true),
        ]);
        let err = reg.client(PortalId::DataGovTn).unwrap_err();

        let response = err.into_tool_response().unwrap();
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            unreachable!()
        };
        let suggestion = result
            .structured_content
            .and_then(|v| {
                v.get("suggestion")
                    .and_then(|s| s.as_str())
                    .map(str::to_owned)
            })
            .expect("a suggestion");
        assert!(suggestion.contains("agridata"), "{suggestion}");
        assert!(suggestion.contains("openculture"), "{suggestion}");
    }

    #[test]
    fn with_everything_down_no_false_alternative_is_offered() {
        let reg = registry(&[(PortalId::DataGovTn, false), (PortalId::Agridata, false)]);
        let response = reg
            .client(PortalId::Agridata)
            .unwrap_err()
            .into_tool_response()
            .unwrap();
        let tn_mcp_common::rmcp::model::CallToolResponse::Complete(result) = response else {
            unreachable!()
        };
        assert!(
            result
                .structured_content
                .is_some_and(|v| v.get("suggestion").is_none()),
            "pointing at a portal that is also down wastes a call"
        );
    }

    #[test]
    fn an_unconfigured_portal_is_an_argument_error_not_an_outage() {
        // The per-portal binaries configure one portal each. Asking those for a
        // sibling is a caller mistake, not a portal being down.
        let reg = registry(&[(PortalId::Agridata, true)]);
        let err = reg.client(PortalId::Transport).unwrap_err();
        assert_eq!(err.kind(), ToolErrorKind::InvalidArguments);
        assert!(err.kind().is_protocol_error());
    }

    #[test]
    fn entries_come_back_in_the_documented_order_not_map_order() {
        let reg = registry(&[
            (PortalId::Openculture, true),
            (PortalId::DataGovTn, true),
            (PortalId::Transport, false),
            (PortalId::Agridata, true),
        ]);
        let ids: Vec<_> = reg.entries().map(|(p, _)| p.id.as_str()).collect();
        assert_eq!(ids, ["data-gov-tn", "agridata", "transport", "openculture"]);
        assert_eq!(reg.available_count(), 3);
    }
}

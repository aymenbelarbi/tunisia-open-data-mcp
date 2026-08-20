//! Outbound host allowlist.
//!
//! # Why this is not simply "the portal we are configured for"
//!
//! Resource download URLs come from portal metadata, which is untrusted input, and they
//! legitimately point at *other* hosts: the national catalog harvests the sector portals,
//! so a dataset found on `catalog.data.gov.tn` routinely serves its file from
//! `catalog.agridata.tn`, `www.openculture.gov.tn` or `openbaladiati.tn`.
//!
//! Sampling the full national catalog produced this host distribution, which is where the
//! list below comes from:
//!
//! ```text
//! 483  catalog.agridata.tn          70  catalog.data.gov.tn
//! 163  www.openculture.gov.tn       65  data.transport.tn
//! 143  openbaladiati.tn             61  app.openbaladiati.tn
//!   9  www.commune-metouia.gov.tn    4  www.marchespublics.gov.tn
//! ```
//!
//! So the allowlist must span the family while still refusing everything outside it.
//! Adding a host is a deliberate act that should cite evidence in
//! `docs/07-reference/RECON-2026-08.md`.
//!
//! # Four of these hosts serve nothing, and they stay
//!
//! Re-measured 2026-08-17 by enumerating **every** resource URL on the national
//! catalog — 5,137, not a sample — and probing 20 per host. The distribution above was
//! taken from a sample and undercounts by three to six times: `openbaladiati.tn` is 900
//! rather than 143, `data.transport.tn` 276 rather than 65, `app.openbaladiati.tn` 294
//! rather than 61.
//!
//! | Allowlisted host | Resources | Answers |
//! |---|---|---|
//! | `openbaladiati.tn` | 900 | HTTP 404 on every one of the 20 probed |
//! | `app.openbaladiati.tn` | 294 | nothing — NXDOMAIN from its own nameservers |
//! | `data.transport.tn` | 276 | HTTP 404, though its root answers 200 |
//! | `www.marchespublics.gov.tn` | 43 | HTTP 404; these are `.php?…` pages, not files |
//!
//! **They are kept, and that is a decision rather than an oversight.** Removing them
//! would turn a 404 into `HostNotAllowed`, which reads as *this server refuses to fetch
//! that* when the truth is *the ministry's host no longer has it*. The first is a
//! statement about us and the second about the portal, and only the second is true.
//! Keeping them costs one wasted request per attempt and preserves a record of what was
//! once reachable; `tn_ckan_server::catalog` names the condition in the per-resource
//! `access` sentence so a caller is told before downloading rather than after.
//!
//! There is a second reason none of the four is reachable anyway: every URL on all four
//! is `http://`, and [`crate::tls`] permits plaintext only for openculture and INS. So
//! these entries protect access to nothing twice over — which is a fact about the entries,
//! not a reason to delete the record. Issue #59;
//! `crates/tn-ckan-server/tests/resource_liveness_live.rs` re-runs the measurement.

use std::collections::BTreeSet;

use url::Url;

use crate::error::HttpError;

/// Hosts that serve portal **APIs**.
///
/// `pub(crate)` because [`crate::rate`] checks its rate rules against this list rather
/// than against a copy. A parallel list of "every portal" is a list that goes stale the
/// first time somebody adds a portal and does not think about rate limiting — which is
/// precisely the moment the rate rules need to be enforced.
pub(crate) const API_HOSTS: &[&str] = &[
    "catalog.data.gov.tn",
    "catalog.agridata.tn",
    "catalogue-data.transport.tn",
    "www.openculture.gov.tn",
    "openculture.gov.tn",
    "dataportal.ins.tn",
    "opendata.interieur.gov.tn",
    "registre.data.gov.tn",
    "www.environnement.gov.tn",
];

/// Additional hosts that appear only as **resource download** targets, via harvesting.
///
/// `pub(crate)` for the same reason as [`API_HOSTS`]: these are contacted too, so the
/// rate ceiling has to hold for them as well.
pub(crate) const RESOURCE_HOSTS: &[&str] = &[
    "data.transport.tn",
    "s3-data.transport.tn",
    "openbaladiati.tn",
    "app.openbaladiati.tn",
    "www.commune-metouia.gov.tn",
    "www.commune-jendouba.gov.tn",
    "www.marchespublics.gov.tn",
    "www.cmam.tn",
];

/// Every host that serves a portal API.
///
/// The lists above are `pub(crate)` so nothing outside can mutate the policy, but they
/// have to be *readable* outside: two places had already copied them by hand rather than
/// reach for a getter that did not exist.
///
/// - `portal_characterisation.rs` — an integration test, so external to this crate —
///   carried a six-host `TARGETS` documented as "Every portal this family talks to"
///   while this list held nine.
/// - `tn-ckan-server`'s `rows.rs` retyped twelve hostnames to check that a real host is
///   never mistaken for a filename, which is a test of a rule against a *sample* rather
///   than against the set the rule applies to.
///
/// Both are now derived. A getter is what the copies were substituting for.
#[must_use]
pub fn api_hosts() -> &'static [&'static str] {
    API_HOSTS
}

/// Every host contacted only to download a resource.
///
/// Separate from [`api_hosts`] because the distinction is real — these appear through
/// harvesting and serve no API — and a caller checking "is this a host we contact" wants
/// both, while a caller characterising *portals* wants only the first.
#[must_use]
pub fn resource_hosts() -> &'static [&'static str] {
    RESOURCE_HOSTS
}

/// Hosts that are never permitted, with the reason recorded.
///
/// `www.agridata.tn` answers **every** path with HTTP 200 and an HTML body — including
/// paths that do not exist. A client cannot tell it apart from a working API by status
/// code, so it is excluded outright rather than merely "not added".
const DENIED_HOSTS: &[&str] = &["www.agridata.tn", "agridata.tn"];

/// The set of hosts this process may contact.
#[derive(Debug, Clone)]
pub struct HostAllowlist {
    hosts: BTreeSet<String>,
}

impl HostAllowlist {
    /// Only the portal API hosts. The tightest useful set.
    #[must_use]
    pub fn api_only() -> Self {
        Self {
            hosts: API_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
        }
    }

    /// API hosts plus the harvested resource-download hosts.
    ///
    /// Required by any tool that fetches a resource file, because the download URL is
    /// chosen by the portal rather than by us.
    #[must_use]
    pub fn portal_family() -> Self {
        Self {
            hosts: API_HOSTS
                .iter()
                .chain(RESOURCE_HOSTS.iter())
                .map(|h| (*h).to_owned())
                .collect(),
        }
    }

    /// Build from an explicit host list, for tests and for narrowly scoped clients.
    pub fn from_hosts<I, S>(hosts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            hosts: hosts
                .into_iter()
                .map(|h| h.as_ref().trim_end_matches('.').to_ascii_lowercase())
                .collect(),
        }
    }

    /// Permit an additional host.
    ///
    /// Denied hosts stay denied: this cannot be used to re-add `www.agridata.tn`.
    pub fn allow(&mut self, host: &str) -> &mut Self {
        let host = normalise(host);
        if !is_denied(&host) {
            self.hosts.insert(host);
        }
        self
    }

    /// Whether a host may be contacted.
    #[must_use]
    pub fn permits(&self, host: &str) -> bool {
        let host = normalise(host);
        !is_denied(&host) && self.hosts.contains(&host)
    }

    /// Check a URL, returning its host on success.
    ///
    /// # Errors
    ///
    /// [`HttpError::UrlMissingHost`] when the URL has no host at all, and
    /// [`HttpError::HostNotAllowed`] when the host is outside the family.
    pub fn check(&self, url: &Url) -> Result<String, HttpError> {
        let host = url.host_str().ok_or_else(|| HttpError::UrlMissingHost {
            url: url.to_string(),
        })?;
        let host = normalise(host);
        if self.permits(&host) {
            Ok(host)
        } else {
            Err(HttpError::HostNotAllowed { host })
        }
    }
}

fn normalise(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn is_denied(host: &str) -> bool {
    DENIED_HOSTS.contains(&host)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    fn url(s: &str) -> Url {
        Url::parse(s).expect("test url should parse")
    }

    #[test]
    fn api_hosts_are_permitted() {
        let list = HostAllowlist::api_only();
        assert!(list.permits("catalog.data.gov.tn"));
        assert!(list.permits("dataportal.ins.tn"));
    }

    #[test]
    fn harvested_resource_hosts_need_the_wider_list() {
        // A resource found via catalog.data.gov.tn but served from agridata is the single
        // most common shape in the national catalog, so it must work.
        assert!(!HostAllowlist::api_only().permits("openbaladiati.tn"));
        assert!(HostAllowlist::portal_family().permits("openbaladiati.tn"));
        assert!(HostAllowlist::portal_family().permits("data.transport.tn"));
    }

    #[test]
    fn the_cms_that_fakes_success_is_always_denied() {
        let mut list = HostAllowlist::portal_family();
        assert!(!list.permits("www.agridata.tn"));
        // Even an explicit request to allow it is refused.
        list.allow("www.agridata.tn");
        assert!(!list.permits("www.agridata.tn"));
    }

    #[test]
    fn off_family_hosts_are_refused() {
        let list = HostAllowlist::portal_family();
        assert!(!list.permits("example.com"));
        // A suffix lookalike must not slip through.
        assert!(!list.permits("catalog.data.gov.tn.evil.example"));
    }

    #[test]
    fn hostnames_are_compared_case_and_dot_insensitively() {
        let list = HostAllowlist::api_only();
        assert!(list.permits("CATALOG.DATA.GOV.TN"));
        assert!(list.permits("catalog.data.gov.tn."));
    }

    #[test]
    fn check_extracts_the_host_or_explains_why_not() {
        let list = HostAllowlist::portal_family();
        assert_eq!(
            list.check(&url("https://catalog.data.gov.tn/api/3/action/status_show"))
                .unwrap(),
            "catalog.data.gov.tn"
        );

        let err = list.check(&url("https://evil.example/x")).unwrap_err();
        assert!(matches!(err, HttpError::HostNotAllowed { .. }));

        let err = list.check(&url("data:text/plain,hello")).unwrap_err();
        assert!(matches!(err, HttpError::UrlMissingHost { .. }));
    }
}

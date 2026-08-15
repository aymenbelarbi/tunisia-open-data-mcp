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

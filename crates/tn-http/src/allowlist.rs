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

/// The set of hosts this process may contact, and on which ports.
///
/// # Ports
///
/// A host is contacted on its scheme's default port — 443 for `https`, 80 for `http` —
/// and on no other. Until 2026-12-08 only the host was checked, so a resource URL from
/// portal metadata such as `https://catalog.data.gov.tn:22/` or
/// `http://www.openculture.gov.tn:6379/` would have been fetched, on a port no portal
/// serves (SEC-22). No recorded resource URL in this family names another port.
///
/// The one exception is spelled out in the entry: [`Self::from_hosts`] accepts
/// `host:port`, which permits that port on that host and nothing more. It is what a test
/// serving a fake portal on a loopback port needs, and the production lists have no such
/// entry.
///
/// # Addresses
///
/// The check here is on the URL. What a permitted name *resolves* to is checked when the
/// connection is made, by the resolver every [`crate::PortalClient`] is built with: a name
/// on the allowlist that resolves only to loopback, private, link-local or other
/// non-public addresses is not contacted. See `resolve.rs`.
#[derive(Debug, Clone)]
pub struct HostAllowlist {
    /// Hosts permitted on their scheme's default port.
    hosts: BTreeSet<String>,
    /// Host and port pairs permitted exactly, from `host:port` entries.
    ports: BTreeSet<(String, u16)>,
}

impl HostAllowlist {
    /// Only the portal API hosts. The tightest useful set.
    #[must_use]
    pub fn api_only() -> Self {
        Self {
            hosts: API_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
            ports: BTreeSet::new(),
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
            ports: BTreeSet::new(),
        }
    }

    /// Build from an explicit list, for tests and for narrowly scoped clients.
    ///
    /// An entry is a host, permitted on its scheme's default port, or `host:port`
    /// (`[::1]:8080` for an IPv6 address), permitting that port on that host and no other
    /// — a test's fake portal listening on `127.0.0.1:41234` is `"127.0.0.1:41234"`, and
    /// a redirect to another port on the same address is refused.
    pub fn from_hosts<I, S>(hosts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut list = Self {
            hosts: BTreeSet::new(),
            ports: BTreeSet::new(),
        };
        for entry in hosts {
            match split_port(entry.as_ref()) {
                (host, Some(port)) => {
                    list.ports.insert((normalise(host), port));
                }
                (host, None) => {
                    list.hosts.insert(normalise(host));
                }
            }
        }
        list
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

    /// Whether a host may be contacted, on some port.
    ///
    /// The host alone: [`Self::check`] is the full decision for a URL, port included.
    #[must_use]
    pub fn permits(&self, host: &str) -> bool {
        let host = normalise(host);
        !is_denied(&host)
            && (self.hosts.contains(&host) || self.ports.iter().any(|(h, _)| *h == host))
    }

    /// Every host name on the list, normalised: the names whose resolved addresses the
    /// client's resolver checks.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.hosts
            .iter()
            .map(String::as_str)
            .chain(self.ports.iter().map(|(h, _)| h.as_str()))
    }

    /// Check a URL, returning its host on success.
    ///
    /// # Errors
    ///
    /// [`HttpError::UrlMissingHost`] when the URL has no host at all,
    /// [`HttpError::HostNotAllowed`] when the host is outside the family, and
    /// [`HttpError::PortNotAllowed`] when it names a port other than its scheme's default
    /// that no `host:port` entry permits.
    pub fn check(&self, url: &Url) -> Result<String, HttpError> {
        let host = url.host_str().ok_or_else(|| HttpError::UrlMissingHost {
            url: url.to_string(),
        })?;
        let host = normalise(host);
        if !self.permits(&host) {
            return Err(HttpError::HostNotAllowed { host });
        }
        // `Url::port` is `None` for the scheme's default port, written or not:
        // `https://host:443/` parses to the same URL as `https://host/`.
        // A `host:port` entry naming the scheme's own default port (`localhost:80`)
        // permits it too, however the URL spells it.
        let permitted = match url.port() {
            None => {
                self.hosts.contains(&host)
                    || url
                        .port_or_known_default()
                        .is_some_and(|port| self.ports.contains(&(host.clone(), port)))
            }
            Some(port) => self.ports.contains(&(host.clone(), port)),
        };
        if permitted {
            return Ok(host);
        }
        Err(HttpError::PortNotAllowed {
            port: url.port_or_known_default().unwrap_or_default(),
            host,
        })
    }
}

fn normalise(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// An entry split into its host and, when it names one, its port.
///
/// `[::1]:8080` keeps its brackets, because that is how [`Url::host_str`] spells an IPv6
/// host, and the two have to compare equal. A bare IPv6 address has more than one colon
/// and no brackets, and is a host with no port.
fn split_port(entry: &str) -> (&str, Option<u16>) {
    let entry = entry.trim();
    let Some((host, port)) = entry.rsplit_once(':') else {
        return (entry, None);
    };
    let bracketed = host.starts_with('[') && host.ends_with(']');
    if host.contains(':') && !bracketed {
        return (entry, None);
    }
    match port.parse::<u16>() {
        Ok(port) => (host, Some(port)),
        Err(_) => (entry, None),
    }
}

fn is_denied(host: &str) -> bool {
    DENIED_HOSTS.contains(&host)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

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

    /// SEC-22: the audit's two examples, a family host on SSH's port and a plaintext one on
    /// Redis's. Both used to pass, because only the host was compared.
    #[test]
    fn a_non_default_port_is_refused() {
        let list = HostAllowlist::portal_family();
        for (raw, port) in [
            ("https://catalog.data.gov.tn:22/", 22),
            ("http://www.openculture.gov.tn:6379/", 6379),
            ("https://catalog.agridata.tn:8443/dataset/x.csv", 8443),
            // The other scheme's default is not this scheme's default.
            ("https://catalog.data.gov.tn:80/", 80),
            ("http://www.openculture.gov.tn:443/", 443),
        ] {
            match list.check(&url(raw)) {
                Err(HttpError::PortNotAllowed {
                    host,
                    port: refused,
                }) => {
                    assert_eq!(refused, port, "{raw}");
                    assert!(list.permits(&host), "{raw}: the host itself is on the list");
                }
                other => panic!("{raw} should be refused for its port, got {other:?}"),
            }
        }
    }

    #[test]
    fn the_default_port_written_out_is_still_the_default() {
        let list = HostAllowlist::portal_family();
        for raw in [
            "https://catalog.data.gov.tn:443/api/3/action/status_show",
            "http://www.openculture.gov.tn:80/api/3/action/status_show",
            "https://opendata.interieur.gov.tn:443/fr/catalog",
        ] {
            assert!(list.check(&url(raw)).is_ok(), "{raw}");
        }
    }

    #[test]
    fn a_host_and_port_entry_permits_that_port_and_no_other() {
        let list = HostAllowlist::from_hosts(["127.0.0.1:41234", "[::1]:41234", "localhost"]);
        assert!(list.check(&url("http://127.0.0.1:41234/x")).is_ok());
        assert!(list.check(&url("http://[::1]:41234/x")).is_ok());
        assert!(matches!(
            list.check(&url("http://127.0.0.1:41235/x")),
            Err(HttpError::PortNotAllowed { port: 41235, .. })
        ));
        // A port entry does not open the default port on the same host.
        assert!(matches!(
            list.check(&url("http://127.0.0.1/x")),
            Err(HttpError::PortNotAllowed { port: 80, .. })
        ));
        // A host entry opens the default port only.
        assert!(list.check(&url("http://localhost/x")).is_ok());
        assert!(matches!(
            list.check(&url("http://localhost:8080/x")),
            Err(HttpError::PortNotAllowed { port: 8080, .. })
        ));
        assert!(list.permits("127.0.0.1") && list.permits("[::1]"));
        // An entry naming the scheme's default port permits it, written or not, and only
        // for that scheme.
        let defaulted = HostAllowlist::from_hosts(["localhost:80", "example.tn:443"]);
        assert!(defaulted.check(&url("http://localhost/")).is_ok());
        assert!(defaulted.check(&url("http://localhost:80/")).is_ok());
        assert!(defaulted.check(&url("https://example.tn/")).is_ok());
        assert!(defaulted.check(&url("https://localhost/")).is_err());
        assert!(defaulted.check(&url("http://example.tn/")).is_err());
    }

    #[test]
    fn entries_split_on_a_port_only_where_there_is_one() {
        assert_eq!(split_port("127.0.0.1:8080"), ("127.0.0.1", Some(8080)));
        assert_eq!(split_port("[::1]:8080"), ("[::1]", Some(8080)));
        assert_eq!(split_port("example.tn"), ("example.tn", None));
        assert_eq!(split_port("::1"), ("::1", None));
        assert_eq!(split_port("example.tn:http"), ("example.tn:http", None));
    }

    /// The resolver check is only as good as the list being names: an IP literal is
    /// connected to without any lookup, and a port entry permits a port. The production
    /// lists have neither, and this keeps it so.
    #[test]
    fn the_production_lists_are_names_on_default_ports() {
        for host in API_HOSTS.iter().chain(RESOURCE_HOSTS.iter()) {
            assert!(
                matches!(url::Host::parse(host), Ok(url::Host::Domain(_))),
                "`{host}` is not a domain name"
            );
        }
        assert!(HostAllowlist::portal_family().ports.is_empty());
        assert!(HostAllowlist::api_only().ports.is_empty());
    }
}

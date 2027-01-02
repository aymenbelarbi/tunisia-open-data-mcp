//! Outbound host allowlist.
//!
//! # Why this is not simply "the portal we are configured for"
//!
//! Resource download URLs come from portal metadata, which is untrusted input, and they
//! legitimately point at *other* hosts: the national catalog harvests the sector portals,
//! so a dataset found on `catalog.data.gov.tn` routinely serves its file from
//! `catalog.agridata.tn`, `www.openculture.gov.tn` or `data.transport.tn`.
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
//! # Hosts that serve nothing, and the two that are not on the list
//!
//! Re-measured 2026-08-17 by enumerating **every** resource URL on the national
//! catalog — 5,137, not a sample — and probing 20 per host. The distribution above was
//! taken from a sample and undercounts by three to six times: `openbaladiati.tn` is 900
//! rather than 143, `data.transport.tn` 276 rather than 65, `app.openbaladiati.tn` 294
//! rather than 61.
//!
//! | Host | Resources | Answers | On this list |
//! |---|---|---|---|
//! | `openbaladiati.tn` | 900 | the domain now serves an unrelated blog; HTTP 404 on every one of the 20 probed | no, since #209 |
//! | `app.openbaladiati.tn` | 294 | nothing — NXDOMAIN from its own nameservers | no, since #209 |
//! | `data.transport.tn` | 276 | HTTP 404, though its root answers 200 | yes |
//! | `www.marchespublics.gov.tn` | 43 | HTTP 404; these are `.php?…` pages, not files | yes |
//! | `www.cmam.tn` | none on record | HTTP 200 to one header request on 2026-12-13: up, owner unknown | no, since #384 |
//!
//! **The two `openbaladiati` names were taken off in #209.** An allowlisted name is the
//! only control on a portal-supplied resource URL, so a name that a third party holds or
//! can re-register is a name from which this client would fetch and parse bytes over
//! ordinary public-CA HTTPS. Those two hold nothing readable, so the entry bought nothing
//! and cost that exposure. Until then the protection was that every recorded URL on them
//! is `http://`, which [`crate::tls`] refuses for a host with the standard profile — a
//! property of today's catalogue data, not of the code.
//!
//! A resource on either name is still **not** reported as a policy refusal. The
//! `access` sentence in `tn_ckan_server::catalog` names the condition from its
//! `ORPHANED_HOSTS` table before any download, and the downloader answers a URL on an
//! orphaned host that is not allowlisted with that same explanation, without a request:
//! the first is a statement about the ministry's host and the second would have been a
//! statement about us. If the municipal portal returns on these names, restore the
//! entries only after a recorded fixture shows government-controlled content on them.
//!
//! **`www.cmam.tn` was taken off in #384.** No fixture, recorded URL or document in this
//! repository says who owns it or which dataset links to it, and a single header request
//! on 2026-12-13 (HTTP 200) shows only that it is up. It is in `ORPHANED_HOSTS` so a
//! resource on it is answered without a request; that entry says it is withheld for
//! ownership, not that it is dead. Restore it only with a recorded owner and a dated source.
//!
//! `data.transport.tn` and `www.marchespublics.gov.tn` stay: both are government names
//! (see the basis table in the tests below), and every URL on them is `http://`, which
//! [`crate::tls`] permits only for openculture and INS. Issue #59;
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
    "data.humdata.org",
];

/// Additional hosts that appear only as **resource download** targets, via harvesting.
///
/// `pub(crate)` for the same reason as [`API_HOSTS`]: these are contacted too, so the
/// rate ceiling has to hold for them as well.
pub(crate) const RESOURCE_HOSTS: &[&str] = &[
    "data.transport.tn",
    "s3-data.transport.tn",
    "www.commune-metouia.gov.tn",
    "www.commune-jendouba.gov.tn",
    "www.marchespublics.gov.tn",
    "s3.us-east-1.amazonaws.com",
    "firms.modaps.eosdis.nasa.gov",
    "hot.storage.heigit.org",
];

/// Hosts that carry other people's files too, each open below one path only.
///
/// `data.humdata.org` answers a download with a redirect into its bucket on Amazon's store.
/// Anyone can keep a file on that store, so the name alone proves nothing about who wrote it;
/// the bucket, the first part of the path, does. Measured on 2027-01-01
/// (`docs/07-reference/RECON-2027-01-01.md`).
///
/// The two hosts of ArcGIS Online are the same kind of place: the first part of the path is the
/// organisation, here the state petroleum company and the municipality of Sousse. Measured on
/// 2027-01-01 (`docs/07-reference/GEO-RECON-2027-01.md`).
pub(crate) const PATH_BOUND_HOSTS: &[(&str, &str)] = &[
    ("s3.us-east-1.amazonaws.com", "/hdx-production-filestore/"),
    ("services-eu1.arcgis.com", "/PZdPH0kWiSrIKL2w/"),
    ("services5.arcgis.com", "/jrt7qLvyaz5L9bhT/"),
];

/// Public bodies that publish files on their own sites, read by `tn-publications-mcp` alone.
///
/// Kept apart from the two lists above so that adding one changes nothing for the other
/// programs: a resource address in a portal's metadata still cannot send them here, and
/// [`HostAllowlist::publishers`] cannot reach a portal. Each was measured in
/// `docs/07-reference/RECON-2026-12-27.md` and admitted by ADR-0024.
pub(crate) const PUBLISHER_HOSTS: &[&str] = &[
    "www.finances.gov.tn",
    "www.energiemines.gov.tn",
    "www.onagri.nat.tn",
    "www.bct.gov.tn",
    // Also a host of files that portals link, above.
    "www.marchespublics.gov.tn",
    "www.ins.tn",
    // Not Tunisian: what partner countries recorded of their trade with Tunisia (ADR-0027).
    "ec.europa.eu",
    "comtradeapi.un.org",
    // An association's site, with what citizens reported (ADR-0024).
    "www.watchwater.tn",
];

/// Hosts of maps and of catalogues of places, read by `tn-geo-mcp` alone.
///
/// Each was measured in `docs/07-reference/GEO-RECON-2027-01.md` and passes the tests of
/// ADR-0024. What is asked of them is fixed in `crates/tn-geo-server/resources/`: no address and
/// no part of one comes from a caller.
pub(crate) const GEO_HOSTS: &[&str] = &[
    // The state petroleum company's map services.
    "services-eu1.arcgis.com",
    // The municipality of Sousse's map services.
    "services5.arcgis.com",
    // Not Tunisian: earthquakes, sea limits, shared aquifers, faults, burnt areas.
    "earthquake.usgs.gov",
    "geo.vliz.be",
    "ggis.un-igrac.org",
    "services.seismofaults.eu",
    "maps.effis.emergency.copernicus.eu",
    // Not Tunisian: grids of height, rain, land cover and the like, a few kilobytes at a time.
    "copernicus-dem-30m.s3.eu-central-1.amazonaws.com",
    "deafrica-input-datasets.s3.af-south-1.amazonaws.com",
    "deafrica-services.s3.af-south-1.amazonaws.com",
    "opentopography.s3.sdsc.edu",
    "esa-worldcover.s3.eu-central-1.amazonaws.com",
    "io-10m-annual-lulc.s3.amazonaws.com",
    "isdasoil.s3.amazonaws.com",
    "storage.googleapis.com",
    "s3.waw4-1.cloudferro.com",
    "cdn.proj.org",
    "dmsdata.cr.usgs.gov",
    // Grids on a publisher's own site, or its service for one point.
    "data.worldpop.org",
    "rest.emodnet-bathymetry.eu",
    "gis.ngdc.noaa.gov",
];

/// The hosts of [`GEO_HOSTS`] that are stores of files, built to be asked for parts of them by
/// many at once. They are on the shared default pace; the others are on one request a second.
pub(crate) const GRID_STORES: &[&str] = &[
    "copernicus-dem-30m.s3.eu-central-1.amazonaws.com",
    "deafrica-input-datasets.s3.af-south-1.amazonaws.com",
    "deafrica-services.s3.af-south-1.amazonaws.com",
    "opentopography.s3.sdsc.edu",
    "esa-worldcover.s3.eu-central-1.amazonaws.com",
    "io-10m-annual-lulc.s3.amazonaws.com",
    "isdasoil.s3.amazonaws.com",
    "storage.googleapis.com",
    "s3.waw4-1.cloudferro.com",
    "cdn.proj.org",
    "dmsdata.cr.usgs.gov",
];

/// The portals whose files `tn-geo-mcp` reads besides [`GEO_HOSTS`].
const GEO_PORTALS: &[&str] = &[
    "catalog.data.gov.tn",
    "catalog.agridata.tn",
    "www.openculture.gov.tn",
];

/// Every host any program of this project may contact.
pub(crate) fn every_host() -> impl Iterator<Item = &'static str> {
    API_HOSTS
        .iter()
        .chain(RESOURCE_HOSTS)
        .chain(PUBLISHER_HOSTS)
        .chain(GEO_HOSTS)
        .copied()
}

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

/// Every public body whose own site is read for the files it publishes.
///
/// Separate from [`api_hosts`] and [`resource_hosts`]: only [`HostAllowlist::publishers`]
/// permits these.
#[must_use]
pub fn publisher_hosts() -> &'static [&'static str] {
    PUBLISHER_HOSTS
}

/// Every host of maps and catalogues of places that is not a portal of this family.
///
/// Separate from the other lists: only [`HostAllowlist::geographic`] permits these.
#[must_use]
pub fn geo_hosts() -> &'static [&'static str] {
    GEO_HOSTS
}

/// The hosts of [`geo_hosts`] that are stores of files and on the shared default pace.
#[must_use]
pub fn grid_stores() -> &'static [&'static str] {
    GRID_STORES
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
    /// The hosts among them that serve no HTTPS and may be read without it
    /// ([`crate::plain_http`]).
    plain: BTreeSet<String>,
}

impl HostAllowlist {
    /// Only the portal API hosts. The tightest useful set.
    #[must_use]
    pub fn api_only() -> Self {
        Self {
            hosts: API_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
            ports: BTreeSet::new(),
            plain: BTreeSet::new(),
        }
        .with_recorded_plain_hosts()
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
            plain: BTreeSet::new(),
        }
        .with_recorded_plain_hosts()
    }

    /// The publishers of files, and nothing else.
    ///
    /// For `tn-publications-mcp`. The links it follows come from the publisher's own page,
    /// and a link to any other host is refused, a portal of this family included.
    #[must_use]
    pub fn publishers() -> Self {
        Self {
            hosts: PUBLISHER_HOSTS.iter().map(|h| (*h).to_owned()).collect(),
            ports: BTreeSet::new(),
            plain: BTreeSet::new(),
        }
        .with_recorded_plain_hosts()
    }

    /// The hosts of `tn-geo-mcp`: the map services, and the three portals whose files of places
    /// it reads.
    #[must_use]
    pub fn geographic() -> Self {
        Self {
            hosts: GEO_HOSTS
                .iter()
                .chain(GEO_PORTALS)
                .map(|h| (*h).to_owned())
                .collect(),
            ports: BTreeSet::new(),
            plain: BTreeSet::new(),
        }
        .with_recorded_plain_hosts()
    }

    /// The hosts of [`crate::plain_http::PLAIN_HTTP_HOSTS`] that are on this list.
    fn with_recorded_plain_hosts(self) -> Self {
        self.with_plain_hosts(crate::plain_http::PLAIN_HTTP_HOSTS)
    }

    /// Allow those of `hosts` that are on this list to be read without encryption. Only for
    /// this crate: no program can add a host of its own.
    pub(crate) fn with_plain_hosts(mut self, hosts: &[&str]) -> Self {
        self.plain = hosts
            .iter()
            .map(|host| normalise(host))
            .filter(|host| self.permits(host))
            .collect();
        self
    }

    /// Whether `host` is one that serves no HTTPS and may be read without it.
    pub(crate) fn is_plain(&self, host: &str) -> bool {
        self.plain.contains(&normalise(host))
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
            plain: BTreeSet::new(),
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
        // `Url` has already resolved `..`, written plainly or encoded, so the path compared is
        // the path requested.
        if PATH_BOUND_HOSTS
            .iter()
            .any(|(bound, path)| *bound == host && !url.path().starts_with(path))
        {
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
        assert!(!HostAllowlist::api_only().permits("data.transport.tn"));
        assert!(HostAllowlist::portal_family().permits("data.transport.tn"));
    }

    /// #564: a publisher of files is reached by the one program that reads it. No portal's
    /// metadata may send an existing program there, and that program may go nowhere else.
    #[test]
    fn publishers_of_files_are_on_a_list_of_their_own() {
        assert_eq!(
            publisher_hosts(),
            [
                "www.finances.gov.tn",
                "www.energiemines.gov.tn",
                "www.onagri.nat.tn",
                "www.bct.gov.tn",
                "www.marchespublics.gov.tn",
                "www.ins.tn",
                "ec.europa.eu",
                "comtradeapi.un.org",
                "www.watchwater.tn",
            ]
        );
        // The procurement site is both: portals link files on it.
        let both = "www.marchespublics.gov.tn";
        for host in publisher_hosts() {
            assert!(HostAllowlist::publishers().permits(host), "{host}");
            assert_eq!(
                HostAllowlist::portal_family().permits(host),
                *host == both,
                "{host}"
            );
            assert!(!HostAllowlist::api_only().permits(host), "{host}");
        }
        for host in API_HOSTS.iter().chain(RESOURCE_HOSTS) {
            assert_eq!(
                HostAllowlist::publishers().permits(host),
                *host == both,
                "{host}"
            );
        }
    }

    /// #749: the map services are reached by the one program that reads them, and that program
    /// reaches the three portals whose files of places it reads and nobody else.
    #[test]
    fn map_services_are_on_a_list_of_their_own() {
        let geo = HostAllowlist::geographic();
        for host in geo_hosts().iter().chain(GEO_PORTALS) {
            assert!(geo.permits(host), "{host}");
        }
        for host in geo_hosts() {
            assert!(!HostAllowlist::portal_family().permits(host), "{host}");
            assert!(!HostAllowlist::publishers().permits(host), "{host}");
            assert!(!HostAllowlist::api_only().permits(host), "{host}");
        }
        for host in API_HOSTS
            .iter()
            .chain(RESOURCE_HOSTS)
            .chain(PUBLISHER_HOSTS)
        {
            assert_eq!(geo.permits(host), GEO_PORTALS.contains(host), "{host}");
        }
    }

    /// Anyone can publish a map on ArcGIS Online. The organisation is the first part of the path.
    #[test]
    fn a_shared_map_host_is_open_for_one_organisation_only() {
        let geo = HostAllowlist::geographic();
        for ours in [
            "https://services5.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/x/FeatureServer/0",
            "https://services-eu1.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/x",
        ] {
            assert!(geo.check(&url(ours)).is_ok(), "{ours}");
        }
        for other in [
            "https://services5.arcgis.com/PZdPH0kWiSrIKL2w/arcgis/rest/services/x",
            "https://services5.arcgis.com/another/arcgis/rest/services/x",
            "https://services5.arcgis.com/jrt7qLvyaz5L9bhT/../another/x",
            "https://services5.arcgis.com/",
            "https://services6.arcgis.com/jrt7qLvyaz5L9bhT/arcgis/rest/services/x",
        ] {
            assert!(geo.check(&url(other)).is_err(), "{other}");
        }
    }

    #[test]
    fn a_name_that_resembles_a_publisher_is_refused() {
        let list = HostAllowlist::publishers();
        for lookalike in [
            "finances.gov.tn",
            "wwwfinances.gov.tn",
            "www.finances.gov.tn.evil.example",
            "www.finances.gov.tn.",
            "www.energiemines.gov.tn.evil.example",
            "energiemines.gov.tn",
            "onagri.nat.tn",
            "www.onagri.tn",
            "nat.tn",
        ] {
            // A trailing dot spells the same name, so that one is the publisher itself.
            assert_eq!(
                list.permits(lookalike),
                lookalike == "www.finances.gov.tn.",
                "{lookalike}"
            );
        }
        for raw in [
            "https://www.finances.gov.tn:8443/x.xls",
            "https://www.finances.gov.tn@evil.example/x.xls",
        ] {
            assert!(list.check(&url(raw)).is_err(), "{raw}");
        }
    }

    /// #209: both names are off the list. `openbaladiati.tn` now serves an unrelated blog
    /// and `app.openbaladiati.tn` does not resolve, so a name a third party holds or can
    /// re-register must not be a host this client downloads from.
    #[test]
    fn the_two_openbaladiati_names_are_refused() {
        for list in [HostAllowlist::portal_family(), HostAllowlist::api_only()] {
            for host in ["openbaladiati.tn", "app.openbaladiati.tn"] {
                assert!(!list.permits(host), "{host} must not be allowlisted");
            }
        }
        for host in ["openbaladiati.tn", "app.openbaladiati.tn"] {
            assert!(!RESOURCE_HOSTS.contains(&host));
            assert!(!API_HOSTS.contains(&host));
        }
    }

    /// Why each resource host is trusted: a recorded fixture that shows a
    /// government-controlled URL on it, or a stated ownership justification.
    ///
    /// A host is added here deliberately. The test below fails for a `RESOURCE_HOSTS` entry
    /// with no row, for a row whose host is not on the list, for a fixture path that does not
    /// exist or does not name the host, and for a justification that says nothing.
    const RESOURCE_HOST_BASIS: &[(&str, &str)] = &[
        (
            "data.transport.tn",
            "no fixture names this exact host (the transport fixture's host is \
             `catalogue-data.transport.tn`): a sibling name under the transport ministry's \
             `transport.tn` zone, whose 276 harvested URLs are in RECON-2026-08.md",
        ),
        (
            "s3-data.transport.tn",
            "fixture:fixtures/ckan/transport/package_search_rows1.json",
        ),
        (
            "www.commune-metouia.gov.tn",
            "a `.gov.tn` name: that suffix is delegated to Tunisian government bodies, and a \
             municipality's own site is the publisher of its files (RECON-2026-08.md)",
        ),
        (
            "www.commune-jendouba.gov.tn",
            "a `.gov.tn` name: that suffix is delegated to Tunisian government bodies, and a \
             municipality's own site is the publisher of its files (MCP-10-openbaladiati-10.md)",
        ),
        (
            "www.marchespublics.gov.tn",
            "a `.gov.tn` name: the public-procurement portal, named in RECON-2026-08.md",
        ),
        (
            "s3.us-east-1.amazonaws.com",
            "not a government's: where data.humdata.org redirects each download, open for its \
             own bucket only (PATH_BOUND_HOSTS, RECON-2027-01-01.md)",
        ),
        (
            "firms.modaps.eosdis.nasa.gov",
            "a `.nasa.gov` name: the United States space agency's fire maps, 36 Tunisian \
             files of the exchange (RECON-2027-01-01.md)",
        ),
        (
            "hot.storage.heigit.org",
            "Heidelberg Institute for Geoinformation Technology, which contributes the 20 \
             Tunisian files the exchange lists on it (RECON-2027-01-01.md)",
        ),
    ];

    #[test]
    fn every_resource_host_has_a_fixture_or_a_stated_ownership_basis() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for host in RESOURCE_HOSTS {
            let Some((_, basis)) = RESOURCE_HOST_BASIS.iter().find(|(h, _)| h == host) else {
                panic!(
                    "{host} is an allowlisted resource host with no basis on record. Add a row \
                     to RESOURCE_HOST_BASIS: a fixture that shows a government-controlled URL \
                     on it, or why the name is the government's. An allowlisted name is the \
                     only control on a portal-supplied URL."
                );
            };
            if let Some(path) = basis.strip_prefix("fixture:") {
                let text = std::fs::read_to_string(root.join(path))
                    .unwrap_or_else(|e| panic!("{host}: fixture {path} unreadable: {e}"));
                assert!(
                    text.contains(&format!("://{host}")),
                    "{host} is not the host of any URL in fixture {path} (a longer name that \
                     merely ends in it does not count)"
                );
            } else {
                assert!(
                    basis.len() >= 40,
                    "{host}: a justification must say why, not just name a file"
                );
            }
        }
        for (host, _) in RESOURCE_HOST_BASIS {
            assert!(
                RESOURCE_HOSTS.contains(host),
                "{host} has a basis row but is not a resource host: delete the row"
            );
        }
    }

    #[test]
    fn the_cms_that_fakes_success_is_always_denied() {
        let mut list = HostAllowlist::portal_family();
        assert!(!list.permits("www.agridata.tn"));
        // Even an explicit request to allow it is refused.
        list.allow("www.agridata.tn");
        assert!(!list.permits("www.agridata.tn"));
    }

    /// #611: the exchange keeps its files in one bucket of a store that anyone can rent a
    /// bucket in, and redirects each download there. The name alone would let a portal's
    /// metadata send this client to anybody's file.
    #[test]
    fn a_shared_file_store_is_open_for_the_exchanges_bucket_only() {
        let list = HostAllowlist::portal_family();
        assert!(list.permits("data.humdata.org"));
        for ours in [
            "https://s3.us-east-1.amazonaws.com/hdx-production-filestore/resources/a/b.csv",
            "https://s3.us-east-1.amazonaws.com/hdx-production-filestore/resources/a/b.csv?X=1",
        ] {
            assert!(list.check(&url(ours)).is_ok(), "{ours}");
        }
        for other in [
            "https://s3.us-east-1.amazonaws.com/",
            "https://s3.us-east-1.amazonaws.com/another-bucket/b.csv",
            "https://s3.us-east-1.amazonaws.com/hdx-production-filestore-copy/b.csv",
            "https://s3.us-east-1.amazonaws.com/hdx-production-filestore/../another/b.csv",
            "https://s3.us-east-1.amazonaws.com/hdx-production-filestore/%2e%2e/another/b.csv",
            "https://s3.us-east-1.amazonaws.com//hdx-production-filestore/b.csv",
            "https://another.s3.us-east-1.amazonaws.com/hdx-production-filestore/b.csv",
            "https://s3.us-east-1.amazonaws.com:8443/hdx-production-filestore/b.csv",
        ] {
            assert!(list.check(&url(other)).is_err(), "{other}");
        }
        assert!(!HostAllowlist::publishers().permits("data.humdata.org"));
        assert!(!HostAllowlist::publishers().permits("s3.us-east-1.amazonaws.com"));
    }

    #[test]
    fn every_host_bound_to_a_path_is_on_a_list() {
        for (host, path) in PATH_BOUND_HOSTS {
            assert!(every_host().any(|h| h == *host), "{host}");
            assert!(
                path.starts_with('/') && path.ends_with('/') && path.len() > 2,
                "{path}"
            );
        }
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
        for host in every_host() {
            assert!(
                matches!(url::Host::parse(host), Ok(url::Host::Domain(_))),
                "`{host}` is not a domain name"
            );
        }
        assert!(HostAllowlist::portal_family().ports.is_empty());
        assert!(HostAllowlist::api_only().ports.is_empty());
        assert!(HostAllowlist::publishers().ports.is_empty());
    }
}

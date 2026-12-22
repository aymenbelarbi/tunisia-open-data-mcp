//! Name resolution that refuses non-public addresses for the family's hosts.
//!
//! # Why the allowlist is not enough on its own
//!
//! [`crate::HostAllowlist`] decides which *names* may be contacted. What a name resolves
//! to is decided by DNS, which this process does not control: a poisoned or split-horizon
//! answer, or an on-path attacker on the two plaintext hosts, can point
//! `www.openculture.gov.tn` at `127.0.0.1` or at a cloud metadata address, and the
//! request — which for server-side request forgery *is* the damage — goes there (SEC-22).
//!
//! So every [`crate::PortalClient`] resolves through [`PublicOnly`], which drops the
//! addresses no portal can have — loopback, private, link-local, shared (CGNAT), unique
//! local, documentation, benchmarking, multicast, reserved and unspecified — from the
//! answer for any name on the client's allowlist, and refuses the name when nothing is
//! left.
//!
//! # What it does not cover
//!
//! - **A name not on the allowlist** resolves unfiltered. The only such name a client
//!   looks up is its HTTP proxy's, which is commonly on a private address, and every
//!   target is checked against the allowlist before a request is sent, redirects
//!   included.
//! - **Behind an HTTP proxy** the proxy resolves the portal's name, not this process, so
//!   the check is the proxy's to make. `tests/proxy_bypass.rs` shows it: with `HTTP_PROXY`
//!   set, a name that resolves to loopback is requested through the proxy, and without it
//!   the same request is refused. A client built with a proxy variable set says so in a
//!   warning, once per process (#287).
//! - **An IP literal** is connected to without a lookup. The production allowlists hold
//!   names only, which `allowlist::tests::the_production_lists_are_names_on_default_ports`
//!   keeps true; a test that permits `127.0.0.1` has chosen to.
//!
//! # A lookup with no name server in reach
//!
//! A static Linux program gives up at once when the kernel has no route to any name
//! server, as a program linked against glibc does by itself. [`name_servers`] says why and
//! what it leaves alone (#518).

use std::collections::BTreeSet;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::error::HttpError;

/// A resolver that refuses non-public addresses for the names it guards.
#[derive(Debug)]
pub(crate) struct PublicOnly {
    /// Normalised host names whose answers are filtered.
    guarded: Arc<BTreeSet<String>>,
}

impl PublicOnly {
    /// Guard every name on `allowlist`.
    pub(crate) fn for_allowlist(allowlist: &crate::HostAllowlist) -> Self {
        Self {
            guarded: Arc::new(allowlist.names().map(str::to_owned).collect()),
        }
    }
}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().trim_end_matches('.').to_ascii_lowercase();
        let guarded = self.guarded.contains(&host);
        Box::pin(async move {
            let found = look_up(host.as_str()).await?;
            let kept = if guarded {
                keep_public(&host, found)?
            } else {
                found
            };
            let addrs: Addrs = Box::new(kept.into_iter());
            Ok(addrs)
        })
    }
}

/// The addresses the system resolver gives for `host`.
///
/// # Errors
///
/// The resolver's own error. On a build that would otherwise wait
/// ([`name_servers::WAITS_WITHOUT_A_ROUTE`]), a name that nothing can answer is refused
/// with [`io::ErrorKind::NetworkUnreachable`] and the resolver is not asked.
async fn look_up(host: &str) -> io::Result<Vec<SocketAddr>> {
    if name_servers::WAITS_WITHOUT_A_ROUTE && name_servers::nothing_can_answer(host) {
        return Err(io::Error::new(
            io::ErrorKind::NetworkUnreachable,
            name_servers::NO_ROUTE,
        ));
    }
    // Port 0: reqwest puts the URL's port, or the scheme's, in its place.
    Ok(tokio::net::lookup_host((host, 0)).await?.collect())
}

/// Whether any name server can be reached, asked of the kernel before a lookup waits.
///
/// # Why
///
/// With no route to any name server a lookup cannot succeed. glibc is told so when it
/// sends its question, and fails at once. musl sends, is not told, and waits out its
/// timeouts: two attempts of five seconds each, unless `/etc/resolv.conf` says otherwise.
/// The release archives hold static musl programs, so with no network each call of a
/// released program waited ten seconds where a build from source took two or three (#518).
///
/// So a musl build asks the kernel what glibc learns by sending. Connecting a datagram
/// socket looks the route up and sends nothing. With no route, the lookup is not started:
/// a lookup that was started and then abandoned would keep a thread for as long as musl
/// waits, and the retries of one portal check would pile several up.
///
/// # What it leaves alone
///
/// - **A name server that has a route and never answers.** That is a slow network, and
///   the lookup waits for it as it always did.
/// - **A name the hosts file may answer.** musl reads the hosts file before it asks a name
///   server, so the lookup is left to it. The match here is looser than musl's, in case
///   and in a final dot: a name is refused only when no reading of the file lists it.
/// - **A file it cannot read, or a line it cannot parse.** Then it does not judge.
/// - **A build that does not wait.** On glibc, macOS and Windows nothing here runs.
mod name_servers {
    use std::io;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

    /// Whether this build's resolver waits out its timeouts with no route to ask through.
    pub(super) const WAITS_WITHOUT_A_ROUTE: bool = cfg!(target_env = "musl");

    /// The cause a refused lookup gives.
    pub(super) const NO_ROUTE: &str =
        "this machine has no route to any name server in /etc/resolv.conf";

    /// Where the name servers are listed.
    const FILE: &str = "/etc/resolv.conf";

    /// Where the names that need no name server are listed.
    const HOSTS: &str = "/etc/hosts";

    /// How many servers a C library reads from the file. Both read the first three.
    const READ: usize = 3;

    /// The server a C library asks when the file lists none.
    const WHEN_NONE_IS_LISTED: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

    /// The port a name server listens on.
    const PORT: u16 = 53;

    /// Whether a lookup of `host` can only wait: no name server has a route, and the
    /// hosts file does not list the name.
    ///
    /// `false` whenever that cannot be told. Two small files and a few system calls, so
    /// it runs where it is called; a lookup is made once for each new connection.
    pub(super) fn nothing_can_answer(host: &str) -> bool {
        // An address needs no lookup, and a route to it is not a route to a name server.
        if host.parse::<IpAddr>().is_ok() || !none_has_a_route() {
            return false;
        }
        match std::fs::read_to_string(HOSTS) {
            Ok(text) => !lists(&text, host),
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(_) => false,
        }
    }

    /// Whether the hosts file `text` lists `host`, in any case and with or without its
    /// final dot.
    pub(super) fn lists(text: &str, host: &str) -> bool {
        let host = host.trim_end_matches('.');
        text.lines().any(|line| {
            let entry = line.split('#').next().unwrap_or_default();
            // The first word is the address; the rest are its names.
            entry
                .split_whitespace()
                .skip(1)
                .any(|name| name.trim_end_matches('.').eq_ignore_ascii_case(host))
        })
    }

    /// Whether the kernel has a route to none of this machine's name servers.
    ///
    /// `false` whenever that cannot be told.
    pub(super) fn none_has_a_route() -> bool {
        let text = match std::fs::read_to_string(FILE) {
            Ok(text) => text,
            // No file is no server listed, which a C library reads the same way.
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(_) => return false,
        };
        listed(&text).is_some_and(|servers| none_among(&servers, has_a_route))
    }

    /// The name servers `text` lists, or `None` when it names one this cannot read.
    pub(super) fn listed(text: &str) -> Option<Vec<IpAddr>> {
        let mut servers = Vec::new();
        for line in text.lines() {
            // The keyword starts the line, as the C library requires: an indented line
            // names no server to it, and must name none here.
            let Some(rest) = line.strip_prefix("nameserver") else {
                continue;
            };
            if !rest.starts_with(|next: char| next.is_ascii_whitespace()) {
                continue;
            }
            servers.push(rest.split_whitespace().next()?.parse().ok()?);
        }
        Some(servers)
    }

    /// Whether `has_a_route` is false for every server a C library would ask.
    pub(super) fn none_among(servers: &[IpAddr], has_a_route: impl Fn(IpAddr) -> bool) -> bool {
        if servers.is_empty() {
            return !has_a_route(WHEN_NONE_IS_LISTED);
        }
        !servers.iter().take(READ).any(|server| has_a_route(*server))
    }

    /// Whether the kernel has a route to `server`. `true` when it does not say.
    pub(super) fn has_a_route(server: IpAddr) -> bool {
        // An IPv4 address written in IPv6 form is routed as IPv4.
        let server = server.to_canonical();
        let from: SocketAddr = match server {
            IpAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
            IpAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
        };
        let Ok(socket) = UdpSocket::bind(from) else {
            return true;
        };
        match socket.connect((server, PORT)) {
            Ok(()) => true,
            Err(error) => !matches!(
                error.kind(),
                io::ErrorKind::NetworkUnreachable | io::ErrorKind::HostUnreachable
            ),
        }
    }
}

/// The public addresses of an answer for `host`, or the refusal when there are none.
///
/// # Errors
///
/// [`HttpError::AddressNotPublic`], naming what the answer held, when no address in it
/// is public. An empty answer is left to fail as the lookup failure it is.
pub(crate) fn keep_public(
    host: &str,
    found: Vec<SocketAddr>,
) -> Result<Vec<SocketAddr>, HttpError> {
    if found.is_empty() {
        return Ok(found);
    }
    let (public, refused): (Vec<SocketAddr>, Vec<SocketAddr>) =
        found.into_iter().partition(|a| is_public(a.ip()));
    if !public.is_empty() {
        if !refused.is_empty() {
            tracing::warn!(
                host,
                refused = %join(&refused),
                "dropped non-public addresses from a portal's DNS answer"
            );
        }
        return Ok(public);
    }
    Err(HttpError::AddressNotPublic {
        host: host.to_owned(),
        addresses: join(&refused),
    })
}

fn join(addresses: &[SocketAddr]) -> String {
    let unique: BTreeSet<IpAddr> = addresses.iter().map(SocketAddr::ip).collect();
    unique
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether an address could belong to a public web server.
///
/// An explicit list rather than `IpAddr::is_global`, which is not stable. The ranges are
/// the IANA special-purpose registries' entries that are not globally reachable, plus
/// multicast; an IPv6 address that carries an IPv4 one (mapped, compatible, NAT64, 6to4)
/// is judged by the IPv4 address it carries, so `::ffff:127.0.0.1` is loopback.
#[must_use]
pub(crate) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let refused = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        // 0.0.0.0/8, "this network".
        || a == 0
        // 100.64.0.0/10, shared address space (carrier-grade NAT).
        || (a == 100 && (b & 0b1100_0000) == 64)
        // 192.0.0.0/24, IETF protocol assignments.
        || (a == 192 && b == 0 && c == 0)
        // 198.18.0.0/15, benchmarking.
        || (a == 198 && (b & 0xfe) == 18)
        // 240.0.0.0/4, reserved.
        || a >= 240;
    !refused
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return false;
    }
    let segments = ip.segments();
    let [s0, s1, ..] = segments;
    // An IPv4 address carried inside: mapped (::ffff:0:0/96), the deprecated compatible
    // form (::/96), NAT64 (64:ff9b::/96) and 6to4 (2002::/16).
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    let octets = ip.octets();
    let carried = |at: usize| {
        octets
            .get(at..at + 4)
            .and_then(|b| <[u8; 4]>::try_from(b).ok())
            .map(Ipv4Addr::from)
    };
    if segments
        .get(..6)
        .is_some_and(|head| head.iter().all(|s| *s == 0))
    {
        return carried(12).is_some_and(is_public_v4);
    }
    if s0 == 0x0064
        && s1 == 0xff9b
        && segments
            .get(2..6)
            .is_some_and(|m| m.iter().all(|s| *s == 0))
    {
        return carried(12).is_some_and(is_public_v4);
    }
    if s0 == 0x2002 {
        return carried(2).is_some_and(is_public_v4);
    }
    let refused =
        // 64:ff9b:1::/48, local-use NAT64 (RFC 8215): refused outright, because where the
        // IPv4 address sits depends on the operator's prefix length, and a local
        // translator may reach private IPv4 destinations through it.
        (s0 == 0x0064 && s1 == 0xff9b && segments.get(2) == Some(&0x0001))
        // 5f00::/16, SRv6 segment identifiers (RFC 9602).
        || s0 == 0x5f00
        // 100:0:0:1::/64, the dummy prefix (RFC 9780).
        || (s0 == 0x0100 && segments.get(1..4) == Some(&[0, 0, 1][..]))
        // fc00::/7, unique local.
        || (s0 & 0xfe00) == 0xfc00
        // fe80::/10, link-local; fec0::/10, the deprecated site-local.
        || (s0 & 0xffc0) == 0xfe80
        || (s0 & 0xffc0) == 0xfec0
        // 2001:db8::/32 and 3fff::/20, documentation.
        || (s0 == 0x2001 && s1 == 0x0db8)
        || (s0 == 0x3fff && (s1 & 0xf000) == 0)
        // 100::/64, discard-only.
        || (s0 == 0x0100 && segments.get(1..4).is_some_and(|m| m.iter().all(|s| *s == 0)))
        // 2001::/23, IETF protocol assignments, Teredo (2001::/32) among them.
        || (s0 == 0x2001 && s1 < 0x0200);
    !refused
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().expect("test address")
    }

    #[test]
    fn addresses_no_portal_can_have_are_not_public() {
        for refused in [
            "0.0.0.0",
            "0.1.2.3",
            "127.0.0.1",
            "127.255.0.9",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "192.0.0.8",
            "192.0.2.1",
            "198.18.0.1",
            "198.19.255.255",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "::127.0.0.1",
            "64:ff9b::a00:1",
            "2002:7f00:1::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
            "3fff::1",
            "3fff:fff::1",
            "100::1",
            "2001::1",
            // Found by the M10 review: listed by IANA as not globally reachable, and taken
            // for public until 2026-12-09.
            "64:ff9b:1::a9fe:a9fe",
            "64:ff9b:1:ffff::1",
            "5f00::1",
            "100:0:0:1::1",
        ] {
            assert!(!is_public(ip(refused)), "{refused} was taken for public");
        }
    }

    /// The positive control: without it, a function that refused everything would pass
    /// the test above.
    #[test]
    fn public_addresses_are_public() {
        for public in [
            "41.231.53.10",
            "197.13.2.1",
            "8.8.8.8",
            "100.63.255.255",
            "100.128.0.1",
            "172.15.255.255",
            "172.32.0.1",
            "198.17.255.255",
            "198.20.0.1",
            "2a00:1450:4001:80b::200e",
            "2606:4700::6810:84e5",
            "::ffff:41.231.53.10",
            "64:ff9b::808:808",
            "2002:0808:0808::",
            "3fff:1000::1",
            "3ff0::1",
            // Beside the new ranges, and public.
            "64:ff9b:2::1",
            "5f01::1",
            "100:0:0:2::1",
        ] {
            assert!(is_public(ip(public)), "{public} was refused");
        }
    }

    /// SEC-22's case: a family name whose answer points at loopback.
    #[test]
    fn a_family_name_resolving_to_loopback_is_refused() {
        let answer = vec![SocketAddr::new(ip("127.0.0.1"), 0)];
        match keep_public("www.openculture.gov.tn", answer) {
            Err(HttpError::AddressNotPublic { host, addresses }) => {
                assert_eq!(host, "www.openculture.gov.tn");
                assert_eq!(addresses, "127.0.0.1");
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_mixed_answer_keeps_only_its_public_addresses() {
        let answer = vec![
            SocketAddr::new(ip("10.0.0.5"), 0),
            SocketAddr::new(ip("41.231.53.10"), 0),
            SocketAddr::new(ip("169.254.169.254"), 0),
        ];
        let kept = keep_public("catalog.data.gov.tn", answer).expect("one address is public");
        assert_eq!(kept, vec![SocketAddr::new(ip("41.231.53.10"), 0)]);
    }

    #[test]
    fn the_name_servers_of_a_resolver_file_are_read() {
        let text = "# written by the network manager\n\
                    search example.tn\n\
                    nameserver 192.0.2.1\n\
                    ; a comment in the other style\n\
                    nameserver 2001:db8::53 # the second\n\
                    options timeout:2 attempts:3\n";
        assert_eq!(
            name_servers::listed(text),
            Some(vec![ip("192.0.2.1"), ip("2001:db8::53")])
        );
        assert_eq!(name_servers::listed(""), Some(Vec::new()));
        assert_eq!(
            name_servers::listed("search example.tn\n"),
            Some(Vec::new())
        );
    }

    /// The C library reads the keyword only at the start of a line. A server it does not
    /// ask must not be judged here, or a lookup it would answer could be refused.
    #[test]
    fn only_a_line_that_starts_with_the_keyword_names_a_server() {
        let text = " nameserver 192.0.2.1\n\
                    \tnameserver 192.0.2.2\n\
                    nameservers 192.0.2.3\n\
                    nameserver\t192.0.2.4\n";
        assert_eq!(name_servers::listed(text), Some(vec![ip("192.0.2.4")]));
        assert_eq!(
            name_servers::listed("nameserver\n"),
            Some(Vec::new()),
            "the keyword alone names no server"
        );
    }

    #[test]
    fn a_resolver_file_with_a_line_that_cannot_be_read_is_not_judged() {
        for unreadable in [
            "nameserver fe80::1%eth0\n",
            "nameserver resolver.example\n",
            "nameserver 192.0.2.1\nnameserver 192.0.2\n",
        ] {
            assert_eq!(name_servers::listed(unreadable), None, "{unreadable:?}");
        }
    }

    #[test]
    fn no_route_means_no_route_to_any_server_a_c_library_would_ask() {
        let servers: Vec<IpAddr> = ["192.0.2.1", "192.0.2.2", "192.0.2.3", "192.0.2.4"]
            .into_iter()
            .map(ip)
            .collect();
        assert!(name_servers::none_among(&servers, |_| false));
        assert!(!name_servers::none_among(&servers, |server| server == ip("192.0.2.2")));
        // A C library reads the first three, so a route to the fourth changes nothing.
        assert!(name_servers::none_among(&servers, |server| server == ip("192.0.2.4")));
        // With none listed, loopback is what gets asked.
        assert!(name_servers::none_among(&[], |_| false));
        assert!(!name_servers::none_among(&[], |server| server.is_loopback()));
    }

    #[test]
    fn the_names_of_a_hosts_file_are_read() {
        let text = "127.0.0.1 localhost\n\
                    ::1 ip6-localhost ip6-loopback\n\
                    # 192.0.2.7 commented.example.tn\n\
                    192.0.2.8\tPortal.Example.TN portal # and a comment\n\
                    192.0.2.9 dotted.example.tn.\n";
        for listed in [
            "localhost",
            "ip6-loopback",
            "portal.example.tn",
            "PORTAL",
            "portal.example.tn.",
            "dotted.example.tn",
        ] {
            assert!(name_servers::lists(text, listed), "{listed}");
        }
        for absent in ["commented.example.tn", "192.0.2.8", "example.tn", "and", ""] {
            assert!(!name_servers::lists(text, absent), "{absent:?}");
        }
        assert!(!name_servers::lists("", "localhost"));
    }

    /// The machine that runs the tests has loopback, and that is all this can say here.
    /// The case with no route needs a network namespace: `scripts/release-local.sh` makes
    /// one call in one, on each static `tn-opendata-mcp` it builds.
    #[test]
    fn loopback_has_a_route_where_the_tests_run() {
        assert!(name_servers::has_a_route(ip("127.0.0.1")));
        assert!(
            name_servers::has_a_route(ip("::ffff:127.0.0.1")),
            "an IPv4 address in IPv6 form is routed as IPv4"
        );
    }

    #[tokio::test]
    async fn a_name_the_hosts_file_answers_is_looked_up_as_before() {
        let found = look_up("localhost").await.expect("localhost resolves");
        assert!(found.iter().any(|a| a.ip().is_loopback()), "{found:?}");
    }

    /// Through the real system resolver: `localhost` is a name every machine resolves to
    /// loopback, so it stands in for a family name with a poisoned answer.
    #[tokio::test]
    async fn a_guarded_name_is_refused_and_an_unguarded_one_is_not() {
        let guarded = PublicOnly::for_allowlist(&crate::HostAllowlist::from_hosts(["localhost"]));
        let refused = guarded
            .resolve("localhost".parse().expect("name"))
            .await
            .err()
            .expect("a guarded name resolving to loopback is refused");
        assert!(
            matches!(
                refused.downcast_ref::<HttpError>(),
                Some(HttpError::AddressNotPublic { .. })
            ),
            "refused with {refused}"
        );

        // The control, and the proxy's case: a name not on the list resolves as it is.
        let unguarded =
            PublicOnly::for_allowlist(&crate::HostAllowlist::from_hosts(["example.tn"]));
        let found: Vec<SocketAddr> = unguarded
            .resolve("localhost".parse().expect("name"))
            .await
            .expect("an unguarded name resolves")
            .collect();
        assert!(found.iter().any(|a| a.ip().is_loopback()), "{found:?}");
    }
}

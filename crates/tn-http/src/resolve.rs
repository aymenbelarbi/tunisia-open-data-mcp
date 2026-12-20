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

use std::collections::BTreeSet;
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
            // Port 0: reqwest puts the URL's port, or the scheme's, in its place.
            let found: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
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

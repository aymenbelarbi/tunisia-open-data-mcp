//! The one `Origin` the edge serves without being told to: this server's own address on
//! the loopback interface (ADR-0019).
//!
//! rmcp refuses a request whose `Origin` is not listed, and with nothing listed it refuses
//! every one (see [`crate::serve`]). That is right for a page on another site. It is wrong
//! for a request whose `Origin` is the very address it was sent to: such a request does
//! not come from another site, and the protocol's conformance suite expects a server on
//! `localhost` to serve it.
//!
//! # Why this is safe to serve
//!
//! A browser sets both headers itself, and a page cannot change either. `Host` is the
//! address the request goes to; `Origin` is the address the page was loaded from. They
//! match only for a page loaded from this server's own address, and this server serves no
//! page: every answer is JSON or an event stream.
//!
//! The rule is narrower than "the two match":
//!
//! - **Loopback only.** Nothing on the network can answer for `localhost`, `127.0.0.1` or
//!   `[::1]`, so no one can plant a page at this origin by intercepting traffic. A `Host`
//!   that names anything else keeps today's rule: list its origin or it is refused.
//! - **`http` only.** The edge speaks plain HTTP. A page loaded over TLS came through
//!   something in front of this server, and that deployment lists its origin.
//! - **`Host` is still checked.** The header is removed from the one request and nothing
//!   else changes: rmcp checks `Host` against the allowlist as before, so a rebinding
//!   request, whose `Host` is the attacker's name, is refused exactly as it was. The rule
//!   is off unless that allowlist names the loopback interface (see `serve_until`).
//! - **Read strictly.** A host is `localhost`, an IPv4 address, or an IPv6 address in
//!   brackets, and a port is decimal digits. Anything else is not compared at all.
//!
//! # What the edge cannot see
//!
//! The rule judges the `Host` this server receives. A reverse proxy that rewrites `Host`
//! to its upstream address hands the server a loopback `Host` for a request a browser
//! sent to a public name. Three signs of that turn the rule off for the request: a
//! forwarding header (`Forwarded`, `X-Forwarded-For`, `X-Forwarded-Host`,
//! `X-Forwarded-Proto`, `Via`), a `Sec-Fetch-Site` that is not `same-origin` (a browser
//! sets it and a page cannot), and a request scheme that is not `http`. A proxy that sends
//! none of them, in front of a browser that sends no `Sec-Fetch-Site`, is not seen. The
//! deployment guide therefore has the proxy pass `Host` through.
//!
//! A client that is not a browser can send any header it likes, and gains nothing here:
//! it could always send no `Origin` at all.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use http::header::{FORWARDED, HOST, HeaderName, ORIGIN, VIA};
use http::uri::Authority;
use http::{HeaderMap, HeaderValue, Uri};

/// The scheme this edge speaks, as an origin writes it.
const OWN_SCHEME: &str = "http://";
/// The port `http` means when none is written.
const DEFAULT_PORT: u16 = 80;
/// What a browser sends in `Sec-Fetch-Site` for a request to the page's own origin.
const SAME_ORIGIN: &str = "same-origin";
/// The headers a proxy adds to say where a request came from. None is standard but
/// `Forwarded` and `Via`; the `X-` three are what proxies write in practice.
const FORWARDING_HEADERS: [HeaderName; 5] = [
    FORWARDED,
    VIA,
    HeaderName::from_static("x-forwarded-for"),
    HeaderName::from_static("x-forwarded-host"),
    HeaderName::from_static("x-forwarded-proto"),
];
/// The header a browser sets to say how the page relates to the request's target.
const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// A host and a port, compared without regard to letter case.
#[derive(Debug, PartialEq, Eq)]
struct HostPort {
    /// Lower case, with the brackets an IPv6 literal carries.
    host: String,
    port: u16,
}

/// Whether the request's `Origin` is the loopback address the request was sent to.
///
/// `false` for anything that is not exactly that: no `Origin`, more than one, `null`,
/// another scheme, another host or port, a `Host` that is not a loopback name, a value
/// that does not parse, or a request that shows it came through something else (see
/// [`came_through_something_else`]). A `false` leaves the request for rmcp to judge, as
/// before.
pub(crate) fn is_own_loopback_origin(uri: &Uri, headers: &HeaderMap) -> bool {
    if came_through_something_else(uri, headers) {
        return false;
    }
    let Some(origin) = only(headers, &ORIGIN).and_then(text) else {
        return false;
    };
    let (Some(origin), Some(target)) = (origin_address(origin), target_address(uri, headers))
    else {
        return false;
    };
    is_loopback(&target.host) && origin == target
}

/// Whether the request says that `Host` may not be the address a browser sent it to.
///
/// - A forwarding header: a proxy handled it, and a proxy may rewrite `Host`.
/// - A `Sec-Fetch-Site` that is not exactly `same-origin`: the browser itself says the
///   page is on another origin. A client that is not a browser sends no such header.
/// - A scheme that is not `http`: the request was made over something this edge does not
///   speak, so its origin cannot be an `http` one.
fn came_through_something_else(uri: &Uri, headers: &HeaderMap) -> bool {
    if FORWARDING_HEADERS
        .iter()
        .any(|name| headers.contains_key(name))
    {
        return true;
    }
    if headers.contains_key(&SEC_FETCH_SITE)
        && only(headers, &SEC_FETCH_SITE).and_then(text) != Some(SAME_ORIGIN)
    {
        return true;
    }
    uri.scheme_str()
        .is_some_and(|scheme| !scheme.eq_ignore_ascii_case("http"))
}

/// The address a request was sent to: its `Host` header, or the `:authority` of an HTTP/2
/// request that carries none. The same choice rmcp makes when it checks the allowlist.
///
/// A request that carries both must name one address with them. rmcp reads `Host` and
/// would not notice a target that names another host, so this rule does not guess.
fn target_address(uri: &Uri, headers: &HeaderMap) -> Option<HostPort> {
    let from_target = match uri.authority() {
        Some(authority) => Some(host_port(authority.as_str())?),
        None => None,
    };
    if !headers.contains_key(HOST) {
        return from_target;
    }
    let from_header = host_port(text(only(headers, &HOST)?)?)?;
    match from_target {
        Some(target) if target != from_header => None,
        _ => Some(from_header),
    }
}

/// The host and port an `Origin` names, when it is an `http` origin and nothing more.
fn origin_address(origin: &str) -> Option<HostPort> {
    let scheme = origin.get(..OWN_SCHEME.len())?;
    if !scheme.eq_ignore_ascii_case(OWN_SCHEME) {
        return None;
    }
    let rest = origin.get(OWN_SCHEME.len()..)?;
    // An origin is a scheme, a host and a port. A path, a query or credentials make the
    // value something else, and something else is not this server's address.
    if rest.bytes().any(|byte| matches!(byte, b'/' | b'?' | b'#')) {
        return None;
    }
    host_port(rest)
}

/// Parse `host` or `host:port`. Credentials and a port that is not a number are refused,
/// not ignored: a value read loosely here would be compared loosely.
///
/// The library's own readers are looser than that. Its `host()` stops at the `]` of a
/// bracketed host and drops what follows, and its `port()` takes a sign and leading
/// zeros. So the port is read here, from exactly what follows the host.
fn host_port(value: &str) -> Option<HostPort> {
    if value.contains('@') {
        return None;
    }
    let authority = Authority::try_from(value).ok()?;
    let host = authority.host();
    if host.is_empty() {
        return None;
    }
    let port = match authority.as_str().get(host.len()..)? {
        // Nothing follows the host, so the port is the scheme's own.
        "" => DEFAULT_PORT,
        after => decimal_port(after.strip_prefix(':')?)?,
    };
    Some(HostPort {
        host: host.to_ascii_lowercase(),
        port,
    })
}

/// A port as a browser writes it: decimal digits, no sign, no leading zero.
fn decimal_port(digits: &str) -> Option<u16> {
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Whether `host`, lower case, names the loopback interface: `localhost`, an IPv4 address
/// in `127.0.0.0/8`, or `[::1]`. Brackets belong to an IPv6 address and to nothing else.
fn is_loopback(host: &str) -> bool {
    if host == "localhost" {
        return true;
    }
    match host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(inside) => inside
            .parse::<Ipv6Addr>()
            .is_ok_and(|address| address.is_loopback()),
        None => host
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback()),
    }
}

/// Whether a Host allowlist names the loopback interface in a well-formed entry: a name or
/// an address, with or without a port, an IPv6 address with or without its brackets.
///
/// The rule is on only then. A server whose allowlist holds public names alone refuses
/// every loopback `Host`, so it has no loopback address of its own to serve, and an empty
/// list means the library checks no `Host` at all.
///
/// An entry written any other way is not counted, whatever the library makes of it:
/// `[127.0.0.1]`, `localhost:` and `localhost:080` are three. Such an entry leaves the rule
/// off, so the origin of a loopback address is listed or refused, as before the rule.
pub(crate) fn allowlist_names_loopback(entries: &[String]) -> bool {
    entries.iter().any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        let name = entry
            .rsplit_once(':')
            .filter(|(_, port)| decimal_port(port).is_some())
            .map_or(entry.as_str(), |(name, _)| name);
        is_loopback(name)
            || entry
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback())
            || entry
                .parse::<SocketAddr>()
                .is_ok_and(|address| address.ip().is_loopback())
    })
}

/// A header the edge takes once at most, sent more than once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeated {
    /// More than one `Host`.
    Host,
    /// More than one `Origin`.
    Origin,
}

/// Whether the request carries `Host` or `Origin` more than once.
///
/// rmcp judges the first value of each and reads no other. A listed origin followed by
/// another one was served, and a loopback `Host` followed by another name passed the
/// allowlist. RFC 9112 section 3.2 asks for `400` to a request with more than one `Host`,
/// and a browser sends one `Origin` at most (RFC 6454 section 7), so the edge answers
/// such a request itself.
pub(crate) fn repeated(headers: &HeaderMap) -> Option<Repeated> {
    if headers.get_all(HOST).iter().nth(1).is_some() {
        return Some(Repeated::Host);
    }
    if headers.get_all(ORIGIN).iter().nth(1).is_some() {
        return Some(Repeated::Origin);
    }
    None
}

/// The header's value when the request carries it exactly once. Two values are two claims,
/// and the edge does not choose between them.
fn only<'h>(headers: &'h HeaderMap, name: &HeaderName) -> Option<&'h HeaderValue> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    values.next().is_none().then_some(first)
}

/// A header value as text, when it is text.
fn text(value: &HeaderValue) -> Option<&str> {
    value.to_str().ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use super::*;

    /// A request sent to `host` (its `Host` header) carrying each of `origins`.
    fn request(host: &str, origins: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(HOST, HeaderValue::from_str(host).expect("host"));
        for origin in origins {
            headers.append(ORIGIN, HeaderValue::from_str(origin).expect("origin"));
        }
        headers
    }

    fn own(host: &str, origin: &str) -> bool {
        is_own_loopback_origin(&Uri::from_static("/mcp"), &request(host, &[origin]))
    }

    #[test]
    fn the_address_the_request_was_sent_to_is_its_own_origin() {
        for (host, origin) in [
            ("127.0.0.1:8080", "http://127.0.0.1:8080"),
            ("localhost:8080", "http://localhost:8080"),
            ("[::1]:8080", "http://[::1]:8080"),
            // Letter case is not part of a host name or a scheme.
            ("LocalHost:8080", "HTTP://localhost:8080"),
            // Port 80 is what `http` means, written or not.
            ("localhost", "http://localhost"),
            ("localhost:80", "http://localhost"),
            ("localhost", "http://localhost:80"),
            // The whole of 127.0.0.0/8 is the loopback interface.
            ("127.0.0.2:9000", "http://127.0.0.2:9000"),
        ] {
            assert!(
                own(host, origin),
                "`{origin}` sent to `{host}` was not served"
            );
        }
    }

    #[test]
    fn another_origin_is_left_to_the_allowlist() {
        for (host, origin) in [
            // Another site.
            ("127.0.0.1:8080", "https://evil.example"),
            ("127.0.0.1:8080", "http://evil.example:8080"),
            // Another port: another program on this machine.
            ("127.0.0.1:8080", "http://127.0.0.1:3000"),
            ("localhost:8080", "http://localhost"),
            // Another name for the loopback interface is another origin to a browser.
            ("127.0.0.1:8080", "http://localhost:8080"),
            ("localhost:8080", "http://[::1]:8080"),
            // TLS means something stands in front of this server.
            ("127.0.0.1:8080", "https://127.0.0.1:8080"),
            ("localhost", "https://localhost"),
            // Not a web origin at all.
            ("127.0.0.1:8080", "null"),
            ("127.0.0.1:8080", "file://"),
            ("127.0.0.1:8080", "ws://127.0.0.1:8080"),
            ("127.0.0.1:8080", "127.0.0.1:8080"),
        ] {
            assert!(!own(host, origin), "`{origin}` sent to `{host}` was served");
        }
    }

    #[test]
    fn a_name_served_to_the_network_is_never_its_own_origin() {
        // The rebinding request: the attacker's name in both headers. rmcp refuses its
        // Host; this rule must not be what lets its Origin through.
        for (host, origin) in [
            ("evil.example.com", "http://evil.example.com"),
            ("evil.example.com:8080", "http://evil.example.com:8080"),
            ("mcp.example.com", "http://mcp.example.com"),
            ("192.168.1.20:8080", "http://192.168.1.20:8080"),
            ("[2001:db8::1]:8080", "http://[2001:db8::1]:8080"),
            // Names that only look like loopback.
            ("localhost.evil.example", "http://localhost.evil.example"),
            ("127.0.0.1.evil.example", "http://127.0.0.1.evil.example"),
            ("evil.localhost:8080", "http://evil.localhost:8080"),
            ("localhost.:8080", "http://localhost.:8080"),
        ] {
            assert!(!own(host, origin), "`{origin}` sent to `{host}` was served");
        }
    }

    #[test]
    fn a_value_that_is_more_than_an_origin_is_not_one() {
        for origin in [
            "http://127.0.0.1:8080/",
            "http://127.0.0.1:8080/mcp",
            "http://127.0.0.1:8080?x=1",
            "http://127.0.0.1:8080#x",
            "http://user@127.0.0.1:8080",
            "http://user:secret@127.0.0.1:8080",
            "http://127.0.0.1:8080@evil.example",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:port",
            "http://127.0.0.1:",
            "http://",
            "http:/127.0.0.1:8080",
            "",
        ] {
            assert!(!own("127.0.0.1:8080", origin), "`{origin}` was served");
        }
        // The same strictness for the address the request was sent to.
        for host in ["user@127.0.0.1:8080", "127.0.0.1:99999", "127.0.0.1:port"] {
            assert!(
                !own(host, "http://127.0.0.1:8080"),
                "Host `{host}` was read"
            );
        }
    }

    /// The library's own readers stop at the `]` of a bracketed host and take a sign or
    /// leading zeros in a port, so each of these once read as the address beside it.
    #[test]
    fn a_host_or_a_port_written_loosely_is_not_compared() {
        for (host, origin) in [
            ("[::1]:8080", "http://[::1].attacker.example:8080"),
            ("[::1].attacker.example:8080", "http://[::1]:8080"),
            ("[::1],:8080", "http://[::1],:8080"),
            ("127.0.0.1:8080", "http://127.0.0.1:+8080"),
            ("127.0.0.1:+8080", "http://127.0.0.1:8080"),
            ("localhost:08080", "http://localhost:08080"),
            ("localhost:8080", "http://localhost:08080"),
            ("localhost:0", "http://localhost:0"),
            // Brackets belong to an IPv6 address.
            ("[127.0.0.1]:8080", "http://[127.0.0.1]:8080"),
            ("[localhost]:8080", "http://[localhost]:8080"),
        ] {
            assert!(!own(host, origin), "`{origin}` sent to `{host}` was served");
        }
    }

    /// The request a reverse proxy hands over when it rewrites `Host` to its upstream
    /// address: a loopback `Host` for a request a browser sent to a public name.
    #[test]
    fn a_request_that_shows_a_proxy_or_another_site_is_left_to_the_allowlist() {
        let uri = Uri::from_static("/mcp");
        let plain = || request("127.0.0.1:8080", &["http://127.0.0.1:8080"]);
        assert!(is_own_loopback_origin(&uri, &plain()));

        for (name, value) in [
            (
                "forwarded",
                "for=203.0.113.9;host=mcp.example.org;proto=https",
            ),
            ("x-forwarded-for", "203.0.113.9"),
            ("x-forwarded-host", "mcp.example.org"),
            ("x-forwarded-proto", "https"),
            ("via", "1.1 proxy"),
            // The browser says where the page is. Only `same-origin` is this server.
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-site", "same-site"),
            ("sec-fetch-site", "none"),
            ("sec-fetch-site", "Same-Origin"),
            ("sec-fetch-site", ""),
        ] {
            let mut headers = plain();
            headers.insert(
                HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
            assert!(
                !is_own_loopback_origin(&uri, &headers),
                "served with `{name}: {value}`"
            );
        }

        let mut same_origin = plain();
        same_origin.insert(SEC_FETCH_SITE, HeaderValue::from_static("same-origin"));
        assert!(is_own_loopback_origin(&uri, &same_origin));
        // Two values are two claims.
        same_origin.append(SEC_FETCH_SITE, HeaderValue::from_static("same-origin"));
        assert!(!is_own_loopback_origin(&uri, &same_origin));

        // A request made over TLS has no `http` origin of its own.
        let over_tls = Uri::from_static("https://127.0.0.1:8080/mcp");
        assert!(!is_own_loopback_origin(&over_tls, &plain()));
    }

    /// A request names its target once in `Host` and, in absolute form or over HTTP/2,
    /// once more in the target itself. rmcp reads `Host` alone.
    #[test]
    fn a_target_and_a_host_that_disagree_are_not_chosen_between() {
        let headers = request("127.0.0.1:8080", &["http://127.0.0.1:8080"]);
        for elsewhere in [
            "http://evil.example/mcp",
            "http://evil.example:8080/mcp",
            "http://127.0.0.1:9000/mcp",
            "http://localhost:8080/mcp",
        ] {
            let uri: Uri = elsewhere.parse().expect("a target");
            assert!(
                !is_own_loopback_origin(&uri, &headers),
                "served with the target `{elsewhere}`"
            );
        }
        let here = Uri::from_static("http://127.0.0.1:8080/mcp");
        assert!(is_own_loopback_origin(&here, &headers));
    }

    #[test]
    fn a_host_or_an_origin_sent_twice_is_reported() {
        let mut once = HeaderMap::new();
        once.append(HOST, HeaderValue::from_static("localhost:8080"));
        once.append(ORIGIN, HeaderValue::from_static("http://localhost:8080"));
        assert_eq!(repeated(&once), None);
        assert_eq!(repeated(&HeaderMap::new()), None);

        let mut two_origins = once.clone();
        two_origins.append(ORIGIN, HeaderValue::from_static("https://evil.example"));
        assert_eq!(repeated(&two_origins), Some(Repeated::Origin));

        // `Host` is reported first: a request with two of them is malformed whatever else
        // it carries.
        let mut two_of_each = two_origins;
        two_of_each.append(HOST, HeaderValue::from_static("evil.example"));
        assert_eq!(repeated(&two_of_each), Some(Repeated::Host));
    }

    #[test]
    fn the_rule_is_on_only_when_the_host_allowlist_names_loopback() {
        let list = |entries: &[&str]| entries.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>();
        for entries in [
            &["localhost", "127.0.0.1", "::1"][..],
            &["mcp.example.com", "localhost"],
            &["LOCALHOST:8080"],
            &["127.0.0.1:8080"],
            &["127.0.0.2"],
            &["::1"],
            &["[::1]"],
            &["[::1]:8080"],
            &[" localhost "],
        ] {
            assert!(allowlist_names_loopback(&list(entries)), "{entries:?}");
        }
        for entries in [
            &[][..],
            &["mcp.example.com"],
            &["mcp.example.com:443", "192.168.1.20"],
            &["localhost.evil.example"],
            &["0.0.0.0"],
            &["*"],
            // Written in a way this function does not read: the rule stays off.
            &["[127.0.0.1]"],
            &["[localhost]"],
            &["localhost:"],
            &["localhost:080"],
            &["localhost:99999"],
            &["a@localhost"],
        ] {
            assert!(!allowlist_names_loopback(&list(entries)), "{entries:?}");
        }
    }

    #[test]
    fn two_origins_or_two_hosts_are_not_chosen_between() {
        let uri = Uri::from_static("/mcp");
        let twice = request(
            "127.0.0.1:8080",
            &["http://127.0.0.1:8080", "https://evil.example"],
        );
        assert!(!is_own_loopback_origin(&uri, &twice));
        let same_twice = request(
            "127.0.0.1:8080",
            &["http://127.0.0.1:8080", "http://127.0.0.1:8080"],
        );
        assert!(!is_own_loopback_origin(&uri, &same_twice));

        let mut two_hosts = request("127.0.0.1:8080", &["http://127.0.0.1:8080"]);
        two_hosts.append(HOST, HeaderValue::from_static("evil.example.com"));
        assert!(!is_own_loopback_origin(&uri, &two_hosts));
    }

    #[test]
    fn a_request_without_an_origin_is_not_a_page() {
        let headers = request("127.0.0.1:8080", &[]);
        assert!(!is_own_loopback_origin(&Uri::from_static("/mcp"), &headers));
    }

    #[test]
    fn an_http2_request_is_judged_by_its_authority() {
        // HTTP/2 carries the address in `:authority`, which arrives in the URI.
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static("http://localhost:8080"));
        let sent_here = Uri::from_static("http://localhost:8080/mcp");
        assert!(is_own_loopback_origin(&sent_here, &headers));
        let sent_elsewhere = Uri::from_static("http://evil.example.com:8080/mcp");
        assert!(!is_own_loopback_origin(&sent_elsewhere, &headers));
        // No address at all: nothing to compare with.
        assert!(!is_own_loopback_origin(&Uri::from_static("/mcp"), &headers));
    }

    #[test]
    fn a_header_that_is_not_text_is_not_read() {
        let mut headers = request("127.0.0.1:8080", &[]);
        headers.insert(
            ORIGIN,
            HeaderValue::from_bytes(b"http://127.0.0.1:8080\xff").expect("opaque bytes"),
        );
        assert!(!is_own_loopback_origin(&Uri::from_static("/mcp"), &headers));
    }
}

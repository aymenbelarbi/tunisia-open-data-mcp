//! What the edge decides about `Origin` and `Host` itself.
//!
//! [`refusal`] answers a disallowed `Origin` with `403` before the token is read (#527). It
//! decides what rmcp decides for the same header, so the edge refuses nothing the library
//! would have served; rmcp's functions are private, so they are mirrored here and pinned
//! against the library by a table test.
//!
//! # The server's own origin
//!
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
use http::{HeaderMap, HeaderValue, StatusCode, Uri};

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
/// [`came_through_something_else`]). A `false` leaves the request to the allowlist
/// ([`refusal`], and rmcp behind it).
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

/// Whether a request's `Host` is refused, for a path rmcp does not answer: its status and
/// a reason. What rmcp 3.16.0's `parse_host_header` and `host_is_allowed` decide, with a
/// repeated header refused as on `/mcp` ([`repeated`]).
pub(crate) fn host_refusal(
    uri: &Uri,
    headers: &HeaderMap,
    allowed_hosts: &[String],
) -> Option<(StatusCode, &'static str)> {
    if repeated(headers) == Some(Repeated::Host) {
        return Some((StatusCode::BAD_REQUEST, "more than one Host header"));
    }
    let authority = match headers.get(HOST) {
        Some(host) => text(host).and_then(|host| Authority::try_from(host).ok()),
        None => uri.authority().cloned(),
    };
    let Some(authority) = authority else {
        return Some((StatusCode::BAD_REQUEST, "missing or invalid Host header"));
    };
    if allowed_hosts.is_empty() {
        return None;
    }
    let normal = |host: &str| {
        host.trim_matches('[')
            .trim_matches(']')
            .to_ascii_lowercase()
    };
    let host = normal(authority.host());
    let allowed = allowed_hosts
        .iter()
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
        .any(|entry| {
            let (name, port) = Authority::try_from(entry).map_or_else(
                |_| (normal(entry), None),
                |entry| (normal(entry.host()), entry.port_u16()),
            );
            name == host && port.is_none_or(|port| authority.port_u16() == Some(port))
        });
    (!allowed).then_some((StatusCode::FORBIDDEN, "Host header is not allowed"))
}

/// Why the edge refuses a request for its `Origin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OriginRefusal {
    /// More than one `Origin`.
    Repeated,
    /// A value that is not text or does not read as an origin.
    Malformed,
    /// An origin that is not on the allowlist.
    NotAllowed,
}

impl OriginRefusal {
    /// The `reason` field of the log line. Never the header's value.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Repeated => "origin_repeated",
            Self::Malformed => "origin_malformed",
            Self::NotAllowed => "origin_not_allowed",
        }
    }
}

/// Whether the request's `Origin` header is refused, and why.
///
/// `own_origin` is [`is_own_loopback_origin`]'s answer, when that rule is on: such a
/// request is served without its origin being listed (ADR-0019). A repeated header is
/// refused whatever it says.
pub(crate) fn refusal(
    headers: &HeaderMap,
    allowed_origins: &[String],
    own_origin: bool,
) -> Option<OriginRefusal> {
    if headers.get_all(ORIGIN).iter().nth(1).is_some() {
        return Some(OriginRefusal::Repeated);
    }
    if own_origin {
        return None;
    }
    refused_by_allowlist(headers, allowed_origins)
}

/// What rmcp 3.16.0 decides about the `Origin` header with `enforce_origin_validation()`
/// on: `validate_origin_header`. No header is allowed; a value that is not text or does
/// not parse is refused; any other is allowed only when an entry matches, so an empty
/// list refuses every `Origin`.
fn refused_by_allowlist(headers: &HeaderMap, allowed_origins: &[String]) -> Option<OriginRefusal> {
    let value = headers.get(ORIGIN)?;
    let Some(origin) = text(value).and_then(parse_origin) else {
        return Some(OriginRefusal::Malformed);
    };
    let listed = allowed_origins
        .iter()
        .filter_map(|entry| parse_entry(entry))
        .any(|entry| entry.matches(&origin));
    (!listed).then_some(OriginRefusal::NotAllowed)
}

/// An `Origin` value or an allowlist entry, normalised.
#[derive(Debug, PartialEq, Eq)]
enum Origin {
    /// The word `null`.
    Null,
    /// A scheme and an authority. The port is `None` when none is written.
    Tuple {
        scheme: String,
        host: String,
        port: Option<u16>,
    },
}

/// rmcp's `parse_origin_value` with `normalize_host`: surrounding space is dropped, `null`
/// is read without regard to case, anything else must be a URI with a scheme and an
/// authority. Scheme and host are lower case and the host has no brackets. A path or
/// credentials are ignored, as the library ignores them.
fn parse_origin(value: &str) -> Option<Origin> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if value.eq_ignore_ascii_case("null") {
        return Some(Origin::Null);
    }
    let uri = Uri::try_from(value).ok()?;
    let scheme = uri.scheme_str()?.to_ascii_lowercase();
    let authority = uri.authority()?;
    Some(Origin::Tuple {
        scheme,
        host: authority
            .host()
            .trim_matches('[')
            .trim_matches(']')
            .to_ascii_lowercase(),
        port: authority.port_u16(),
    })
}

/// One entry of the allowlist.
#[derive(Debug)]
struct Entry {
    origin: Origin,
    /// The entry ended in `:*`.
    any_port: bool,
}

/// rmcp's `parse_allowed_origin`: `:*` after an origin with no port means any port. An
/// entry that does not parse is left out of the list.
fn parse_entry(entry: &str) -> Option<Entry> {
    let entry = entry.trim();
    if let Some(base) = entry.strip_suffix(":*") {
        let origin = parse_origin(base)?;
        return matches!(origin, Origin::Tuple { port: None, .. }).then_some(Entry {
            origin,
            any_port: true,
        });
    }
    Some(Entry {
        origin: parse_origin(entry)?,
        any_port: false,
    })
}

impl Entry {
    /// rmcp's `origin_is_allowed` and `AllowedPort::matches`: same scheme and host; an
    /// entry with `:*` or with no port matches any port, and one with a port matches that
    /// port, or the scheme's default when the origin writes none.
    fn matches(&self, origin: &Origin) -> bool {
        match (&self.origin, origin) {
            (Origin::Null, Origin::Null) => true,
            (
                Origin::Tuple { scheme, host, port },
                Origin::Tuple {
                    scheme: their_scheme,
                    host: their_host,
                    port: their_port,
                },
            ) => {
                scheme == their_scheme
                    && host == their_host
                    && (self.any_port
                        || port.is_none_or(|port| {
                            their_port.or_else(|| default_port(their_scheme)) == Some(port)
                        }))
            }
            _ => false,
        }
    }
}

/// rmcp's `default_port`: the port a scheme implies when an origin writes none.
fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" => Some(DEFAULT_PORT),
        "https" => Some(443),
        _ => None,
    }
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

    #[test]
    fn a_host_is_judged_by_the_allowlist_for_the_paths_the_edge_answers() {
        let judged = |host: &str, allowed: &[&str]| {
            let allowed: Vec<String> = allowed.iter().map(|a| (*a).to_owned()).collect();
            host_refusal(&Uri::from_static("/x"), &request(host, &[]), &allowed)
                .map(|(status, _)| status.as_u16())
        };
        let loopback = ["localhost", "127.0.0.1", "::1"];
        for (host, allowed, expected) in [
            ("127.0.0.1:8080", &loopback[..], None),
            ("LOCALHOST", &loopback[..], None),
            ("[::1]:8080", &loopback[..], None),
            ("mcp.example.org", &["mcp.example.org"][..], None),
            ("mcp.example.org:8443", &["mcp.example.org:8443"][..], None),
            ("anything.example", &[][..], None),
            ("mcp.example.org", &["mcp.example.org:8443"][..], Some(403)),
            ("attacker.example", &loopback[..], Some(403)),
            ("a b", &loopback[..], Some(400)),
        ] {
            assert_eq!(
                judged(host, allowed),
                expected,
                "{host} against {allowed:?}"
            );
        }
        let mut twice = request("localhost", &[]);
        twice.append(HOST, HeaderValue::from_static("localhost"));
        let refused = host_refusal(&Uri::from_static("/x"), &twice, &[]);
        assert_eq!(refused.map(|(status, _)| status.as_u16()), Some(400));
        let none = host_refusal(&Uri::from_static("/x"), &HeaderMap::new(), &[]);
        assert_eq!(none.map(|(status, _)| status.as_u16()), Some(400));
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

    /// What the library itself answers with the edge's settings: `true` for its `403`.
    /// A `GET` is used because nothing but the header checks runs before its `405`.
    async fn sdk_refuses(allowed: &[String], origin: Option<&[u8]>) -> bool {
        use std::sync::Arc;

        use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
        use rmcp::transport::streamable_http_server::{
            StreamableHttpServerConfig, StreamableHttpService,
        };

        #[derive(Clone)]
        struct Bare;
        impl rmcp::ServerHandler for Bare {}

        let mut config = StreamableHttpServerConfig::default();
        config.legacy_session_mode = false;
        config.allowed_origins = allowed.to_vec();
        let config = config.enforce_origin_validation();
        let service = StreamableHttpService::new(
            || Ok(Bare),
            Arc::new(LocalSessionManager::default()),
            config,
        );
        let mut request = http::Request::get("/mcp").header(HOST, "localhost");
        if let Some(origin) = origin {
            request = request.header(
                ORIGIN,
                HeaderValue::from_bytes(origin).expect("header bytes"),
            );
        }
        let response = service
            .handle(
                request
                    .body(http_body_util::Full::new(bytes::Bytes::new()))
                    .expect("request"),
            )
            .await;
        match response.status().as_u16() {
            403 => true,
            405 => false,
            other => panic!("the library answered {other}"),
        }
    }

    /// An allowlist, a header value, and whether the pair is refused.
    type Row = (&'static [&'static str], Option<&'static [u8]>, bool);

    /// The pin against the library: for every row, rmcp answers `403` exactly when
    /// [`refused_by_allowlist`] refuses. A row that disagrees after an upgrade is a change
    /// in the library, and the function is what changes.
    #[tokio::test]
    async fn the_allowlist_is_read_as_the_library_reads_it() {
        const APP: &str = "https://app.example.com";
        const APP_443: &str = "https://app.example.com:443";
        const APP_8443: &str = "https://app.example.com:8443";
        const APP_ANY: &str = "https://app.example.com:*";
        let rows: &[Row] = &[
            (&[APP], None, false),
            (&[APP], Some(b"https://app.example.com"), false),
            (&[APP], Some(b"http://app.example.com"), true),
            (&[APP], Some(b"https://other.example.com"), true),
            (&[APP], Some(b"https://app.example.com:8443"), false),
            (&[APP_8443], Some(b"https://app.example.com:9443"), true),
            (&[APP_8443], Some(b"https://app.example.com"), true),
            (&[APP_443], Some(b"https://app.example.com"), false),
            (&[APP_443], Some(b"https://app.example.com:443"), false),
            (&[APP], Some(b"https://app.example.com:443"), false),
            (&["http://a.example:80"], Some(b"http://a.example"), false),
            (&["ftp://a.example:21"], Some(b"ftp://a.example"), true),
            (&[APP_ANY], Some(b"https://app.example.com:1"), false),
            (&[APP_ANY], Some(b"https://app.example.com"), false),
            (
                &["https://app.example.com:443:*"],
                Some(b"https://app.example.com"),
                true,
            ),
            (&[APP], Some(b"HTTPS://APP.Example.COM"), false),
            (
                &["HTTPS://APP.EXAMPLE.COM"],
                Some(b"https://app.example.com"),
                false,
            ),
            (&["http://[::1]:8080"], Some(b"http://[::1]:8080"), false),
            (&["http://[::1]:8080"], Some(b"http://[::2]:8080"), true),
            (&["null"], Some(b"null"), false),
            (&["null"], Some(b"NULL"), false),
            (&[APP], Some(b"null"), true),
            (&["null"], Some(b"https://app.example.com"), true),
            (&["null:*"], Some(b"null"), true),
            (&[APP], Some(b""), true),
            (&[APP], Some(b"https://app.example.com/"), false),
            (&[APP], Some(b"https://app.example.com/path?q=1"), false),
            (&[APP], Some(b"https://user:secret@app.example.com"), false),
            (&[APP], Some(b"  https://app.example.com  "), false),
            (
                &[" https://app.example.com "],
                Some(b"https://app.example.com"),
                false,
            ),
            (&[APP], Some(b"https://app.example.com:99999"), false),
            // A port that is not a number is read as no port.
            (&[APP], Some(b"https://app.example.com:port"), false),
            (&[APP], Some(b"not an origin"), true),
            (&[APP], Some(b"app.example.com"), true),
            (&[APP], Some(b"file://"), true),
            (&[APP], Some(b"https://app.example.com\xff"), true),
            (
                &[APP],
                Some(b"https://app.example.com https://b.example"),
                true,
            ),
            (&[], Some(b"https://app.example.com"), true),
            (&[], Some(b"null"), true),
            (&[], None, false),
            (&["garbage", APP], Some(b"https://app.example.com"), false),
        ];
        assert!(rows.len() >= 25);
        for (entries, origin, refused) in rows {
            let allowed: Vec<String> = entries.iter().map(|e| (*e).to_owned()).collect();
            let mut headers = HeaderMap::new();
            if let Some(origin) = origin {
                headers.insert(
                    ORIGIN,
                    HeaderValue::from_bytes(origin).expect("header bytes"),
                );
            }
            let ours = refused_by_allowlist(&headers, &allowed).is_some();
            let theirs = sdk_refuses(&allowed, *origin).await;
            let row = format!("{entries:?} and {:?}", origin.map(String::from_utf8_lossy));
            assert_eq!(
                ours, theirs,
                "{row}: the edge says refused = {ours}, the library {theirs}"
            );
            // The expectation written beside the row, so a change in the library shows.
            assert_eq!(theirs, *refused, "{row}");
        }
    }

    #[test]
    fn a_refusal_says_why_and_a_repeated_origin_is_refused_even_from_here() {
        let listed = ["https://app.example.com".to_owned()];
        let with = |origins: &[&str]| request("localhost:8080", origins);
        let why = |origins: &[&str], own| refusal(&with(origins), &listed, own);
        assert_eq!(why(&[], false), None);
        assert_eq!(why(&["https://app.example.com"], false), None);
        assert_eq!(why(&["https://evil.example"], true), None);
        assert_eq!(
            why(&["https://evil.example"], false),
            Some(OriginRefusal::NotAllowed)
        );
        assert_eq!(
            why(&["nonsense here"], false),
            Some(OriginRefusal::Malformed)
        );
        assert_eq!(
            why(
                &["https://app.example.com", "https://app.example.com"],
                true
            ),
            Some(OriginRefusal::Repeated)
        );
    }
}

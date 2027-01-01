# ADR-0019: On loopback, a server serves a request from its own address

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-22 |
| Decided | 2026-12-22. The protocol's official conformance suite, run that day, reported that every program refuses a request from its own `localhost` address. The AI agent working on this repository, as Technical Lead, decided the rule below on the owner's standing instruction to decide such questions |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#512](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/512) |

![A request that names an origin is served when the operator listed that origin. Otherwise it is served only when the server was called by a loopback name, the origin is http with the same host and port, and nothing shows that it came through a proxy or from another site. Every other origin is refused.](../../assets/diagrams/adr-0019-own-origin.svg)

## Context and problem

In remote mode a program refuses a request whose `Origin` header is not listed in
`TN_MCP_ALLOWED_ORIGINS`, and with nothing listed it refuses every one. That rule closed a real
gap on 2026-12-08: until then an unset list accepted every origin.

The official conformance suite (`@modelcontextprotocol/conformance` 0.2.0) sends a server on
`localhost` two requests. The first names another host in `Host` and `Origin`, and must be
refused. The second names the server's own address in both, and must be served. On 2026-12-22
every program passed the first check and failed the second with `403`
([the recorded run](../../07-reference/OFFICIAL-CONFORMANCE-RUN.md)).

The second request is not a request from another site. Its `Origin` is the address it was sent
to. Refusing it protects nothing, and it makes a correct client fail.

## Decision drivers

- The rule of 2026-12-08 stays: a page on another site is refused unless its origin is listed.
- A browser sets `Host` and `Origin` itself, and a page cannot change either. Whatever is
  decided must hold for a hostile page, which cannot lie in these headers, and must give
  nothing to a hostile program, which can.
- The programs serve no page. Every answer is JSON or an event stream, so no page is ever
  loaded from a program's own address.
- No setting. A rule that is safe needs no switch, and a switch would be one more way to
  configure a server wrongly.

## Options considered

| Option | What it means | Taken |
|---|---|---|
| A. Serve a request whose origin is the loopback address it was sent to | The edge recognises one case before the transport library checks the list: the request was sent to a loopback name, and its `Origin` is `http` with that same host and port | **yes** |
| B. Serve any request whose origin matches its `Host` | Simpler to state, and wrong on two counts. The request a DNS-rebinding attack sends matches too: it carries the attacker's name in both headers. And for a name served to the network through a TLS proxy, a page injected over plain HTTP at the same name would match, because `Host` carries no scheme | no |
| C. List the loopback origins at start | Add `http://localhost:<port>`, `http://127.0.0.1:<port>` and `http://[::1]:<port>` to the list with the port the program listens on. It needs no code on the request path. It fails when the port the client uses is not the port the program listens on: a container's published port, an SSH tunnel, a local proxy. It also serves a page from one loopback name asking under another, which is a cross-origin request to a browser | no |
| D. Leave the rule as it is and record the failed check | The check stays failed against every program, and a client that sends its target as `Origin` keeps failing against a server on `localhost` | no |

## Decision

Option A.

1. **The rule.** A request is served without its origin being listed when all of these hold:
   - it carries exactly one `Origin`, and exactly one `Host` or, with no `Host`, the
     authority of its request target, as over HTTP/2. A request that carries a `Host` and a
     target of its own must name one address with them;
   - the address in its `Host` is a loopback name: `localhost`, an address in `127.0.0.0/8`,
     or `[::1]`;
   - the `Origin` is `http`, with the same host and the same port, and nothing more: no path,
     no query, no credentials. A port that is not written is 80, in `Host` and in `Origin`;
   - nothing in the request says it came through something else (item 6).

   Hosts and ports are read strictly: a host is `localhost`, an IPv4 address, or an IPv6
   address in brackets, and a port is decimal digits with no sign and no leading zero. A value
   written any other way is not compared.
2. **How.** The edge removes the `Origin` header from that one request before the transport
   library reads it. Nothing else changes. The library still checks `Host` against
   `TN_MCP_ALLOWED_HOSTS`, the token is still required, and the rate limit still applies.
3. **Loopback only.** Nothing on the network can answer for a loopback name, so no one can
   plant a page at such an origin by intercepting traffic. A `Host` that names anything else
   keeps the rule it had: its origin is listed or refused, whether or not the two match.
4. **`http` only.** The edge speaks plain HTTP. A page loaded over TLS came through something
   in front of the program, and that deployment lists its origin.
5. **Off unless the Host allowlist names loopback.** A server told to answer for public names
   alone refuses every loopback `Host`, so it has no loopback address of its own to serve, and
   its start-up line does not claim one. The library checks no `Host` against an empty list,
   and the rule is off then as well. `TN_MCP_ALLOWED_HOSTS` cannot be emptied from the
   environment; a program that builds its configuration in code with an empty list gets the
   old rule, every origin refused. An entry counts when it is a name or an address, with or
   without a port. An entry written any other way, such as `[127.0.0.1]` or `localhost:080`,
   leaves the rule off.
6. **The edge judges the `Host` it receives.** A reverse proxy that rewrites `Host` to its
   upstream address hands the program a loopback `Host` for a request a browser sent to a
   public name. A page on the visitor's own loopback address, at the same port, would then
   match. Three signs of that turn the rule off for the request:
   - a forwarding header: `Forwarded`, `X-Forwarded-For`, `X-Forwarded-Host`,
     `X-Forwarded-Proto` or `Via`;
   - a `Sec-Fetch-Site` header that is not `same-origin`. A browser sets it and a page cannot;
     a client that is not a browser sends none;
   - a request scheme that is not `http`.

   A proxy that rewrites `Host` and adds no forwarding header, in front of a browser that
   sends no `Sec-Fetch-Site`, is not seen. Two things still stand in that case: the token, and
   the preflight a browser sends first, which the edge does not answer. The deployment guide
   has the proxy pass `Host` through and the allowlist hold the public name alone, which turns
   the rule off (item 5).
7. **Everything else is refused as before:** another site, another port, another loopback
   name, `https`, `null`, a value that does not parse.
8. **A header sent twice is refused at the edge.** The library judges the first `Host` and
   the first `Origin` and reads no other. A listed origin followed by a second `Origin` was
   therefore served, and a loopback `Host` followed by another name passed the allowlist, in
   every version with remote mode. A request with more than one `Origin` now gets `403` and
   one with more than one `Host` gets `400` (RFC 9112, section 3.2), before the library sees
   it. A browser sends one of each, so no page is affected.

   Note of 2026-12-22 ([#527](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/527)):
   the `403` for a repeated `Origin`, and for any other `Origin` this rule does not serve, now
   comes from the edge before the token is checked. The `400` for a repeated `Host` still comes
   after it. What is served and what is refused is unchanged. To answer first, the edge now
   judges each `Origin` against the allowlist itself, as the library does, and the library
   checks it again behind the edge. So the statement under Consequences that the allowlists
   stay in the library no longer holds for the origin list.

## Consequences and trade-offs

- The conformance check passes, and a client that sends its target as `Origin` is served on
  `localhost`.
- The rule works through a published container port or an SSH tunnel, because it compares the
  request's own two headers and not the port the program listens on. It is off behind anything
  that adds a forwarding header, where the origin is listed as before.
- A page left open from another program that used the same loopback port earlier has this
  origin, and is no longer refused by the origin check. It is refused by the token check, as
  any caller without a token is.
- A program on the same machine gains nothing: it could always send no `Origin` at all.
- The edge now holds a few lines that read `Host` and `Origin` itself. They decide only whether
  to remove a header; the allowlists stay in the library.
- An independent review on 2026-12-22, before release, found the proxy case of item 6, loose
  readings of a host and of a port, a request that names two addresses, and a start-up line
  that claimed the rule on a server that refuses every loopback `Host`. Items 1, 5 and 6 are
  as corrected after it, and each correction has a test.
- A second review the same day found the rule itself sound and reported the repeated headers
  of item 8, which are older than this decision. Item 8 is the correction, with a test. It
  also asked for the wording of items 1 and 5 to say what the code does, and they now do.

## Review this decision when

Reconsider if:

- a program starts serving a page from its own address, which would give a page this origin;
- the transport library adds a same-origin rule of its own, in which case this one goes;
- the edge gains TLS, which changes what the scheme of a same-origin request is.

## Related work

- [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md): the token and the rate limit every request still meets.
- [`TRANSPORTS.md`](../../01-program/TRANSPORTS.md) and [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md#browser-origins): the rule as an operator reads it.
- [`OFFICIAL-CONFORMANCE-RUN.md`](../../07-reference/OFFICIAL-CONFORMANCE-RUN.md): the run that found it, and the run after the fix.
- `crates/tn-mcp-remote/src/origin.rs` and the tests named there and in
  `crates/tn-mcp-remote/tests/edge.rs`.

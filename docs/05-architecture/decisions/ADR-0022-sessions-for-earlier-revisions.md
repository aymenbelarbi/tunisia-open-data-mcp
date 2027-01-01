# ADR-0022: Sessions over HTTP for clients of earlier revisions

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-22 |
| Decided | 2026-12-22. The comparison of the servers with the specification's text, made that day, left five statements open for want of a session. The AI agent working on this repository, as Technical Lead, decided them on the owner's standing instruction to decide such questions |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#542](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/542) |

![An initialize request opens a session when fewer than 256 are open, and is refused with 503 otherwise. Each later request names the session. An unknown, ended or foreign session gets 404. A session ends when the client deletes it, after 300 seconds in which it served nothing, after three unanswered pings, or when the server stops. Revision 2026-07-28 never has a session.](../../assets/diagrams/adr-0022-session-life.svg)

## Context and problem

Revision `2026-07-28` has a stateless core, and the servers were built for it: over HTTP each
request stood alone, at every revision. The revisions before it assume a session, and most
deployed clients use one of them. [The comparison with the specification](../../07-reference/SPECIFICATION-COMPARISON.md)
listed five statements that a server without sessions cannot meet for those clients:

| Area | State when this was decided |
|---|---|
| B-94 | The receiver of a cancellation should stop the call, free what it holds and send no answer. A `notifications/cancelled` over HTTP is a request of its own, and without a session nothing says which client's call it names. |
| B-97 | The reason of a cancellation should be logged. An ignored notification logs nothing. |
| B-122 | The initialization phase must be the first interaction. A server that remembers nothing cannot tell a first request from a second. |
| T-30 | An event stream should start with an event that carries an id and empty data, so that a client can come back for the rest. There was nothing to come back to. |
| T-37 | A lost connection should not be read as a cancellation. Without a session the answer could not be delivered later, so the call was stopped. |

## Decision drivers

- A client of an earlier revision on a poor network loses its connection during a long read
  and has to start the call again, which costs the portal a second download.
- A session is state a client can create. It must not become a way to exhaust the server.
- A session id must not become a second credential.
- A deployment behind a load balancer has several instances, and a session lives in one.
- `2026-07-28` forbids what the earlier revisions ask for: there a closed connection cancels.

## Options considered

| Option | Taken |
|---|---|
| A. Sessions for the earlier revisions, on by default, with a setting that turns them off, a limit on their number and an idle time | **yes** |
| B. No sessions, as before. Simple, and right for `2026-07-28`. The five statements stay open for the clients most people have | no |
| C. Sessions kept in a store that several instances share. It removes the load-balancer constraint and needs a store, a format and an owner for it, for a server that otherwise keeps nothing | no |
| D. Accept a request of an earlier revision without a session when none is named. It would keep every present client working and leave B-122 unmet | no |

## Decision

1. **`initialize` over HTTP opens a session**, named in the `Mcp-Session-Id` header of its
   answer. The id is a version 4 UUID, 122 bits from the operating system's generator.
   `TN_MCP_LEGACY_SESSIONS=0` turns sessions off, and the server is then stateless at every
   revision.
2. **Every other request of an earlier revision names its session.** Without the header it is
   refused with `400`. With one that is unknown, ended or another caller's it is refused with
   `404`, the same answer for all three.
3. **A request of `2026-07-28` never has a session**, whatever the setting. A header that names
   one is ignored.
4. **At most `TN_MCP_SESSION_MAX` sessions are open** (256). An `initialize` past that gets
   `503` with `Retry-After`. The place is taken before the session is created and given back
   when it has ended.
5. **A session ends** with a `DELETE`, after `TN_MCP_SESSION_IDLE_SECS` (300) in which it
   served nothing, after `TN_MCP_PING_MISSES` (3) unanswered pings in a row, or when the server
   stops. It is serving while a call runs, even one whose client has gone, and while a client is
   connected to its stream. Unanswered pings end it whatever it serves: the specification says to
   treat them as a failed connection. A ping that is not answered in time is cancelled with
   `notifications/cancelled` on the stream that carried it. An answer in time starts the count
   again, a later one is ignored, and `0` never ends a session for them.
6. **A session belongs to the credential that opened it**, known by its label. To any other
   credential it does not exist, and the attempt is counted and logged.
7. **Within a session a `notifications/cancelled` stops the call**, frees its place among the
   calls in flight, sends no answer and logs the reason. **A lost connection does not**: the
   call runs to its end or to the ten-minute deadline, and its answer can be fetched with
   `Last-Event-ID` for a minute after that.
8. **Nothing in front of the protocol changes.** `Origin`, the credential, the rate limit, the
   `Host` check, the limit on calls in flight and the time limits apply to a request in a
   session as to any other.
9. **An event id is unique in its session.** The SDK starts the `initialize` stream and every
   standalone stream (the one a `GET` opens) with the id `0`. The edge gives the first the id
   `initialize`, and the others `get-1`, `get-2` and so on, counted in the session. A `GET` that
   names `initialize` gets an empty stream, because the answer to `initialize` has no sequel. One
   that names `get-<n>` gets what the session has kept for the standalone stream, from the start,
   as one that names `0` does. A `get-<n>` the session never gave gets an empty stream.
10. **The standalone stream carries nothing that belongs to a request.** When a cancellation
    crosses the end of its call, the SDK puts the late response or progress there. The edge drops
    both: the request was cancelled, and nothing is owed. A `GET` whose session ends while its
    stream is being opened gets the `404` of an ended session, and nothing the SDK had kept.
11. **A version header is compared with the body before anything else is said about it.** If the
    two name different revisions the answer is `400` with `-32020`, whichever of them is served.
    If they agree, or the body names none, a revision that is not served gets `400` with `-32022`.
12. **A refusal names the request it answers.** A `POST` that is refused after its credential was
    accepted gets an error with the request's `id`, and its body is read for that, within the limits
    of any body. A request refused for its `Host` or `Origin` is answered unread. An error without a
    known `id` has no such member: the protocol has no null id.

## Consequences and trade-offs

- A client of an earlier revision that never sent `initialize`, or that drops the header, is
  refused. The specification requires both of it. A hand-written script that posted one
  `tools/call` at `2025-11-25` has to do the handshake, use `2026-07-28`, or run against a
  server with sessions off.
- Answers in a session are event streams (`text/event-stream`), because only a stream can
  carry the first event and be taken up again. Without a session they stay plain JSON.
- A session lives in one process. Behind a load balancer a client's requests must reach the
  instance that holds its session, or sessions are turned off.
- A restart ends every session. A client that gets `404` starts a new one, as the specification
  tells it to.
- A caller whose connection is lost keeps a place among the calls in flight until its call
  ends. The limits on calls in flight bound that.
- A client connected to its stream is sent a `ping` every `TN_MCP_PING_INTERVAL_SECS` (60). One
  that goes unanswered is counted and logged. A client that hangs with its stream open loses its
  session, and the call it had running, after four and a half minutes. So does one that does not
  answer pings at all, though it may still send requests. Its operator raises
  `TN_MCP_PING_MISSES` or sets it to `0`.
- The edge changes bytes the SDK wrote: the id of the first event of some streams, and which
  events leave on one stream. It relies on the SDK writing one whole event at a time. The tests in
  `crates/tn-mcp-remote/tests/sessions.rs` fail when an SDK upgrade changes that.
- The places are shared by all callers. One valid credential can take them all, up to its rate
  limit; each comes back after the idle time.
- A credential without a label is known by its position in the list. When the list changes, a
  credential that moves loses its sessions and its client opens a new one. The credential that
  takes its position could use the old sessions until they end, if it knew their ids. Labels
  avoid both.

## Review this decision when

Reconsider if:

- clients of the earlier revisions become rare enough that sessions serve nobody;
- a deployment needs several instances and cannot route a client to one of them, which is the
  case for a shared store;
- one caller is seen taking the places others need, which is the case for a limit per
  credential;
- the memory of an idle session grows beyond the figure in
  [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md#sessions-for-clients-of-earlier-revisions).

## Related work

- [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) says the servers keep no
  session over HTTP and names sessions as a reason to look at pings again. For the earlier
  revisions this record replaces that sentence. In a session the servers do send pings, on the
  stream the client holds open
  ([#546](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/546)). Points 9 to 12 and
  the end of a session after unanswered pings came with
  [#547](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/547).
- [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md): the label a session is bound
  to.
- `crates/tn-mcp-remote/src/sessions.rs` and `crates/tn-mcp-remote/tests/sessions.rs`.

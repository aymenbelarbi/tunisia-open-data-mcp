# ADR-0020: Subscriptions, pings, the server's name in results, and the stdio call limit

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-22 |
| Decided | 2026-12-22. The comparison of the servers with the specification's text, made that day, left four statements where the specification allows more than one behaviour. The AI agent working on this repository, as Technical Lead, decided them on the owner's standing instruction to decide such questions |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#532](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/532) and [#530](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/530) |

![A subscription is acknowledged with an empty filter and closed at once. A ping from the client is answered at once. Connecting gives the server's name. A tool call over standard input runs when it is within 50 calls a second, and is refused with an error that can be retried when it is not.](../../assets/diagrams/adr-0020-four-choices.svg)

## Context and problem

[The comparison with the specification](../../07-reference/SPECIFICATION-COMPARISON.md) listed
four statements that a fix alone does not settle, because each leaves the server a choice:

| Area | State when this was decided |
|---|---|
| Subscriptions | Revision `2026-07-28` lists `subscriptions/listen` among the message patterns every implementation supports. The servers answered it "method not found". |
| Pings | Revision `2025-11-25` says implementations should send pings from time to time to learn whether the connection is alive. The servers answer a ping and send none. |
| The server's name in results | Revision `2026-07-28` says a server should put its name and version in the `_meta` of every result, unless it is configured not to. The servers send them in the answer to `server/discover`. |
| A rate limit on tool calls | Both revisions say a server must limit the rate of tool calls. Over HTTP each caller has a bucket ([ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md)). Over stdio there was a cap on calls in flight and a pace per portal, and no limit on calls a second. |

## Decision drivers

- A server's tools and resources are fixed when it is built. Nothing a client could subscribe
  to ever changes while a program runs.
- A program over stdio must stop when its input ends
  ([known limitations](../../04-ops-reference/KNOWN-LIMITATIONS.md)). A request that is never
  answered works against that.
- Over HTTP the servers keep no session. There is no connection to keep alive and no channel
  on which a server could send a request of its own. *Since
  [ADR-0022](ADR-0022-sessions-for-earlier-revisions.md) a client of an earlier revision has a
  session.*
- A limit must not get in the way of an assistant, and it must not need tuning to be safe.
- An assistant reads every answer into a limited context. The size of each answer is recorded
  and held from one version to the next ([performance](../../04-ops-reference/PERFORMANCE.md)).

## Options considered

### Subscriptions

| Option | Taken |
|---|---|
| A. Accept the request, acknowledge an empty filter, close at once. The acknowledgement says truthfully that no notification type is offered. The closing answer is the one the specification defines for a server that ends a subscription itself | **yes** |
| B. Accept and keep the stream open until the client cancels. Over HTTP every subscriber would hold a connection that can never carry anything. Over stdio the open request would be an answer still owed when input ends | no |
| C. Keep answering "method not found". Clear to a client, and what the specification prescribes for a method a server does not implement, but it leaves a listed message pattern unsupported | no |

### Pings

| Option | Taken |
|---|---|
| A. Answer pings, send none. Over stdio the operating system reports a closed pipe, and the program stops within the same moment (measured on 2026-12-22). A ping would add no information. A ping that is not answered in time would force a choice between ignoring it and dropping a client that is only slow, for example one that waits for its user | **yes** |
| B. Send a ping on a timer over stdio. It needs a setting for the period and a rule for a missed answer, and every rule that acts on a missed answer can end a healthy session | no |

### The server's name in results

| Option | Taken |
|---|---|
| A. Send it when a client connects, and on no tool or resource result. The name and version are in the answer to `server/discover`, in the answer to `initialize` for earlier revisions, and in the closing answer of a subscription, where the SDK adds them. The statement itself lets a server be configured not to send them | **yes** |
| B. Add it to every result. A fixed cost in every answer for a value the client already holds, and every recorded answer size changes | no |

### Calls a second over stdio

| Option | Taken |
|---|---|
| A. A token bucket on tool calls, on by default, with two settings. 50 calls a second with 100 at once, `TN_MCP_STDIO_CALL_RPS` and `TN_MCP_STDIO_CALL_BURST` | **yes** |
| B. No limit, as before. The cap on calls in flight and the pace per portal already protect the portals; only an answer from the cache is unpaced. The specification still asks for a limit | no |
| C. The HTTP limit's numbers (10 a second, 20 at once). Those size one caller among many behind a shared server. A local assistant that fans out over a cached catalogue would meet them in ordinary use | no |

## Decision

1. **`subscriptions/listen` is accepted and carries nothing.** A request of revision
   `2026-07-28` gets `notifications/subscriptions/acknowledged` with an empty filter, whatever
   it asked for, then the closing answer `resultType: "complete"`. No stream stays open. A
   session of an earlier revision gets "method not found", because the method does not exist
   there. *Amended on 2026-12-22 by [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md):* before the closing answer the server sends
   `notifications/cancelled` with the request's id and the reason.
2. **The servers send no ping.** They answer one at once on every transport. *Replaced on
   2026-12-22 by [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md):* the servers send pings to a session opened with `initialize`.
3. **The server's name is not repeated in every result.** A client gets it when it connects.
   *Replaced on 2026-12-22 by [ADR-0023](ADR-0023-stdio-edges-result-metadata-and-the-end-of-a-subscription.md):* every result of revision `2026-07-28` names the server.
4. **Tool calls over stdio have a rate limit.** A call past it is refused before the tool runs,
   with the retryable `budget_exceeded` error that the cap on calls in flight already uses, and
   a message that names both settings. Requests that are not tool calls are not charged. Over
   HTTP nothing changes: the per-caller bucket of ADR-0007 is the limit there.

## Consequences and trade-offs

- A client that subscribes learns in one exchange that nothing will come. A client written to
  re-open a subscription that closed cleanly would loop; the specification gives a clean close
  as the signal not to.
- A client that hangs without closing its end is not detected by a ping. What happens then is
  in the known limitations: the program runs until its input ends or it is stopped.
- The numbers 50 and 100 are a first setting, not a measurement of real use. They are far above
  an assistant's pace and far below what a loop on a cached answer reaches. A harness that
  measures throughput sets both to a large number, and says so.
- A client that looks for the server's name on a tool result finds none. It has the name from
  `server/discover` or from `initialize`.
- Four rows of the comparison change. B-01 (subscriptions) and F-26 (the rate limit) become
  met. B-132 (pings) and B-49 (the name in results) stay as they were, now by this decision.

## Review this decision when

Reconsider if:

- a server gains something that changes while it runs, such as a tool list that depends on a
  portal's state: then a subscription has something to carry and must stay open;
- a client is found that re-opens a subscription closed cleanly, in a loop;
- a deployment shows the stdio limit refusing ordinary use, in which case the defaults go up;
- the servers gain HTTP sessions, which would give pings a connection to check;
- a client is found that needs the server's name on a result to route or to attribute it.

## Related work

- [`SPECIFICATION-COMPARISON.md`](../../07-reference/SPECIFICATION-COMPARISON.md): rows B-01,
  B-49, B-132 and F-26.
- [ADR-0007](ADR-0007-remote-edge-identity-and-authorisation.md): the limit over HTTP.
- [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md): the two settings.
- `crates/tn-mcp-common/src/admission.rs` and the tests named there.

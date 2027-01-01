# ADR-0023: Stdio edges, result metadata and the end of a subscription

| Field | Value |
|---|---|
| Status | ACCEPTED |
| Date | 2026-12-22 |
| Decided | 2026-12-22. After version 1.3.0 the comparison with the specification's text still listed statements the servers met in part or not at all. Seven of them concern a session over stdio and the content of a result. The AI agent working on this repository, as Technical Lead, decided them on the owner's standing instruction to decide such questions |
| Decision owner | Technical Lead |
| Questions | None from the audit of 2026-12-12 |
| Decision issue | [#535](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/535), [#536](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/536), [#537](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/537), [#538](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/538), [#539](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/539), [#540](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/540), [#541](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/541) and [#547](https://github.com/aymenbelarbi/tunisia-open-data-mcp/issues/547) |

![A line longer than 16 MiB is discarded and answered with error -32600. A line that is not JSON is answered with -32700. JSON that is not a message is answered with -32600. A message goes to the server. In every case there is one answer and the session goes on. When the input ends, the program stops within ten seconds.](../../assets/diagrams/adr-0023-a-line-of-input.svg)

## Context and problem

[The comparison with the specification](../../07-reference/SPECIFICATION-COMPARISON.md) of
version 1.3.0 left 24 statements open. Nine need OAuth and five need HTTP sessions; those are
decided in [ADR-0021](ADR-0021-oauth-resource-server-mode.md) and
[ADR-0022](ADR-0022-sessions-for-earlier-revisions.md). This record decides the other ten
statements, which fall under seven questions:

- A line over stdio that is not a message. The SDK ignored a line that is not JSON, and
  answered a line that is JSON but not a message without its `id`.
- The time a program runs after its input ends. It could wait eleven minutes for a slow
  call, and without limit for a reader that reads nothing.
- Pings. [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md) decided to
  send none.
- A count outside its range. The schema published `minimum` and `maximum`, and the server
  accepted a value outside them and brought it into range with a note.
- The two keys the servers write in a result's `_meta`. Their prefix was `tn-gov-data/`,
  which is not a reverse DNS name.
- The server's name in results. ADR-0020 decided to send it once, when a client connects.
- The end of a subscription. The servers closed it with the final result and sent no
  `notifications/cancelled`.

## Decision drivers

- A statement of the specification that a server can meet without harm to a client is met.
  ADR-0020 weighed two of these questions as a choice; this record takes the
  specification's side of each.
- No call that worked may be refused, and no field a client reads may go missing, in a
  minor version ([compatibility policy](../../01-program/COMPATIBILITY.md)).
- A program over stdio must stop when its input ends, in a time its operator can state.
- A check on a session must never end a healthy session.
- Every answer is read into an assistant's limited context. A fixed cost per answer must be
  small and measured.

## Options considered

### A line that is not a message

| Option | Taken |
|---|---|
| A. Answer it in front of the SDK. A line that is not JSON gets `-32700` with no `id`. A line that is JSON and not a message gets `-32600` with its `id` when one can be read. A line longer than 16 MiB is discarded as it comes and gets `-32600` with a message that names the limit, and with its `id` when its first 8 KiB show one. The session goes on | **yes** |
| B. Leave it to the SDK. The client that sent a faulty request waits for an answer that never comes | no |

### After the input ends

| Option | Taken |
|---|---|
| A. A bound, ten seconds by default, set by `TN_MCP_STDIO_EOF_GRACE_SECS`. The program stops at once when it owes nothing, as soon as the last owed answer is written, and when the bound is reached whatever is unfinished | **yes** |
| B. No bound, as before. An answer is never lost, and a program whose reader has stalled never stops | no |
| C. Stop at once. A shell pipeline that closes its input after one request loses the answer | no |

### Pings

| Option | Taken |
|---|---|
| A. Over stdio, ping a session that opened with `initialize`, every 60 seconds, set by `TN_MCP_PING_INTERVAL_SECS`. A ping that goes unanswered is logged and counted. Three in a row end the session, as a failed connection does. `TN_MCP_PING_MISSES` sets the number, and `0` never ends it | **yes** |
| B. Send none, as ADR-0020 decided. It leaves a SHOULD of revision `2025-11-25` unmet | no |
| C. Log the missed pings and never end the session. The specification's ping page says that timeouts should be treated as connection failures, and a program whose client has stopped reading would run until someone stops it | no |

### A count outside its range

| Option | Taken |
|---|---|
| A. Keep the behaviour, change the schema. The bound a handler does not enforce leaves the schema, and the description states the range and what happens outside it | **yes** |
| B. Refuse the value. It is what the schema said, and it breaks calls that worked | no |

### The metadata keys

| Option | Taken |
|---|---|
| A. Write `io.github.aymenbelarbi/notes` and `io.github.aymenbelarbi/error` beside the old keys, with the same values. The old keys are deprecated since 1.4.0 and leave in the next major version | **yes** |
| B. Rename them at once. A client that reads the old key loses its notes in a minor version | no |
| C. Keep the old keys. The specification asks for a reverse DNS prefix | no |

### The server's name

| Option | Taken |
|---|---|
| A. Put it in the `_meta` of every result of revision `2026-07-28`. The cost is 317 to 356 bytes a result, measured | **yes** |
| B. Send it once, as ADR-0020 decided. It leaves a SHOULD of that revision unmet | no |

### The end of a subscription

| Option | Taken |
|---|---|
| A. Send `notifications/cancelled` with the request's id and a reason, then the final result. The cancellation page requires the first; the subscriptions page asks for the second | **yes** |
| B. The final result alone, as before. It leaves a MUST of the cancellation page unmet | no |

## Decision

1. **A faulty line over stdio is answered.** It gets `-32700` or `-32600` as above, exactly
   one answer for each line, and the session goes on. A line longer than 16 MiB is one of
   them: it never reaches the SDK, and only its first 8 KiB are read, for its `id`. The answer
   carries the `id` when they show exactly one at the top level of a JSON object, complete, and
   a string or a whole number. Nothing else of the line is kept. A faulty line before the
   handshake does not open a session.
2. **A program stops within a stated time after its input ends.** Ten seconds by default,
   `0` to `660` by setting. One line on standard error says how many answers were dropped.
3. **The servers send pings over stdio.** This replaces decision 2 of ADR-0020. A session of
   revision `2026-07-28` gets none, because that revision has no `ping`. Over HTTP a
   session has pings of its own (ADR-0022).
   **Pings that go unanswered end the session**: three in a row by default, `0` to `100` by
   setting, where `0` never does. An answer in time starts the count again, an error included.
   One that comes after the ping was given up is ignored, as the specification asks of whoever
   cancelled a request. A client's own requests do not start it again. The program then
   stops with status 0, as it does when its client has gone.
4. **A count publishes no bound it does not enforce.** Every bound left in a schema is
   refused when broken, and a test proves it for every tool of every program.
5. **The metadata keys have a reverse DNS prefix.** Both pairs are written until the next
   major version.
6. **Every result of revision `2026-07-28` names the server.** This replaces decision 3 of
   ADR-0020. Results of earlier revisions are unchanged.
7. **The end of a subscription is announced.** This amends decision 1 of ADR-0020: the
   stream still carries nothing and closes at once, and it now says so with
   `notifications/cancelled` before the final result. It is sent as well when the client has
   already ended its input: only a ping and the cancellation of a ping are held back then.

## Consequences and trade-offs

- A shell pipeline whose call takes longer than ten seconds after the input closes loses
  that answer unless the setting is raised. An MCP client reads its answers before it ends
  the input and is not affected.
- A client that takes every message with an `id` for an answer would misread a ping. The
  official SDK clients answer it. A harness that reads raw lines sets the interval to `0`.
- A client that used `initialize` and answers no ping loses its session about three and a half
  minutes after its handshake, though it may still send requests. So does a client stopped for
  that long in a debugger. Its operator raises `TN_MCP_PING_MISSES` or sets it to `0`.
- A client written against the published bounds of a count sees them gone and reads the
  range in the description. A call it made before still works.
- Results of revision `2026-07-28` grow by the server's name. The size baselines were
  measured again and the budgets raised by the measured bytes.
- The official Rust client reports the end of a subscription as cancelled, where it
  reported a clean close. The reason in the notification says why.
- The comparison changes for these rows: B-03, B-32, B-49, B-74, B-82, B-132 and T-16 become
  met. B-11 and B-42 stay met in part: an error has no id in three cases where the request is
  refused before its id is read, and the two old keys are written until the next major
  version. B-87, B-136 and T-11 are met in part, each for the one case the
  [comparison](../../07-reference/SPECIFICATION-COMPARISON.md#what-is-not-met-or-met-in-part)
  names.

## Review this decision when

Reconsider if:

- a client is found that fails on a ping or on the cancellation of a subscription, or that a
  user still needs after it missed three pings;
- a deployment shows ten seconds cutting off answers in ordinary use, in which case the
  default goes up;
- the next major version is cut: the two old metadata keys leave then.

## Related work

- [`SPECIFICATION-COMPARISON.md`](../../07-reference/SPECIFICATION-COMPARISON.md): the ten
  rows named above.
- [ADR-0020](ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md): decisions 1 to 3,
  which this record amends or replaces.
- [`DEPLOYMENT.md`](../../04-ops-reference/DEPLOYMENT.md): the three settings.
- [`COMPATIBILITY.md`](../../01-program/COMPATIBILITY.md): the deprecated keys and the
  changed answers.

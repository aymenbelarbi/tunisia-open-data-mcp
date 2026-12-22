# The servers against the specification's text

On 2026-12-22 the eight programs were compared with the normative text of the MCP
specification, statement by statement. This record is for a reviewer who wants to know where
the servers follow the specification, where they do not, and why.

The comparison was made on version 1.2.1 and left 34 statements not fully met. Version 1.3.0
closed eleven of them the same day. It also began to take subscriptions, which made one more
statement apply that is not met (B-82). This record describes version 1.3.0.

**The result.** 319 statements bind a server. 165 are met, 130 do not apply to these
servers, 14 are met in part and 10 are not met.

Of the 24 that are not fully met:

- **19 follow from a decision**: no OAuth (9), no HTTP sessions (5), and 5 stated
  behaviours.
- **5 are the behaviour of the SDK** the servers are built on: malformed input over stdio,
  one case of the `initialize` handshake, and the signal that ends a subscription.

None is a gap left open: the eight that the first comparison listed as not done are closed or
decided in version 1.3.0.

Every MUST that is not met at all is on the authorization page, which the specification makes
optional and the servers do not offer, with one exception. B-82 asks for
`notifications/cancelled` when a server ends a subscription, where the subscriptions page asks
for a final result; the SDK sends the final result.
[What is not met, or met in part](#what-is-not-met-or-met-in-part) has every row, with what
would close it.

| Level | Met | In part | Not met | Does not apply | Total |
|---|---|---|---|---|---|
| MUST | 82 | 9 | 4 | 47 | 142 |
| MUST NOT | 25 | 0 | 0 | 13 | 38 |
| SHOULD | 37 | 5 | 5 | 57 | 104 |
| SHOULD NOT | 10 | 0 | 1 | 1 | 12 |
| MAY | 11 | 0 | 0 | 12 | 23 |
| **All** | **165** | **14** | **10** | **130** | **319** |

## Contents

- [What is not met, or met in part](#what-is-not-met-or-met-in-part)
- [How the comparison was made](#how-the-comparison-was-made)
- [What the comparison does not show](#what-the-comparison-does-not-show)
- [When a statement does not apply](#when-a-statement-does-not-apply)
- [Every statement, page by page](#every-statement-page-by-page)

## What is not met, or met in part

24 rows in four groups. "In part" means the statement holds on one transport or for most
cases and fails for the case the row names. "Probed" means the behaviour was seen on the
`tn-opendata-mcp` program of version 1.3.0 on 2026-12-22.

### No OAuth, by decision

Remote mode serves one operator with static bearer tokens ([ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md)). The specification makes authorization optional; these statements bind a server that offers it.

| # | Level | Revision | The specification says | Verdict | What the servers do | What would close it |
|---|---|---|---|---|---|---|
| B-25 | SHOULD | both | Implementations using an HTTP-based transport SHOULD conform to this specification, | not met | Remote mode takes static bearer tokens, not OAuth 2.1. The specification makes authorization optional. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-95 | SHOULD | 2026-07-28 | Implementations using an HTTP-based transport SHOULD conform to this specification. | not met | The same statement on the authorization page: static bearer tokens, not OAuth 2.1. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-98 | MUST | 2026-07-28 | MCP servers MUST implement OAuth 2.0 Protected Resource Metadata (RFC9728). | not met | No protected-resource metadata is served, and the 401 names none. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-99 | MUST | 2026-07-28 | Implementations MUST follow the normative discovery requirements defined in Authorization Server Discovery | not met | No authorization-server discovery. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-106 | MUST | 2026-07-28 | Access token handling when making requests to MCP servers MUST conform to the requirements defined in OAuth 2.1 Section 5 "Resource Requests" | in part | The bearer header is checked on every request. The tokens are configured strings, not OAuth access tokens. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-107 | MUST | 2026-07-28 | MCP servers, acting in their role as an OAuth 2.1 resource server, MUST validate access tokens as described in OAuth 2.1 Section 5.2 | in part | Each request's token is compared with the configured ones in constant time. No expiry or scope exists to check. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-108 | MUST | 2026-07-28 | MCP servers MUST validate that access tokens were issued specifically for them as the intended audience | not met | No audience is read: a token is a configured string. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-109 | MUST | 2026-07-28 | If validation fails, servers MUST respond according to OAuth 2.1 Section 5.3 error handling requirements. | in part | A wrong token gets 401 with `WWW-Authenticate: Bearer realm="mcp"`, without `error="invalid_token"`. | A decision to serve more than one party, which brings OAuth 2.1 |
| T-114 | MUST | 2026-07-28 | Servers MUST return appropriate HTTP status codes for authorization errors: | in part | A missing or wrong token gets 401. A malformed `Authorization` header also gets 401, where the specification's table says 400. No scopes exist, so no 403 for them. | A decision to serve more than one party, which brings OAuth 2.1 |

### No HTTP sessions, by design

Over HTTP each request stands alone: no session id, no stream to resume ([feature table](../01-program/COMPATIBILITY.md#protocol-feature-support)). Four of the five statements are from revision `2025-11-25`, which assumes a session.

| # | Level | Revision | The specification says | Verdict | What the servers do | What would close it |
|---|---|---|---|---|---|---|
| B-94 | SHOULD | 2025-11-25 | Receivers of cancellation notifications SHOULD: Stop processing the cancelled request; Free associated resources; Not send a response for the cancelled request | in part | Met over stdio. Over HTTP the notification is answered 202 and not acted on: closing the connection is what cancels a call. | Sessions and resumable streams, which the servers do not keep |
| B-97 | SHOULD | both | Both parties SHOULD log cancellation reasons for debugging | in part | Logged over stdio. Over HTTP the notification is not acted on, so its reason is not logged. | Sessions and resumable streams, which the servers do not keep |
| B-122 | MUST | 2025-11-25 | The initialization phase MUST be the first interaction between client and server. | in part | Over stdio a first request that is neither `initialize` nor a `2026-07-28` request is refused. Over HTTP each request stands alone and is served without a prior `initialize`. | Sessions and resumable streams, which the servers do not keep |
| T-30 | SHOULD | 2025-11-25 | The server SHOULD immediately send an SSE event consisting of an event ID and an empty `data` field in order to prime the client to reconnect (using that event ID as … | not met | No stream can be resumed, so no priming event and no event id is sent. | Sessions and resumable streams, which the servers do not keep |
| T-37 | SHOULD NOT | 2025-11-25 | Disconnection SHOULD NOT be interpreted as the client cancelling its request. | not met | A closed connection cancels the call at every revision. The `2026-07-28` text requires that; the `2025-11-25` text advises against it. | Sessions and resumable streams, which the servers do not keep |

### Five stated behaviours

Each is deliberate and has a test, a published contract or a decision record behind it.

| # | Level | Revision | The specification says | Verdict | What the servers do | What would close it |
|---|---|---|---|---|---|---|
| B-32 | MUST | both | Clients and servers MUST validate schemas according to their declared or default dialect. | in part | Types, required fields, enumerations and sizes are enforced. A count above its schema maximum is not refused: it is lowered to the maximum and the answer says so. | A decision to refuse the call instead |
| B-42 | SHOULD | both | Implementations SHOULD use reverse DNS notation (e.g., `com.example/` rather than `example.com/`). | not met | The error key is `tn-gov-data/error`, part of the published contract. `ui/` is the MCP Apps extension's own prefix. | A rename, which breaks every client that reads the key |
| B-49 | SHOULD | 2026-07-28 | Servers SHOULD include the following `io.modelcontextprotocol/*` field in every result's `_meta`, unless specifically configured not to do so, to identify themselves … | in part | The server's name and version are in the answer to `server/discover` and in the final result of a subscription, and in no other result. The statement lets a server be configured not to send them, and these are, so that no answer grows ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). | Add it to every result |
| B-132 | SHOULD | 2025-11-25 | Implementations SHOULD periodically issue pings to detect connection health | not met | The servers send no ping and answer one. Over stdio the end of the input and a closed output tell a program that its client is gone, and over HTTP each request stands alone ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). | A periodic ping over stdio |
| T-16 | SHOULD | 2026-07-28 | Servers SHOULD exit promptly when their standard input is closed or reads return end-of-file. | in part | With nothing owed a program stops at once: 0.00 s measured. With requests read and not yet answered it writes their answers first. | Nothing planned. A client that will not wait ends the program with the specification's shutdown sequence: 0.00 s after `SIGTERM`, measured |

### The behaviour of the SDK

The servers are built on the official Rust SDK, version 3.16.0. It reads each line of standard input, negotiates the `initialize` handshake and ends a subscription before or after any code of the servers runs. The HTTP refusals it writes as plain text are rewritten at the edge since version 1.3.0.

| # | Level | Revision | The specification says | Verdict | What the servers do | What would close it |
|---|---|---|---|---|---|---|
| B-03 | MUST | both | All messages between MCP clients and servers MUST follow the JSON-RPC 2.0 specification. | in part | Over stdio a line that is not JSON gets no answer, where JSON-RPC asks for a parse error, and the error for a message with no method carries no id. Probed. | A change in the SDK, or a reader in front of its stdio transport that answers such a line itself |
| B-11 | MUST | both | Error responses MUST include the same ID as the request they correspond to (except in error cases where the ID could not be read due to a malformed request). | in part | Over stdio a message that is valid JSON and not a valid request is answered `-32600` with no id, though its id was readable. Over HTTP the id is returned. Probed over stdio. | A change in the SDK, or a reader in front of its stdio transport that answers such a line itself |
| B-74 | SHOULD | 2026-07-28 | Protocol errors (malformed JSON, invalid schema, internal server errors) SHOULD return a JSON-RPC error response with an appropriate error code and message. | in part | True over HTTP and for most faults over stdio. A line that is not JSON gets no answer over stdio. Probed. | A change in the SDK, or a reader in front of its stdio transport that answers such a line itself |
| B-82 | MUST | 2026-07-28 | A server MUST send `notifications/cancelled` referencing a `subscriptions/listen` request ID when it tears down that subscription stream | not met | The servers end a subscription with the final result that the subscriptions page asks for (B-80, B-81), which the SDK sends, and they send no `notifications/cancelled`. The two pages of the specification name different signals for the same event. | One signal in the specification, then the same in the SDK |
| T-94 | MUST | 2025-11-25 | If the server receives a request with an invalid or unsupported `MCP-Protocol-Version`, it MUST respond with `400 Bad Request`. | in part | Refused with 400, except an `initialize` whose header repeats the unknown version of its body: that one is negotiated down. Read from the SDK's code, not run. | A change in the SDK. A refusal at the edge would turn away a newer client that the handshake can serve at an older revision |

## How the comparison was made

1. **The text.** 32 pages of the specification were read on 2026-12-22: 21 of revision
   `2026-07-28` and 11 of revision `2025-11-25`. They hold 652 normative keywords (MUST, SHOULD, MAY
   and their negations).
2. **First reading.** Every statement that carries a keyword and binds a server was given a row:
   a verdict, the reason, and the test, code or document that shows it. A statement that binds
   only a client has no row; the reading counted 175 of them.
3. **Second reading.** Each row was then attacked against the code. That changed 12 verdicts and
   added 5 statements the first reading had missed.
4. **By hand.** The 35 rows left in part or not met after the second reading were checked again,
   and one was closed by stating the schema dialect in COMPATIBILITY.md. Six inputs were sent to the
   `tn-opendata-mcp` program of the release archive over stdio: a line that is not JSON, a
   request with no method, `tools/list` and `resources/list` with a cursor the server never
   issued, `subscriptions/listen`, and `ping`. Every test a row cites was checked to be
   defined in the file the row names.
5. **Version 1.3.0.** Eleven of the 34 rows were closed by code with tests, and two were decided
   in [ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md).
   The servers now take `subscriptions/listen`, so the seven rows about a subscription were
   judged again: five are met, one still does not apply, and one (B-82) is not met. One MAY row
   (T-M03) changed because the servers now use the option. The six inputs were sent again to
   the 1.3.0 program.

The two readings were automated. No person outside this project has reviewed the table.

The comparison is a reading, not a test, and nothing reruns it. The tests the rows cite run in
the gate.

## What the comparison does not show

- **A statement both readings missed.** One statement can carry several keywords, so the
  keyword count (652) does not prove that every statement has a row.
- **A test behind every row.** Of the 189 rows that are met or not fully met, 105 cite a test or the
  official conformance suite, 76 rest on reading code and 8 on a document. Code moves: line
  numbers are left out for that reason.
- **Pages that were not read.** The schema reference, the pages for prompts and completions,
  the client features, the pages under authorization after its first, the extensions and the
  draft beyond `2026-07-28`.
- **Revisions before `2025-11-25`.** The servers answer them; the comparison did not read them.
- **Another system.** The probes ran on Linux.

## When a statement does not apply

A statement does not apply when it binds something these servers do not do. Each of the 130 rows
gives its reason, and the reasons come down to three:

- **The servers send no request to a client.** Rules for the side that sends a request, sends a
  ping, asks the user for input or keeps request state bind the other side here.
- **The feature is not offered.** No change to announce on a subscription, no session, no event id and no replay,
  no custom transport, no scopes, no tool parameter mirrored into an HTTP header, no extension
  of the servers' own, no logging capability.
- **The rule is for another kind of server.** A server that speaks one revision only, an
  intermediary, or the author of an extension.

## Every statement, page by page

Verdicts: **met**, **in part**, **not met**, and **n/a** for a statement that does not apply.
Statements are shortened; the page linked above each table has the full text, and that text
governs. A test is cited as its name and its file.

### `basic/index`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic) · [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-01 | 2026-07-28 | MUST | All implementations MUST support the base protocol, versioning, and the message patterns. | met | Requests, responses and notifications work, and no tool ever needs input from the client. `subscriptions/listen` is acknowledged with an empty filter and closed at once with a final result, because the servers have nothing to announce (ADR-0020). Proof: `a_subscription_is_acknowledged_with_nothing_and_ends_at_once` in `tests/conformance/tests/subscriptions.rs`; `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` |
| B-02 | 2025-11-25 | MUST | All implementations MUST support the base protocol and lifecycle management components. | met | initialize is answered at every earlier revision. Proof: `every_server_negotiates_down_to_the_first_revision` in `tests/conformance/tests/client_simulation.rs` |
| B-03 | both | MUST | All messages between MCP clients and servers MUST follow the JSON-RPC 2.0 specification. | in part | Over stdio a line that is not JSON gets no answer, where JSON-RPC asks for a parse error, and the error for a message with no method carries no id. Probed. Proof: the Rust SDK, transport/async_rw.rs |
| B-04 | 2025-11-25 | MUST | Requests MUST include a string or integer ID. | n/a | Binds the sender; these servers send no requests to clients. |
| B-05 | 2025-11-25 | MUST NOT | Unlike base JSON-RPC, the ID MUST NOT be `null`. | n/a | Binds the sender; these servers send no requests. |
| B-06 | 2025-11-25 | MUST NOT | The request ID MUST NOT have been previously used by the requestor within the same session. | n/a | Servers are never the requestor. |
| B-07 | both | MUST | Result responses MUST include the same ID as the request they correspond to. | met | The SDK serve loop answers with the request's id. Proof: the Rust SDK, service.rs |
| B-08 | both | MUST | Result responses MUST include a `result` field. | met | Raw answers are read through their result member. Proof: `a_modern_call_result_carries_result_type_complete` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-09 | 2026-07-28 | MUST | The `result` MUST include a `resultType` field to indicate the type of the result. | met | resultType is filled for 2026-07-28 peers (tools/call, tools/list, discover pinned). Proof: `a_modern_list_result_carries_result_type_complete` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-10 | 2026-07-28 | MUST | The set of supported `ResultType` values MUST be created from the set defined in the core protocol and include any additional values of supported … | met | No extensions are declared; only core values are produced (complete). Proof: `crates/tn-mcp-common/src/identity.rs` into_server_info; the Rust SDK, handler/server.rs |
| B-11 | both | MUST | Error responses MUST include the same ID as the request they correspond to (except in error cases where the ID could not be read due to a malformed … | in part | Over stdio a message that is valid JSON and not a valid request is answered `-32600` with no id, though its id was readable. Over HTTP the id is returned. Probed over stdio. Proof: the Rust SDK, transport/async_rw.rs (PendingErrorResponse::Queue(None)) |
| B-12 | both | MUST | Error responses MUST include an `error` field with a `code` and `message`. | met | Errors are built from ErrorData, which has both. Proof: `an_unknown_method_is_32601_naming_the_method_and_status_200_or_404` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-13 | both | MUST | Error codes MUST be integers. | met | ErrorCode is an i32. Proof: the Rust SDK, model.rs |
| B-14 | 2026-07-28 | MUST NOT | New codes MUST NOT be allocated in this sub-range, and new implementations SHOULD NOT use codes from this sub-range at all. | met | No new code is allocated; the only one in -32000..-32019 is -32002, sent to 2025-11-25 and earlier peers as those revisions define it. Proof: `crates/tn-ckan-server/src/widget.rs` not_found; the Rust SDK, handler/server.rs |
| B-15 | 2026-07-28 | MUST NOT | Apart from `-32002` (see below), receivers MUST NOT assume any specific meaning for these codes. | n/a | Servers send no requests, so receive no error responses to interpret. |
| B-16 | 2026-07-28 | MUST NOT | Implementations MUST NOT emit any code from this sub-range that is not defined by this specification and MUST use defined codes only with their … | met | Only -32020 (header mismatch) and -32022 (unsupported version) are emitted, with those meanings. Proof: `a_method_header_that_contradicts_the_body_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-17 | 2026-07-28 | MUST NOT | Implementations of this protocol version MUST NOT emit these codes: | met | -32002 is rewritten to -32602 for 2026-07-28 peers; -32042 is never used. The suite's sep-2164 error-code check is not baselined for programs with resources. Proof: `tests/official-conformance/baseline/2026-07-28/with-resources.yml` (sep-2164 not listed); [OFFICIAL-CONFORMANCE-RUN.md](../07-reference/OFFICIAL-CONFORMANCE-RUN.md) |
| B-18 | 2026-07-28 | SHOULD | New error codes for purposes not defined by this specification SHOULD be allocated outside the JSON-RPC reserved range (`-32768` to `-32000`) … | n/a | The servers define no error codes of their own. |
| B-19 | both | MUST NOT | The receiver MUST NOT send a response. | met | Over stdio notifications are dispatched with no reply; over stateless HTTP they are ignored and answered 202 with no JSON-RPC body. Proof: the Rust SDK, transport/streamable_http_server/tower.rs (stateless branch); the Rust SDK, service.rs Event::PeerMessage(Notification) |
| B-20 | both | MUST NOT | Notifications MUST NOT include an ID. | met | The only notification sent is progress, built from the SDK notification type, which has no id. Proof: `crates/tn-mcp-common/src/progress.rs` Heartbeat::send |
| B-21 | 2026-07-28 | MUST NOT | Servers MUST NOT rely on prior requests over the same connection to establish context (e.g., capabilities, protocol version, client identity). | met | Each modern request is validated from its own _meta; a first-ever tools/call works. Proof: `a_call_is_served_without_any_earlier_request` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-22 | 2026-07-28 | SHOULD | Servers SHOULD be prepared to handle requests associated with multiple tasks, threads, or conversations. | met | Requests run concurrently with no per-conversation state; an in-flight cap bounds them. Proof: `crates/tn-mcp-common/src/instrument.rs` dispatch_admitted |
| B-23 | 2026-07-28 | SHOULD NOT | Servers SHOULD NOT require that a client reuse the same connection or process to perform related operations. | met | HTTP is stateless with no session id. Proof: `a_call_is_served_without_any_earlier_request` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-24 | 2026-07-28 | MUST | State that needs to span multiple requests (e.g., long-running tasks, application-level handles) MUST be referenced by an explicit identifier the … | met | Follow-ups pass ids and paging arguments explicitly; no server-side handles. Proof: `crates/tn-mcp-common/src/discovery.rs` SearchHit.id |
| B-25 | both | SHOULD | Implementations using an HTTP-based transport SHOULD conform to this specification, | not met | Remote mode takes static bearer tokens, not OAuth 2.1. The specification makes authorization optional. Proof: [ADR-0007-remote-edge-identity-and-authorisation.md](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md), Decision |
| B-26 | both | SHOULD NOT | whereas implementations using STDIO transport SHOULD NOT follow this specification, and instead retrieve credentials from the environment. | met | stdio runs no authorization flow; the portals need no credentials. Proof: `crates/tn-mcp-remote/src/stdio.rs` |
| B-27 | both | MAY | Additionally, clients and servers MAY negotiate their own custom authentication and authorization strategies. | met | Used: static bearer token over HTTP. Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs` |
| B-28 | both | MUST | Supported dialects: Implementations MUST support at least 2020-12 and SHOULD document which additional dialects they support | met | 2020-12 is supported: schemas are 2020-12, declared explicitly except the no-argument input schemas (default dialect). The hand-run SDK interop checks them against the 2020-12 meta-schema. Proof: `tests/sdk-interop/python_client.py` schema_check |
| B-29 | both | SHOULD | Clients and servers SHOULD document which schema dialects they support | met | COMPATIBILITY.md states the dialect: JSON Schema 2020-12 and no other, declared in every schema that has properties. Proof: [COMPATIBILITY.md](../01-program/COMPATIBILITY.md), Clients; `tests/conformance/golden/tool-schemas/` |
| B-30 | both | SHOULD | Recommendation: Implementors are RECOMMENDED to use JSON Schema 2020-12. | met | All $schema values in the golden schemas are 2020-12. Proof: `tests/conformance/golden/tool-schemas/tn-agridata-mcp.json` |
| B-31 | both | MUST | Clients and servers MUST support JSON Schema 2020-12 for schemas without an explicit `$schema` field | met | Servers receive no schemas from peers. Their own are 2020-12, explicit except the no-argument input schemas, which rely on the 2020-12 default. Proof: `tests/conformance/golden/tool-schemas/` (e.g. list_portals inputSchema in tn-opendata-mcp.json) |
| B-32 | both | MUST | Clients and servers MUST validate schemas according to their declared or default dialect. | in part | Types, required fields, enumerations and sizes are enforced. A count above its schema maximum is not refused: it is lowered to the maximum and the answer says so. Proof: `a_count_past_the_maximum_is_clamped_and_the_answer_says_so` in `tests/conformance/tests/instrumentation.rs` |
| B-33 | both | MUST | They MUST handle unsupported dialects gracefully by returning an appropriate error indicating the dialect is not supported. | n/a | No server accepts a schema from a client. |
| B-34 | both | MUST | Schemas MUST be valid according to their declared or default dialect | met | Every input and output schema is checked against the 2020-12 meta-schema. Proof: `tests/sdk-interop/python_client.py` (check_schema); [SECOND-CLIENT-RUN.md](../07-reference/SECOND-CLIENT-RUN.md) |
| B-35 | 2026-07-28 | MUST NOT | Implementations MUST NOT automatically dereference `$ref` values that resolve to a network URI. | met | Schema flattening resolves only local $defs; no code fetches a $ref. Proof: `crates/tn-mcp-common/src/portable.rs` |
| B-36 | 2026-07-28 | MUST | Implementations MAY offer an opt-in mode that fetches non-local `$ref`s but it MUST be disabled by default and SHOULD enforce an allowlist of hosts … | n/a | No such mode exists. |
| B-37 | 2026-07-28 | SHOULD | Schemas that fail to validate due to an unresolved external `$ref` SHOULD be rejected rather than silently treated as permissive. | n/a | No external $ref in any schema and none accepted from peers. |
| B-38 | 2026-07-28 | SHOULD | Implementations SHOULD apply reasonable bounds, such as a maximum schema depth, a cap on the total number of subschemas, or a per-validation time … | n/a | Servers validate no third-party schema. |
| B-39 | both | MUST NOT | Certain key names are reserved by MCP for protocol-level metadata, as specified below; implementations MUST NOT make assumptions about values at … | met | Reserved keys are read only through the SDK's typed accessors (progress token, version, capabilities). Proof: `crates/tn-mcp-common/src/instrument.rs` dispatch_admitted; the Rust SDK, handler/server.rs |
| B-40 | both | MUST | If specified, MUST be a series of labels separated by dots (`.`), followed by a slash (`/`). | met | Own keys are tn-gov-data/error, tn-gov-data/notes and ui/resourceUri. Proof: `crates/tn-mcp-common/src/error.rs`; instrument.rs; `crates/tn-ckan-server/src/widget.rs` |
| B-41 | both | MUST | Labels MUST start with a letter and end with a letter or digit; interior characters can be letters, digits, or hyphens (`-`). | met | tn-gov-data and ui satisfy the rule. Proof: `crates/tn-mcp-common/src/error.rs` |
| B-42 | both | SHOULD | Implementations SHOULD use reverse DNS notation (e.g., `com.example/` rather than `example.com/`). | not met | The error key is `tn-gov-data/error`, part of the published contract. `ui/` is the MCP Apps extension's own prefix. Proof: `crates/tn-mcp-common/src/error.rs`; `crates/tn-ckan-server/src/widget.rs` |
| B-43 | both | MUST | Unless empty, MUST begin and end with an alphanumeric character (`[a-z0-9A-Z]`). | met | Names error, notes, resourceUri and ui qualify. Proof: `crates/tn-mcp-common/src/error.rs` |
| B-44 | 2026-07-28 | MUST | A request missing any required field is malformed; the server MUST reject it with JSON-RPC error code `-32602` (Invalid params). | met | protocolVersion and clientCapabilities are required for modern requests. Proof: `a_request_missing_its_required_meta_fields_is_32602_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-45 | 2026-07-28 | MUST | On HTTP, the response status MUST be `400 Bad Request`. | met | For a missing _meta field the status is 400. Proof: `a_request_missing_its_required_meta_fields_is_32602_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-46 | 2026-07-28 | MUST NOT | A server MUST NOT rely on capabilities the client has not declared. | met | Results are identical whatever the client declares, and no request is sent to it. Proof: `a_client_declaring_every_capability_gets_the_same_results_and_no_request` in `tests/conformance/tests/client_capabilities.rs` |
| B-47 | 2026-07-28 | MUST | If processing a request requires a capability the client did not include in `io.modelcontextprotocol/clientCapabilities`, the server MUST return a … | n/a | No request needs a client capability. |
| B-48 | 2026-07-28 | MUST | On HTTP, the response status MUST be `400 Bad Request`. (for MissingRequiredClientCapabilityError) | n/a | That error is never needed. |
| B-49 | 2026-07-28 | SHOULD | Servers SHOULD include the following `io.modelcontextprotocol/*` field in every result's `_meta`, unless specifically configured not to do so, to … | in part | The server's name and version are in the answer to `server/discover` and in the final result of a subscription, and in no other result. The statement lets a server be configured not to send them, and these are, so that no answer grows ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). Proof: [COMPATIBILITY.md](../01-program/COMPATIBILITY.md), Wire behaviour pinned over raw HTTP; `discover_names_the_server_in_result_meta_and_lists_the_revisions` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-50 | 2026-07-28 | SHOULD NOT | Implementations SHOULD NOT use them to change the behavior of the client or server, and SHOULD NOT rely on them for security decisions. | met | No server code reads clientInfo or peer info. Proof: grep for client_info\|peer_info in crates/*/src returns nothing |
| B-51 | 2026-07-28 | MUST | On notifications delivered via a `subscriptions/listen` stream, the server MUST include `io.modelcontextprotocol/subscriptionId` in `_meta` … | met | The only notification a subscription carries is its acknowledgment, and it has the subscription id in `_meta`. So does the final result. Proof: `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` |
| B-52 | 2026-07-28 | MUST | When present, their values MUST follow W3C Trace Context and W3C Baggage formats respectively. | n/a | Servers set and propagate no traceparent, tracestate or baggage. |

### `basic/versioning`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-53 | 2026-07-28 | MUST | If the server does not implement the requested version … it MUST respond with an `UnsupportedProtocolVersionError` listing the versions it does … | met | `-32022` with the supported list, whether the version is named in the request's `_meta` or in the HTTP header alone. Proof: `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-54 | 2026-07-28 | MUST | Servers MUST implement `server/discover`. | met | Implemented by all programs. Proof: `a_modern_client_is_told_the_surface_is_cacheable` in `tests/conformance/tests/client_simulation.rs` |
| B-55 | 2026-07-28 | MUST | Extension identifiers MUST follow the `_meta` key naming rules, with a mandatory prefix. | n/a | No extensions are declared. |
| B-56 | 2026-07-28 | MUST | If one party supports an extension but the other does not, the supporting party MUST either revert to core protocol behavior or reject the request … | met | The servers do support one extension, MCP Apps (table preview). A client without it gets the same text and JSON and can ignore the page, so behaviour reverts to core. Proof: `a_client_declaring_every_capability_gets_the_same_results_and_no_request` in `tests/conformance/tests/client_capabilities.rs` |
| B-57 | 2026-07-28 | SHOULD | Extensions SHOULD document their expected fallback behavior. | n/a | Binds extension authors; none here. |
| B-58 | 2026-07-28 | MAY | A server that wishes to support both legacy clients … and modern clients … MAY implement both behaviors. | met | Used: initialize and server/discover are both served. Proof: `every_server_negotiates_down_to_the_first_revision` in `tests/conformance/tests/client_simulation.rs` |
| B-59 | 2026-07-28 | SHOULD | A server that supports only modern versions SHOULD name the protocol versions it supports in any error it returns to an `initialize` request, on any … | n/a | The servers are dual-era and answer initialize. |
| B-60 | 2026-07-28 | MAY | A dual-era server MAY serve both eras concurrently on the same endpoint or process. | met | Used: one HTTP endpoint serves both. Proof: `no_answer_carries_a_session_id` in `crates/tn-mcp-remote/tests/wire.rs` |

### `basic/patterns/index`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-61 | 2026-07-28 | MUST NOT | Servers MUST NOT initiate JSON-RPC requests, and clients do not send JSON-RPC responses. | met | A client declaring every capability receives no request from any server. Proof: `a_client_declaring_every_capability_gets_the_same_results_and_no_request` in `tests/conformance/tests/client_capabilities.rs` |

### `basic/patterns/mrtr`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/mrtr)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-62 | 2026-07-28 | MUST | Servers MUST send server-to-client requests (such as `roots/list`, `sampling/createMessage`, or `elicitation/create`) using the MRTR pattern. | n/a | Servers never need client input. |
| B-63 | 2026-07-28 | MUST NOT | Servers MUST NOT send `InputRequiredResult` responses on any other client requests. | met | No code constructs an InputRequiredResult at all. Proof: `crates/tn-mcp-common/src/instrument.rs` (only completed results are produced) |
| B-64 | 2026-07-28 | MUST | `inputRequests` keys are server assigned identifiers and MUST be unique within the scope of the request. | n/a | No InputRequiredResult is sent. |
| B-65 | 2026-07-28 | MUST | `inputRequests` values are request objects that MUST be one of `ElicitRequest`, `CreateMessageRequest`, or `ListRootsRequest` | n/a | No InputRequiredResult is sent. |
| B-66 | 2026-07-28 | MUST | If a client request contains a `requestState` field, servers MUST treat `requestState` as an attacker-controlled input. | n/a | Servers issue no requestState and read none. |
| B-67 | 2026-07-28 | MUST | If `requestState` influences authorization, resource access, or business logic, servers MUST protect its integrity (e.g. HMAC or AEAD) and MUST … | n/a | requestState is never used. |
| B-68 | 2026-07-28 | SHOULD | To prevent replay, servers SHOULD include the following inside the integrity-protected `requestState` payload and verify each on receipt: | n/a | requestState is never used. |
| B-69 | 2026-07-28 | MUST | Servers for which a given `requestState` must be consumed at most once (e.g., one-time redemptions) MUST enforce that invariant server-side. | n/a | requestState is never used. |
| B-70 | 2026-07-28 | MUST | Servers MUST include at least one of `inputRequests` or `requestState` in every `InputRequiredResult` response. | n/a | No InputRequiredResult is sent. |
| B-71 | 2026-07-28 | MUST NOT | Servers MUST NOT send an `inputRequests` that the client has not declared support for in its capabilities. | n/a | No inputRequests are sent. |
| B-72 | 2026-07-28 | MUST NOT | Servers MUST NOT assume that clients will fulfill the `inputRequests` or retry the original request. | n/a | No inputRequests are sent. |
| B-73 | 2026-07-28 | SHOULD | Servers SHOULD validate that the data provided by the client is a valid `InputResponses` object and that the information inside can be correctly … | n/a | Servers ask for no input. |
| B-74 | 2026-07-28 | SHOULD | Protocol errors (malformed JSON, invalid schema, internal server errors) SHOULD return a JSON-RPC error response with an appropriate error code and … | in part | True over HTTP and for most faults over stdio. A line that is not JSON gets no answer over stdio. Probed. Proof: the Rust SDK, transport/async_rw.rs |
| B-75 | 2026-07-28 | SHOULD | If additional, unexpected parameters are provided in the `InputResponses` object, the server SHOULD ignore any information it does not recognize or … | n/a | Servers ask for no input. |
| B-76 | 2026-07-28 | SHOULD | If the client fails to send all the information requested … the server SHOULD respond with a new `InputRequiredResult` requesting the missing … | n/a | Servers ask for no input. |
| B-77 | 2026-07-28 | MUST | Servers MUST validate request state as described in the server requirements above. | n/a | requestState is never used. |

### `basic/patterns/subscriptions`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/subscriptions)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-78 | 2026-07-28 | MUST NOT | The server MUST NOT send notification types the client has not explicitly requested. | met | The acknowledged filter is empty whatever was asked for, and nothing follows the acknowledgment but the end of the subscription. Proof: `a_subscription_is_acknowledged_with_nothing_and_ends_at_once` in `tests/conformance/tests/subscriptions.rs` |
| B-79 | 2026-07-28 | MUST | The server MUST send `notifications/subscriptions/acknowledged` as the first message carrying the subscription's ID in `_meta` … and MUST NOT send … | met | The acknowledgment is the first message on the stream and carries the subscription id. The SDK sends it before any code of the servers runs. Proof: `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` |
| B-80 | 2026-07-28 | SHOULD | The server tears it down (e.g., during shutdown) — it SHOULD send a successful `subscriptions/listen` response to signal a graceful end … | met | The server ends every subscription itself, at once, with a successful response, and the stream then closes. Proof: `a_subscription_is_acknowledged_with_nothing_and_ends_at_once` in `tests/conformance/tests/subscriptions.rs`; `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` |
| B-81 | 2026-07-28 | SHOULD | When the server ends a subscription on its own initiative (for example, during shutdown), it SHOULD respond to the original `subscriptions/listen` … | met | The final result has `resultType` `complete` and the subscription id, and it comes before the stream closes. Proof: `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` |

### `basic/patterns/cancellation`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/cancellation)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-82 | 2026-07-28 | MUST | A server MUST send `notifications/cancelled` referencing a `subscriptions/listen` request ID when it tears down that subscription stream | not met | The servers end a subscription with the final result that the subscriptions page asks for (B-80, B-81), which the SDK sends, and they send no `notifications/cancelled`. The two pages of the specification name different signals for the same event. Proof: `a_subscription_is_acknowledged_with_nothing_and_ends_at_once` in `tests/conformance/tests/subscriptions.rs` |
| B-83 | 2026-07-28 | MUST NOT | Servers MUST NOT send `notifications/cancelled` for any other purpose. | met | No server code sends it; the SDK sends it only for requests of its own, and there are none. Proof: grep for notify_cancelled in crates/*/src returns nothing; the Rust SDK, service.rs |
| B-84 | 2026-07-28 | MUST | The server MUST treat a client disconnect as cancellation of that request. | met | Closing the connection drops the running call. Proof: `closing_the_connection_cancels_a_call_that_has_not_answered` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-85 | both | SHOULD | Implementations SHOULD establish timeouts for all sent requests, to prevent hung connections and resource exhaustion. | n/a | Servers send no MCP requests. |
| B-86 | 2026-07-28 | SHOULD | When the request has not received a success or error response within the timeout period, the sender SHOULD cancel the request and stop waiting for a … | n/a | Servers send no requests. |
| B-88 | both | SHOULD | SDKs and other middleware SHOULD allow these timeouts to be configured on a per-request basis. | n/a | Concerns sent requests; none are sent. |
| B-89 | both | SHOULD | However, implementations SHOULD always enforce a maximum timeout, regardless of progress notifications, to limit the impact of a misbehaving client … | n/a | Concerns sent requests. (Served calls do have a 600 s deadline.) |
| B-91 | 2026-07-28 | MUST | Server-sent cancellation notifications MUST reference a `subscriptions/listen` request, to terminate that subscription stream | n/a | Servers send no cancellations. |
| B-93 | 2026-07-28 | SHOULD | Servers receiving cancellation notifications SHOULD: Stop processing the cancelled request; Free associated resources; Not send a response for the … | met | Over stdio the call is dropped and no response sent. Modern HTTP cancels by disconnect, covered separately. Proof: `a_call_the_client_cancels_is_dropped` in `tests/conformance/tests/instrumentation.rs`; the Rust SDK, service.rs |

### `basic/lifecycle`

Specification page: [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-87 | 2025-11-25 | SHOULD | When the request has not received a success or error response within the timeout period, the sender SHOULD issue a cancellation notification for that … | n/a | Servers send no requests. |
| B-122 | 2025-11-25 | MUST | The initialization phase MUST be the first interaction between client and server. | in part | Over stdio a first request that is neither `initialize` nor a `2026-07-28` request is refused. Over HTTP each request stands alone and is served without a prior `initialize`. Proof: the Rust SDK, service/server.rs serve_server_with_ct_inner; `crates/tn-mcp-remote/src/serve.rs` serve_until (legacy_session_mode = false) |
| B-123 | 2025-11-25 | MUST | The server MUST respond with its own capabilities and information: | met | initialize returns capabilities and serverInfo. Proof: `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs` |
| B-124 | 2025-11-25 | SHOULD NOT | The server SHOULD NOT send requests other than pings and logging before receiving the `initialized` notification. | met | Servers send no requests at all. Proof: `a_client_declaring_every_capability_gets_the_same_results_and_no_request` in `tests/conformance/tests/client_capabilities.rs` |
| B-125 | 2025-11-25 | MUST | If the server supports the requested protocol version, it MUST respond with the same version. | met | 2024-11-05 to 2025-11-25 are answered at the client's revision. Proof: `every_server_negotiates_down_to_the_first_revision` in `tests/conformance/tests/client_simulation.rs` |
| B-126 | 2025-11-25 | MUST | Otherwise, the server MUST respond with another protocol version it supports. | met | An unavailable version falls back to the newest handshake revision. Proof: `an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake` in `tests/conformance/tests/client_simulation.rs` |
| B-127 | 2025-11-25 | SHOULD | This SHOULD be the *latest* version supported by the server. | met | Fallback is 2025-11-25, the newest revision with a handshake. Proof: `an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake` in `tests/conformance/tests/client_simulation.rs` |
| B-128 | 2025-11-25 | MUST | Both parties MUST: Respect the negotiated protocol version | met | Result shape follows the peer's revision (newer fields stripped for legacy peers). Proof: the Rust SDK, handler/server.rs shape_result_for_protocol_version |
| B-129 | 2025-11-25 | MUST | Both parties MUST: … Only use capabilities that were successfully negotiated | met | Servers use only tools, resources, progress and cancellation; no client feature is called. Proof: `a_client_declaring_every_capability_gets_the_same_results_and_no_request` in `tests/conformance/tests/client_capabilities.rs` |
| B-130 | 2025-11-25 | SHOULD | Implementations SHOULD be prepared to handle these error cases: Protocol version mismatch; Failure to negotiate required capabilities; Request … | met | Version mismatch falls back or is refused, no client capability is required, served calls have a deadline. Proof: `a_call_past_its_deadline_is_answered_and_stopped` in `tests/conformance/tests/instrumentation.rs` |

### `basic/utilities/cancellation`

Specification page: [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/cancellation)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-90 | 2025-11-25 | MUST | Cancellation notifications MUST only reference requests that: Were previously issued in the same direction; Are believed to still be in-progress | n/a | Servers send no cancellations. |
| B-92 | 2025-11-25 | MUST | For task-augmented requests, the `tasks/cancel` request MUST be used instead of the `notifications/cancelled` notification. | n/a | Tasks are not declared. |
| B-94 | 2025-11-25 | SHOULD | Receivers of cancellation notifications SHOULD: Stop processing the cancelled request; Free associated resources; Not send a response for the … | in part | Met over stdio. Over HTTP the notification is answered 202 and not acted on: closing the connection is what cancels a call. Proof: [COMPATIBILITY.md](../01-program/COMPATIBILITY.md), Protocol feature support, row cancellation; `a_call_the_client_cancels_is_dropped` in `tests/conformance/tests/instrumentation.rs` |
| B-95 | 2025-11-25 | SHOULD | The sender of the cancellation notification SHOULD ignore any response to the request that arrives afterward | n/a | Servers send no cancellations. |
| B-96 | both | MUST | Both parties MUST handle these race conditions gracefully: | met | A late or unknown cancel finds no token and is ignored; a response for a cancelled id is dropped. Proof: the Rust SDK, service.rs and 2218-2224 |
| B-97 | both | SHOULD | Both parties SHOULD log cancellation reasons for debugging | in part | Logged over stdio. Over HTTP the notification is not acted on, so its reason is not logged. Proof: the Rust SDK, service.rs; `crates/tn-observability/src/logging.rs` init_with (info default) |
| B-98 | both | SHOULD | Invalid cancellation notifications SHOULD be ignored: | met | Unknown or finished ids match no token and nothing is sent. Proof: the Rust SDK, service.rs |

### `basic/utilities/progress`

Specification page: [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/progress)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-99 | 2025-11-25 | MUST | Progress tokens MUST be a string or integer value | n/a | Binds the party asking for progress; servers send no requests (and echo the client's token unchanged). |
| B-100 | 2025-11-25 | MUST | Progress tokens can be chosen by the sender using any means, but MUST be unique across all active requests. | n/a | Servers send no requests. |
| B-106 | 2025-11-25 | SHOULD | Senders and receivers SHOULD track active progress tokens | met | Same as the 2026-07-28 row. Proof: `crates/tn-mcp-common/src/progress.rs` Heartbeat::for_call |
| B-109 | 2025-11-25 | MUST | For task-augmented requests, the `progressToken` provided in the original request MUST continue to be used for progress notifications throughout the … | n/a | Tasks are not declared. |
| B-110 | 2025-11-25 | MUST | Progress notifications for tasks MUST use the same `progressToken` that was provided in the initial task-augmented request | n/a | Tasks are not declared. |
| B-111 | 2025-11-25 | MUST | Progress notifications for tasks MUST stop after the task reaches a terminal status (`completed`, `failed`, or `cancelled`) | n/a | Tasks are not declared. |

### `basic/patterns/progress`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/patterns/progress)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-101 | both | MUST | The `progress` value MUST increase with each notification, even if the total is unknown. | met | A counter is incremented per heartbeat. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| B-102 | both | SHOULD | The `message` field SHOULD provide relevant human readable progress information. | met | The message names the current phase or tool and elapsed seconds. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| B-103 | both | MUST | Progress notifications MUST only reference tokens that: Were provided in an active request; Are associated with an in-progress operation | met | The heartbeat exists only for a call with a token and lives only inside that call's loop. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs`; `a_quick_call_sends_no_progress` in `tests/conformance/tests/instrumentation.rs` |
| B-104 | both | MAY | Choose not to send any progress notifications; Send notifications at whatever frequency they deem appropriate; Omit the total value if unknown | met | Used: every 5 s, no total, only for tool calls. Proof: `crates/tn-mcp-common/src/progress.rs` PROGRESS_EVERY and Heartbeat::send |
| B-105 | 2026-07-28 | SHOULD | Clients and servers SHOULD track active progress tokens | met | Each call holds its token; the SDK tracks and closes them on cancel. Proof: `crates/tn-mcp-common/src/progress.rs` Heartbeat::for_call; the Rust SDK, service.rs |
| B-107 | both | SHOULD | Both parties SHOULD implement rate limiting to prevent flooding | met | At most one notification per 5 s per call. Proof: `crates/tn-mcp-common/src/progress.rs` PROGRESS_EVERY |
| B-108 | both | MUST | Progress notifications MUST stop after completion | met | The heartbeat is owned and polled only by the call's own dispatch loop, so nothing can send it after the call ends. Proof: `crates/tn-mcp-common/src/instrument.rs` (dispatch_admitted loop); progress.rs Heartbeat |

### `deprecated`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/deprecated)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-112 | 2026-07-28 | SHOULD NOT | A Deprecated feature remains part of the specification but is scheduled for removal: new implementations SHOULD NOT adopt it … | met | No roots, sampling, logging, client registration or HTTP+SSE. Proof: `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs`; `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-113 | 2026-07-28 | SHOULD | and existing implementations SHOULD migrate before the feature's earliest removal. | n/a | No deprecated feature is in use. |

### `server/discover`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/discover)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-114 | 2026-07-28 | MUST | `server/discover` lets a client query a server's supported protocol versions, capabilities, and identity before sending any other requests. Servers … | met | Implemented; lists versions, capabilities and identity. Proof: `discover_names_the_server_in_result_meta_and_lists_the_revisions` in `crates/tn-mcp-remote/tests/wire.rs` |
| B-115 | 2026-07-28 | SHOULD | `_meta['io.modelcontextprotocol/serverInfo']`: Name and version of the server software. Servers SHOULD include this field. | met | Present on discover. Proof: `discover_names_the_server_in_result_meta_and_lists_the_revisions` in `crates/tn-mcp-remote/tests/wire.rs` |

### `server/utilities/caching`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-116 | 2026-07-28 | MUST | Servers MUST include caching hints on results with `resultType: "complete"` returned by the following operations: | met | discover and tools/list set them; resource results set them or the SDK fills them; prompts are not offered. Proof: `a_modern_client_is_told_the_surface_is_cacheable` in `tests/conformance/tests/client_simulation.rs`; `crates/tn-ckan-server/src/widget.rs` resource_list and read |
| B-117 | 2026-07-28 | MUST | Servers MUST provide a `ttlMs` value that is `>= 0`. | met | ttlMs is unsigned; 300000 for the surface. Proof: `a_modern_client_is_told_the_surface_is_cacheable` in `tests/conformance/tests/client_simulation.rs` |
| B-118 | 2026-07-28 | MAY | A server MAY provide `ttlMs` without advertising `listChanged: true` in its capabilities. | met | Used: TTL of 5 minutes, no listChanged. Proof: `a_tool_list_is_complete_and_public_for_five_minutes` in `crates/tn-mcp-common/src/surface.rs` |
| B-119 | 2026-07-28 | MUST | Servers MUST apply the same `cacheScope` to all response pages for a given list request. | met | Every list is a single page with no cursor. Proof: `a_tool_list_is_complete_and_public_for_five_minutes` in `crates/tn-mcp-common/src/surface.rs` |
| B-120 | 2026-07-28 | MUST | Servers MUST be aware that responses with a `"public"` `cacheScope` may be shared between callers even if the Result is coming from an authenticated … | met | Public results are identical for every caller; the reasoning is written down. Proof: `crates/tn-mcp-common/src/surface.rs` module documentation |
| B-121 | 2026-07-28 | MUST | MUST apply appropriate per-primitive access controls, and MUST NOT rely on `cacheScope` alone to prevent unauthorized access to primitives. | met | Every token holder may use every primitive; the edge authenticates each request, not cacheScope. Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs`; [ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md) |

### `basic/utilities/ping`

Specification page: [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/utilities/ping)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| B-131 | 2025-11-25 | MUST | The receiver MUST respond promptly with an empty response: | met | ping is answered with {}. Proof: `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs` |
| B-132 | 2025-11-25 | SHOULD | Implementations SHOULD periodically issue pings to detect connection health | not met | The servers send no ping and answer one. Over stdio the end of the input and a closed output tell a program that its client is gone, and over HTTP each request stands alone ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)). Proof: no ping call in crates/*/src or servers/*/src |
| B-133 | 2025-11-25 | SHOULD | The frequency of pings SHOULD be configurable | n/a | No pings are sent. |
| B-134 | 2025-11-25 | SHOULD | Timeouts SHOULD be appropriate for the network environment | n/a | No pings are sent. |
| B-135 | 2025-11-25 | SHOULD | Excessive pinging SHOULD be avoided to reduce network overhead | met | No pings are sent. Proof: no ping call in crates/*/src |
| B-136 | 2025-11-25 | SHOULD | Timeouts SHOULD be treated as connection failures | n/a | No pings are sent. |
| B-137 | 2025-11-25 | SHOULD | Implementations SHOULD log ping failures for diagnostics | n/a | No pings are sent. |

### `basic/transports`

Specification page: [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| T-01 | both | MUST | JSON-RPC messages MUST be UTF-8 encoded. | met | Output is serde_json; the stdio test reads each line as UTF-8 JSON; invalid UTF-8 input over HTTP is refused. Proof: `pipes_are_served_and_the_log_says_which_handles_are_in_use` in `servers/tn-environnement-mcp/tests/standard_streams.rs` |
| T-07 | 2025-11-25 | MUST | Implementers who choose to support custom transports MUST ensure they preserve the JSON-RPC message format and lifecycle requirements defined by MCP. | n/a | No custom transport. |
| T-08 | 2025-11-25 | SHOULD | Custom transports SHOULD document their specific connection establishment and message exchange patterns to aid interoperability. | n/a | No custom transport. |
| T-19 | 2025-11-25 | MUST | The server MUST provide a single HTTP endpoint path (hereafter referred to as the MCP endpoint) that supports both POST and GET methods. | met | /mcp takes POST; GET is answered 405, which the GET rules of the same page allow. Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-27 | 2025-11-25 | MUST | If the server accepts the input, the server MUST return HTTP status code 202 Accepted with no body. | met | Accepted notifications get 202. A posted response is never accepted (the server sends no requests); it is refused with 400. Proof: the Rust SDK, tower.rs |
| T-28 | 2025-11-25 | MUST | If the server cannot accept the input, it MUST return an HTTP error status code (e.g., 400 Bad Request). | met | A posted JSON-RPC response gets 400; other refusals are 4xx. No repo test posts one. Proof: the Rust SDK, tower.rs invalid_request_jsonrpc_response (400), used at :2600 |
| T-29 | 2025-11-25 | MUST | If the input is a JSON-RPC *request*, the server MUST either return Content-Type: text/event-stream, to initiate an SSE stream, or Content-Type … | met | The same statement in the earlier revision: a served request is answered as JSON or as an event stream, and no refusal is plain text. Proof: `an_accept_header_without_the_event_stream_is_a_406_json_rpc_error` in `crates/tn-mcp-remote/tests/wire.rs`; `a_body_that_is_not_declared_json_is_a_415_json_rpc_error` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-30 | 2025-11-25 | SHOULD | The server SHOULD immediately send an SSE event consisting of an event ID and an empty `data` field in order to prime the client to reconnect (using … | not met | No stream can be resumed, so no priming event and no event id is sent. Proof: the Rust SDK, tower.rs stateless_sse_response |
| T-31 | 2025-11-25 | MAY | …the server MAY close the *connection* (without terminating the *SSE stream*) at any time in order to avoid holding a long-lived connection. | n/a | No event ids are sent, so the server does not close and resume. |
| T-32 | 2025-11-25 | SHOULD | If the server does close the *connection* prior to terminating the *SSE stream*, it SHOULD send an SSE event with a standard `retry` field before … | n/a | The server never closes a connection before ending its stream. |
| T-33 | 2025-11-25 | SHOULD | The SSE stream SHOULD eventually include a JSON-RPC *response* for the JSON-RPC *request* sent in the POST body. | met | Each stream ends with the response; tool calls have deadlines. A cancelled call has none. Proof: the Rust SDK, transport.rs OneshotTransport |
| T-34 | 2025-11-25 | MAY | The server MAY send JSON-RPC *requests* and *notifications* before sending the JSON-RPC *response*. | met | Only progress notifications are sent; never requests. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| T-35 | 2025-11-25 | SHOULD | These messages SHOULD relate to the originating client *request*. | met | Progress carries the request's progress token. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| T-36 | 2025-11-25 | SHOULD | After the JSON-RPC *response* has been sent, the server SHOULD terminate the SSE stream. | met | The one-shot transport closes after the response. Proof: the Rust SDK, transport.rs |
| T-37 | 2025-11-25 | SHOULD NOT | Disconnection SHOULD NOT be interpreted as the client cancelling its request. | not met | A closed connection cancels the call at every revision. The `2026-07-28` text requires that; the `2025-11-25` text advises against it. Proof: the Rust SDK, tower.rs disconnect_guard and :1740 CancelOnDisconnect |
| T-38 | 2025-11-25 | MAY | To avoid message loss due to disconnection, the server MAY make the stream resumable. | n/a | Not used: streams are not resumable. |
| T-76 | 2025-11-25 | MUST | The server MUST either return `Content-Type: text/event-stream` in response to this HTTP GET, or else return HTTP 405 Method Not Allowed | met | 405 with Allow: POST. Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-77 | 2025-11-25 | MAY | The server MAY send JSON-RPC *requests* and *notifications* on the stream. | n/a | No GET stream is offered (405). |
| T-78 | 2025-11-25 | SHOULD | These messages SHOULD be unrelated to any concurrently-running JSON-RPC *request* from the client. | n/a | No GET stream. |
| T-79 | 2025-11-25 | MUST NOT | The server MUST NOT send a JSON-RPC *response* on the stream unless resuming a stream associated with a previous client request. | n/a | No GET stream. |
| T-80 | 2025-11-25 | SHOULD | If the server closes the *connection* without terminating the *stream*, it SHOULD follow the same polling behavior as described for POST requests … | n/a | No GET stream. |
| T-81 | 2025-11-25 | MUST | The server MUST send each of its JSON-RPC messages on only one of the connected streams; that is, it MUST NOT broadcast the same message across … | met | Each request has its own one-shot channel; there is no shared or broadcast stream. Proof: the Rust SDK, tower.rs one OneshotTransport per request |
| T-82 | 2025-11-25 | MAY | Servers MAY attach an `id` field to their SSE events | n/a | Not used: no event ids. |
| T-83 | 2025-11-25 | MUST | If present, the ID MUST be globally unique across all streams within that session | n/a | No event ids are sent. |
| T-84 | 2025-11-25 | SHOULD | Event IDs SHOULD encode sufficient information to identify the originating stream | n/a | No event ids are sent. |
| T-85 | 2025-11-25 | MAY | The server MAY use this header to replay messages that would have been sent after the last event ID, *on the stream that was disconnected* | n/a | No resumption. |
| T-86 | 2025-11-25 | MUST NOT | The server MUST NOT replay messages that would have been delivered on a different stream. | n/a | No replay at all. |
| T-87 | 2025-11-25 | MAY | A server using the Streamable HTTP transport MAY assign a session ID at initialization time | n/a | Not used: stateless, no session id. Proof: `no_answer_carries_a_session_id` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-88 | 2025-11-25 | SHOULD | The session ID SHOULD be globally unique and cryptographically secure | n/a | No session ids. |
| T-89 | 2025-11-25 | MUST | The session ID MUST only contain visible ASCII characters (ranging from 0x21 to 0x7E). | n/a | No session ids. |
| T-90 | 2025-11-25 | SHOULD | Servers that require a session ID SHOULD respond to requests without an `MCP-Session-Id` header (other than initialization) with HTTP 400 Bad Request. | n/a | No session is required. |
| T-91 | 2025-11-25 | MUST | The server MAY terminate the session at any time, after which it MUST respond to requests containing that session ID with HTTP 404 Not Found. | n/a | No sessions exist. |
| T-92 | 2025-11-25 | MAY | The server MAY respond to this request with HTTP 405 Method Not Allowed, indicating that the server does not allow clients to terminate sessions. | met | Used: DELETE is 405. Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-93 | 2025-11-25 | SHOULD | …if the server does *not* receive an `MCP-Protocol-Version` header, and has no other way to identify the version, the server SHOULD assume protocol … | met | A missing header and body version default to 2025-03-26. Proof: the Rust SDK, tower.rs |
| T-94 | 2025-11-25 | MUST | If the server receives a request with an invalid or unsupported `MCP-Protocol-Version`, it MUST respond with `400 Bad Request`. | in part | Refused with 400, except an `initialize` whose header repeats the unknown version of its body: that one is negotiated down. Read from the SDK's code, not run. Proof: the Rust SDK, tower.rs |
| T-M04 | 2025-11-25 | MAY | The server MAY terminate the SSE stream if the session expires. | n/a | No sessions exist (legacy_session_mode is false). Proof: `crates/tn-mcp-remote/src/serve.rs` serve_until: http.legacy_session_mode = false |
| T-M05 | 2025-11-25 | MAY | The server MAY close the SSE stream at any time. | n/a | No GET stream is offered (405). Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |

### `basic/transports/index`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| T-02 | 2026-07-28 | MUST | A binding MUST deliver client-sent *requests* and *notifications* to the server, and server-sent *responses* and *notifications* to the client. | met | Both transports carry them; discover, initialize, list and call work end to end. Proof: `a_modern_client_discovers_and_calls_over_http` in `tests/conformance/tests/remote_lifecycle.rs` |
| T-03 | 2026-07-28 | MAY | Clients and servers MAY implement additional custom transport mechanisms to suit their specific needs. | n/a | Only stdio and Streamable HTTP are offered (same freedom in 2025-11-25). |
| T-04 | 2026-07-28 | MUST | Implementers who choose to support custom transports MUST preserve the JSON-RPC message format, the message patterns, and the per-request metadata … | n/a | No custom transport. |
| T-05 | 2026-07-28 | SHOULD | Custom transports SHOULD document their connection establishment, message framing, and cancellation patterns to aid interoperability. | n/a | No custom transport. |
| T-06 | 2026-07-28 | SHOULD | Custom transports that run over a reliable bidirectional byte stream (e.g., Unix domain sockets or TCP) SHOULD reuse the stdio framing | n/a | No custom transport; sockets handed in as stdin/stdout are still stdio with the same framing. |

### `basic/transports/stdio`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| T-09 | both | MUST NOT | Messages are delimited by newlines, and MUST NOT contain embedded newlines. | met | The codec writes compact serde_json (newlines escaped) then one newline; the test parses one JSON per line. Proof: `pipes_are_served_and_the_log_says_which_handles_are_in_use` in `servers/tn-environnement-mcp/tests/standard_streams.rs` |
| T-10 | both | MAY | The server MAY write UTF-8 strings to `stderr` for any logging purposes including informational, debug, and error messages. | met | Used: all logs go to standard error. Proof: `crates/tn-observability/src/logging.rs` |
| T-11 | both | MUST NOT | The server MUST NOT write anything to its `stdout` that is not a valid MCP message. | met | A source scan forbids other stdout writers; --version/--help print text but exit without serving. Proof: `nothing_but_the_protocol_writes_to_standard_output` in `tests/conformance/tests/stdio_hygiene.rs` |
| T-12 | 2026-07-28 | SHOULD | Custom transports built on such streams SHOULD reuse this framing and the message rules on this page … | n/a | No custom transport. |
| T-13 | 2026-07-28 | MUST NOT | The server MUST NOT write JSON-RPC *requests* to `stdout`. | met | No sampling, elicitation or roots request is sent; the test rejects such calls in the source. Proof: `the_capability_register_matches_what_is_declared_and_called` in `tests/conformance/tests/protocol.rs` |
| T-14 | 2026-07-28 | SHOULD | Servers SHOULD stop work on a cancelled request as soon as practical and MUST NOT send any further messages for it. | met | SHOULD half: notifications/cancelled drops the running call. Proof: `a_call_the_client_cancels_is_dropped` in `tests/conformance/tests/instrumentation.rs` |
| T-15 | 2026-07-28 | MUST NOT | Servers SHOULD stop work on a cancelled request as soon as practical and MUST NOT send any further messages for it. | met | MUST NOT half: The SDK stops progress and drops the response for a cancelled id. No test asserts the silence. Proof: the Rust SDK, service.rs (response dropped) and :2219 (progress cancelled) |
| T-16 | 2026-07-28 | SHOULD | Servers SHOULD exit promptly when their standard input is closed or reads return end-of-file. | in part | With nothing owed a program stops at once: 0.00 s measured. With requests read and not yet answered it writes their answers first. Proof: `crates/tn-mcp-remote/src/owed.rs` (module rules) and NO_ANSWER_FOR |
| T-17 | 2026-07-28 | MAY | The server MAY initiate shutdown by closing its output stream to the client and exiting. | n/a | The programs do not start a stdio shutdown; they stop when input ends or on a signal. |

### `basic/transports/streamable-http`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| T-18 | 2026-07-28 | MUST | The server MUST provide a single HTTP endpoint path (hereafter referred to as the MCP endpoint) that supports POST. | met | One /mcp endpoint; other paths are 404 except the two probes. Proof: `a_call_is_served_without_any_earlier_request` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-20 | both | MUST | Servers MUST validate the `Origin` header on all incoming connections to prevent DNS rebinding attacks | met | Checked on /mcp even with an empty list; own loopback origin allowed (ADR-0019). The /healthz and /readyz probes are not checked. Proof: `an_origin_nobody_listed_is_refused_with_403` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-21 | both | MUST | If the `Origin` header is present and invalid, servers MUST respond with HTTP 403 Forbidden. | met | A repeated `Origin`, or one the allowlist does not hold, is refused with 403 before the token is read, so the answer is the same with a valid token, a wrong one or none. A request from the server's own loopback address is the exception (ADR-0019). Proof: `a_disallowed_origin_is_403_whatever_the_token_and_charges_no_rate_limit` in `crates/tn-mcp-remote/tests/edge.rs`; `a_repeated_origin_is_403_without_a_token` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-22 | both | SHOULD | When running locally, servers SHOULD bind only to localhost (127.0.0.1) rather than all network interfaces (0.0.0.0). | met | Default bind is 127.0.0.1:8080; the Dockerfile sets 0.0.0.0 for container use. Proof: `the_default_bind_is_loopback` in `crates/tn-mcp-remote/src/config.rs` |
| T-23 | both | SHOULD | Servers SHOULD implement proper authentication for all connections. | met | Bearer token required on /mcp; probes answer status only without one. Proof: `an_unauthenticated_request_never_reaches_the_tool_surface` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-24 | 2026-07-28 | MUST | If the server accepts it, the server MUST return HTTP status code `202 Accepted` with no body. | met | The stateless path answers an accepted notification with an empty 202. No repo test asserts it. Proof: the Rust SDK, tower.rs |
| T-25 | 2026-07-28 | MUST | If the server cannot accept it, it MUST return an HTTP error status code (e.g., `400 Bad Request`). | met | Bad headers, type, token or body give 4xx. No test sends a refused notification. Proof: the Rust SDK, tower.rs (version header check for notifications); `crates/tn-mcp-remote/src/serve.rs` route() |
| T-26 | 2026-07-28 | MUST | If the body is a JSON-RPC *request*, the server MUST return either Content-Type: application/json (a single JSON object) or Content-Type … | met | A request that is served is answered as JSON or as an event stream. A refusal the SDK writes as plain text (an unknown version header, 405, 406, 415, a disallowed `Host`) leaves the edge as a JSON-RPC error with `Content-Type: application/json`. Proof: `an_accept_header_without_the_event_stream_is_a_406_json_rpc_error` in `crates/tn-mcp-remote/tests/wire.rs`; `a_body_that_is_not_declared_json_is_a_415_json_rpc_error` in `crates/tn-mcp-remote/tests/wire.rs`; `an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-39 | 2026-07-28 | MAY | The server MAY send JSON-RPC *notifications* — for example, `notifications/progress` or `notifications/message` — before the final response. | met | Used for progress only; no log messages. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| T-40 | 2026-07-28 | MUST | These notifications MUST relate to the originating client request. | met | Progress carries the request token and travels on that request's stream. Proof: `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` |
| T-41 | 2026-07-28 | MUST NOT | The server MUST NOT send independent JSON-RPC *requests* on this stream. | met | The servers send no server-to-client requests. Proof: `the_capability_register_matches_what_is_declared_and_called` in `tests/conformance/tests/protocol.rs` |
| T-42 | 2026-07-28 | SHOULD | The final JSON-RPC *response* SHOULD terminate the stream. | met | The one-shot transport closes after the response. Proof: the Rust SDK, transport.rs |
| T-43 | 2026-07-28 | SHOULD | When initiating an SSE stream, servers SHOULD include the `X-Accel-Buffering: no` header in the HTTP response. | met | The SDK sets it on every SSE response. No repo test asserts it. Proof: the Rust SDK, transport/common/server_side_http.rs |
| T-44 | 2026-07-28 | MUST | Closing the SSE response stream MUST be treated by the server as cancellation of that request. | met | Disconnect cancels the call (test closes before the first message; the SSE case is CancelOnDisconnect). Proof: `closing_the_connection_cancels_a_call_that_has_not_answered` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-45 | 2026-07-28 | SHOULD | The server SHOULD stop work on the cancelled request as soon as practical and MUST NOT send any further messages for it. | met | SHOULD half: the running call is cancelled. Proof: `closing_the_connection_cancels_a_call_that_has_not_answered` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-46 | 2026-07-28 | MUST NOT | The server SHOULD stop work on the cancelled request as soon as practical and MUST NOT send any further messages for it. | met | MUST NOT half: the connection is closed and no other stream exists. Proof: the Rust SDK, tower.rs CancelOnDisconnect |
| T-47 | 2026-07-28 | MUST | If the values do not match, the server MUST reject the request with `400 Bad Request` and a `HeaderMismatch` JSON-RPC error | met | 400 and -32020. Proof: `a_version_header_that_contradicts_the_body_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-48 | 2026-07-28 | MUST | If the server does not implement the requested protocol version, it MUST respond with `400 Bad Request` and an `UnsupportedProtocolVersionError` … | met | `-32022` with the supported list and status 400, whether the version is named in `_meta` or in the HTTP header alone. Proof: `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-49 | 2026-07-28 | MUST | If the server does not implement the requested RPC method, it MUST respond with 404 Not Found and a JSON-RPC error with code -32601 (Method not … | met | Modern requests get 404 with -32601; legacy ones keep 200 per their revision. Proof: `an_unknown_method_is_32601_naming_the_method_and_status_200_or_404` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-50 | 2026-07-28 | MAY | A server that supports clients implementing protocol versions earlier than `2025-06-18` MAY treat a request that omits the header as protocol version … | met | Used: older revisions are served and a missing header is read as 2025-03-26. Proof: the Rust SDK, tower.rs |
| T-51 | 2026-07-28 | MUST | A server that does not support such clients MUST reject a request without the header per Server Validation. | n/a | The servers do support pre-2025-06-18 clients (2024-11-05, 2025-03-26). |
| T-52 | 2026-07-28 | MUST | These headers are REQUIRED for compliance. | met | Modern requests lacking Mcp-Method or a required Mcp-Name get -32020. The repo test covers only Mcp-Method; missing Mcp-Name is enforced in the SDK code and no repo test sends that case. Proof: the Rust SDK, transport/common/mcp_headers.rs validate_request_headers; `a_modern_request_without_the_method_header_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-53 | 2026-07-28 | MUST NOT | MUST NOT be empty | n/a | No tool schema carries x-mcp-header. |
| T-54 | 2026-07-28 | MUST | MUST match HTTP field-name token syntax (`1*tchar`, RFC 9110 Section 5.1) | n/a | No tool schema carries x-mcp-header. |
| T-55 | 2026-07-28 | MUST NOT | MUST NOT contain control characters, including carriage return (CR, `\r`) or line feed (LF, `\n`) | n/a | No tool schema carries x-mcp-header. |
| T-56 | 2026-07-28 | MUST | MUST be case-insensitively unique among all `x-mcp-header` values in the `inputSchema` | n/a | No tool schema carries x-mcp-header. |
| T-57 | 2026-07-28 | MUST | MUST only be applied to parameters with primitive types (integer, string, boolean). | n/a | No tool schema carries x-mcp-header. |
| T-58 | 2026-07-28 | MUST | Integer values MUST be within the safe range for JavaScript | n/a | No tool schema carries x-mcp-header. |
| T-59 | 2026-07-28 | MUST | MUST only be applied to properties that are *statically reachable* from the schema root | n/a | No tool schema carries x-mcp-header. |
| T-60 | 2026-07-28 | MUST | Servers and intermediaries that need to inspect these values MUST decode them accordingly. | met | The SDK Base64-decodes Mcp-Name before use. No repo test sends an encoded name. Proof: the Rust SDK, transport/common/mcp_headers.rs decode_header_value, validate_request_headers |
| T-61 | 2026-07-28 | MUST | In particular, servers MUST decode an encoded `Mcp-Name` or `Mcp-Param-{Name}` value before comparing it to the corresponding request body value | met | Mcp-Name is decoded before comparison; no Mcp-Param headers are declared. Untested in the repo. Proof: the Rust SDK, transport/common/mcp_headers.rs validate_request_headers |
| T-62 | 2026-07-28 | MUST | Servers MUST reject requests with a recognized `Mcp-Param-{Name}` header that contains invalid characters | n/a | No Mcp-Param header is recognised: no tool declares x-mcp-header. |
| T-63 | 2026-07-28 | MUST | Any server that processes the message body MUST validate that encoded header values, after decoding if Base64-encoded, match the corresponding values … | met | Holds for Mcp-Name; there are no Mcp-Param headers. Proof: the Rust SDK, tower.rs validate_standard_headers |
| T-64 | 2026-07-28 | MUST | Servers MUST reject requests with a `400 Bad Request` HTTP status and JSON-RPC error code `-32020` (`HeaderMismatch`) if any validation fails. | met | Mismatched or missing standard headers give 400 -32020 (for a malformed version header see the Server Validation row). Proof: `a_method_header_that_contradicts_the_body_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-65 | 2026-07-28 | MUST | Client omits header but value is in body \| Non-conforming client \| Server MUST reject the request | n/a | The table (also: MUST validate, MUST NOT expect the header) is about Mcp-Param headers; none declared. |
| T-66 | 2026-07-28 | MUST | Clients and servers MUST use case-insensitive comparisons for header names. | met | Headers live in http::HeaderMap, which ignores case; values are compared case-sensitively. Proof: `crates/tn-mcp-remote/src/serve.rs` route(); the Rust SDK, mcp_headers.rs header_str |
| T-67 | 2026-07-28 | MUST | Servers that process the request body MUST reject requests where the values specified in the headers do not match the corresponding values in the … | met | Enforced for 2026-07-28 requests. Older-revision requests are not checked for Mcp-Method outside initialize (not defined there). Proof: `a_method_header_that_contradicts_the_body_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-68 | 2026-07-28 | SHOULD | When validating integer parameter values, servers SHOULD compare the header value and the body value numerically rather than as strings | n/a | No Mcp-Param integer parameters (the SDK would compare numerically). |
| T-69 | 2026-07-28 | MUST | When rejecting a request due to header validation failure, servers MUST return HTTP status `400 Bad Request` and MUST include a JSON-RPC error … | met | A missing or contradicting header gets `-32020` with status 400, and so does an `MCP-Protocol-Version` value that is not text. A version the server does not speak gets the more specific `-32022`, also with 400. Proof: `a_modern_request_without_the_method_header_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `a_version_header_that_contradicts_the_body_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `a_version_header_that_is_not_text_is_32020_with_status_400` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-70 | 2026-07-28 | MUST | For headers that permit the Base64 sentinel encoding (`Mcp-Name` and `Mcp-Param-{Name}`), servers MUST decode encoded values before comparing them to … | met | Same the SDK decode step; untested in the repo. Proof: the Rust SDK, transport/common/mcp_headers.rs validate_request_headers |
| T-71 | 2026-07-28 | SHOULD | HTTP GET or DELETE to the MCP endpoint: respond with `405 Method Not Allowed`. | n/a | Binds servers supporting only this revision; these serve older ones too. Behaviour matches anyway: both are 405. Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-72 | 2026-07-28 | SHOULD | An `Mcp-Session-Id` header on a request: ignore it, and do not mint or echo session IDs. | n/a | Binds single-revision servers. Behaviour matches anyway: ignored, never minted. Proof: `a_session_id_the_client_supplies_is_ignored` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-73 | 2026-07-28 | SHOULD | A `Last-Event-ID` header: ignore it; streams are not resumable. | n/a | Binds single-revision servers. No event store exists, so nothing is replayed. |
| T-74 | 2026-07-28 | SHOULD NOT | New implementations SHOULD NOT adopt it | met | Only Streamable HTTP and stdio; GET opens no SSE endpoint. Proof: `get_and_delete_on_the_endpoint_are_405` in `crates/tn-mcp-remote/tests/wire.rs` |
| T-75 | 2026-07-28 | SHOULD | existing implementations SHOULD migrate to Streamable HTTP | met | Streamable HTTP is the only HTTP transport. Proof: `crates/tn-mcp-remote/src/serve.rs` |
| T-M01 | 2026-07-28 | MAY | MCP servers MAY designate specific tool parameters to be mirrored into HTTP headers using an `x-mcp-header` extension property in the parameter's … | n/a | Option not used: no tool schema carries x-mcp-header. Proof: `tests/conformance/golden` (no x-mcp-header in the recorded tool schemas, or anywhere under crates/ and servers/) |
| T-M02 | 2026-07-28 | MUST | Intermediate servers that do not recognize an `Mcp-Param-{Name}` header MUST forward it and otherwise ignore it, as required by the HTTP Semantics … | n/a | Binds intermediaries; these programs are origin servers and forward no client headers to portals. |
| T-M03 | both | MAY | The HTTP response body MAY comprise a JSON-RPC *error response* that has no `id`. | met | Used. An `Origin` that the allowlist refuses gets a JSON-RPC error whose id is null. A repeated `Origin` keeps its own JSON body, which is not JSON-RPC. Proof: `a_disallowed_origin_is_403_whatever_the_token_and_charges_no_rate_limit` in `crates/tn-mcp-remote/tests/edge.rs` |

### `basic/authorization/index`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| T-95 | 2026-07-28 | SHOULD | Implementations using an HTTP-based transport SHOULD conform to this specification. | not met | The same statement on the authorization page: static bearer tokens, not OAuth 2.1. Proof: [ADR-0007-remote-edge-identity-and-authorisation.md](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md), decision 4 |
| T-96 | 2026-07-28 | SHOULD NOT | Implementations using an STDIO transport SHOULD NOT follow this specification, and instead retrieve credentials from the environment. | met | Stdio runs no auth flow and reads no token; portals are keyless. Proof: `crates/tn-mcp-remote/src/runtime.rs` run(): remote config read only for Transport::Http |
| T-97 | 2026-07-28 | MUST | Implementations using alternative transports MUST follow established security best practices for their protocol. | n/a | No alternative transport. |
| T-98 | 2026-07-28 | MUST | MCP servers MUST implement OAuth 2.0 Protected Resource Metadata (RFC9728). | not met | No protected-resource metadata is served, and the 401 names none. Proof: [ADR-0007-remote-edge-identity-and-authorisation.md](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md), decision 4 |
| T-99 | 2026-07-28 | MUST | Implementations MUST follow the normative discovery requirements defined in Authorization Server Discovery | not met | No authorization-server discovery. Proof: [ADR-0007-remote-edge-identity-and-authorisation.md](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md), decision 4 |
| T-100 | 2026-07-28 | SHOULD | MCP servers SHOULD include a `scope` parameter in the `WWW-Authenticate` header | n/a | No scopes exist; the challenge is Bearer realm="mcp". |
| T-101 | 2026-07-28 | MAY | The scopes included in the `WWW-Authenticate` challenge MAY match `scopes_supported`, be a subset or superset of it … | n/a | No scopes. |
| T-102 | 2026-07-28 | SHOULD | Servers SHOULD strive for consistency in how they construct scope sets | n/a | No scopes. |
| T-103 | 2026-07-28 | SHOULD | implementations SHOULD accept uppercase scheme and host components for robustness and interoperability. | n/a | No resource indicator or canonical URI is processed. |
| T-104 | 2026-07-28 | SHOULD | implementations SHOULD consistently use the form without the trailing slash | n/a | No canonical resource URI is published. |
| T-105 | 2026-07-28 | MUST NOT | Access tokens MUST NOT be included in the URI query string | met | The server reads the token only from the Authorization header. Proof: `crates/tn-mcp-remote/src/serve.rs` route(): http::header::AUTHORIZATION only |
| T-106 | 2026-07-28 | MUST | Access token handling when making requests to MCP servers MUST conform to the requirements defined in OAuth 2.1 Section 5 "Resource Requests" | in part | The bearer header is checked on every request. The tokens are configured strings, not OAuth access tokens. Proof: `a_correct_token_gets_through_to_the_protocol` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-107 | 2026-07-28 | MUST | MCP servers, acting in their role as an OAuth 2.1 resource server, MUST validate access tokens as described in OAuth 2.1 Section 5.2 | in part | Each request's token is compared with the configured ones in constant time. No expiry or scope exists to check. Proof: `crates/tn-mcp-remote/src/auth.rs` |
| T-108 | 2026-07-28 | MUST | MCP servers MUST validate that access tokens were issued specifically for them as the intended audience | not met | No audience is read: a token is a configured string. Proof: `crates/tn-mcp-remote/src/auth.rs` |
| T-109 | 2026-07-28 | MUST | If validation fails, servers MUST respond according to OAuth 2.1 Section 5.3 error handling requirements. | in part | A wrong token gets 401 with `WWW-Authenticate: Bearer realm="mcp"`, without `error="invalid_token"`. Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-110 | 2026-07-28 | MUST | Invalid or expired tokens MUST receive an HTTP 401 response. | met | Wrong or removed tokens get 401 (static tokens have no expiry). Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-111 | 2026-07-28 | MUST | MCP servers MUST only accept tokens that are valid for use with their own resources. | met | Only tokens configured for this server process are accepted. Proof: `crates/tn-mcp-remote/src/auth.rs` |
| T-112 | 2026-07-28 | MUST NOT | MCP servers MUST NOT accept or transit any other tokens. | met | Others get 401. The caller's token stays at the edge; portals are keyless (no forwarding found). Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-113 | 2026-07-28 | SHOULD NOT | MCP Servers (Protected Resources) SHOULD NOT include `offline_access` in `WWW-Authenticate` scope or Protected Resource Metadata `scopes_supported` | met | The challenge is Bearer realm="mcp" only; no metadata is published. Proof: `an_unauthenticated_request_never_reaches_the_tool_surface` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-114 | 2026-07-28 | MUST | Servers MUST return appropriate HTTP status codes for authorization errors: | in part | A missing or wrong token gets 401. A malformed `Authorization` header also gets 401, where the specification's table says 400. No scopes exist, so no 403 for them. Proof: `a_malformed_authorization_header_is_refused_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs` |
| T-115 | 2026-07-28 | SHOULD | When a client makes a request with an access token with insufficient scope during runtime operations, the server SHOULD respond with: | n/a | No scopes: every valid token may call every tool. |
| T-116 | 2026-07-28 | SHOULD | servers SHOULD include the scopes needed to satisfy the current operation in the `scope` parameter | n/a | No scopes. |
| T-117 | 2026-07-28 | SHOULD | servers SHOULD include all scopes required for the current operation in a single challenge. | n/a | No scopes. |
| T-118 | 2026-07-28 | SHOULD | Servers SHOULD be consistent in their scope inclusion strategy to provide predictable behavior for clients. | n/a | No scopes. |
| T-119 | 2026-07-28 | SHOULD | Servers SHOULD consider the user experience impact when determining which scopes to include in the response | n/a | No scopes. |
| T-120 | 2026-07-28 | MUST | Servers MUST account for scope hierarchies, where a broader scope implies narrower ones, when deciding whether a token is sufficient for an operation. | n/a | No scopes. |
| T-121 | 2026-07-28 | MUST | Implementations of this specification MUST follow the normative security requirements in Security Considerations | n/a | The servers do not implement the OAuth specification (ADR-0007). |

### `server/tools`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/tools) · [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| F-01 | both | MUST | Servers that support tools MUST declare the `tools` capability: | met | All eight declare tools without listChanged: every server's get_info goes through ServerIdentity, which enables tools in both branches. Proof: `crates/tn-mcp-common/src/identity.rs`; ServerIdentity::new in tn-ckan-server/src/server.rs, tn-ins-client/src/server.rs, tn-html-crawl environnement_server.rs and interieur_server.rs |
| F-02 | 2026-07-28 | MUST | Servers that declare the `tools` capability MUST respond to `tools/list` requests with the set of tools currently available to the requesting client. | met | tools/list returns the compiled-in list on all four server types, checked over a connection at 2026-07-28 and 2025-06-18. Proof: `the_served_tool_list_is_the_certified_one` in `tests/conformance/tests/client_simulation.rs` |
| F-03 | 2026-07-28 | MUST NOT | This set MAY be empty and MAY change over time (see List Changed Notification), but MUST NOT vary per-connection or as a side effect of other … | met | The list is built once per process and shared; it takes nothing from the request or connection. Proof: `crates/tn-ckan-server/src/server.rs` list_tools and advertised_tools; `crates/tn-mcp-common/src/surface.rs` the_advertised_tools_are_built_once_and_shared_by_every_clone |
| F-04 | 2026-07-28 | SHOULD | Servers SHOULD return tools in a deterministic order (i.e., the same ordering across requests when the underlying set of tools has not changed). | met | The SDK's list_all sorts by name and every server serves that order. Proof: the Rust SDK, handler/server/router/tool.rs; `crates/tn-ckan-server/src/server.rs` tool_router_surface |
| F-05 | 2026-07-28 | SHOULD | When the list of available tools changes, servers that declared the `listChanged` capability SHOULD send a notification to clients that have opened a … | n/a | listChanged is not declared; the list cannot change while a process runs. |
| F-06 | 2025-11-25 | SHOULD | When the list of available tools changes, servers that declared the `listChanged` capability SHOULD send a notification: | n/a | listChanged is not declared. |
| F-07 | both | MUST | `inputSchema`: … MUST be a valid JSON Schema object (not `null`) | met | Every tool's input schema is an object schema; the recorded Inspector run found no schema error. Proof: `every_tool_declares_both_schemas` in `tests/conformance/tests/protocol.rs` |
| F-08 | both | SHOULD | `{ "type": "object", "additionalProperties": false }` - Recommended: explicitly accepts only empty objects | met | No-parameter tools use the closed form (golden schemas); every input root is closed. Proof: `every_input_schema_is_closed_and_uses_only_standard_keywords` in `tests/conformance/tests/client_portability.rs` |
| F-09 | both | SHOULD | Tool names SHOULD be between 1 and 128 characters in length (inclusive). | met | Test holds names non-empty and at most 64. Proof: `every_tool_name_is_a_plain_identifier_within_sixty_four_characters` in `tests/conformance/tests/client_portability.rs` |
| F-10 | both | SHOULD | Tool names SHOULD be considered case-sensitive. | met | Tools are looked up by exact name in the router; no case folding. Proof: `crates/tn-mcp-common/src/instrument.rs` dispatch_admitted: router.get(&tool) |
| F-11 | both | SHOULD | The following SHOULD be the only allowed characters: uppercase and lowercase ASCII letters (A-Z, a-z), digits (0-9), underscore (_), hyphen (-), and … | met | Names are lower-case letters, digits and underscore only. Proof: `every_tool_name_is_a_plain_identifier_within_sixty_four_characters` in `tests/conformance/tests/client_portability.rs` |
| F-12 | both | SHOULD NOT | Tool names SHOULD NOT contain spaces, commas, or other special characters. | met | Same character rule. Proof: `every_tool_name_is_lowercase_snake_case` in `tests/conformance/tests/protocol.rs` |
| F-13 | both | SHOULD | Tool names SHOULD be unique within a server. | met | The router keys tools by name, so a list cannot hold two; golden schemas show no duplicate. Proof: the Rust SDK, handler/server/router/tool.rs list_all over a name-keyed map; `tests/conformance/golden/tool-schemas/` |
| F-14 | 2026-07-28 | MUST NOT | `x-mcp-header` values … MUST NOT be empty | n/a | No tool schema uses x-mcp-header. |
| F-15 | 2026-07-28 | MUST | MUST match HTTP field-name token syntax (`1*tchar`, RFC 9110 Section 5.1) | n/a | No tool schema uses x-mcp-header. |
| F-16 | 2026-07-28 | MUST NOT | MUST NOT contain control characters, including carriage return (CR, `\r`) or line feed (LF, `\n`) | n/a | No tool schema uses x-mcp-header. |
| F-17 | 2026-07-28 | MUST | MUST be case-insensitively unique among all `x-mcp-header` values in the `inputSchema` | n/a | No tool schema uses x-mcp-header. |
| F-18 | 2026-07-28 | MUST | MUST only be applied to parameters with primitive types (integer, string, boolean). Parameters with type `number` are not permitted. Integer values … | n/a | No tool schema uses x-mcp-header. |
| F-19 | 2026-07-28 | MUST | MUST only be applied to properties that are statically reachable from the schema root, as defined in Custom Headers from Tool Parameters … | n/a | No tool schema uses x-mcp-header. |
| F-20 | 2026-07-28 | SHOULD NOT | Server developers SHOULD NOT mark sensitive parameters (passwords, API keys, tokens, PII) with `x-mcp-header`, as header values are visible to … | n/a | No parameter is marked with x-mcp-header. |
| F-21 | both | SHOULD | Servers that use embedded resources SHOULD implement the `resources` capability: | n/a | No tool returns embedded resources. |
| F-22 | both | SHOULD | For backwards compatibility, a tool that returns structured content SHOULD also return the serialized JSON in a TextContent block. | met | Every tool returns Json&lt;T>, which the SDK turns into structuredContent plus a text block holding the same JSON. Proof: the Rust SDK, model.rs CallToolResult::structured; the Rust SDK, handler/server/wrapper/json.rs; Result&lt;Json&lt;..>> handlers in the four server files |
| F-23 | both | MUST | Servers MUST provide structured results that conform to this schema. | met | Every served tool has a structured result checked against the output schema that the same connection lists, through the real handler. A guard fails when a served tool has no such check. Proof: `every_structured_result_validates_against_its_output_schema` in `tests/conformance/tests/perf_harness/output_schema.rs`; `the_tools_without_a_recording_return_results_that_match_their_output_schema` in `tests/conformance/tests/perf_harness/output_schema_rest.rs`; `every_served_tool_has_a_structured_result_checked_against_its_schema` in `tests/conformance/tests/perf_harness/output_schema_rest.rs` |
| F-24 | both | MUST | Servers MUST: Validate all tool inputs | met | Unknown arguments, sizes, ranges and types are refused or clamped before the tool runs. Proof: `an_argument_the_tool_does_not_take_is_refused_by_name` in `tests/conformance/tests/client_simulation.rs`; `only_a_count_is_clamped_and_every_other_bound_refuses` in `crates/tn-mcp-common/src/instrument.rs` |
| F-25 | both | MUST | Servers MUST: … Implement proper access controls | met | HTTP needs a bearer token and passes Origin checks; tools only read public data; stdio is a local process. Proof: `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs`; `no_code_in_this_family_can_write_to_a_portal` in `tests/conformance/tests/read_only.rs` |
| F-26 | both | MUST | Servers MUST: … Rate limit tool invocations | met | Over HTTP each caller has its own rate limit. Over stdio tool calls pass a token bucket, 100 at once and then 50 a second unless set otherwise, and a call past it is refused before the tool runs (ADR-0020). Proof: `a_caller_over_its_own_rate_is_refused_by_its_own_bucket_and_counted` in `crates/tn-mcp-remote/src/limits.rs`; `the_burst_is_served_the_next_call_is_refused_and_tokens_come_back_at_the_rate` in `crates/tn-mcp-common/src/admission.rs`; `over_stdio_a_call_over_the_rate_is_refused_like_one_over_the_cap` in `servers/tn-opendata-mcp/tests/call_rate.rs` |
| F-27 | both | MUST | Servers MUST: … Sanitize tool outputs | met | Portal text is cleaned in tools and errors, and dispatch scrubs hidden characters from every result. Proof: `every_tool_that_returns_portal_text_cleans_it` in `tests/conformance/tests/sanitisation.rs`; `every_string_and_key_is_scrubbed` in `crates/tn-mcp-common/src/backstop.rs` |

### `server/resources`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/resources) · [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/resources)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| F-28 | both | MUST | Servers that support resources MUST declare the `resources` capability: | met | Five of the eight programs list the preview page, and each declares resources with no option; the other three do not. Proof: `resources_are_declared_bare_and_only_beside_the_previewed_tool` in `tests/conformance/tests/table_preview.rs` |
| F-29 | 2026-07-28 | MUST | Servers that declare the `resources` capability MUST respond to `resources/list` requests with the set of resources currently available to the … | met | resources/list returns the one page at every revision. Proof: `a_client_is_served_the_one_page_and_nothing_else` in `tests/conformance/tests/table_preview.rs` |
| F-30 | 2026-07-28 | MUST NOT | This set MAY be empty and MAY change over time (see List Changed Notification), but MUST NOT vary per-connection or as a side effect of other … | met | The list is a constant built from compiled-in values. Proof: `crates/tn-ckan-server/src/widget.rs` resource_list |
| F-31 | 2026-07-28 | SHOULD | When the list of available resources changes, servers that declared the `listChanged` capability SHOULD send a notification to clients that have … | n/a | listChanged is not declared. |
| F-32 | 2025-11-25 | SHOULD | When the list of available resources changes, servers that declared the `listChanged` capability SHOULD send a notification: | n/a | listChanged is not declared. |
| F-33 | both | SHOULD | Servers SHOULD use this scheme only when the client is able to fetch and load the resource directly from the web on its own … | n/a | No https:// resource is served; the one resource uses ui://. Proof: `crates/tn-ckan-server/src/widget.rs` TABLE_PREVIEW_URI |
| F-34 | both | SHOULD | For other use cases, servers SHOULD prefer to use another URI scheme, or define a custom one, even if the server will itself be downloading resource … | met | The page is read through the server and uses the ui:// scheme. Proof: `crates/tn-ckan-server/src/widget.rs` TABLE_PREVIEW_URI |
| F-35 | both | MUST | Custom URI schemes MUST be in accordance with RFC3986 … | met | ui://tn-gov-data/table-preview.html is a well-formed RFC 3986 URI. Proof: `crates/tn-ckan-server/src/widget.rs` TABLE_PREVIEW_URI |
| F-36 | 2026-07-28 | MUST | If the requested resource does not exist, servers MUST return a JSON-RPC error with code `-32602` (Invalid Params). | met | The SDK maps -32002 to -32602 for 2026-07-28 requests; the recorded suite passes that check for each of the five that serve a resource. Proof: sep-2164-resource-not-found:sep-2164-error-code, not in `tests/official-conformance/baseline/2026-07-28/with-resources.yml`; the Rust SDK, handler/server.rs |
| F-37 | 2026-07-28 | SHOULD | Servers SHOULD return `-32603` for internal errors. | n/a | resources/list and resources/read serve a compiled-in page and have no internal error path. Proof: `crates/tn-ckan-server/src/server.rs` |
| F-38 | 2026-07-28 | MUST NOT | Servers MUST NOT return an empty `contents` array for a non-existent resource. | met | Any other address gets an error, never an empty result. Proof: `a_client_is_served_the_one_page_and_nothing_else` in `tests/conformance/tests/table_preview.rs` |
| F-39 | 2025-11-25 | SHOULD | Servers SHOULD return standard JSON-RPC errors for common failure cases: Resource not found: `-32002`; Internal errors: `-32603` | met | Unknown address answers -32002 on older revisions; no internal error path exists. The wire test accepts either code, so proof is the code. Proof: `crates/tn-ckan-server/src/widget.rs` not_found; the Rust SDK, handler/server.rs |
| F-40 | both | MUST | Servers MUST validate all resource URIs | met | Only the exact page address is read; all others are refused. Proof: `only_the_page_address_is_read` in `crates/tn-ckan-server/src/widget.rs` |
| F-41 | both | SHOULD | Access controls SHOULD be implemented for sensitive resources | n/a | The only resource is a static public page with no portal data. Proof: `crates/tn-ckan-server/src/widget.rs` |
| F-42 | both | MUST | Binary data MUST be properly encoded | n/a | No binary resource; the page is served as text. Proof: `crates/tn-ckan-server/src/widget.rs` read |
| F-43 | both | SHOULD | Resource permissions SHOULD be checked before operations | n/a | No resource has permissions; one public page. Proof: `crates/tn-ckan-server/src/widget.rs` |
| F-44 | 2026-07-28 | MUST | Servers MUST sanitize file paths to prevent directory traversal attacks when serving `file://` resources | n/a | No file:// resource is served. Proof: `crates/tn-ckan-server/src/widget.rs` read |

### `server/utilities/pagination`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/pagination) · [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/utilities/pagination)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| F-45 | both | SHOULD | Servers SHOULD: Provide stable cursors | n/a | Every list is one page and no cursor is ever issued. Proof: `a_tool_list_is_complete_and_public_for_five_minutes` in `crates/tn-mcp-common/src/surface.rs` |
| F-46 | both | SHOULD | Servers SHOULD: … Handle invalid cursors gracefully | met | A cursor the server never issued is refused with `-32602`, and a request with no cursor is answered as before. Every list is one page and no cursor is ever issued. Proof: `tools_list_refuses_a_cursor_on_every_program` in `tests/conformance/tests/list_cursors.rs`; `resources_list_refuses_a_cursor_where_resources_are_declared` in `tests/conformance/tests/list_cursors.rs` |
| F-47 | both | SHOULD | Invalid cursors SHOULD result in an error with code -32602 (Invalid params). | met | `tools/list`, `resources/list` and `resources/templates/list` answer `-32602` to any cursor, on every program that serves them and on both revisions tested. Proof: `tools_list_refuses_a_cursor_on_every_program` in `tests/conformance/tests/list_cursors.rs`; `resources_list_refuses_a_cursor_where_resources_are_declared` in `tests/conformance/tests/list_cursors.rs`; `resources_templates_list_refuses_a_cursor_where_resources_are_declared` in `tests/conformance/tests/list_cursors.rs` |

### `server/utilities/logging`

Specification page: [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/logging) · [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/server/utilities/logging)

| # | Revision | Level | The specification says | Verdict | Reason and proof |
|---|---|---|---|---|---|
| F-48 | 2026-07-28 | SHOULD NOT | New implementations SHOULD NOT adopt it; existing implementations SHOULD migrate to logging to `stderr` for stdio transports, or to OpenTelemetry for … | met | Logging capability is not adopted; logs go to stderr and only protocol goes to stdout. Proof: `nothing_but_the_protocol_writes_to_standard_output` in `tests/conformance/tests/stdio_hygiene.rs`; `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs` |
| F-49 | both | MUST | Servers that emit log message notifications MUST declare the `logging` capability: | n/a | No server emits notifications/message (no call in crates/ or servers/). Proof: grep notify_logging/LoggingMessageNotification in crates/*/src servers/*/src: no match |
| F-50 | 2026-07-28 | MUST NOT | The server MUST NOT emit `notifications/message` for a request that does not include this field. | met | No shipped code sends notifications/message at all; the only server notification sent is progress. Proof: `crates/tn-mcp-common/src/progress.rs` (notify_progress is the only peer notification in crates/*/src); `tests/conformance/tests/official_conformance.rs` (fixture call of test_logging_tool) |
| F-51 | 2026-07-28 | MUST NOT | `notifications/message` is request-scoped: the server MUST NOT deliver it on a `subscriptions/listen` stream or on any stream other than the one … | n/a | No log message is emitted, on any stream. |
| F-52 | 2026-07-28 | SHOULD | If the `io.modelcontextprotocol/logLevel` value carried in a request's `_meta` is not a recognized log level, the server SHOULD reject that request … | n/a | Logging is not declared. Note: an unknown level is silently ignored by the SDK, not rejected with -32602. Proof: the Rust SDK, model/meta.rs log_level (decode failure gives None) |
| F-53 | 2025-11-25 | SHOULD | Servers SHOULD return standard JSON-RPC errors for common failure cases: Invalid log level: `-32602` (Invalid params); Configuration errors: `-32603` … | n/a | Logging is not declared; logging/setLevel answers -32601. Proof: `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs` |
| F-54 | both | SHOULD | Servers SHOULD: Rate limit log messages; Include relevant context in data field; Use consistent logger names; Remove sensitive information | n/a | No MCP log messages are sent to clients. |
| F-55 | both | MUST NOT | Log messages MUST NOT contain: Credentials or secrets; Personal identifying information; Internal system details that could aid attacks | n/a | Concerns MCP log messages, which are never sent; operator stderr logs are not these messages. |
| F-56 | both | SHOULD | Implementations SHOULD: Rate limit messages; Validate all data fields; Control log access; Monitor for sensitive content | n/a | No MCP log messages are sent. |

Statements are quoted, shortened, from the Model Context Protocol specification at
modelcontextprotocol.io, as read on 2026-12-22.

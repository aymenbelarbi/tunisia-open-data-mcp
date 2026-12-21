# Compatibility Policy

<!-- historical-count: this document counts the tools the nine original specs prescribed,
33 of them, and what became of each. That is a count of what was asked for, not of what
ships, and it must not move when the shipped surface does. Its "three tools" is likewise a
statement about one spec's § 5, not about this repository. -->

What this family promises not to break, and what it does when it must.

> **Canonical location.** This document used to exist twice: a stub here and the real
> policy under `04-ops-reference/`. Five structural documents pointed at the stub, so the
> content moved here; the pointer left under `04-ops-reference/` was removed on 2026-12-19.

## Protocol version

Every server **prefers** MCP `2026-07-28`: that is the version it names in its
own `initialize` response, and a conformance test asserts it across all server
types so one binary cannot drift into a different compatibility story from its
siblings.

**It is a preference, not a floor.** rmcp's `supported_protocol_versions` covers
every revision it knows, so a client arriving on an older one negotiates
successfully and gets the same tools. `tests/conformance/tests/client_simulation.rs`
drives a real client through a real handshake at every revision the SDK knows
(`2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25` and `2026-07-28`) against each
server type and asserts the negotiated version matches what was asked for. The list is
compared with the SDK's own, so a revision a future rmcp learns is simulated or fails the
suite; `2025-03-26` was missing until M11.

This paragraph used to say "and advertises no other", which was wrong and
discouraging in the same sentence: a reader on a 2025 client would have
concluded, from the compatibility policy, not to bother.

Worth recording because it was an easy mistake in the other direction: up to rmcp 3.1,
`rmcp::ProtocolVersion::LATEST` was `2025-11-25`, *not* `2026-07-28`, and a server that did
not set the version advertised the older revision. From rmcp 3.12 (adopted 2026-12-07)
`LATEST` is `2026-07-28`; `ServerIdentity` still sets it explicitly, so the revision this
family claims moves when this repository does, not when the SDK does.

**`initialize` and `server/discover`.** `2026-07-28` is stateless and has no `initialize`
handshake. A client on `2025-11-25` or earlier, which is most deployed clients, initializes
and is answered at its own revision. A `2026-07-28` client probes with `server/discover`. An
`initialize` that asks for `2026-07-28` is answered at `2025-11-25`, the newest revision that
has one (rmcp 3.2, "keep initialize on legacy protocol versions"). That is correct and is not
a downgrade of a modern client, because a modern client does not send it.
`tests/conformance/tests/client_simulation.rs` connects a client at each of `2024-11-05`,
`2025-03-26`, `2025-06-18` and `2025-11-25` through `initialize`, and at `2026-07-28`
through `server/discover`. Negotiation, readable answers without structured content,
refused ids, refused arguments and unadvertised methods are checked at all five; the
cache hints at `2026-07-28`, where they exist, and their absence at the four before it.
It also sends an `initialize` naming `2026-07-28` to every server and asserts it is met
at `2025-11-25`.

**Oldest revision served: `2024-11-05`.** There is no floor: the servers keep answering
every revision the pinned SDK lists, and a revision is retired only when the SDK stops
listing it or a defect in handling it cannot be fixed, which is a major release
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
decision 8). `the_stated_oldest_revision_is_the_first_one_the_suite_simulates` in
`tests/conformance/tests/client_capabilities.rs` ties the revision written here to the first
entry of `REVISIONS` in `client_simulation.rs`.

## Protocol feature support

Current behaviour, not a roadmap: a row says what a client observes today, and a feature
marked "declined for v1" is a decision about version 1
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
decision 5), to be reconsidered only if a measured benefit for real clients is recorded. The
rows for the capabilities are the register in
[`SECURITY-MODEL.md`](SECURITY-MODEL.md#capability-register-374); adding a capability means
changing both. A method of a feature the server does not offer is answered JSON-RPC
`-32601` ("method not found"), at every revision and on every server.

| Feature | Side | Status | What a client observes | Tests |
|---|---|---|---|---|
| `initialize` | server | supported | Answered at the client's own revision from `2024-11-05` to `2025-11-25`; an `initialize` naming `2026-07-28` is answered at `2025-11-25` | `every_server_negotiates_down_to_the_first_revision`, `every_revision_the_sdk_knows_is_simulated` |
| `server/discover` | server | supported | The `2026-07-28` handshake, stateless: the revisions served, `tools`, and `ttlMs` and `cacheScope` hints | `a_modern_client_is_told_the_surface_is_cacheable`, `discover_names_the_server_in_result_meta_and_lists_the_revisions` |
| `ping` | both | supported | Answered with an empty result | `every_method_of_a_declined_feature_is_method_not_found` |
| `tools` | server | supported | `tools/list` and `tools/call`; declared by every server, without `listChanged` | `only_the_tools_capability_is_declared`, `the_capability_register_matches_what_is_declared_and_called` |
| `tools/list_changed` | server | not supported | No notification and no subscription: the list can change across a deploy, and a client may act on a cached list for the five minutes `ttlMs` says | `only_the_tools_capability_is_declared`, `a_tool_list_is_complete_and_public_for_five_minutes` |
| `pagination` | server | supported | A list is always complete in one page: no `nextCursor`, `resultType: complete` | `a_tool_list_is_complete_and_public_for_five_minutes` |
| `resources` | server | supported | One static page, on the programs that list `read_tabular_resource` (five of the eight): `resources/list` returns it, `resources/read` serves it, `resources/templates/list` is empty, any other address is refused, and `resources/subscribe` and `resources/unsubscribe` answer `-32601`. Declared without `subscribe` or `listChanged`. The other three programs answer every resource method `-32601`. No portal data is a resource ([ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md)) | `resources_are_declared_bare_and_only_beside_the_previewed_tool`, `a_client_is_served_the_one_page_and_nothing_else`, `the_other_servers_refuse_resource_methods` |
| `prompts` | server | declined for v1 | `prompts/list` and `prompts/get` answer `-32601` | `an_unadvertised_method_is_not_found`, `every_method_of_a_declined_feature_is_method_not_found` |
| `completions` | server | declined for v1 | `completion/complete` answers `-32601` | `every_method_of_a_declined_feature_is_method_not_found` |
| `tasks` | server | declined for v1 | `tasks/get`, `tasks/list`, `tasks/result` and `tasks/cancel` answer `-32601`; a call is answered when it finishes or is cut at the ten-minute deadline | `every_method_of_a_declined_feature_is_method_not_found` |
| `logging` | server | deprecated, not supported | `logging/setLevel` answers `-32601`; logs go to the operator, never to the client | `every_method_of_a_declined_feature_is_method_not_found` |
| `progress` | server | supported | `notifications/progress` every five seconds, only for a request that carries a progress token | `a_long_call_reports_progress_before_its_result` |
| `cancellation` | server | supported | A cancelled call, or a closed connection, stops the call; over HTTP a `notifications/cancelled` is answered `202` and ignored | `a_call_the_client_cancels_is_dropped`, `closing_the_connection_cancels_a_call_that_has_not_answered` |
| `experimental` | both | not supported | The server declares none; a client's experimental capabilities are ignored | `the_capability_register_matches_what_is_declared_and_called`, `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `extensions` | both | not supported | The server declares none, the tasks extension included; a client's are ignored | `the_capability_register_matches_what_is_declared_and_called`, `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `sampling` | client | deprecated, not supported | The server never sends `sampling/createMessage`, whatever the client declares | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `elicitation` | client | not supported | The server never asks the user anything; arguments come with the call | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |
| `roots` | client | deprecated, not supported | The server never sends `roots/list` and reads no client file location | `a_client_declaring_every_capability_gets_the_same_results_and_no_request` |

`sampling`, `roots` and `logging` are deprecated in the `2026-07-28` revision. The table is
checked by `the_feature_table_has_a_row_for_every_feature_that_matters`,
`every_capability_a_server_declares_has_a_supported_row` and `every_test_the_table_names_exists`
(all in `tests/conformance/tests/client_capabilities.rs`): a row is needed for each
capability a server declares, each row of the register, each client capability the suite's
capable client declares and each feature in the test's list of the specification's, and
every test a row names must exist. The list is written by hand and is read again when the
specification changes.

## Client capability behaviour

How the servers treat clients that differ, in the order a client author meets it:

- Every client is served the same. Nothing a server offers depends on what the client
  declares: the tool list, every tool result and the one preview page are the same for a
  client declaring no capability and one declaring all of them, at every revision. No
  server reads the client's identity or its capabilities, the MCP Apps declaration included.
- The text is always complete. A successful result is fully readable from `content`
  alone; `structuredContent` repeats it for clients that read it. A client that reads only
  text, as a `2024-11-05` one does, loses nothing.
- `structuredContent` is sent on success only. A failure is a tool result with `isError`, text
  and `_meta`, with no `structuredContent` (`a_tool_error_carries_no_structured_content`;
  see [Errors](#errors)).
- Progress is sent only on request. `notifications/progress` is sent only for a request that
  carries a progress token and only after five seconds; a client that sends none is never
  sent one.
- No request starts at the server. A server never sends sampling, elicitation or roots
  requests, nor a `ping`, whatever the client declares
  (`a_client_declaring_every_capability_gets_the_same_results_and_no_request`).
- Nothing is subscribed. There is no `listChanged` and no subscription; a client that
  wants a fresh tool list asks again after `ttlMs`.

## What a client is told besides the tools

Three things every server says on every revision that has them, each checked by a
conformance test that fails when the line that sets it is removed:

- The surface may be cached. `tools/list` and `server/discover` carry
  `ttlMs: 300000` and `cacheScope: public`, set once in `tn-mcp-common`'s `surface.rs`.
  The tool list is compiled in and the same for every caller, the hosted server's
  authenticated ones included, so sharing is correct. It can change across a deploy, and
  nothing can tell a client so (no server declares `listChanged`, and a restarted
  stateless server has no subscription to send it on), so five minutes is the bound on
  how long a client may act on a list a deploy replaced. The SDK's
  default, `0` and `private`, made every modern client fetch the whole surface again on
  every connection. Clients on revisions before `2026-07-28` are sent neither field:
  rmcp removes them, and `client_simulation.rs` checks it did
  (`a_modern_client_is_told_the_surface_is_cacheable`,
  `an_older_client_is_not_sent_cache_hints`).
- Every tool only reads. Each `#[tool]` carries a human `title` and the annotations
  `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true` and
  `openWorldHint: true`. Without them a client must apply the specification's defaults
  (not read-only, destructive), and many ask the user before every call. The annotations
  are written on each tool rather than defaulted, so a tool that wrote anything would
  have to declare it, and `protocol.rs`'s `every_tool_is_annotated_read_only_and_titled`
  fails until it does.
- A failure is a result the model reads. See [Errors](#errors).
- Output schemas are shapes. Each tool declares an output schema for its answers, and
  since M11 it carries structure and no prose: every `description` and `title` keyword is
  dropped, and the caveat union is the list of its six tags. The prose was written for
  maintainers (Rust paths among it) and made the bundled server's tool list 136 KB;
  `protocol.rs` holds each server to a budget (`LIST_BUDGET`: 94,500 bytes for the bundled server on 2026-12-19) and fails on any Rust path
  in what a client is sent. What fields mean is in tool descriptions, the server's
  instructions, the README, the
  [tool reference](../04-ops-reference/TOOL-REFERENCE.md#what-every-result-carries), and each
  answer's `warnings`. Removing prose changes no shape.
  Collapsing the caveat union does loosen one: a caveat item is now advertised as
  `{caveat: <one of six tags>}`, and the fields only some caveats carry (`returned`,
  `limit`, `attempts`, …) are no longer in the schema. The new schema admits everything
  the old one did, so a client validating `structuredContent` against it accepts every
  answer it accepted before; a client that generated types from the old union loses the
  per-variant fields. No release carried the old schema, so this is recorded here rather
  than under the table below.
- Tool-list size has dated raises. The budget rises only with a dated entry naming the
  measured need
  ([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
  decision 4). 2026-12-19, #445: naming the [table preview](../04-ops-reference/TABLE-PREVIEW.md)
  page on `read_tabular_resource` adds 210 bytes to each program that lists the tool (five of
  the eight), 124 for two `_meta` keys and 86 for one sentence of description. Their budgets rose
  by 200 to 250 bytes. 2026-12-19, #213: every free-text, list and map argument now advertises
  `maxLength`, `maxItems` or `maxProperties` ([argument limits](../04-ops-reference/TOOL-REFERENCE.md#argument-size-limits)),
  which adds 44 to 480 bytes per program (94,204 bytes for the bundled server); the budgets rose
  by 50 to 150 bytes above that. A schema that only adds a bound is a tightening for a caller
  that sent more than 256 characters, 16 entries or 16 filters, and no recorded legitimate call
  did. 2026-12-19, #214: the `fields` and `sort` descriptions of `query_tabular_dataset` state the
  grammar and the refusal, 218 bytes on each of the five programs that list the tool (94,422 bytes
  for the bundled server); their budgets rose by 78 to 117 bytes above that. 2026-12-19, #279: the row window of `get_interior_dataset` (three
  arguments in, `next_offset` and `rows_total` out, two descriptions) takes `tn-interieur-mcp` from
  19,553 to 20,300 bytes; its budget rose from 19,650 to 20,400. 2026-12-19, #257: the script labels `title_ar_script` and
  `notes_ar_script` and the reworded descriptions take the bundled server to 94,557 bytes and the
  other five affected programs by 16 to 57 bytes over their budgets; the budgets rose by 50 to 120
  bytes above that. 2026-12-20, #343: one sentence on each of the three place tools names the tools that return the full source row (165 bytes a tool), taking `tn-opendata-mcp` to 95,052, `tn-transport-mcp` to 60,709 and `tn-openculture-mcp` to 60,748 bytes; their budgets rose by 91 to 102 bytes above that. 2026-12-21, #358: the optional `value_states` counts on the columns of `query_tabular_dataset` and `read_tabular_resource` and on `get_climate_observations` (one shared schema definition) take `tn-opendata-mcp` to 96,173, `tn-agridata-mcp` to 75,674, `tn-datagovtn-mcp` to 51,199, `tn-transport-mcp` to 61,429 and `tn-openculture-mcp` to 61,468 bytes; their budgets rose by 100 to 130 bytes above that. Earlier raises, each with its
  measurement, are in the comment above `LIST_BUDGET`.

## Paging

The per-tool meaning of `limit`, the order of each answer and the departures from the shared
conventions are in the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md#conventions-and-exceptions).

Paging is offset-based and stateless: the answer is rebuilt on every call and `next_offset`
says where the next window starts ([ADR-0006](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md)).
Every paged tool follows one rule for an `offset` that starts no page, written once in
[`check_offset`](../../crates/tn-mcp-common/src/window.rs) and reached by the tools that
hold their answer in memory through `slice_page`:

- When the total is known, an `offset` at or past it is refused with `invalid_arguments`
  that names the offset and the total. Offset 0 always starts a page, even of an empty
  answer. This covers `search_interior_datasets`, `read_environment_inventory`,
  `read_tabular_resource`, the agriculture and INS observation windows, and
  `query_tabular_dataset` when the portal's DataStore reports a total.
- When the total is not known (DataStore that reports none), the answer is an empty page
  with no `next_offset`.
- A client that remembered a `next_offset` and gets this refusal starts again from offset 0:
  the data may have shrunk between the calls.

The Environment `fetch` returns the tool's default window of the sheet. When the sheet is
longer, the document metadata carries a caveat starting `truncated:` that names the rows the
text holds, the rows in the sheet, and the `read_environment_inventory` call (agency and
`offset`) that reads the rest.

Before this rule those tools answered an offset past the end with `rows: []` and success;
a client that treated an empty page as the end of the data now sees an error for a stale
offset instead.

## Errors

A failure the model can act on (a portal down, a dataset not found, a file that cannot
be read, an answer too large, an argument refused) is a tool result with `isError:
true` and one text block holding `{"error", "message", "retryable", "suggestion"?,
"alternative_portals"?, "retry_after_seconds"?}` as JSON. The same object is in the
result's `_meta` under `tn-gov-data/error`. The `error` tags are part of the contract, like
caveat tags: a new one is a minor bump.

The last two fields are optional and additive. `alternative_portals` lists the ids of the
other portals that answered their last check, the national catalog first, on a
`portal_unavailable` error from a tool that takes a `portal` or an id; it is absent when
none is reachable and for the shortcuts, which have no other portal to try.
`retry_after_seconds` is the delay a rate-limited portal stated in its `Retry-After`
header, rounded up to whole seconds; it is absent when the portal stated none. A `message`
or `suggestion` longer than 4,000 characters is cut there and ends in ` [… truncated]`
within that limit; a text that fits is unchanged (#155). From 2026-12-21 a text field of a
result that is cut at its character limit ends in the same marker, inside the limit (#319).

Two choices in that, both made in M11:

- An argument the tool refuses is a tool error, `invalid_arguments`, not a JSON-RPC
  `-32602`. The `2026-07-28` revision lists input validation among *tool execution
  errors*, which clients should show the model so it can correct the call; a protocol
  error carries a message and no more, and many clients show the model nothing. Eight
  refusals wrote a remedy (the candidates for an ambiguous station name, the missing
  half of a coordinate pair) that the old path dropped. Arguments so malformed the SDK
  cannot deserialise them are still answered by rmcp before any tool runs.
- An error carries no `structuredContent`. Every tool declares an output schema for
  its answers, the specification says structured content must conform to it, and an
  error object conforms to none of them. A Cursor bug report, confirmed by its staff in
  May 2026, shows Cursor checking, and replacing such a failure with its own validation
  message; it was not reproduced here. A client that read error fields from `structuredContent`
  reads them from `_meta` or from the text instead.

Protocol errors are left for a tool name that does not exist (`-32602`, as rmcp and the
specification's own example answer it) and a bug in the server (`-32603`).

**Arguments a tool does not declare are refused**, since M11: every input schema says
`additionalProperties: false`, and dispatch refuses an undeclared argument by name before
the tool runs, listing those it takes. That narrows what a call may send (a call with a
stray key used to succeed, ignoring it), which this policy counts as breaking. It is
accepted without a major bump because no release carried the old behaviour, and because
what it broke was an answer that silently ignored part of the question. rmcp's own refusal
of arguments it cannot read (`invalid type: integer`, `unknown variant`) is reshaped into
the same `invalid_arguments` failure, keeping rmcp's words.

**Schemas state what the code applies**, since M11, and dispatch holds calls to them. Each
count (`limit`, `pages`) advertises `minimum: 1`, its `maximum` and its `default`, written
from the `Window` constant the tool uses; a count outside that range is brought inside it
and the answer carries a `partial_coverage` caveat, so a call that worked still works. A
result that is not an envelope has no caveats to add to; its notes are put in the result's
`_meta` under `tn-gov-data/notes`, an array of sentences, and the answer is not changed (#308).
No tool returns such a result today. A result over the response limit is refused as
`budget_exceeded`, and the message says it is "more than" the limit in bytes: counting stops
at the first byte past the limit, so no larger figure is stated.
Measurements are refused when out of range: latitude and longitude, a distance below
zero. Years are four digits and climate bounds `YYYY-MM-DD` with an optional time,
refused otherwise: a climate bound in another shape used to filter silently and wrongly.
Filter values may be numbers or booleans as well as strings, which widens the input.
Tightening was accepted without a major bump for the reason above.

Two consequences of that revision shape the code:

- The core is stateless: no hidden per-connection business state. In remote mode
  `legacy_session_mode` is off, so requests are served without a session, which
  is also what SEP-2567 requires for this version.
- Catalogs are deterministic. `tools/list` returns the same order every time, so
  client-side and prompt caches stay stable.

## Failure semantics

What a server does when a portal does not answer, written once
([ADR-0006](../05-architecture/decisions/ADR-0006-result-paging-completeness-and-failure-semantics.md),
option F1). Each rule names the test that holds it. The per-tool detail of paging and
arguments is in the [tool reference](../04-ops-reference/TOOL-REFERENCE.md).

1. **Retry.** The HTTP client retries a transient failure of one request (a reset
   connection, a 5xx, a rate-limit answer with a `Retry-After` it is willing to honour) with
   exponential backoff and full jitter: five attempts by default, eight for
   `registre.data.gov.tn`, and one request, its retries and waits included, ends at 270
   seconds (`crates/tn-http/src/retry.rs`; tests `default_allows_four_retries_after_the_first_attempt`,
   `a_host_with_its_own_retry_budget_is_one_this_family_contacts`, and the budget tests in
   `crates/tn-http/tests/retry_budget.rs`). Nothing else is retried: a refusal, a
   not-found, a file over its size limit is returned as it is.
2. **Stale cache.** A cached value past its freshness window but inside its grace period is
   served, labelled with a `stale` caveat carrying its age, when the refresh fails or has
   not answered after 20 seconds. A value is cached only when complete; a partial one is
   never stored (`a_stale_but_complete_value_is_served_when_a_refresh_fails`,
   `there_is_no_way_to_publish_a_partial_value` in `crates/tn-cache/tests/cache.rs`;
   `a_stale_value_is_served_at_the_deadline_while_one_refresh_continues_and_fills_the_cache`
   in `crates/tn-cache/tests/refresh_deadline.rs`). Catalogue metadata and DataStore rows
   are not cached at all, and the place listings are held five minutes and never served
   stale ([`cache-refresh.md`](../06-runbooks/cache-refresh.md)).
3. **Partial result.** A tool that combines several sources may return what it has, on one
   condition: the answer says what is missing, in a `partial_coverage` caveat and, for the
   tools that have it, a `source_status` entry per source with status `failed`, `timed_out`,
   `no_data` or `refused`. A partial answer is a success, never an error. ADR-0006 also
   decides a `completeness` field and a machine-readable `reason` on the caveat; neither
   exists in the code yet, so a client reads `partial_coverage` and `source_status`.
4. **Failure.** When no source answered, or the only source did not, the call is a tool
   error: `portal_unavailable`, `retryable: true`, naming each source and why
   (`search_is_a_retryable_error_naming_every_portal_when_none_answered`). Where every
   source refused the same argument, that argument error is returned instead
   (`the_same_refusal_from_every_portal_is_returned_as_it_is`).
5. **No automatic fallback between portals.** No code path re-runs a call on another
   portal. A `portal_unavailable` error may *suggest* one: the national catalog, which
   harvests the sector portals and usually holds a copy of their datasets, or the other
   portals that are up. The calling model repeats the call with `portal` set; the server
   does not. An answer read from a copy says so (`partial_coverage` naming the original),
   so provenance never claims the sector portal answered when the national catalog did.
   Tests: `a_down_portal_points_at_the_harvester_that_has_a_copy`,
   `when_the_harvester_itself_is_down_the_remaining_portals_are_named`,
   `with_everything_down_no_false_alternative_is_offered`,
   `a_shortcut_over_a_down_portal_offers_no_portal_to_try` (all in
   `crates/tn-ckan-server/src/registry.rs`) and
   `a_shortcut_over_a_down_portal_says_there_is_no_fallback` (`crates/tn-ckan-server/src/server.rs`).
   A labelled automatic fallback would need its own decision record first; none exists.
   `tests/conformance/tests/failure_policy.rs` fails when a document or source file claims
   one, and when this section names a test that does not exist.

### Partial or fail, tool by tool

| Tool | One source down | Several sources, some down | Test |
|---|---|---|---|
| `search` (`tn-opendata-mcp`) | not applicable | the hits of the portals that answered, the others named in `source_status` (`failed`, `timed_out`) and a `partial_coverage` caveat; none answered is a retryable `portal_unavailable` | `search_names_the_portal_that_failed_beside_the_one_that_answered`, `search_names_the_portal_that_timed_out_beside_the_one_that_answered` |
| `list_portals` | the portal is listed as unavailable with its reason | never fails | `list_portals_names_a_portal_that_did_not_answer_as_partial_coverage` |
| `get_ins_observations` | `portal_unavailable` | an indicator with no series among several is named in `source_status` (`no_data`) and a caveat; all empty is an outcome of its own | `an_indicator_with_no_series_among_several_is_named` |
| `get_administrative_divisions` | the join needs the governorate list: a source missing governorates is refused | answers from the datasets that respond; a dataset that did not answer, or whose page changed shape, is named with the reason and its total is absent, never zero (#279) | `a_dataset_that_did_not_answer_is_named_and_the_other_three_still_join`, `a_source_whose_shape_changed_is_left_out_like_one_that_did_not_answer`, `a_source_that_joins_to_nothing_is_absent_rather_than_zero` |
| `list_climate_stations` | `portal_unavailable` | a station whose vocabulary query failed is still listed and counted with the kind of failure | `a_station_that_failed_is_named_with_the_kind_of_failure` |
| `get_climate_observations` | `portal_unavailable` | a later page that fails ends the paging; the rows already read are kept and the failure named | `a_failed_older_page_keeps_the_rows_read_and_names_the_failure` |
| `find_taxi_lines` | `portal_unavailable` | resources that did not answer are counted in a caveat with the kind of failure | `a_taxi_line_that_failed_is_counted_with_the_kind_of_failure` |
| `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` | `portal_unavailable` | rows without a name or coordinates are left out and counted with the reason | `dropped_rows_are_counted_with_their_reasons` |
| `find_crop_production_data`, `find_water_resource_data`, `find_agricultural_cooperatives` | `portal_unavailable` | resources that did not answer a schema query are counted in a caveat | `an_agridata_table_that_failed_is_counted_with_the_kind_of_failure` |
| every other tool | `portal_unavailable` (retryable), `not_found` or the specific refusal | not applicable | `flaky_portals_become_readable_retryable_tool_errors` in `crates/tn-http/src/mcp.rs` |

## Semantic versioning, with tools as API

The tool surface **is** the public API, and it is versioned as one:

| Change | Bump | Migration note |
|---|---|---|
| Tool renamed or removed | **major** | required |
| New required input field | **major** | required |
| Input field's type narrowed | **major** | required |
| Output field removed or retyped | **major** | required |
| Enum variant removed from a caveat or status | **major** | required |
| New tool | minor | no |
| New optional input field | minor | no |
| New output field | minor | no |
| New enum variant added | minor | see below |
| Description reworded | patch | no |
| Bug fix with unchanged shape | patch | no |

![A change that removes, renames, narrows, retypes or newly requires anything is a major release, with a migration note in the changelog. Otherwise, a change that adds a tool, an optional input field, an output field or an enum variant is a minor release. Anything else, such as a reworded description or a bug fixed with the shape unchanged, is a patch release.](../assets/diagrams/version-bump.svg)

This is stricter than versioning a library, deliberately. A model chooses a tool
by *name* and fills arguments from a *schema*; both are as load-bearing as a
function signature, and neither produces a compile error when it changes. A
renamed tool fails at call time, in the field, in someone else's conversation.

The surface is pinned by
[`tests/conformance/golden/tool-surface.txt`](../../tests/conformance/golden/tool-surface.txt),
and the count of tools in that file is asserted against the numeral written in the
README, and every name against the README and the
[tool reference](../04-ops-reference/TOOL-REFERENCE.md), so a rename or an addition cannot
land while the user-facing documentation still claims the old number or lacks the tool.

Names are half of it. Each server's whole advertised surface (every tool's title,
description, input and output schema and annotations, as a client is served them) is
kept in [`tests/conformance/golden/tool-schemas/`](../../tests/conformance/golden/tool-schemas/),
one file per server, and `protocol.rs` compares it as JSON. A reworded argument, a
narrowed type or a dropped output field fails the build with the JSON path that changed,
per tool (`query_tabular_dataset/inputSchema/properties/query/description changed`) and
the `cp` that accepts it. Whether accepting it is a major, minor or patch change is this
table's call, not the test's.

All eight binaries are held this way, the four single-portal ones included
(`tn-agridata-mcp.json`, `tn-datagovtn-mcp.json`, `tn-transport-mcp.json` and
`tn-openculture-mcp.json`, whose descriptions and `instructions` differ from the bundle's).
Each binary's `instructions` string is kept whole in
[`tests/conformance/golden/instructions/`](../../tests/conformance/golden/instructions/),
and one recorded answer per tool family, caveat and warning wording included, in
[`tests/conformance/golden/recorded-answers/`](../../tests/conformance/golden/recorded-answers/)
(#201). Rewording any of them is a change to what models read, and is judged by this table.

Two smaller guards sit beside them (#375). Every tool name starts with one of the verbs
`search`, `find`, `get`, `list`, `read`, `describe`, `query` or `fetch`
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)
decision 3); a new verb needs a recorded reason and an edit to the list in `protocol.rs`. The
document-identifier grammar of `id.rs`, with what it accepts and the wording of each refusal, is kept
whole in [`tests/conformance/golden/identifier-grammar.txt`](../../tests/conformance/golden/identifier-grammar.txt);
a change to it changes that file and is judged by this table.

### Two tightened behaviours taken in a minor version (#363, #371)

Version 1.4.0 holds two changes that the table above calls major, and takes them in a minor
version. The reason is recorded here so the exception is not read as the rule.

- `get_ins_observations` gained `maxItems: 20` on `indicators` (#363, decision ADR-0005). A
  list of 21 or more keys used to be sent to the portal and is now refused. Migration: split
  the keys over several calls.
- In remote mode the two portals that serve no HTTPS are refused unless
  `TN_REFUSE_PLAINTEXT=0` is set (#371, decision ADR-0009). A remote server that reached
  INS or openculture with the variable unset no longer does. Migration: set
  `TN_REFUSE_PLAINTEXT=0`. The stdio default is unchanged.

Both merged on 2026-12-19, when versions 1.0.0 to 1.3.0 had been cut and built but none
had been published: the repository had no tag and no release page, so no published binary
carried the old behaviour. That is the same ground on which the earlier tightening of the
schemas was accepted. Once a version is published, a change like either of these takes a
major version and a migration note, as the table says.

### The untrusted-source notice on `fetch` text (#211)

The `text` of every `fetch` document now starts with one bracketed line saying that what
follows was written by a government portal and is data, not instructions, then a blank line.
The shape of `fetch` is unchanged (the same keys, `text` still a string); only the string
gained a prefix, which is an additive output change. A client that parsed `text` from its
first character should skip the first two lines.

### Provenance on search hits and fetched datasets (#166)

Each `search` hit gains two optional-to-read string fields, `portal` (the first segment of the
hit's `id`, so a client need not parse it) and `retrieved_at` (RFC 3339 in UTC; the fetch time
of the cached catalogue a hit came from). `fetch` of a dataset the national catalogue harvested
from a sector portal now carries the harvested-copy sentence in `metadata.caveats`, as
`get_dataset_metadata` already did, and the coverage figures quoted for a sparse filter follow
the portal searched, not the `portal` argument. All of this is additive, so a minor change:
the contract's own keys (`results`, `id`, `title`, `text`, `url`) are unchanged. This
repository already returns further keys on hits (`terms`) and on the result (`source_status`,
`caveats`); whether a particular client rejects unknown keys on a hit has not been tested
against any client, because that needs the client. If one does, the fallback is to carry the
portal and time in `text`. `protocol.rs` checks that the hit schema of every server carries the
two fields, and the hit-building tests of each server crate check their values.

### Zero-result language caveat (#360)

A free-text search with no rows now carries one more `partial_coverage` caveat naming the
other language to try (ADR-0003): on `search` a `caveats` entry with reason `no_match`, on the
enveloped search tools a `caveats` entry. Additive; no schema or tool name changes.

### Script labels on fields named for Arabic (#257)

`title_ar` and `notes_ar` keep their name and type, and their text is returned as published. Each
now has an optional sibling, `title_ar_script` and `notes_ar_script` (`title_ar_script` on
`search_interior_datasets`), that states the script of the letters: `arabic`, `latin`, `mixed` or
`other`. A result whose field has no Arabic letter also carries a caveat naming the field. The
`fetch` text of a dataset no longer prints the second title or description when it repeats the
first word for word. The rule is in `tn_mcp_common::script_label`. All of it is additive; a
client that ignores the new fields sees the same values as before.

### `fetch` of a resource id (#181)

A resource id advertised by a fetched dataset is now read when its format is a PDF (as page
text, with the page window and scan refusal of `read_pdf_resource`). A resource in a format
neither reader handles is no longer advertised as fetchable; its download link is printed, and
`fetch` of its id is refused with that link. No tool name or input schema changed.

### Source terms in results (#178)

`source.terms` (and `terms` on each `search` hit, `metadata.terms` on `fetch`) is a new
optional output field, so it is a minor change. It holds the producer, the licence exactly as
the source publishes it (`stated`, `id`, `title`, `url`, or `stated: false` when it publishes
none; `null` where the terms were not established, as for INS), the id and review status of the entry in
[the reuse-conditions register](../07-reference/reuse-conditions-register.md), and
`source_updated_at`, which is `null` when the source states no date for the data itself. The
descriptions of the tools that carry it say so, and `source_terms.rs` fails when a tool's
output schema lacks it. These fields state what a source says. They are not a statement of
permitted use, and `terms_review_status: "unreviewed"` is not permission.

`terms_refs` (every contributing source's register id, deduplicated), `derived` (the product
joined, reshaped or calculated the result, following the ADR-0001 boundary rule) and the
reserved `conditions_text` (absent until legal counsel approves text for it) are further
additive fields of the same block (#179). The ids are references to register entries: no
combination rule is applied, no most-restrictive status is computed and nothing is enforced.
A cache entry stores the ids of the sources behind its value (`Cache::with_terms_refs`,
`insert_complete_with_terms`) and returns them with every read.

The INS attribution sentence now reads `indicator metadata last edited <ISO 8601, no time
zone stated>` where it printed the portal's `dd/mm/yyyy hh:mm:ss` unlabelled; the sentence is
free text and the change is a patch to its wording.

### Covered period and declared update frequency (#165)

`source.terms` gains three optional fields, so this is a minor change: `period_start` and
`period_end`, the period a dataset covers, and `update_frequency`, the update cadence its
record declares. Each is the portal's own text, trimmed and cleaned like any portal text, and
is `null` when the record states nothing (a blank counts as nothing). They come from the
dataset record (`temporal_startDate`, `temporal_endDate`, `temporal_frequency`) for the
CKAN-backed tools and the row tools that read a resource through its parent dataset; the INS,
interior and environment sources state none and carry `null`. Nothing is inferred from the
rows, the file or the metadata edit date, the frequency string is not interpreted, and no
caveat is raised when a source looks overdue: frequency is free text, and CKAN has no date
for when the data last changed (ADR-0004). `source_updated_at` stays the source's own update
indicator, and `retrieved_at` stays when this product fetched the answer.

### Catalogue index coverage on `search_interior_datasets` (#340)

`total_in_catalogue` has always been the number of rows the crawl read; its documentation said
"as the portal states it". The documentation now says what the code does, so no value changes.
The portal's own figure is a new optional field, `stated_total`, absent when the listing's
paginator cannot be read. The index keeps one row per slug, so a dataset listed on two pages is
counted once in `matched`. A `partial_coverage` caveat names both figures when they differ and
says when the listing page cap ended the crawl; the recorded count of 210 is compared only when
the portal states no total. This is an additive change.

### Which returned fields are not the source's own values (#184)

The result envelope gains an optional `field_classes` list beside `data`, `source`, `caveats`
and `warnings`: an additive field, so a minor change. It is absent when every field is the
source's own value, and otherwise holds `{ "path", "class" }` entries, `path` being a path
inside `data` with `[]` for each array element (`places[].distance_km`). The classes are the
four of the ADR-0001 boundary rule and no others:

- `source`: the source's value as given, apart from documented sanitisation. Never listed: a
  field not in the list is a source value.
- `transformed`: the same value in a changed form, such as a unit or a format.
- `calculated`: computed here by a named method.
- `merged`: rows or values joined from more than one dataset.

There is no `inferred` class: a tool does not return a value that the source did not state
and that this product did not compute by a named method. No program here calls a model, so no
result carries AI-generated text. A column type that this product computes by sampling the
column's cells is declared `calculated`, the class the boundary rule gives a value computed by
a named method. Adding `field_classes`, a path to it or a counted field is an additive change
and a minor version.

The committed inventory is `tests/conformance/golden/derived-fields.txt`, one line per
declared field, and `field_classes.rs` fails when a tool's declaration and the inventory
differ. It lists derived fields only, and a tool's comment in the declaring crate says which
of its other fields are the portal's own values. Declared as of 2026-12-21:

| Tools | Declared |
|---|---|
| `find_cultural_sites`, `find_cultural_events`, `find_transport_stops` | `places[]` merged; `places[].distance_km` calculated when a point was given |
| `get_administrative_divisions` | `governorates[]` merged |
| `find_taxi_lines` | `lines[]` merged from several resources; `governorate`, `match_kind` and `from_consumed_header` calculated; `ins_code` and `iso_code` merged from the gazetteer |
| `get_ins_observations` | `series[]` and `stratified_by[]` calculated; `series[].attribution` transformed; the ISO period bounds and currency fields transformed; the region codes merged |
| `get_climate_observations` | `observations[].value` transformed; `measurements`, `oldest_observation_read`, `window_start_reached` and `value_states` calculated |
| `list_climate_stations` | `stations[]` merged; `measurements[]` and `unit_not_stated` calculated |
| `read_tabular_resource` | `columns[].inferred_type` and `columns[].value_states` calculated |
| `query_tabular_dataset` | `columns[].value_states` calculated |
| `read_environment_inventory` | `column_types` calculated |

The boolean `source.terms.derived` is unchanged. The per-column counts are described in
[value-states](../07-reference/value-states.md).

### Normalised companions beside verbatim values (#233)

Four output changes, all additive except the first, which is a change of value and is noted
here as such:

- `get_climate_observations`: `unit` is `null` when the row states none, where it was the
  literal `unknown`. `raw_value`, the reading as the portal wrote it, is new beside `value`,
  and `value` is read with the shared number grammar, so an ambiguous `1,234` is no reading
  (counted as unparseable) where it was 1.234. In `list_climate_stations` the placeholder is no
  longer listed in `units`, and `unit_not_stated` (omitted when false) says a row had none.
- `get_ins_observations`: each point may carry `period_start` and `period_end` (ISO dates)
  beside `period`, and a series may carry `unit_currency` and `unit_is_subunit` beside `unit`.
- All are listed in `field_classes` as `transformed`; the verbatim text is always present.

No conversion is made: a millime is tagged as a sub-unit of the dinar and not divided. The
representations are in [value-conventions](../07-reference/value-conventions.md). Spreadsheet
years already read as integers and the number grammar was already shared (#196, #382).

### The one genuinely awkward row

**Adding an enum variant is a minor bump**, but a client that exhaustively
matches on `Caveat` will not handle the new one. The alternative, a major bump
every time a new caveat is worth reporting, would either freeze the vocabulary
or churn the major version for what is strictly more information. So new
variants are minor, they are listed in the changelog under **Added**, and
clients should treat unknown caveats as "something is qualified about this
result that I do not understand", which is the safe reading.

## Clients

"Works with any MCP client" was, for most of this project, a hope with nothing
checking it. Two conformance suites now check the parts that can be checked
without the client in the room:

- `client_portability.rs` reads what each server *advertises*: every input
  schema is in the JSON Schema subset that clients translating MCP into their own
  function-calling format can read, with no `$ref`, no `$defs` and no union of
  any kind;
- `client_simulation.rs` drives a real client through a real handshake and a real
  `tools/call` at every protocol revision the SDK knows, reading only `content` and never
  `structuredContent`, because that is what an old client can see.

A second implementation is run by hand: `tests/second-client/run.mjs` drives the TypeScript SDK through `initialize`, `tools/list` and one `tools/call` over stdio and over HTTP ([record](../07-reference/SECOND-CLIENT-RUN.md)); it backs no label below.

What neither can check is a specific product's behaviour. So the column below is
about *evidence*, not about quality. "Tested." appears only beside a link to a dated row in
the [client verification log](../07-reference/CLIENT-VERIFICATION.md), and
`tests/conformance/tests/client_verification.rs` fails on one without it. No row exists
yet: no client product has been run from the machine that keeps this repository, and the
log says so. The v1 targets are those the table does not mark "not targeted"
([ADR-0001](../05-architecture/decisions/ADR-0001-product-boundary-and-operating-modes.md),
decision 8):

| Client family | Transport | Auth | Status |
|---|---|---|---|
| Claude Desktop | stdio | none needed | **Expected to work, no dated test recorded.** [`examples/claude-desktop/`](../../examples/claude-desktop/); [log](../07-reference/CLIENT-VERIFICATION.md#claude-desktop) |
| Cursor | stdio | none needed | **Expected to work, no dated test recorded.** [`examples/cursor/`](../../examples/cursor/); [log](../07-reference/CLIENT-VERIFICATION.md#cursor) |
| Any stdio client | stdio | none needed | **Expected to work.** [`examples/generic-stdio/`](../../examples/generic-stdio/); no credential, no port; the flagship path |
| A hosted connector, token | Streamable HTTP | bearer | **Expected to work.** [`examples/hosted/`](../../examples/hosted/); exercised over real HTTP by `tn-mcp-remote`'s `edge.rs`. Vendor pages read on 2026-12-19 and 2026-12-20: Claude's custom connector and Mistral's Le Chat accept a bearer credential; ChatGPT, Copilot Studio and Perplexity's custom connectors are unclear; Gemini Enterprise is not established; the others were not read ([findings](../07-reference/HOSTED-CLIENT-CREDENTIALS.md)) |
| A hosted connector, no auth | Streamable HTTP | none | **Cannot connect, not targeted.** Public mode was removed before the first release; the server answers `401` without a bearer token |
| A client requiring OAuth 2.1 | Streamable HTTP | OAuth | **Not supported, not targeted.** See below |
| A deep-research client | either | either | **Expected to work.** [`examples/generic-stdio/`](../../examples/generic-stdio/), [`examples/hosted/`](../../examples/hosted/); every server offers `search` and `fetch` with the single string argument that contract fixes |
| An HTTP+SSE-only client | HTTP+SSE | — | **Not supported, not targeted**, and will not be. See below |

### Long calls: progress, cancellation, and a deadline

Reading a file off a portal can take minutes: a download of up to 32 MiB (the HTTP client's
cap on any response) from a host that may need five attempts, then a parse. Three things keep a client informed and in control while it
does, the same for every tool because all three live in `tn_mcp_common::dispatch`:

- Progress: a request that carries `_meta.progressToken` is sent
  `notifications/progress` every five seconds until it is answered: `progress` counts the
  notifications, and `message` says what the call is doing ("downloading and parsing the
  file (35 s so far)"), in this server's own words, never in text a portal sent. A call that
  answers within five seconds sends none. A client that resets its request timeout on
  progress (the TypeScript SDK's `resetTimeoutOnProgress`, rmcp's
  `reset_timeout_on_progress`) therefore waits as long as the call is working, and one that
  does not still has to allow for the slowest call. Before 2026-12-08 nothing was sent, and
  a client with the TypeScript SDK's sixty-second default gave up on calls that were working.
  A client that sent a token and then stopped reading is not waited on: each notification
  is written within two seconds or the call carries on without further notifications, and
  its deadline and cancellation are still honoured (#180).
- Cancellation over stdio: `notifications/cancelled` stops the call. Its future is
  dropped, and with it whatever it was waiting on, except a refresh of a shared cache. A
  spreadsheet, workbook or catalogue being fetched into a cache is fetched by a task of its
  own, which other callers may be waiting on too: it runs to its end, bounded by the HTTP
  client's timeouts and retries, and fills the cache, so the next caller asking for the same
  file is answered from it. A closed connection does the same as the notification. In remote mode a call is stopped by closing the HTTP connection that carries it, whether
  it has answered nothing yet or is streaming progress; rmcp cancels it on disconnect either
  way (the request's cancellation token fires, which every tool's dispatch watches; checked
  over a raw socket by `closing_the_connection_cancels_a_call_that_has_not_answered` in
  `crates/tn-mcp-remote/tests/wire.rs`, which sees the call end within ten seconds of the close). A `notifications/cancelled` sent there arrives as a request of its own, which the
  stateless transport cannot tie to a call: it is answered `202` and otherwise ignored.
- A deadline: a call still running after ten minutes is answered as unavailable and
  stopped, whatever the client asked, with the same exception for a cache refresh in flight.

`tests/conformance/tests/instrumentation.rs` checks all three over a real client and server:
a slow call reports progress with the phase it set, a quick one reports nothing, a cancelled
one is dropped, and one past its deadline is answered.

### Wire behaviour pinned over raw HTTP

The edge's HTTP answers are mostly the SDK's, not this repository's. They are pinned by
`crates/tn-mcp-remote/tests/wire.rs`, which talks to the real edge with a plain HTTP client
and a raw socket, written against `rmcp` 3.12.1 and run again against 3.16.0 with no answer changed (both on
2026-12-19). An SDK upgrade that changes one of them fails a test; read that as a change to
judge, then update the value.

| Request | Status and answer | Test |
|---|---|---|
| `2026-07-28` request without an `Mcp-Method` header, or with one that names another method | `400`, JSON-RPC `-32020` | `a_modern_request_without_the_method_header_is_32020_with_status_400`, `a_method_header_that_contradicts_the_body_is_32020_with_status_400` |
| `MCP-Protocol-Version` header that disagrees with the version in the request's `_meta` | `400`, `-32020` | `a_version_header_that_contradicts_the_body_is_32020_with_status_400` |
| `_meta` without its required fields | `400`, `-32602` | `a_request_missing_its_required_meta_fields_is_32602_with_status_400` |
| a revision the SDK does not know, in header and body | `400`, `-32022` with `data.requested` and `data.supported` | `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` |
| an unknown revision in the header alone | `400`, plain text, not JSON-RPC | `an_unsupported_version_in_the_header_alone_is_a_400_without_a_json_rpc_body` |
| an unknown method | `200` for a legacy request, `404` for a `2026-07-28` one, `-32601` naming the method | `an_unknown_method_is_32601_naming_the_method_and_status_200_or_404` |
| `GET` or `DELETE` on `/mcp` | `405` with `Allow: POST` | `get_and_delete_on_the_endpoint_are_405` |
| any request | no `Mcp-Session-Id` header; one the client sends is ignored; the first request needs no earlier one | `no_answer_carries_a_session_id`, `a_session_id_the_client_supplies_is_ignored`, `a_call_is_served_without_any_earlier_request` |
| `tools/call`, `tools/list`, `server/discover` at `2026-07-28` | `resultType: complete`; `_meta["io.modelcontextprotocol/serverInfo"]` on `server/discover` only (the specification says SHOULD) | `a_modern_call_result_carries_result_type_complete`, `a_modern_list_result_carries_result_type_complete`, `discover_names_the_server_in_result_meta_and_lists_the_revisions` |
| a client that closes the connection during a call | the call's cancellation token fires and the call ends | `closing_the_connection_cancels_a_call_that_has_not_answered` |

Turning the SDK's legacy session mode on in the edge's configuration makes the `405`, session-header and
legacy-initialize tests fail (shown in a scratch run on 2026-12-19).

### Two boundaries, stated rather than discovered

**No OAuth 2.1.** [`auth.rs`](../../crates/tn-mcp-remote/src/auth.rs) explains
why: the authorization framework in the current specification exists for servers
needing delegated user identity, and there is none here: no per-user data, no
third party to delegate from. A token-issuing endpoint nobody needs is attack
surface, not less of it. The cost is real and is this row: a client whose only
authenticated option is OAuth cannot connect, and there is no unauthenticated
alternative (public mode was removed). Reconsider if this ever serves per-user data.

[Issue #57](../../../../issues/57) records what OAuth would take and what it
would unlock, so the option not taken is read rather than rediscovered. The issue is closed;
what would bring the question back is item OA-20 of
[`OWNER-ACTIONS.md`](OWNER-ACTIONS.md#oa-20-reconsider-oauth-21-if-a-trigger-fires).

**No HTTP+SSE.** [`TRANSPORTS.md`](TRANSPORTS.md) settled this (*"Do not build
new HTTP+SSE servers"*), and it is not reopened here. The transport is deprecated
in the current specification, and Streamable HTTP covers what it did. It is
listed so a reader who needs it learns it here rather than by trying.

## What is deliberately not promised

- **Result *contents*.** Portals change what they publish; that is the weather
  in this project, not a compatibility event. Content changes surface as drift
  signals (see [`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md)), not as
  version bumps.
- That the data is correct. The envelope commits to four quality signals, each an
  observable fact: timeliness (`retrieved_at` and the `stale` caveat), completeness of the
  returned window (`truncated` and `partial_coverage`), validity of the parse
  (`uncertain_header` and per-tool counts of values that could not be parsed) and, where a
  tool joins sources, consistency (disagreements are listed, never resolved). Not measured:
  accuracy, referential integrity, uniqueness, validity of single records, any confidence
  figure, completeness of a whole dataset, and whether models act on caveats. An empty
  caveat list means none of the listed conditions was detected; it does not mean the data
  is correct ([ADR-0004](../05-architecture/decisions/ADR-0004-provenance-quality-freshness-and-usage-rights-metadata.md),
  guarded by `tool_contract_page.rs`, #361).
- Log line wording: the structured fields are stable (`drift_kind`,
  `call_id`, `tool`, `outcome`), and alert rules should key on those. The
  human-readable message is not part of the contract.
- Internal crate APIs: everything under `crates/` is an implementation
  detail of the binaries. Only the MCP surface and the environment variables are
  public.

## Environment variables

Treated as API, on the same table above: renaming or removing one is a major
bump, adding one with a safe default is minor. The full list is in
[`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md).

One rule constrains any future addition: **a variable's absence must be the safe
outcome.** `TN_MCP_TOKEN` missing refuses to start rather than serving
unauthenticated; an unrecognised `TN_MCP_TRANSPORT` falls back to stdio rather
than opening a port. A new variable whose default is the dangerous case would be
a breaking change even if nothing else about it changed.

**One variable is the deliberate exception, and says so.** `TN_REFUSE_PLAINTEXT`,
added 2026-12-08, refuses plaintext when set to `1`; its absence keeps the two
portals that serve no HTTPS reachable in plaintext. That is not the strictest
outcome, and it was chosen anyway: it is the behaviour every deployment already
had, disclosed on every affected result by the `plaintext_transport` caveat and
now logged once per host, while the strict default would take `tn-ins-mcp` and
the openculture portal offline for every deployment on upgrade: a breaking change
by the rule above. `TN_LOG_UNTRUSTED`, added the same day, follows the rule: unset
is the safe outcome.

The exception is narrowed for remote mode (#371, ADR-0009, 2026-12-13): there the absence of
`TN_REFUSE_PLAINTEXT` is the safe outcome too, because a remote server refuses plaintext
unless the operator writes `0`. Over stdio the default is unchanged. A remote deployment that
needs openculture or INS sets `TN_REFUSE_PLAINTEXT=0`.

### Fourteen variables the specs asked for and this family does not offer

Four specs' § 8 named per-portal overrides for endpoint, request rate, cache lifetime and
log level. **None of them exists**, and they are all the same three or four ideas
under four prefixes:

| Spec | Asked for |
|---|---|
| MCP-01 | `TNDATAGOVTN_BASE_URL`, `TNDATAGOVTN_RPS`, `TNDATAGOVTN_CACHE_TTL_SECS`, `TNDATAGOVTN_LOG_LEVEL` |
| MCP-02 | `TNAGRIDATA_RPS`, `TNAGRIDATA_CACHE_TTL_SECS`, `TNAGRIDATA_RESOURCE_MAP_PATH` |
| MCP-04 | `TN_TRANSPORT_RPS`, `TN_TRANSPORT_CACHE_TTL_SECS`, `TN_TRANSPORT_STOP_INDEX_TTL_SECS` |
| MCP-05 | `TN_OPENCULTURE_BASE_HOST`, `TN_OPENCULTURE_ACTION_PATH_PREFIX`, `TN_OPENCULTURE_RPS`, `TN_OPENCULTURE_CACHE_TTL_SECS` |

MCP-03 is not in the table because it already records its own three, and what became of them,
in its § 8, which is the treatment the other four now have.

`TN_MCP_RPS` is not one of these: it limits *inbound* requests to the remote edge, not
outbound traffic to a portal.

| Asked for | Decision |
|---|---|
| `_BASE_URL` | **Will not be offered.** Portal hostnames are a security control, not configuration: `tn_http::HostAllowlist` is built from them, and an env var that repoints a portal repoints where credentials-free government data is fetched from. Changing one is a code change and a review. |
| `_RPS` | **Not offered for now.** The default is 5 rps with burst 10 (10 rps for `catalog.data.gov.tn`, which was measured), chosen conservatively so the ceiling is never discovered by hitting it. Nobody has reported it as too slow or too aggressive; a knob added before a complaint is a knob tuned by guessing. |
| `_CACHE_TTL_SECS` | **Not offered for now.** Each cache has a fixed lifetime in code, listed in [`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md); the only cache setting is `TN_INS_CACHE_DIR`, which makes the INS catalogue persist. A TTL override would be a setting nobody has asked to tune. |
| `_LOG_LEVEL` | **Not offered.** `RUST_LOG` already does this, per-module, and a second name for one knob is a second thing to keep in step. `TN_LOG_FORMAT` selects the *shape*, which `RUST_LOG` does not. |
| `_RESOURCE_MAP_PATH`, `_STOP_INDEX_TTL_SECS`, `_ACTION_PATH_PREFIX` | **Not offered.** Each names an internal that turned out not to be a setting: the resource maps are committed TOML revalidated by a live test, there is no stop index, and the path prefix is a `PortalProfile` field. A variable pointing at a pinned map would let a caller repoint what the family reads, which is the `_BASE_URL` objection wearing a different name. |

`_RPS` and `_CACHE_TTL_SECS` are reversible and cheap if a real deployment wants them; the
rest are refusals. Recorded here rather than left as silence, because a reader comparing a
spec to `DEPLOYMENT.md` would otherwise find fourteen names that go nowhere, and until
2026-09-03 four specs still listed them under a bare *Environment variables* heading with
nothing saying they were never built.

## Breaking-change procedure

1. Land the new tool or field alongside the old one.
2. Mark the old one deprecated in its description: the model reads that.
3. Ship at least one minor release with both.
4. Remove in the next major, with a migration note in `CHANGELOG.md` giving the
   old name, the new name, and the argument mapping.

Step 3 is the one that costs something and the one worth keeping. A rename that
lands and removes in the same release gives users no version where both work,
which makes an unattended upgrade a breakage.

**Before the first release.** Until version 1.0.0, cut on 2026-12-18, no version of this
project had been published, so no user had a version to upgrade from. Steps 1–3 apply from
1.0.0 onward. Before it, a breaking change landed in one step, but step 4's migration note is still
written in `CHANGELOG.md`, naming each old field and its new form, so a reader of the
history can follow it. TOOL-15's change to `get_ins_observations` is the first case
(review API-02).

## Deprecation convention

The procedure above is mechanised (#202). What each step looks like in the tree, and what a
script checks:

- The marker: a deprecated tool, argument or output field has a description that *starts*
  with `DEPRECATED since <major.minor.patch>: use <name>.` where `<name>` is the replacement
  tool or argument in lowercase snake case, or `DEPRECATED since <major.minor.patch>: no
  replacement.` The text after the first sentence is the old description. The model reads it
  where it chooses a tool, which is why it comes first. A description that begins `DEPRECATED`
  in any other form fails `every_deprecation_marker_in_the_golden_record_is_well_formed`.
- The minimum period is one minor release in which both the old and the replacement are
  served and the old one carries the marker. A tool that is removed without having carried
  the marker in the release it is compared with is refused by the check, whatever the
  changelog says. Removal is a major release.
- The migration note is a `###` section of `CHANGELOG.md` whose heading starts `Deprecated`
  (when the marker is added) or `Breaking` (when the item is removed, an argument or output field
  is removed or retyped, or an optional argument becomes required). The section names the
  binary and the item in backticks, a tool as `` `old_tool` ``, an argument or output field as
  `` `old_tool.argument` ``, and says what replaces it (`Use `new_tool``, with the argument
  mapping) or `No replacement`. Example:

  ```text
  ### Breaking — `old_tool` removed from `tn-opendata-mcp` (#123)

  Removed `old_tool` from `tn-opendata-mcp`. Use `new_tool`; argument `q` is now `query`.
  ```

  The note names the version it belongs to by sitting under that version's heading.
- Before the first release the pre-release exception above stands; from 1.0.0 the check
  applies to every change.

`scripts/check-contract-change.sh` does the comparison. It reads the last release from the
`## vX.Y.Z` headings of `CHANGELOG.md` (not from git tags, which are the owner's step and may not
exist), finds that release's commit as the tag `vX.Y.Z` or else the newest commit whose subject
starts `Cut version X.Y.Z` (on the development branch) or `Version X.Y.Z` (the squash merge that
lands the release on `main`), compares the golden contract record at that commit
(`tests/conformance/golden/`: the tool objects of all eight binaries, and each `instructions`
string) with the record now, and requires the entries above for each removed tool, removed or
retyped argument or output field, newly required argument and newly deprecated tool. Added tools
and reworded descriptions or instructions are listed and need no entry: rewording is a patch
change by the table above, and the golden diff in review is what reads it. With no earlier
release to compare with it prints `SKIPPED`, exits 3 (0 under `--skip-ok`, which the CI job and
the release workflow pass), and says the contract was not compared; it never reports a pass.

It runs in the CI `contract` job, so `./scripts/ci-local.sh` runs it on every change; in
`scripts/release-local.sh` with `--release <version>`, so the comparison is against the release
before the one being cut, and the manifest line `tool contract:` records whether it was made;
and in `release.yml` before the build. The check proves a note exists and names the item, not
that the note is right.

**Rehearsal.** `a_tool_is_deprecated_then_removed_and_each_step_needs_its_note`
(`tests/conformance/tests/contract_change.rs`) runs the sequence on a throwaway repository:
release 1.0.0 serves `old_tool` and `new_tool`; marking `old_tool` deprecated without a
`Deprecated` entry fails (`marked deprecated: old_tool in tn-a-mcp ... no ### Deprecated entry`)
and passes with it; release 1.1.0 is cut with both; removing `old_tool` without a `Breaking` entry
fails (`tool removed: old_tool in tn-a-mcp ... no ### Breaking entry`) and, as release 2.0.0 with
the entry, passes. The sibling tests cover an entry that names the wrong binary or item or
does not say what replaces the tool (fails), a removal that was never deprecated (fails even
with an entry), an argument removed, retyped or made required (needs a `Breaking` entry), and no
earlier release (SKIPPED, exit 3). The release workflow itself has not run on a hosted runner (#55);
the rehearsal is of the script the workflow calls.

### One change held for the next major version

Each single-portal program advertises the whole `portal` enumeration in its input schemas,
although it serves one portal. Narrowing the enumeration to that portal narrows an input
field's type, which the table above makes a major change, so it waits for the next major
version (#451, item 93-6).

## Verifying a build

Every release carries SHA-256 checksums:

```sh
sha256sum -c <archive>.sha256      # Linux
shasum -a 256 -c <archive>.sha256  # macOS
```

A release built by the GitHub Actions workflow also carries SLSA provenance and an SBOM
attestation, checked with `gh attestation verify <archive> --repo aymenbelarbi/tn-gov-data-mcp`.
Every release so far was built on a maintainer's machine and has neither
([`RELEASE.md`](../04-ops-reference/RELEASE.md) says what each route produces).

Provenance proves *which workflow, from which commit* produced the artifact.
The checksum proves it arrived intact. They answer different questions.

## Upstream compatibility

This family talks to portals that change without notice, so a few upstream
behaviours are pinned in code and are compatibility-relevant in their own right:

- The vendored Sectigo intermediate: `catalog.data.gov.tn` serves an
  incomplete chain; the fix is a pinned intermediate, never disabled
  verification, and CI fails any change that reintroduces the shortcut. If the
  portal ever repairs its chain nothing reports it; the pin is dropped by a person
  who notices.
- Detected CKAN capabilities, not versions: two of the four portals omit
  `ckan_version` entirely, so behaviour is chosen from the extension list at
  runtime. A portal upgrading in place therefore needs no release here.
- `datastore_search_sql` is never called. Arbitrary SQL from a model is an
  injection surface (what each tool does offer, and where it runs, is in
  [`QUERY-CAPABILITIES.md`](QUERY-CAPABILITIES.md)). `read_only.rs` keeps it out of the code. It was *also*
  returning HTTP 500 when that was decided; re-tested 2026-08-17 it works, and
  the refusal is unaffected because it never depended on that.
- Pinned resource ids and column names: the culture tools read nine resources
  named in [`openculture.toml`](../../crates/tn-ckan-server/resources/openculture.toml)
  with the exact spellings the portal uses. Upstream may rename a column without
  notice; `resource_map_live` revalidates the file against the portal and names what
  changed. A drifted map is a bug fix, not a version bump: the tool surface is
  unchanged.

## Portal drift is not a version event

Upstream portals may change ids, fields or availability at any time. That is handled by
declaring reconfirmation points (the `surveyed` date in a resource map, the measured dates
in [`RECON-2026-08.md`](../07-reference/RECON-2026-08.md)) and by the drift signals in
[`OBSERVABILITY.md`](../04-ops-reference/OBSERVABILITY.md), never by silently returning
less and never by a compatibility bump.

Which fields a drift can change and which it cannot is written per tool in the tool
reference, ["Which fields the interface owns"](../04-ops-reference/TOOL-REFERENCE.md#which-fields-the-interface-owns):
the fields this product names and shapes are the contract; the values and column names a
portal publishes are passed through and are not.

## Every tool the original specs named, and what became of it

The nine server specs uploaded on 2026-07-31 name **33 tools**. This table is the single
place that says what happened to each. It exists because the per-spec § 0.1 blocks were
built from GitHub issue #28 rather than from the specs' own § 5 lists, and two names,
`listagriculturalcooperatives` and `liststopsbyarea`, were invisible until a review
compared the two.

**None of the shipped names matches a prescribed name verbatim.** The specs used
`searchdatasets`, `getdatasetdetails`, `findneareststops`; this family ships
`search_tunisian_open_data`, `get_dataset_metadata`, `find_transport_stops`. Tool names are
a breaking-change surface (see § Semantic versioning), so they were settled before v1,
but the rename was total, and this table is where it is recorded rather than assumed.

`every_prescribed_tool_has_a_recorded_outcome` in `tests/conformance/tests/documented_counts.rs` asserts
that every name below appears here, so a name cannot quietly stop being accounted for; and
`every_status_block_agrees_with_the_ledger` in `tests/conformance/tests/documented_counts.rs` asserts
that each spec's § 0.1 block says what this table says, in both directions, so the two copies
cannot drift apart again.

### MCP-01 — national catalog

| Prescribed | Outcome |
|---|---|
| `searchdatasets` | ships as **`search_tunisian_open_data`** |
| `getdatasetdetails` | ships as **`get_dataset_metadata`** |
| `getresourceschema` | ships as **`get_resource_schema`** |
| `queryresourcerows` | ships as **`query_tabular_dataset`** |
| `listthemes` | ships as **`list_themes`**, backed by `group_list`: `national_theme` is polluted with test values |
| `listorganizations` | ships as **`list_organizations`**. Refused once on the grounds that search covered it; it does not: search matches dataset text, not publisher, and there was no way to learn a slug. Measured: 220 bodies nationally, 55 on agriculture |
| `getdownloadlink` | **not built.** The URL is already on every resource in `get_dataset_metadata`; a tool returning one field of another tool's output is a round trip for nothing |

### MCP-02 — agriculture

| Prescribed | Outcome |
|---|---|
| `getclimateobservations` | ships as **`list_climate_stations`** + **`get_climate_observations`**, split because station ids are 60-character slugs no caller can guess |
| `getcropproduction` | ships as **`find_crop_production_data`**, returning *tables rather than records*: 309 distinct schemas across 360 resources, so a normalised record would need 309 mappings |
| `getwaterresources` | ships as **`find_water_resource_data`**, same reasoning |
| `listagriculturalcooperatives` | ships as **`find_agricultural_cooperatives`**, built 2026-08-17 after a refusal on a count that was wrong. Recorded as "one dataset, 1 governorate of 24"; under `q=text:mutuelle` it is **14 datasets across 13 of 24 governorates**, and **16** under the tool's four-term union. "One" reproduces only under unaccented `q=cooperative`; `coopérative` returns 3 and `SMSA` returns 5. The fourteen `text:mutuelle` finds are each titled some variant of *Sociétés **Mutuelles** de Services Agricoles*, the term Tunisian law uses; the other two of the sixteen are reached by the `coopérative` terms. Returns tables rather than records, like the crop and water tools, and carries a caveat saying the coverage is 13 of 24 governorates so a total is not read as national. Was #61; guarded by `decisions_live.rs` and `cooperatives_live.rs` |

### MCP-03 — statistics (INS)

| Prescribed | Outcome |
|---|---|
| `searchstatisticalcubes` | ships as **`list_ins_cubes`** (78 cubes) |
| `listcubedimensions` | ships as **`describe_ins_cube`** |
| `resolvedimensionelement` | ships as **`search_ins_indicators`**, over a 7,361-node tree |
| `getobservations` | ships as **`get_ins_observations`** |
| `refreshcatalogue` | **not a tool.** Caching is internal; a refresh tool hands a model an operational lever |

### MCP-04 — transport

| Prescribed | Outcome |
|---|---|
| `findneareststops` | ships as **`find_transport_stops`** (10,902 stops over five pinned resources) |
| `liststopsbyarea` | **merged into `find_transport_stops`**, whose radius argument is optional. Two tools would have been one tool twice |
| `findtaxilines` | ships as **`find_taxi_lines`**, *text search only*. All 20 queryable resources consumed their header row into their single column name, so there are no origin, destination or line-id fields to filter on |

### MCP-05 — culture

| Prescribed | Outcome |
|---|---|
| `findculturalinstitutions` | ships as **`find_cultural_sites`**. Renamed on meaning: "institutions" excludes monuments and archaeological sites, which are most of what it returns |
| `findculturalevents` | ships as **`find_cultural_events`** |

### MCP-07 — environment

| Prescribed | Outcome |
|---|---|
| `listenvironmentfiles` | ships as **`list_environment_inventories`** (seven agencies) |
| `queryenvironmentrecords` | ships as **`read_environment_inventory`** |
| `getfilemetadata` | **not built. The decision holds; the reason it gave was an assertion.** It read *"the file list already carries the metadata"*, and the list does **not** carry two things the HTTP responses do: `Content-Length` and `Last-Modified`. Measured 2026-08-17 by requesting all seven workbooks: sizes run 17,377 to 38,390 bytes, and **every one reports the same `Last-Modified`, `Wed, 14 Jan 2026 14:43:54 GMT`, to the second.** That is a deploy stamp, not a revision date: a `getfilemetadata` returning it would hand a model a date it would read as *when this inventory was last updated*, which the portal does not know. Size is genuinely per-file, and `read_environment_inventory` already returns the row count, which is the figure a caller acts on. **Revisit when** the seven `Last-Modified` values stop being identical; `the_ministry_publishes_no_per_file_revision_date` in `environnement_live.rs` fails on exactly that |
| `refreshenvironmentcatalogue` | **not a tool**, for the same reason as MCP-03's |

### MCP-08 — industry · portal dead, subjects served generically

| Prescribed | Outcome |
|---|---|
| `searchpetroleumcontracts` | **not built. The decision holds; its stated evidence did not reproduce.** Recorded as "64 datasets, 0 DataStore-active, 174 PDFs" from a query written `text:petrole OR text:hydrocarbure OR …`, and the `…` is unrecoverable, so the figure cannot be checked by anyone. Re-anchored 2026-08-17 on queries stated in full: the contracts themselves, `q=text:concession AND text:hydrocarbures`, are **12 datasets, 15 resources, 14 of them PDF, 0 queryable**, so a tool returning rows still has none. The wider subject, `q=text:petrole OR text:pétrole OR text:hydrocarbure`, is 32 datasets with **2** queryable resources, not zero: a barrel-price series and a filling-station list, neither of them a contract. Read with `read_pdf_resource`. Guarded by `decisions_live.rs` |
| `getenergybalance` | **not built.** The decision stands; **the number behind it does not.** `text:energie` matches the CKAN *group title* "Industrie, Mines et Energie" through Solr's catch-all field, so the figure measures a group name rather than a subject. Recorded 2026-08-03 as 278; **re-measured 2026-08-17 as 275** under `q=text:energie`. Almost all files, almost no rows. That part re-measured true: 5 of 860 resources queryable |
| `getminingproduction` | **not built.** Same decision, same artifact: `text:mine` lands on the same group. Recorded 2026-08-03 as 276; **re-measured 2026-08-17 as 274** under `q=text:mine`, against `text:energie`'s 275: they converge because they are one group counted twice, which is what `decisions_live.rs` guards (the convergence, not either absolute figure) |
| `getusefuladdresses` | **not built.** Under `q=text:adresse OR text:adresses`, 49 datasets and **26 of 62 resources queryable** (re-run 2026-08-17; recorded 53 and 26 on 2026-08-03), the best of the four, and still served by `search_tunisian_open_data` + `read_tabular_resource` without a dedicated tool. Guarded by `decisions_live.rs` |

### MCP-09 — register · not built, on content rather than reachability

| Prescribed | Outcome |
|---|---|
| `listpublicdatasets` | **not built.** Under `GET https://registre.data.gov.tn/fr/inventaire/jeux-de-donnees` (re-run 2026-08-17; the host answers about one time in five, so retry), the register holds **6 entries, 3 of them test records** (`jeu de données de test`, `jeu de données numéro 4`, `jeu de données n°2`). Three real datasets is not a catalogue |
| `getdatasetinventorydetails` | **not built.** Same three records |
| `searchinventorybytheme` | **not built.** Search over three records is a list |
| `listopeninventories` | **not built, and it could only ever return nothing.** Under `GET .../fr/inventaire/jeux-de-donnees?status=open` (re-run 2026-08-17), the page returns **`0 Jeux de données trouvé(s)`** and every detail page reads `Donnée non ouverte`. This is an inventory of data that has *not* been opened, with a request workflow, not a data catalogue |

**The reason changed on 2026-08-15, and the distinction matters.** These were recorded as
*blocked* (unreachable, `http=000` on six probes), which implies the tools would exist if
the host answered. They would not. The content was measured on 2026-08-01 and it is three
health datasets, none of them open. Reachability is the *second* reason and it is real
(HTTP 502 after five retries, twice, on 2026-08-15, matching the ~10 consecutive 502s
recorded in #34), but recording it first said something untrue about the decision.

**Revisit when** `?status=open` returns a non-zero count, or the inventory passes roughly
fifty non-test entries. Both are one request to check, attempted weekly by
`registre_still_lists_nothing_open_and_almost_nothing_at_all` in `parked_live.rs`. Registre
answers about one week in five: a week it is down or failing is skipped, and any other
answer (a moved inventory, a failed pin) fails the check rather than passing in silence.

### MCP-06 — interior · built 2026-08-15

§ 5 describes three tools rather than naming them: minimal discovery, administrative
division lookup, road-safety lookup.

| Prescribed | Outcome |
|---|---|
| minimal discovery | ships as **`search_interior_datasets`** + **`get_interior_dataset`** |
| administrative division lookup | **Built 2026-08-17 as `get_administrative_divisions`, after a refusal whose two stated reasons were both false.** The subset is **six** on a strict reading and **eight** including the municipality directory and governorate-capital coordinates, not two; and it has now been read. It is the most complete reference data on the portal: 24 governorates → delegations → imadas → municipalities, with coordinates for every governorate capital. The hazard the sampling exposed shaped the tool rather than blocking it: **the two primary datasets disagree, 264 delegations against 274**, differing in eight governorates and always in the same direction, so the tool returns both figures with the dataset that states each and never picks one. Was #60 |
| road-safety lookup | **not built.** Re-measured 2026-08-17 across all 210 catalogue titles, matching `{accident, securite routiere, police/garde de la circulation, infractions routieres, accidents routiers}` accent-folded: **41 datasets, 29 of them naming 2013 or earlier, and 2015 is the newest year any title names.** A tool called `get_road_safety_statistics` promises a national, current lookup and would deliver a decade-old fragment: the `listagriculturalcooperatives` mistake with a different subject. **Re-check trigger:** the newest year moving past 2016 means the ministry resumed publishing and this should be rebuilt. Guarded weekly by `the_road_safety_subset_is_still_an_archive_rather_than_a_feed` in `decisions_live.rs` |

This spec was recorded as **blocked** until 2026-08-15, on the grounds that the portal did
not answer. It answered the whole time. `TlsProfile::for_host` mapped
`opendata.interieur.gov.tn` to the standard trust store, and its certificate (issued by
the same Sectigo CA as the `data.gov.tn` hosts, with the same missing intermediate) was
refused. The intermediate had been vendored since M1. Nothing had ever asked this host for
anything, so the profile table was never contradicted.

What is built returns what the portal has: a searchable index of its 210 datasets, one
dataset at a time with its tables carrying the portal's own column names, and the
administrative hierarchy joined from the four datasets that publish it. Nothing is
normalised across datasets, because 31 sampled datasets produced **30 distinct sets of
column names**.

**Two defects found while building the hierarchy tool**, both of the same family as #58,
the server telling a caller that published data does not exist:

- Column names in a `<thead>` were being dropped. The parser selected only `td`, so on a
  page whose header row uses `<th>` the *first row of data* was published as the column
  names and that row vanished. `delegations-par-gouvernorats-de-la-republique` reported its
  columns as `["Carthage – La Médina – …", "21", "Tunis"]`. Measured across all 210 pages:
  **2 affected**, and both are administrative-division datasets. No page anywhere puts a
  `<th>` inside `<tbody>`, so including them changes nothing else.
- "The portal holds only its metadata" was false for five datasets. 25 of the 210 French
  pages carry *"La version française n'est pas encore disponible. Veuillez consulter la
  version arabe."* 20 of those still offer a file, so a caller is served; the other five
  offer neither a table nor a file in French while their **Arabic** page carries a real
  table: **6, 1, 1, 1 and 274 data rows**, three of them a single wide month-total line.
  (First published as *19, 15, 15, 15 and 287*, which were `<tr>` counts including each
  page's 12-row metadata strip and header row; all five are now re-derived from the portal
  by `the_documented_interior_census_and_its_arabic_row_counts_still_hold`.)
  **`get_interior_dataset` now reads the Arabic page
  for those five** and states the locale switch in a caveat, with `source.url` naming
  `/ar/catalog/…` rather than the page asked for. Their column names come back in Arabic,
  because they are the portal's own and nothing here translates them. The other 205 are
  untouched: no second request, no caveat. Was #63.

### Tools that exist and no spec asked for

| Shipped | Why |
|---|---|
| `read_tabular_resource` | Only **192 of 5,157** national-catalog resources are row-queryable (**3.7%**, every resource enumerated 2026-08-17). Without this the other 96.3% are unreachable. Guarded by `decisions_live.rs` |
| `read_pdf_resource` | 419 PDF resources were recorded as a permanent gap. Measuring found **96% carry a text layer** |
| `list_portals` | Three of the seven served portals are measurably flaky. A caller needs to know which are answering before believing an empty result |

## Minimum supported Rust version

**1.89**, declared as `rust-version` in `Cargo.toml` and checked in CI with
`cargo +1.89 check` (a toolchain named on the command, which `rust-toolchain.toml`
cannot override; `ci_parity.rs` holds the two equal).

It was 1.88, set by `rmcp` 3.x, until 2026-12-07. Then RUSTSEC-2026-0628 was published: a
high-severity (7.5) denial of service in calamine's XLS, XLSB and ODS record parsers, where
crafted files cause panics and unbounded allocations. Those parsers read spreadsheets that
government portals serve, which is the untrusted input this project exists to read. The fix is
calamine 0.39, and calamine 0.39 requires Rust 1.89. The alternative was an advisory ignore,
which this repository does not use for vulnerabilities, and no release had been published at
the time, so no user was building with 1.88.

**How the MSRV moves.** It is raised when a security fix needs it, as here, and otherwise held:
the resolver is MSRV-aware, so `cargo update` picks versions that build on it. A raise is
recorded in this section and in `CHANGELOG.md`. Reverting this one would mean accepting the
advisory instead; it is among the decisions the owner can reverse
([`OWNER-ACTIONS.md`](OWNER-ACTIONS.md#decisions-already-taken-for-you)).

**What it holds back is watched.** Holding the MSRV has a cost the resolver does not
announce: a crate kept below a version that needs a newer Rust may be kept below a security
fix, and cargo-audit only sees a vulnerability once it is in the advisory database. So the
weekly Security scan has a job, *Held back by the MSRV*, that runs `cargo update --dry-run
--verbose`, lists every version it reports as needing a newer Rust, and keeps one issue
labelled `msrv-held-back` open while the list is not empty, closing it when the list
empties. It does not fail the scan: whether to raise the MSRV is a decision, made as above.
On 2026-12-08 nothing was held back. `ci_parity.rs` fails if the job stops doing this
(SEC-28).

## Parser dependencies

The crates that parse portal bytes, and what is decided about each (#304). Decided on
2026-12-19 by the AI agent working on this repository, under the owner's delegation of
2026-12-13; the owner can reverse it. Floors are in
`tests/conformance/tests/security_floors.rs`.

| Crate | Locked | Line and reason |
|---|---|---|
| `quick-xml` | 0.42.0 | The INS client moved from 0.41 to 0.42, the line `calamine` 0.40 uses, so the tree holds one XML parser instead of two (`cargo tree -d` lists none, and a test fails if a second copy returns). 0.42 hands names and attribute values as `str`, and character data without a decoding error; the INS parsers were changed to match and the INS fixtures, the offline calls and a replay of the XML fuzz corpus pass. |
| `scraper` | 0.29.0 | Taken from 0.27; no source change was needed in the HTML crawlers, and their fixtures pass. |
| `lopdf` | 0.42.0 | Held. `pdf-extract` 0.12.1, the latest release, takes `lopdf ^0.42`, and a loaded document is handed to it, so 0.48 cannot be used here. |
| `pdf-extract` | 0.12.1 | The latest release. |
| `weezl` | 0.1.12 | Held for the same reason: `pdf_guard` models the LZW decoder `lopdf` 0.42 runs, which is `weezl` 0.1. Taking 0.2 would add a second copy and model a decoder that is not the one running. Moves with `lopdf`. |

**The PDF parser: pin.** Options considered. *Pin* (chosen): stay on `lopdf` 0.42 and
`pdf-extract` 0.12.1; PDF support and every parse guard are unchanged, because the guard
constants are measured for `lopdf` 0.42. *Patch*: fork `pdf-extract` onto a newer `lopdf`; PDF
support is kept, but the guard's measured constants (`crates/tn-tabular/src/pdf_guard.rs`) have
to be measured again for the new `lopdf`, and a fork is a crate this repository would maintain.
*Replace*: another extractor; none of equal coverage is known, and the 419 PDF resources of
the national catalogue (96% of a sample carry a text layer, as recorded above) would be at risk. The pin is lower risk now
because a PDF is read in a worker process that is killed at its limits
([`parser-worker.md`](../05-architecture/parser-worker.md)). Reconsider if `pdf-extract`
publishes a release on a newer `lopdf`, or if an advisory without a fix lands on `lopdf` 0.42,
`pdf-extract` 0.12.1 or `ttf-parser`.

Dependabot is told to hold both crates: `.github/dependabot.yml` ignores minor and major
updates of `lopdf` and `weezl` in the workspace entry and in the `fuzz/` entry, and patch
releases still arrive (#438). A test fails if the rule is removed from either entry. Remove
the rule when the pin is reconsidered.

**Coverage: floors beside the scan.** Options considered. *Scan only*: the weekly
cargo-audit and cargo-deny scan covers every crate with no list to keep, but it needs the
advisory database and a network and, with GitHub Actions not running on this account, it runs
when the maintainer runs it. *Floors only*: fails offline on every `cargo test`, but covers
only known advisories. Chosen: keep the scan, which `./scripts/ci-local.sh` runs where
`cargo-deny` is installed, and add one floor per parser crate at the line above. No advisory
is open against any of them, so these floors are lines held, not advisory fixes; the existing
floors keep their meaning. When the release scan gates publishing (#55), reconsider whether
the parser floors are still worth keeping.

**Dependabot pull requests #84 to #91** could not be read or closed from here (no GitHub
access in this work); they are left to be merged, superseded or closed by the owner. The
bumps above supersede any of them that proposed `quick-xml`, `scraper` or `weezl` 0.2.


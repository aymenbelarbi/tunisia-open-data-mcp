# Observability Guide

This guide tells an operator what a running server writes to its log and counts in its
metrics, and which signal to alert on: a log line with a `drift_kind` field at warning level or above.
The code is `crates/tn-observability`, wired into every server through
`tn_mcp_common::dispatch`.

![A server writes its log lines to standard error. Drift events are log lines that carry drift_kind at warning level, and one alert rule on that field covers every kind of drift. The counters are written once, as a metrics snapshot, when the process stops. In remote mode /readyz also reports them while the process runs, to a caller with a valid token.](../assets/diagrams/operator-signals.svg)

## Contents

- [Logging](#logging)
- [Metrics](#metrics)
- [Portal drift](#portal-drift)
- [Tracing](#tracing)
- [Audit](#audit)

## Logging

Logs always go to stderr. Every server speaks JSON-RPC over stdio, so stdout carries the
protocol stream and a stray log line there corrupts the session. No option changes this.

| Variable | Values | Default |
|---|---|---|
| `RUST_LOG` | any `tracing` filter | `info` |
| `TN_LOG_FORMAT` | `json`, `human` (aliases `text`, `pretty`) | `human` on a terminal, `json` otherwise |
| `TN_LOG_UNTRUSTED` | `1`, or unset | unset: rmcp held at `info` |

The default follows the destination: a terminal gets readable lines, and a container gets
parseable ones. Under `json`, structured fields stay real keys, which the alert rule below
needs.

### rmcp is held at `info`

At `debug`, the MCP library logs every request it receives and every result it sends, whole.
A tool result is portal text: untrusted, and possibly carrying control characters (SEC-26). A
second filter therefore sits beside `RUST_LOG`, and a line is written only when both allow
it. The `rmcp` targets stop at `info` however `RUST_LOG` is spelled (`debug`, `rmcp=trace`,
`rmcp::service=debug`, a span filter). This family's own targets follow `RUST_LOG`.

The part of the library that runs HTTP sessions
(`rmcp::transport::streamable_http_server::session`) stops at `warn`, because its `info` line
holds the id of the session. No line holds one.

`TN_LOG_UNTRUSTED=1` (exactly `1`) lifts both ceilings, for a protocol diagnosis that needs
rmcp's own detail; the server logs a warning at startup while it is set. Decide where those
logs go before you set it, and unset it afterwards.

### Correlation

Every tool call runs inside a span carrying `server`, `tool` and `call_id`, so every upstream
request, cache decision and warning logged underneath is attributable to the call that caused
it. Two concurrent calls therefore do not interleave into one story: the log tells "the
portal was slow" from "`read_tabular_resource` was slow".

`call_id` is `<pid>-<sequence>`. The pid separates the lines when an operator tails two
servers into one file. The span also carries `boot`, the boot identifier described below, so
the `tool call` line says which run of the process it belongs to.

### Security events of the remote edge

In remote mode the edge writes one structured line for each event that matters to whoever
holds the credentials (ADR-0007 item 7). Every one has the field `event`, and the field names
are stable within a minor series:

| `event` | When | Level | Fields besides `event` and `boot` |
|---|---|---|---|
| `startup` | Once, as the server starts listening | `info` | `server`, `bind`, `auth`, `tokens`, `rps`, `endpoint`, `origins` |
| `origin_refused` | A request refused with `403` for its `Origin`, before the token is read | `warn` | `status` (`403`), `reason` (`origin_repeated`, `origin_malformed` or `origin_not_allowed`), `peer`, `refused_from_peer_this_minute`, `lines_left_out`; never the header's value |
| `request` | Each `/mcp` request that passed authentication and the rate limit, once it has been answered | `info` | `token` (the label), `peer`, `status`, `reason` (`authenticated`) |
| `auth_refused` | A request refused for its credential | `warn` | `status` (`401`, `400` or `403`), `reason` ([below](#why-a-credential-was-refused)), `peer`, `refused_from_peer_this_minute`, `lines_left_out` |
| `rate_limited` | A request refused with `429` | `warn` | `status` (`429`), `reason` (`over_limit`), `token`, `bucket`, `peer`, `retry_after_seconds`, `refused_to_peer_this_minute`, `lines_left_out` |
| `session_refused` | A request that got no session: an `initialize` when every place is taken, or a session named with another token than the one that opened it | `warn` | `status` (`503` or `404`), `reason` (`every_slot_taken` or `another_credential`), `token`, `peer`, `refused_from_peer_this_minute`, `lines_left_out` |

In OAuth mode one more event is written when the issuer's keys cannot be fetched again:
`oauth_keys_not_refreshed`, at `warn`, with `error` and `cause`. The last good keys stay in force.

| Field | What it holds |
|---|---|
| `boot` | the time the process started, in seconds since the Unix epoch: the same on every line of one run, different after a restart |
| `token` | the label from the token file (`token-1`, `token-2`, ... for a plain list), never the token. In [OAuth mode](DEPLOYMENT.md#oauth-mode) `oauth-` and a hash of the token's issuer, subject and client: the same for every token of one caller, and it names nobody. Absent on `auth_refused` and `origin_refused`, where nobody has been identified |
| `peer` | the address the connection came from as the server sees it: behind a reverse proxy, the proxy's |
| `status` | on a `request` event, whatever the answer was: `403` when the Host check refused it, `400` when it sends `Host` twice, `413` for an oversize body. A refused `Origin` is an `origin_refused` event and no `request` event |

Three more lines carry the token's label and no `event`. They are about the
[pings in a session](DEPLOYMENT.md#pings-in-a-session):

- `the client did not answer a ping; the session goes on`, at `warn`, for the first that goes
  unanswered.
- `the client answers pings again`, at `info`, with how many it `missed`.
- `the client left its last pings unanswered; the session is ended (TN_MCP_PING_MISSES)`, at
  `warn`, with how many it `missed`.

At `debug`, `left out of a standalone stream what belongs to a request` counts in `dropped` the
late answers and progress notifications kept off the stream a `GET` opened. It names no session.



Refusals are sampled as described in [`DEPLOYMENT.md`](DEPLOYMENT.md): the counters count
every one, and the lines are the first ten per peer and kind each minute and then one in a
hundred. No event carries the tool name, arguments, a target identifier or any portal
payload: the tool is on the `tool call` line, under `call_id`. **Storage, retention and
access to these lines are the operator's duty**; the server writes to stderr and keeps
nothing.

### What a relay logs

`tn-relay` ([`relay.md`](../06-runbooks/relay.md)) writes one line, `asked`, at `info`, for every request it got:

| Field | What it holds |
|---|---|
| `caller` | the name its token has in the relay's file, or `-` |
| `site` | the host that was asked, or `-` when the request was refused before one was |
| `answer` | the site's status, or the reason of a refusal: `unauthorised`, `bad_request`, `not_allowed`, `too_many_requests`, `too_large`, `unanswered`, `certificate`, `failed` |
| `bytes`, `duration_ms` | the size of the page and the time it took |

It never holds the page's path or query, nor the address of a caller. A program that uses a relay says at the start
`a relay is configured`, and never its address.

### Why a credential was refused

| `reason` | Status | Mode | What it means |
|---|---|---|---|
| `no_authorization_header` | `401` | both | No `Authorization` header was sent, or one of another scheme than `Bearer` |
| `not_a_bearer_token` | `400` | both | A `Bearer` header without exactly one well-formed token, or an `Authorization` header sent twice |
| `token_rejected` | `401` | static tokens | The token is not one the operator configured |
| `token_expired`, `token_not_yet_valid` | `401` | OAuth | The time is outside the token's own, by more than a minute |
| `token_wrong_issuer`, `token_wrong_audience` | `401` | OAuth | Another authorization server issued it, or it is for another service |
| `token_bad_signature`, `token_unknown_key` | `401` | OAuth | The signature does not verify, or no key the issuer publishes fits the token |
| `token_malformed` | `401` | OAuth | It is not a signed JWT this server can read, or it has no expiry |
| `insufficient_scope` | `403` | OAuth | The token is valid and does not hold a required scope or one that implies it |

### Stages of a call

![The spans a call writes to the log at debug level. The call itself, with its server, tool and call_id, holds validate, sanitise, serialise and size_check. The shared cache refresh, a task of its own, holds upstream_fetch, one for each request to a portal, and parse. Its lines carry no call_id, because several calls can wait on one download.](../assets/diagrams/call-trace.svg)

Inside the call's span, each stage of the work is a child span named `stage` with a `stage`
field. When it ends it logs one `stage finished` line at `debug` with `duration_us` (a
duration under a microsecond is written as 1) (#170). Stages are `debug` so that the default
`info` log does not grow by half a dozen lines a call; set `RUST_LOG=debug` (rmcp stays held
at `info`, see above) to see them. The stages:

| `stage` | What it covers |
|---|---|
| `validate` | the argument checks and range handling before the tool runs |
| `upstream_fetch` | one request to a portal, every attempt, retry wait and rate-limit queue included; `detail` is the host, never a path or an argument |
| `parse` | a spreadsheet or PDF parse, the wait for one of the two parsing slots included |
| `sanitise` | cleaning the cells, names and pages of a downloaded file (the `read_tabular_resource` and `read_pdf_resource` paths) |
| `serialise` | serialising the answer to measure it against the response budget |
| `size_check` | comparing that size with the one-megabyte budget |

`upstream_fetch` and `parse` run inside the shared cache refresh, a task of its own that one
caller does not own (several callers wait on one download). Their lines therefore do not carry
the call's `tool_call` span or `call_id`; the host and the time order tie them to the call.

`sanitise` is logged by the CKAN spreadsheet and PDF readers only; the other tools' cleaning
is not a stage. In the same log, the stage durations of a call add up to less than its
`duration_ms`; the remainder is the tool's own work.

### What a call and a retry log

Each call ends with one line inside its span. A success is `tool call` at `info`; a call the
client withdrew is `info` with `outcome: cancelled`; a failure is `tool call failed` at
`warn`, with:

| Field | What it holds |
|---|---|
| `outcome` | `tool_error` (the model read it) or `protocol_error` (the client was refused) |
| `kind` | The error tag the model read (`portal_unavailable`, `budget_exceeded`, `not_found`, …), or `protocol_<code>` for a JSON-RPC error, or `unstructured` for a tool error without this family's payload. rmcp's own refusal of arguments it cannot deserialise is reshaped into `invalid_arguments` before it is logged, so `unstructured` is only what a future SDK might say |
| `reason` | The message the model read, cut at 300 characters. A latitude or longitude the caller sent is `…` here: it can be where the caller stands |
| `duration_ms` | How long the call ran |

Each retry of a portal request is `retrying portal request` at `info`, with `host`,
`attempt`, `delay_ms` and `error`. The retry policy bounds retries (five attempts for most
hosts), so this cannot flood, and it tells a portal answering on its fourth attempt from one
answering on its first.

When `tn-ins-mcp` answers from the catalogue recorded on 2026-08-02 because the portal refused
or did not answer, it logs `INS would not serve its catalogue; answering from the recorded one`
at `warn`, with `kind` and `recorded_on`: once for each failed request for the catalogue, so
at most once a minute. The call itself can still end as a success.

### What is never logged

Secrets, and full raw untrusted payloads. Portal text reaches the model through
`ResultEnvelope` with a `PortalSourcedText` caveat, not through the log. The data-handling
reading of these lines, and the list of every field, is in
[`DATA-HANDLING.md`](DATA-HANDLING.md).

## Metrics

Counters live in the process. The server logs them as one structured event on shutdown
(`"metrics snapshot"`, with the whole snapshot as JSON), because in stdio mode there is no
port to scrape, and a session that answered two hundred calls would otherwise end without
anyone seeing its latency distribution. In remote mode `/readyz` also reports them while the
process runs (see [`DEPLOYMENT.md`](DEPLOYMENT.md)).

Per tool, the snapshot holds:

- `ok`, `tool_errors`, `protocol_errors` and `cancelled`;
- `total_micros` and `max_micros`;
- `in_flight`, the calls of the tool running right now (a gauge);
- `response_bytes_total` and `response_bytes_max`, the serialised size of its answers (a
  refused or failed call adds the size of its error answer, a protocol error 0);
- a latency histogram.

The process-wide counters:

| Counter | Counts | Fed by |
|---|---|---|
| `upstream_retries` | retries of portal requests: one per attempt that failed and was tried again, so a request answered on its fourth attempt adds three | every HTTP client a server builds, through `tn-http`'s transport observer |
| `upstream_failures` | portal requests the portal did not serve, after their retries: unreachable, a server error or "too many requests" every time, or a certificate this client refuses. Not a 4xx (a dataset id a model guessed is the portal answering), and not a redirect this client refused | the same |
| `upstream_relayed` | portal requests answered through the relay of `TN_RELAY_URL`, because the site did not answer this program. In the readiness report, `upstream.relayed` | the same |
| `cache_hits` | cache lookups answered from a fresh entry, without waiting on a portal | every cache a server builds, through `Cache::counted_in` |
| `cache_misses` | cache lookups that needed a refresh, whether or not it succeeded | the same |
| `cache_stale_served` | answers served from an entry past its age because its refresh failed; each carried a `Stale` caveat | the same |
| `cache_incomplete_refreshes` | refreshes that came back partial and were discarded, keeping the last complete value | the same; today the environment ministry's discovery, when the page lists fewer workbooks than expected, and the interior ministry's listing, when it no longer parses |
| `results_scrubbed` | successful tool results the dispatch-level scrub changed (#335): a hidden-format or control character was still in one after the tool's own cleaning. Non-zero means some tool, or a path in one, relies on the backstop; the log line names the tool, never the content | `tn_mcp_common::dispatch` |
| `drift_signals` | drift signals emitted (below) | the drift detectors |
| `auth_failures` | remote mode: requests refused for their credential, whatever the status (also the readiness report's `auth_failures`) | the remote edge |
| `auth_refusals` | the same requests by [reason](#why-a-credential-was-refused) (also in the readiness report) | the remote edge |
| `oauth_key_refresh_failures` | OAuth mode: fetches of the issuer's keys that failed after the start (also in the readiness report) | the remote edge |
| `rate_limited` | remote mode: requests refused with `429` because a rate limit was spent (also the readiness report's `rate_limited`) | the remote edge |
| `origin_refused` | remote mode: requests refused with `403` for their `Origin` (also the readiness report's `origin_refused`) | the remote edge |
| `sessions_open` | remote mode: HTTP sessions open right now, for clients of revisions before `2026-07-28`: a gauge (in the readiness report, `sessions.open`; the next six are beside it) | the remote edge |
| `sessions_opened` | remote mode: sessions opened by an `initialize` | the remote edge |
| `sessions_refused_full` | remote mode: `initialize` requests refused with `503` because `TN_MCP_SESSION_MAX` sessions were open | the remote edge |
| `sessions_ended_idle` | remote mode: sessions ended because they served nothing for `TN_MCP_SESSION_IDLE_SECS` | the remote edge |
| `sessions_ended_unanswered_pings` | remote mode: sessions ended because `TN_MCP_PING_MISSES` pings in a row got no answer | the remote edge |
| `sessions_refused_credential` | remote mode: requests refused with `404` because another token opened the session they named | the remote edge |
| `session_pings_unanswered` | remote mode: pings sent in a session that got no answer in time (in the readiness report, `sessions.pings_unanswered`) | the remote edge |
| `parse_slots_held` | parsing slots held right now, of the two each process has: gauges, not counts, so they fall | `tn_mcp_common::off_the_workers`; a process-wide value, carrying no file name |
| `parses_abandoned` | of those, parses whose caller was answered at the 30 s deadline or went away (a cancelled request) and which still run; at two, new spreadsheet and PDF reads are refused at once until one ends ([`KNOWN-LIMITATIONS.md`](KNOWN-LIMITATIONS.md)) | the same |
| `tool_calls_in_flight` | tool calls admitted and not yet answered: a gauge | `tn_mcp_common::admission`; process-wide |
| `tool_calls_refused_busy` | calls refused at once because `TN_MCP_MAX_IN_FLIGHT`, or one portal's share of it (`TN_MCP_MAX_IN_FLIGHT_PER_PORTAL`), was reached (#161); each is a retryable `budget_exceeded` that no portal saw. A call over the stdio call rate (`TN_MCP_STDIO_CALL_RPS`) is not in it | the same |
| `download_bytes_held` | bytes of downloaded spreadsheets held in memory from the end of the download to the end of the parse: a gauge | the same |
| `download_bytes_peak` | the most `download_bytes_held` has been since startup | the same |
| `uptime_seconds` | seconds since the process started | the process clock |

Each server hands its `Metrics` to every client and cache it builds, and a test per server
fails if one of them does not report the upstream and cache counters (CODE-09).

### How the counters are built

| Counter | Rule |
|---|---|
| `tool_errors`, `protocol_errors` | kept apart: a tool error means the portal or the request was wrong, a protocol error means the client or this server is. Arguments a tool refuses are tool errors, `invalid_arguments`, so the model is told how to fix them. `protocol_errors` counts unknown tool names and server bugs only |
| `cancelled` | a call the client withdrew, or whose connection closed. Logged at `info`; no answer was sent |
| Latency buckets | `10 / 50 / 250 / 1 000 / 5 000 / 30 000 / +Inf` ms, as `latency_buckets_ms: [{le_ms, count}, ...]` with cumulative counts, as Prometheus does. A cached answer lands in under 35 ms, a healthy `package_search` around 250 ms, and the INS dictionary took 40 s |
| P50, P95, P99 | an upper bound: the `le_ms` of the first bucket whose `count` is at least `ceil(q × N)`. A P95 of "at most 5 000 ms" may be 1 001 or 4 999, and a P99 in `+Inf` says only "over 30 s". `ToolStats::latency_quantile_bound_ms` does this in code |
| Mean and worst case | `total_micros / calls` and `max_micros` |
| Several tools or restarts | add the cumulative counts bucket by bucket, and read the sum the same way |
| Unknown tool names | one `<unknown>` bucket: names come from the wire, and a caller looping over random strings would otherwise exhaust memory |

There is no `metrics` crate and no Prometheus exporter: with stdio there is no socket to mount a scrape endpoint on.
`MetricsSnapshot` is a plain serialisable value, and remote mode renders its process-wide counters into `/readyz`.

## Portal drift

Portal drift is the signal worth alerting on, and the reason this crate exists. Five of nine
documented endpoints had drifted or died before a line of code was written (2026-08), so
drift here is the normal condition.

It is also a quiet failure. A portal that goes down produces an error the model reports. A
portal that silently drops `ckanext-scheming` keeps answering with different data, and no
exception is raised anywhere.

| `drift_kind` | Meaning | Emitted today by | Why it is a wrong-answer risk |
|---|---|---|---|
| `ckan_capabilities_changed` | A portal's extension list changed since the last startup, or since the client last asked while the server was running | The CKAN servers, when a portal's check answers or a client's capability refresh finds a different list. Not for the culture catalogue: the pages it leaves open do not say its extensions | `scheming` gone means non-vanilla fields stop arriving; `spatial` gone means geographic filters silently match nothing |
| `mapped_resource_missing` | A resource id in a committed resource map (`crates/tn-ckan-server/resources/*.toml`) no longer resolves | The CKAN servers' `find_*` place tools, in the case below | A working domain tool becomes one that always fails |
| `datastore_deactivated` | A resource stopped being `datastore_active` | The same `find_*` place tools, when the portal refuses a pinned resource's rows and `resource_show` says it is no longer a DataStore table | Row queries degrade to file download: different data, different shape |
| `selector_matched_nothing` | A scraper found fewer files or rows than expected on a page | `tn-environnement-mcp`, when the open-data page lists fewer workbooks than expected; `tn-interieur-mcp`, when a listing page parses to no rows or the four division datasets cannot be joined; `tn-publications-mcp`, when a page no longer links its workbook, the list of bulletins has changed, or the layout of a workbook or a bulletin is new. Each also counts an incomplete refresh when it keeps a previous complete list, once per refresh however many callers wait | Zero workbooks means a redesign, not a withdrawal |
| `pinned_certificate_expiring` | The vendored Sectigo intermediate is near `notAfter` | Every binary, at startup (`tn_mcp_remote::run`): `*.interieur.gov.tn` is on the pinned profile as well | Expiry takes two portals offline at once, with an error that looks like their fault |

A `find_*` place tool emits `mapped_resource_missing` when the portal refuses a pinned
resource's rows and a following `resource_show` says the resource does not exist. Other tools
that read a mapped resource do not emit it; the `resource_map_live` suite finds those by hand
([`smoke-tests.md`](../06-runbooks/smoke-tests.md)).

### The alert rule

```
drift_kind exists AND level >= WARN
```

That is the whole rule. `drift_kind` is on every drift event and stays stable when the
wording of a message changes, so a new signal is covered without changing the rule. Every
kind in the table above has a production emitter, which
`tests/conformance/tests/drift_signals_emitted.rs` checks.

A portal repairing its certificate chain is not reported: nothing here probes the chain
without the pin, so a person who notices removes the pin.

### Capability refresh while running

A CKAN client does not keep the list it detected at connect for the life of the process. A
call that depends on a capability (row queries, bulk export) asks the portal's `status_show`
again in either of two cases:

- the last probe is an hour old;
- the list says the capability is missing, or the portal's DataStore rejected a call, and the
  last probe is five minutes old.

The culture catalogue is not asked: its capabilities are in the list the program holds
([ADR-0040](../05-architecture/decisions/ADR-0040-a-catalogue-read-by-its-open-pages.md)).

One probe runs at a time; other calls go on with the current list, which is replaced as a
whole. A failed probe keeps the previous list and logs a warning. A probe that finds a
different list logs a warning, updates what `list_portals` reports and is compared with the
baseline like a check at start, so it counts as `ckan_capabilities_changed` (once per process
and portal, and only where a baseline file exists). The rule is `CapabilityRefresh` in
`tn-ckan-client`.

### Cross-restart comparison

A change shows only beside the last list, so the server keeps a fingerprint of each portal's extensions.

![A state machine for the capabilities of one portal. A portal seen for the first time is recorded and nothing is reported. While its list stays the same, nothing is reported. When the list differs, the change is reported at every start, until someone accepts it with TN_DRIFT_ACCEPT=1. A portal that does not answer is not observed, so its record does not move.](../assets/diagrams/drift-baseline.svg)

| Variable | Effect |
|---|---|
| `TN_DRIFT_BASELINE` | Explicit path to the baseline file |
| `XDG_STATE_HOME` / `LOCALAPPDATA` / `HOME` | Fall back to `<state>/tunisia-open-data-mcp/drift-baseline.json` |
| `TN_DRIFT_ACCEPT` | Set to `1` for one run to accept the changes that run reports as the new baseline |

With none of the paths set, drift across restarts is not detected.

| Rule | Why |
|---|---|
| A first observation is never drift | a fresh install that alarms on every portal teaches an operator to mute the alert |
| A portal that does not answer is not observed | recording it with no extensions would fire "everything removed" now and "everything added" when it comes back |
| A reported change stays reported until you accept it, or delete the file | a log line nobody read cannot make it the new normal |
| A corrupt baseline is reported, not reset | a silent reset would report no drift forever |
| The file is shared and written under a lock (#240) | every CKAN binary on a machine uses the same path. The lock, `drift-baseline.json.lock`, is waited for at most two seconds; then the update is skipped with a warning, `could not update the drift baseline` |
| It is replaced as a whole | a staging file, `drift-baseline.json.<pid>-<n>.tmp`, is flushed and renamed. Those a killed process left are removed by the next update |

## Tracing

Distributed tracing is not enabled. The spans carry correlation IDs, so an exporter is a
subscriber layer away, but a stdio server invoked by a desktop client has no second hop to
trace. Tracing is worth its cost only in remote mode.

## Audit

Operations that touch untrusted input are logged with enough detail to troubleshoot (host,
tool, call id, outcome, duration) and never with secrets or full raw payloads.
`tn_mcp_security::Redacted` and `redact_url` exist so a URL with a query string cannot reach
the log by accident.

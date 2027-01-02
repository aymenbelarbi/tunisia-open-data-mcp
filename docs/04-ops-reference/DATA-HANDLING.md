# Data Handling

This page tells an operator and a reviewer what the servers keep, log and cache, and which
controls the operator must provide. It describes what the code does on the date below. It is
not a legal opinion, and nothing here says what a law requires; questions that need a qualified
legal review are listed under [Flagged for review](#flagged-for-review). Written 2026-12-19 and
awaiting review by the Security Owner.

The servers keep no account, no query history and no stored result. They relay portal rows as
published, and the application does not decide whether a row may be relayed
([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md),
[register of 2026-12-18](../07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md)).

The controls are described in [`SECURITY-MODEL.md`](../01-program/SECURITY-MODEL.md), the log
lines in [`OBSERVABILITY.md`](OBSERVABILITY.md) and the cache lifetimes in
[`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md). This page says which
of them hold what, and does not copy them.

## What is kept, by data class

![Tool arguments go to the portal the tool names. Results go to the caller. Error reasons go to the caller and to the log. Log lines go to standard error, and so does one snapshot of the counters when the process stops; the operator decides where standard error is kept. Counters, bearer tokens and caches live in the memory of the process and are gone when it stops. The INS catalogue alone can also be kept in one directory on disk, when the operator sets TN_INS_CACHE_DIR.](../assets/diagrams/data-kept.svg)

| Data class | Kept by the application? | Where | How long | Application control | Assumed from the operator |
|---|---|---|---|---|---|
| Tool arguments (search terms, identifiers) | No. Forwarded to the portal named by the tool, held in memory for the call, never written to the application log | The portal receives them (a search term in a request, in the clear for the two plaintext portals) | The call | No argument field is logged (`tests/conformance/tests/log_content.rs`, [below](#how-this-page-is-kept-true)); remote mode refuses plaintext portals unless `TN_REFUSE_PLAINTEXT=0` | The portal's own log retention is the portal's. With `TN_LOG_UNTRUSTED=1` the MCP library logs whole requests at `debug`: decide where those logs go before you set it |
| A caller's position (`near_latitude`, `near_longitude`, `latitude`, `longitude`) | No, in three places: it is in no log line, in no cache key, and it is sent to a publisher only when the publisher has to compute with it. The answer then says so | The place tools, `find_containing_areas` and `find_geographic_features` compute the answer in the program, so the position does not leave it: a map service is asked for its whole layer. `read_grid_values` asks for a part of a file, which tells its publisher the square or the block the point is in. Two of its layers, `sea-depth` and `magnetic-anomaly`, ask a service for the point itself, rounded to about 100 metres and one kilometre, and their `limits` say so. `get_geographic_evidence` reads through these tools, and the plan of `find_geographic_sources` marks with `sends_position` each step that gives the point away | The call | `a_coordinate_reaches_no_line_of_the_log` in `tests/conformance/tests/log_content.rs`; the rule is [ADR-0030](../05-architecture/decisions/ADR-0030-geographic-questions.md) | With `TN_LOG_UNTRUSTED=1` the MCP library logs whole requests, positions included. Do not set it where callers ask about the place they are at. Whether a position is personal data is [a question for a lawyer](../07-reference/GEO-LEGAL-QUESTIONS.md#position-of-a-person) |
| Results (rows, text, files) | No. Returned to the caller; portal data held for reuse only as the cache row says | The caller's client; in-memory caches | The call | Results are scrubbed of hidden characters at dispatch; results are never logged, only their size is counted | What the client and the model host keep |
| Error reasons | Not stored. Returned to the caller and written to the log, clipped to 300 characters | The log line `tool call failed`; the caller | Log retention | Clipping and one-line shape (`crates/tn-mcp-common/src/instrument.rs::a_long_reason_is_clipped_on_a_character_boundary`). A reason can quote a value the caller sent, such as a mistyped identifier or search term, and a 4xx excerpt of the portal's reply. A refused latitude or longitude is quoted to the caller and replaced by `…` in the log (`a_coordinate_reaches_no_line_of_the_log`) | Treat the logs as holding fragments of what callers typed |
| Application logs and remote-edge events | The process writes to standard error and keeps nothing | Wherever the operator sends standard error | Operator-defined | Fields are listed [below](#fields-the-application-logs); edge events carry no row content, tool name, argument, token or portal payload; tokens appear only as labels | Set a retention period, an access rule and an owner for the log; the application has no rotation or deletion |
| Caches | Yes, public portal data and metadata | In memory, per server process; one opt-in directory on disk for the INS catalogue (metadata only) when `TN_INS_CACHE_DIR` is set | Per surface: minutes to 24 hours plus a stated grace; observations and DataStore rows are never cached ([`state-and-cache-policy.md`](../05-architecture/state-and-cache-policy.md)). Disk entries are served for 24 hours plus 12 hours of grace; removing the directory removes them | Keys are validated; the directory must belong to the server user and not be writable by others (`crates/tn-cache/tests/private_dir.rs::a_directory_other_users_can_write_to_is_refused`). Caches are shared by every caller of the process and hold no caller identity | The directory's disk encryption and backups |
| Metrics counters | Yes, counts and timings only | In memory; one snapshot is logged at shutdown; the full `/readyz` report shows process-wide counters in remote mode | The process | No caller identity, argument or result in any counter; unknown tool names fold into one bucket | Who may read the full `/readyz` report: only a holder of a valid token, unless the operator sets `TN_MCP_READYZ_DETAIL=1`, which shows it to anyone who can reach the port |
| Static bearer tokens | Held in memory from `TN_MCP_TOKEN` or `TN_MCP_TOKEN_FILE`; the application writes no copy | The operator's environment or token file | Until removed from the file or the process stops | Constant-time comparison; never logged, only labels; `Debug` prints a count (`crates/tn-mcp-remote/src/tokens.rs::debug_never_prints_a_token`); the file is refused when group- or world-writable or over 64 KiB | Secret storage, file permissions, rotation, and key management for anything stored at rest |
| OAuth access tokens, in [OAuth mode](DEPLOYMENT.md#oauth-mode) | No. Read from the request, checked and dropped. What is kept is a hash of the issuer, subject and client, for the rate limit | Memory; the hash is also the `token` field of a log line | The request; the hash until the caller's bucket is dropped or the process stops | No token and no claim value is logged or returned (`crates/tn-mcp-remote/tests/oauth.rs::no_log_line_holds_a_token_or_the_value_of_a_claim`) | The authorization server: who may get a token, how long it lives, and what that server records |
| The issuer's public keys, in OAuth mode | In memory. They are public | The process | Until replaced by a fetch or the process stops | Fetched with no credential and nothing from a caller | None |

`tn-ins-mcp` also carries, inside the program, the catalogue it recorded from INS on
2026-08-02: cubes, their dimensions and declared periods, and no observation
([ADR-0017](../05-architecture/decisions/ADR-0017-recorded-ins-catalogue.md)). It is public
portal metadata. It holds nothing from a caller, it is not a cache entry and it is not written
to disk.

## Fields the application logs

This section lists every field a call or a remote-edge event writes. The test `log_content.rs`
runs a real call and fails when a field is logged that is not named here. No field holds an
argument, a result row or a token.

| Field | Where | Holds |
|---|---|---|
| `server`, `tool` | the span of every call | The server's name and the tool called |
| `call_id` | the span of every call | `<pid>-<sequence>`, to tie lines of one call together |
| `boot` | the span of every call; edge events | The time the process started, in Unix seconds |
| `outcome`, `duration_ms` | the call's closing line | The result class and how long it took |
| `kind`, `reason` | the line `tool call failed` | The error tag and the message the model read, cut at 300 characters; may quote what a caller sent, except a latitude or longitude, which is `…` |
| `host`, `attempt`, `delay_ms`, `error` | the line `retrying portal request` | The portal's host, the attempt number, the wait and the transport error, which names the host and status and, for a 4xx, a redacted excerpt of the portal's reply |
| `kind`, `recorded_on` | the line `INS would not serve its catalogue; answering from the recorded one` | The kind of failure and the date of the recorded catalogue |
| `stage`, `detail`, `duration_us` | `debug` stage lines | A step of the call, its host (never a path or argument) and its time |
| `request_id`, `reason` | the `debug` line `ending a subscription` | The id the client gave its `subscriptions/listen`, cut at 64 characters, and the server's own fixed reason |
| `event`, `server`, `bind`, `auth`, `tokens`, `rps`, `endpoint`, `origins` | the `startup` event | Configuration the operator set |
| `token`, `peer`, `status`, `reason` | the `request` event | The token label (in OAuth mode, a hash that stands for the caller), the peer address as the server sees it (a proxy's, behind one), the response status |
| `refused_from_peer_this_minute`, `lines_left_out` | `auth_refused`, `origin_refused` | Counts of refusals and of lines not written |
| `url`, `keys`, `error`, `cause` | OAuth mode: the lines on the issuer's keys, and the event `oauth_keys_not_refreshed` | The configured address, how many keys it gave, and why a fetch failed |
| `peer`, `status`, `reason` | `origin_refused` | The peer address, `403` and why; never the `Origin` value |
| `bucket`, `retry_after_seconds`, `refused_to_peer_this_minute` | `rate_limited` | Which limit was spent and counts |
| `token`, `peer`, `status`, `reason`, `refused_from_peer_this_minute`, `lines_left_out` | `session_refused` | The token label, the peer address, the status and why; never the session's id |

The MCP library's own lines (targets beginning `rmcp`) are held at `info`, where they name
protocol methods and no argument or result. One of them holds more: the line for a cancelled
call has the reason the client gave. The id of an HTTP session is in no line. At `debug` they carry whole requests and results,
which is why `TN_LOG_UNTRUSTED=1` is an operator decision ([`OBSERVABILITY.md`](OBSERVABILITY.md)).

## What the operator must provide

The application cannot provide these. A deployment that needs them provides them in front of or
around the process; this page does not design the deployment.

1. Log retention and access. Decide how long standard error is kept, who reads it and who
   deletes it. The recommended maximum is for the owner to choose and is not set here.
2. Handling of peer addresses and token labels. Remote-mode lines carry them, so hold them as
   log content. Whether they are personal data is a question for qualified review, not decided
   here.
3. Transport security and who may reach the port: TLS termination, per-address limits and the
   open or closed state of `/readyz` ([`DEPLOYMENT.md`](DEPLOYMENT.md)).
4. Secret storage for the token file or variable, its mode, and its rotation
   ([`DEPLOYMENT.md`](DEPLOYMENT.md#token-rotation-and-compromise)).
5. Encryption at rest and backups for the log destination and, if `TN_INS_CACHE_DIR` is set,
   that directory. The application stores nothing else on disk.
6. The decision whether to enable `TN_LOG_UNTRUSTED=1`. It lifts the ceiling on the MCP
   library's request and result logging; with it, arguments and results reach the log.

## What a portal sees

The server's requests carry the search term or identifier and a user agent naming this project
and its version. The two plaintext portals receive them in the clear unless refused. The portal
may log them, and this project does not control that.

With `TN_RELAY_URL` set, a Tunisian portal that did not answer gets the same request from the relay, which adds its operator's
contact address. The relay's operator can then see the addresses asked for. `tn-relay` writes none of them to its log and keeps no
page ([what it logs](OBSERVABILITY.md#what-a-relay-logs)).

## How this page is kept true

`tests/conformance/tests/log_content.rs` sends a distinctive string through a real client and
server. It fails if the string appears in the captured log on the success path, or on the
failure path anywhere but the clipped `reason`. It sends a distinctive point to every tool that
takes one, accepted and refused, and fails if a line written at `debug` or above holds it. It also
fails when a call or edge event logs a field that the section above does not name.

## Flagged for review

These questions are not decided here and need a qualified legal review:

- whether peer addresses, token labels or the text of a failure reason are personal data in a
  given deployment;
- any retention period or notification duty;
- whether relaying a given portal column is permitted
  ([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)).

Two items are open: the Security Owner's review of this page, and the recommended maximum log
retention.

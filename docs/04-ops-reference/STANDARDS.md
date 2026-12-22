# Standards the servers meet, and the proof

This page maps each MCP rule and each common practice for MCP servers to what the eight
programs do about it and to the test that fails if they stop. It is for a reviewer who wants to
check a claim against its proof. A row whose proof cannot be named is in
[Not proven or not done](#not-proven-or-not-done). The tests run offline in the default
`cargo test --workspace --locked` unless the row says otherwise; `./scripts/ci-local.sh` runs
them all and is the gate a change must pass.

## The bar

No measure of a good MCP server is agreed, so this page fixes one. A release meets the bar
when every line below passes on the programs it ships.

| # | Claim | Pass line | Last result | How to repeat |
|---|---|---|---|---|
| 1 | The programs conform to the protocol | The official conformance suite and the MCP Inspector, at revisions `2025-11-25` and `2026-07-28`: no check fails or warns outside the recorded baseline, and no baseline entry is left over | Pass: 1,575 checks in 18 suite runs, none outside the baseline, and the Inspector check held for 8 of 8 programs | `tests/official-conformance/run.sh --programs DIR` |
| 2 | The official SDK clients work with them | The Python and TypeScript clients, over stdio and Streamable HTTP, with both handshakes: no check fails | Pass: 1,368 passed, none failed, 160 did not apply | `sh tests/sdk-interop/run.sh OUT --programs DIR` |
| 3 | They start faster than the reference servers | Every program's median cold start is below the fastest reference server's, in the same run | Pass in two runs: 6.64 to 17.92 ms against 100.22 to 458.40 ms | `scripts/bench-compare/outside.sh DIR OUT` |
| 4 | They hold less memory than the reference servers | Every program's resident memory after the timed loops is below the smallest reference server's, in the same run | Pass in two runs: 9,868 to 15,988 kB against 73,104 to 130,632 kB | the same |
| 5 | They answer `ping` at least as fast | Every program's median `ping` is at or below the fastest reference server's, in the same run | Pass in two runs, by 0.013 ms: 0.037 to 0.039 ms against 0.051 to 0.482 ms | the same |
| 6 | With no network a call is answered, not hung | `tn-opendata-mcp` answers a `search` with `portal_unavailable` and stops within 8 seconds, in a network namespace with no route | Pass: 3 s for the x86_64 program and 3 s for the ARM one under emulation, from the release manifest | `scripts/release-local.sh`, which drops an archive that fails |
| 7 | After the input ends, every request read is answered whole | A 600 KiB answer read 7 seconds late arrives whole over pipes, sockets and the plain handles | Pass | `cargo test -p tn-environnement-mcp --test standard_streams` |
| 8 | The budgets hold and the gate passes | Size, start-up, `tools/list` time and memory at rest stay within `tests/conformance/perf/release-budgets.json`, and `./scripts/ci-local.sh` passes every step on the released commit | Pass: 24 of 24 steps on the released commit. Each release's run is in the [release runbook](../06-runbooks/release-local.md) | `./scripts/ci-local.sh` |

The results are of the programs in the 1.3.0 release archive, measured on 2026-12-22.

Lines 1 and 2 rest on a measure someone else set: the protocol's own conformance suite,
Inspector and SDK clients. Lines 3 to 5 are this page's own comparison, and lines 6 to 8 are
this project's own pass lines.

The reference servers are the four that the protocol's maintainers publish;
[PERFORMANCE.md](PERFORMANCE.md#beside-reference-servers-written-by-the-protocols-maintainers)
names them and has every figure. What the bar does not show:

- **Another machine, client or system.** Lines 3 to 5 compare medians from one harness on one
  Linux machine. No line was run on macOS or Windows.
- **A wide margin on `ping`.** Line 5 passed by 0.013 ms, and the p99 ranges overlap.
- **A call that reads data.** No portal is reached in any of these runs.
- **Every statement of the specification.** The suite checks what it has scenarios for. The
  [comparison with the specification's text](../07-reference/SPECIFICATION-COMPARISON.md) reads 319 statements against the servers, and
  34 of them are met in part or not met.

The release script enforces line 6, and the gate enforces lines 7 and 8. Lines 1 to 5 are run
by hand after each release build.

## Which protocol revision the page covers

The specification revision is `2026-07-28`, the newest revision that
[COMPATIBILITY.md](../01-program/COMPATIBILITY.md#protocol-feature-support) records. The
specification's own versioning page named `2026-07-28` as the current protocol version when it
was read on 2026-12-20. A draft exists beyond it, and the servers do not implement the draft.
The servers were compared with the specification's text on 2026-12-22, statement by statement.
Of 319 statements that bind a server, version 1.3.0 meets 165; 130 do not apply, 14 are met in
part and 10 are not met ([comparison](../07-reference/SPECIFICATION-COMPARISON.md)).

The servers answer `initialize` at revisions `2024-11-05` to `2025-11-25`, and they answer the
stateless `server/discover` handshake of `2026-07-28`. The full feature table is in
[COMPATIBILITY.md](../01-program/COMPATIBILITY.md#protocol-feature-support).

## Capabilities declared at `initialize`

| Capability | Declared by | What it covers |
|---|---|---|
| `tools` | all eight programs, without `listChanged` | `tools/list` and `tools/call` |
| `resources` | each program that lists `read_tabular_resource` (five in all), without `subscribe` or `listChanged` | one static page, the table preview for MCP Apps hosts |

No other capability is declared: no `prompts`, `completions`, `logging`, `experimental` or
`extensions`. `the_page_lists_every_declared_capability` in
`tests/conformance/tests/standards_page.rs` fails when a program declares a capability this
table does not name, and when the table names one that no program declares.

## Proven

| Standard or practice | What the servers do | Proof (test in file) | Not proven |
|---|---|---|---|
| Protocol revisions negotiated | An `initialize` is answered at the client's revision from `2024-11-05` to `2025-11-25`; one naming `2026-07-28` meets the newest handshake revision | `every_server_negotiates_down_to_the_first_revision` in `tests/conformance/tests/client_simulation.rs`; `an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake` in `tests/conformance/tests/client_simulation.rs` | Behaviour with clients other than the SDK's own client and the TypeScript SDK run by hand |
| Protocol revisions refused | Over HTTP an unknown revision is answered `-32022` with the supported list and status 400; a header that disagrees with the body is refused | `an_unsupported_version_is_32022_with_the_supported_list_and_status_400` in `crates/tn-mcp-remote/tests/wire.rs`; `a_protocol_version_header_that_disagrees_with_the_body_is_refused` in `crates/tn-mcp-remote/tests/protocol_abuse.rs` | |
| Lifecycle and capabilities | Only the capabilities above are declared; a method of an undeclared feature answers `-32601` | `only_the_tools_capability_is_declared` in `crates/tn-mcp-common/src/identity.rs`; `the_capability_register_matches_what_is_declared_and_called` in `tests/conformance/tests/protocol.rs`; `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs`; `resources_are_declared_bare_and_only_beside_the_previewed_tool` in `tests/conformance/tests/table_preview.rs` | |
| Server instructions | Every program explains its corpus in `instructions` before the first call | `every_server_explains_its_corpus_before_the_first_call` in `tests/conformance/tests/protocol.rs` | Whether a given client shows them to its model |
| Tool names | Lower snake case, an allowed verb first, unique across the eight programs, frozen by a golden file | `every_tool_name_is_lowercase_snake_case` in `tests/conformance/tests/protocol.rs`; `tool_names_are_unique_within_and_across_servers` in `tests/conformance/tests/protocol.rs`; `the_tool_surface_matches_the_golden_record` in `tests/conformance/tests/protocol.rs` | |
| Tool descriptions | Each description says when to use the tool, within a length rule, and names no Rust path | `every_tool_description_helps_a_model_choose` in `tests/conformance/tests/protocol.rs`; `nothing_advertised_names_a_rust_path` in `tests/conformance/tests/protocol.rs` | That a model picks the right tool from them |
| Input schemas | Closed objects in the JSON Schema subset clients read; an unknown argument is refused by name; frozen by a golden file | `every_input_schema_is_closed_and_uses_only_standard_keywords` in `tests/conformance/tests/client_portability.rs`; `an_argument_the_tool_does_not_take_is_refused_by_name` in `tests/conformance/tests/client_simulation.rs`; `the_tool_schemas_match_the_golden_record` in `tests/conformance/tests/protocol.rs` | |
| Annotations and titles | Every tool has a `title` and `annotations` with the same title, `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`, `openWorldHint: true` | `every_tool_is_annotated_read_only_and_titled` in `tests/conformance/tests/protocol.rs` | |
| Structured output and output schemas | Every tool declares an object `outputSchema`; a success carries `structuredContent` and the same facts as text, so a client that reads only text loses nothing; an output schema carries no `format` outside `date`, `date-time`, `uri` and `email` (the Rust number formats `uint`, `uint32`, `uint64`, `int64` and `double` are removed, with no `maximum` added), so a validator logs no unknown-format warning | `every_tool_declares_both_schemas` in `tests/conformance/tests/protocol.rs`; `no_advertised_schema_carries_a_format_outside_the_standard_list` in `tests/conformance/tests/client_portability.rs`; `a_tool_answer_is_readable_without_structured_content` in `tests/conformance/tests/client_simulation.rs`; every served tool has a structured result that validates against the schema the same connection lists: `every_structured_result_validates_against_its_output_schema` in `tests/conformance/tests/perf_harness/output_schema.rs`, `the_tools_without_a_recording_return_results_that_match_their_output_schema` and `every_served_tool_has_a_structured_result_checked_against_its_schema` in `tests/conformance/tests/perf_harness/output_schema_rest.rs`, `the_results_of_the_tools_that_download_match_their_output_schema` in `crates/tn-ckan-server/src/server/output_schema.rs` | What a live portal returns: where no recording exists, the check is fed portal answers written for it. The validator covers the keywords the schemas use and fails on any other |
| Error results and the failure object | A failure a model should read is a result with `isError: true`, text and a failure object in `_meta`, and no `structuredContent`; a protocol fault is a JSON-RPC error | `a_tool_error_carries_no_structured_content` in `crates/tn-mcp-common/src/error.rs`; `every_kind_lands_on_the_intended_side` in `crates/tn-mcp-common/src/error.rs`; `an_ok_error_result_is_a_tool_error_because_the_model_reads_it` in `crates/tn-mcp-common/src/instrument.rs` | |
| Cancellation | A cancelled call, or a closed connection, stops the call | `a_call_the_client_cancels_is_dropped` in `tests/conformance/tests/instrumentation.rs`; `closing_the_connection_cancels_a_call_that_has_not_answered` in `crates/tn-mcp-remote/tests/wire.rs` | |
| Progress | `notifications/progress` every five seconds, only for a request that carries a progress token | `a_long_call_reports_progress_before_its_result` in `tests/conformance/tests/instrumentation.rs` | |
| Timeouts and deadlines | Every call ends within 600 seconds with a result or a tool error; a parse is cut at 30 seconds; each portal's retries fit two requests in the deadline; a stale cached value is served when a refresh is slow | `a_call_past_its_deadline_is_answered_and_stopped` in `tests/conformance/tests/instrumentation.rs`; `a_slow_parse_is_abandoned_at_the_deadline` in `crates/tn-mcp-common/src/blocking.rs`; `every_host_has_a_budget_that_two_sequential_requests_fit_in_the_tool_deadline` in `crates/tn-http/tests/retry_budget.rs`; `a_stale_value_is_served_at_the_deadline_while_one_refresh_continues_and_fills_the_cache` in `crates/tn-cache/tests/refresh_deadline.rs` | Real clients' own timeouts, which are often shorter |
| Paging | The tool list is complete in one page; every tool that caps its rows can read past the cap; a cursor the server never issued is refused with `-32602` | `a_tool_list_is_complete_and_public_for_five_minutes` in `crates/tn-mcp-common/src/surface.rs`; `every_capped_tool_can_read_past_its_cap` in `tests/conformance/tests/paging.rs`; `tools_list_refuses_a_cursor_on_every_program` in `tests/conformance/tests/list_cursors.rs` | |
| Cache hints on the surface | `tools/list` and `server/discover` carry `ttlMs` and `cacheScope` where the revision has them | `a_modern_client_is_told_the_surface_is_cacheable` in `tests/conformance/tests/client_simulation.rs` | |
| Untrusted portal text marked | Text a portal wrote is cleaned of hidden characters and labelled as portal text in every result and error that carries it | `every_tool_that_returns_portal_text_cleans_it` in `tests/conformance/tests/sanitisation.rs`; `every_tool_that_returns_portal_text_says_so` in `tests/conformance/tests/sanitisation.rs`; `every_error_path_that_reaches_the_model_cleans_portal_text` in `tests/conformance/tests/sanitisation.rs` | That a model treats labelled text as data |
| Read-only at the HTTP client | No code can send a write to a portal | `no_code_in_this_family_can_write_to_a_portal` in `tests/conformance/tests/read_only.rs` | |
| TLS | Certificate checks are never turned off; a redirect to plain HTTP from a TLS host is refused; a refused certificate is not retried | `no_code_in_this_family_bypasses_tls_verification` in `tests/conformance/tests/read_only.rs`; `a_redirect_into_plaintext_is_a_downgrade_for_every_tls_host` in `crates/tn-http/src/tls.rs`; `a_refused_certificate_is_never_retried` in `crates/tn-http/src/error.rs` | The live portals' certificates, which only a live run sees |
| Stdio hygiene | While a program serves, nothing but the protocol is written to standard output, and logs go to standard error. `--version` and `--help` print their text and exit without serving | `nothing_but_the_protocol_writes_to_standard_output` in `tests/conformance/tests/stdio_hygiene.rs`; the running release programs, one stdout line per request: `release_programs_stay_within_their_budgets` in `tests/conformance/tests/release_programs.rs` (needs the release build; `scripts/ci-local.sh` runs it) | |
| Streamable HTTP: origin check | A request from an origin nobody listed is refused with 403, before the token is read. On loopback, a request whose origin is the address it was sent to is served ([ADR-0019](../05-architecture/decisions/ADR-0019-a-server-is-its-own-origin-on-loopback.md)); a rebinding request is refused though its origin matches its `Host` | `an_origin_nobody_listed_is_refused_with_403`, `a_disallowed_origin_is_403_whatever_the_token_and_charges_no_rate_limit`, `a_request_from_the_servers_own_loopback_address_is_served` and `a_rebinding_request_is_refused_though_its_origin_matches_its_host` in `crates/tn-mcp-remote/tests/edge.rs` | |
| Streamable HTTP: bearer token | A wrong token is refused exactly like a missing one; logs name the token's label, never the token | `a_wrong_token_is_refused_exactly_like_a_missing_one` in `crates/tn-mcp-remote/tests/edge.rs`; `log_lines_name_the_token_label_and_never_the_token` in `crates/tn-mcp-remote/tests/edge.rs` | |
| Streamable HTTP: rate limit | A caller over its rate is refused by its own bucket and counted | `a_caller_over_its_own_rate_is_refused_by_its_own_bucket_and_counted` in `crates/tn-mcp-remote/src/limits.rs` | |
| Streamable HTTP: refusals | A refusal that the SDK writes as plain text leaves the edge as a JSON-RPC error: `-32022` with the supported revisions for a version the server does not speak, `-32020` for a version header that is not text, `-32600` for 405, 406, 415 and a disallowed `Host` | `an_unsupported_version_in_the_header_alone_is_32022_as_when_the_body_names_it`, `a_version_header_that_is_not_text_is_32020_with_status_400`, `an_accept_header_without_the_event_stream_is_a_406_json_rpc_error` and `a_body_that_is_not_declared_json_is_a_415_json_rpc_error` in `crates/tn-mcp-remote/tests/wire.rs` | |
| Stdio: rate limit on tool calls | Tool calls over stdio pass a token bucket, 100 at once and then 50 a second unless set otherwise; a call past it is refused before the tool runs ([ADR-0020](../05-architecture/decisions/ADR-0020-subscriptions-pings-and-the-stdio-call-limit.md)) | `the_burst_is_served_the_next_call_is_refused_and_tokens_come_back_at_the_rate` in `crates/tn-mcp-common/src/admission.rs`; `over_stdio_a_call_over_the_rate_is_refused_like_one_over_the_cap` in `servers/tn-opendata-mcp/tests/call_rate.rs` | |
| Subscriptions | `subscriptions/listen` is acknowledged with an empty filter and closed at once with a final result: the servers have nothing to announce (ADR-0020) | `a_subscription_is_acknowledged_with_nothing_and_ends_at_once` in `tests/conformance/tests/subscriptions.rs`; `over_http_a_subscription_is_acknowledged_with_nothing_and_the_stream_closes` in `servers/tn-opendata-mcp/tests/subscriptions_http.rs` | |
| Streamable HTTP: sessions | Stateless: no answer carries a session id, and one the client sends is ignored | `no_answer_carries_a_session_id` in `crates/tn-mcp-remote/tests/wire.rs`; `a_session_id_the_client_supplies_is_ignored` in `crates/tn-mcp-remote/tests/wire.rs` | |
| Logging | Logs go to the operator on standard error, never to the client; search strings are not logged on success; `logging/setLevel` answers `-32601` | `a_search_string_is_not_logged_on_the_success_path` in `tests/conformance/tests/log_content.rs`; `every_field_a_call_logs_is_named_on_the_data_handling_page` in `tests/conformance/tests/log_content.rs`; `every_method_of_a_declined_feature_is_method_not_found` in `tests/conformance/tests/client_capabilities.rs` | |
| Packaging (MCP Bundles) | One manifest per program; each starts a program that exists, asks for no setting, and the packaging tool is pinned | `each_manifest_starts_a_server_that_exists` in `tests/conformance/tests/mcpb_bundles.rs`; `the_packaging_tool_is_pinned_and_the_release_packs_every_manifest` in `tests/conformance/tests/mcpb_bundles.rs` | That each bundle installs in a desktop client |
| MCP Apps page | One static page, named on the one tool it previews; any other resource address is refused | `the_page_is_named_on_the_one_tool_it_previews` in `tests/conformance/tests/table_preview.rs`; `a_client_is_served_the_one_page_and_nothing_else` in `tests/conformance/tests/table_preview.rs` | How each host renders it |
| Supply chain: lockfile | Every build and test runs with `--locked` | `every_workflow_builds_from_the_lockfile` in `tests/conformance/tests/workflow_hygiene.rs` | |
| Supply chain: audit and deny | The security scan runs `cargo audit` and `cargo deny`, the local gate runs the scan, and both scanners accept the same advisories | `the_local_run_covers_the_security_scan_and_is_named_as_the_gate` in `tests/conformance/tests/ci_parity.rs`; `both_scanners_accept_the_same_advisories_and_the_security_model_records_them` in `tests/conformance/tests/security_floors.rs` | |
| Supply chain: SBOM | The release's bill of materials lists every crate that ships | `nothing_that_ships_is_left_out_of_the_merged_document` in `tests/conformance/tests/sbom.rs` | |
| Tool-list size | Each program's `tools/list` stays within its byte budget | `every_tool_list_fits_its_budget` in `tests/conformance/tests/protocol.rs` | |
| Performance budgets | Size, start-up, memory, requests per call, response bytes and parse scaling are held to budgets | the tests listed in [PERFORMANCE.md](PERFORMANCE.md#budgets-and-the-tests-that-hold-them), for example `a_second_run_reproduces_every_count_and_the_baseline_holds` in `tests/conformance/tests/perf_harness/main.rs` | The portals' network latency |

## Run with outside clients

The tests above use the servers' own SDK. Five dated runs used the protocol's official tooling
or a client application instead. One script repeats each. None needs a network while it runs; the two of 2026-12-22
first download the packages they use.

| What was run | Date | Result | Record |
|---|---|---|---|
| The official Python SDK client (`mcp` 2.3.0) and the official TypeScript client (2.6.0), against all eight programs, over stdio and Streamable HTTP, with both handshakes | 2026-12-21, and 2026-12-22 against 1.2.0, 1.2.1 and 1.3.0 | 1,368 checks passed, none failed, 160 did not apply, each time | [SECOND-CLIENT-RUN.md](../07-reference/SECOND-CLIENT-RUN.md#recorded-run-2026-12-21) |
| Claude Code 2.1.353, with `tn-opendata-mcp` and `tn-ins-mcp` installed together | 2026-12-21 | Connected to both, listed every tool, kept each server's `search` and `fetch` apart, read a designed failure, printed no warning | [CLIENT-VERIFICATION.md](../07-reference/CLIENT-VERIFICATION.md#claude-code) |
| A reference server written with the official Python SDK, serving the same tool list, measured beside the programs | 2026-12-21 | `tools/list` in 0.72 ms over stdio against 2.76 ms, and 1,338 to 2,953 requests per second over HTTP against 371 to 410. The program also started faster and held less memory | [PERFORMANCE.md](PERFORMANCE.md#compared-with-a-reference-server-on-the-official-python-sdk) |
| The official conformance suite (`@modelcontextprotocol/conformance` 0.2.0), against all eight programs and a test fixture, at revisions `2025-11-25` and `2026-07-28`; then the MCP Inspector command line (`@modelcontextprotocol/inspector` 2.20.0), against each program over stdio | 2026-12-22, against 1.3.0 | 1,575 checks: 984 passed, 539 are baselined as not applying, 52 are information only. None failed or warned outside the baseline. The Inspector listed every tool and reported no schema error | [OFFICIAL-CONFORMANCE-RUN.md](../07-reference/OFFICIAL-CONFORMANCE-RUN.md#recorded-run-version-130) |
| Four reference servers that the protocol's maintainers publish (three on the TypeScript SDK, one on the Python SDK), measured beside the programs over stdio | 2026-12-22, against 1.3.0 | Cold start: 6.64 to 17.92 ms against 100.22 to 458.40 ms. Resident memory: 9,868 to 15,988 kB against 73,104 to 130,632 kB. Median `ping`: 0.037 to 0.039 ms against 0.051 to 0.482 ms. Every program was ahead of every reference server on the first two in both runs, and on `ping` too | [PERFORMANCE.md](PERFORMANCE.md#the-same-measure-on-130) |

## Not proven or not done

| Standard or practice | State | What would prove it or close it |
|---|---|---|
| Authorization (OAuth 2.1) | Not done, by decision: remote mode serves one operator with static bearer tokens (ADR-0007) | A decision to serve more than one party |
| Tasks extension | Not done, by decision: a call is answered when it finishes or at the 600-second deadline | A decision to support long-running calls without holding the request |
| Interoperability with named desktop clients | Claude Code was run on 2026-12-21 ([Run with outside clients](#run-with-outside-clients)). No desktop assistant and no hosted connector has been run | A recorded session per client, repeated at each release |
| Statements of the specification met in part or not met | 24 of 319 in the [comparison of 2026-12-22](../07-reference/SPECIFICATION-COMPARISON.md#what-is-not-met-or-met-in-part): 19 by decision and 5 from the behaviour of the SDK | Each row of the comparison says what would close it |

These are also in [KNOWN-LIMITATIONS.md](KNOWN-LIMITATIONS.md#protocol-limitations).

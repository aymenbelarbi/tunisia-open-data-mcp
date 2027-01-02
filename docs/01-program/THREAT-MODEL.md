# Threat Model

**Status: written 2026-12-19, awaiting sign-off by the Security Owner.** An agent wrote this document from
the code and the accepted decisions, and an agent cannot sign it off. Issue #225 waits for a review recorded
[here](#sign-off).

Who may attack what, across which boundary, and what answers it.

![An attack tree. The goal is harm through the server. It can be reached in four ways: false or hidden text that steers the model, a hostile file that exhausts the process, a flood that exhausts a portal, or a poisoned dependency. Under each way stands the control that answers it.](../assets/diagrams/attack-tree.svg)

| For | Read |
|---|---|
| how each control is built, and what it does not cover | [`SECURITY-MODEL.md`](SECURITY-MODEL.md) |
| how to report a weakness | [`SECURITY.md`](../../SECURITY.md) |
| how to run a server safely | [`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md) |
| the decisions behind this page | [ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md), [ADR-0009](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md), [ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md) |

Every row below names a control and a test. `tests/conformance/tests/threat_model.rs` checks that each test
exists.

## Scope

| In scope | Out of scope |
|---|---|
| Read-only servers over public sources | Accounts, stored results, history and payments: there are none |
| stdio, for one local client | The operator, who holds the process, the logs and the tokens |
| Streamable HTTP, for the clients of one operator | Questions of law. This page draws no legal conclusion |

About a caller the programs keep only what the
[data-handling statement](../04-ops-reference/DATA-HANDLING.md) lists. Rows are given as the portal published
them ([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)).

## Assets

| Asset | Why it matters | Control | Test |
|---|---|---|---|
| Static bearer tokens (remote mode, default) | A token is the only credential; whoever holds one can spend the server's portal capacity | Constant-time compare, labels instead of tokens in logs, file mode and owner checks, re-read without restart | `crates/tn-mcp-remote/tests/edge.rs::a_token_removed_from_the_file_is_refused_without_a_restart`; `crates/tn-mcp-remote/src/tokens.rs::debug_never_prints_a_token` |
| The token of a relay (`TN_RELAY_TOKEN`) | Its holder can read the recorded sites through someone's machine in Tunisia, at that token's rate | Sent only to the relay's address, over https or inside this machine; never printed; on the relay one line for each program, removed by editing a file | `crates/tn-http/src/relay.rs::nothing_prints_the_address_or_the_token`; `crates/tn-relay/tests/relay.rs::a_token_over_its_rate_is_told_when_to_come_back` |
| OAuth access tokens (OAuth mode) | A token admits its holder until it expires | Signature, issuer, audience, time and scope checks; no token or claim in a log or an answer | `crates/tn-mcp-remote/tests/oauth.rs::each_wrong_token_is_refused_with_the_class_of_what_is_wrong`; `crates/tn-mcp-remote/tests/oauth.rs::no_log_line_holds_a_token_or_the_value_of_a_claim` |
| Portals' capacity | Government portals are fragile; INS went down once from unthrottled requests | Per-portal rate limit, per-token and global buckets, a rate of tool calls over stdio, admission caps, authentication at the edge | `crates/tn-mcp-remote/tests/edge.rs::the_rate_limit_returns_429_with_retry_after`; `tests/conformance/tests/admission.rs::calls_beyond_the_in_flight_cap_are_refused_at_once_and_never_reach_the_portal` |
| Integrity of model-facing text | Portal text reaches a model that may act on it | Scrub at the sanitiser, again at dispatch, envelope separation, `portal_sourced_text` caveat | `tests/conformance/tests/sanitisation_behaviour.rs::no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal` |
| The tool surface | Clients wrote tool names and schemas into prompts and configs | Golden files | `tests/conformance/tests/protocol.rs::the_tool_surface_matches_the_golden_record` |
| Supply chain and release artefacts | A poisoned dependency or archive reaches every operator | `cargo-deny`, `cargo-audit`, locked builds, advisory floors, SBOM, checksums | `tests/conformance/tests/security_floors.rs::no_locked_version_is_below_the_release_that_fixed_its_advisory` |
| Where a caller is | A point asked about can be the place the caller stands at | In no log line and no cache key; given to a publisher only where it has to compute with the point, rounded, and the plan says so | `tests/conformance/tests/log_content.rs::a_coordinate_reaches_no_line_of_the_log`; `crates/tn-geo-server/tests/feature_layers.rs::the_point_and_the_words_asked_about_never_reach_a_publisher` |
| The disk cache (INS catalogue, opt-in) | A tampered entry would be served as portal data | Private directory, owner and mode checks at open | `crates/tn-cache/tests/private_dir.rs::a_directory_other_users_can_write_to_is_refused` |

By decision, customer data, accounts, usage records, payments and stored queries are not assets.

**The words of a query are not confidential.** They go to a portal, which writes them to logs this project
does not control, and two portals have no HTTPS. Remote mode refuses those two unless the operator sets
`TN_REFUSE_PLAINTEXT=0`
(`crates/tn-http/tests/plaintext_refusal.rs::the_remote_default_sends_nothing_in_the_clear`).

## Threat actors

| Actor | In scope | Control | Accepted residual risk |
|---|---|---|---|
| Hostile or compromised portal (text, files, redirects) | Yes, the main one | Allowlist on every hop, size and ratio caps, parser bounds, a worker process for legacy XLS and PDF, sanitising | Well-formed false data; visible injected text; the other parsers run in the server's own process ([parser-worker.md](../05-architecture/parser-worker.md), [ADR-0009](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md)) |
| Publisher of a map or a grid, in Tunisia or abroad | Yes, as a portal is | A list of hosts of its own, and on the two shared map hosts only the listed organisations; no address, shape or query from a caller (`tests/conformance/tests/geo_security.rs::no_geography_tool_takes_an_address_a_query_or_a_shape`); limits on each [outline](SECURITY-MODEL.md#limits-on-areas-and-places-707), [answer](SECURITY-MODEL.md#limits-on-the-answers-of-map-services-766) and [grid](SECURITY-MODEL.md#limits-on-grids-752-753) | It learns the block of a file that holds the point, and two services the rounded point. A well-formed wrong number passes; a second source can show it |
| Network attacker on the path | Yes | TLS verification never bypassed; pinned intermediate for `*.data.gov.tn` | The two plaintext portals in stdio mode: declared per host, caveated on every result |
| Unauthenticated remote caller | Yes | An `Origin` that is not allowed is refused with `403`, then the bearer check, both before the protocol; refusals sampled and counted; unauthenticated floods do not use the quota | None known beyond volume at the proxy's layer |
| Authenticated client or malicious token holder | Partly | Per-label rate bucket, removal by label within about 30 seconds | Authenticated clients are indistinguishable in what they may do: one gate over read-only tools. A holder can spend its bucket and read public data. Recorded for the Security Owner to accept or reject |
| Operator of a relay | Trusted for the pages it brings | A program asks it only for the recorded Tunisian sites, and only when one is silent; the answer says `route: relay` | It can read and change those pages. Use a relay only from someone you would let choose your data |
| Holder of a relay token, or someone who found the relay | Yes | `401` without a token; a list of sites, robots rules, one request form, a rate for each token and for each site | A holder can spend the rate and read public pages |
| Authorization server (OAuth mode) | Trusted for who gets a token | `https`, the issuer compared exactly, a time and size limit on what is fetched; the last good keys stay in force when it fails | Whoever controls it, or its signing key, can admit any caller to the read-only tools. A token it withdraws works until it expires |
| Model steered by injected portal text (prompt injection) | Mitigated, not prevented | Labelling, scrub, separation of data, caveats and provenance | Injected text that is visible and well formed reaches the model. Recorded for the Security Owner to accept or reject |
| Local user on the host | Partly | `0700` cache directory, token file checks | A user who is the server's own user, or root |
| Malicious maintainer or dependency author | Partly | Locked dependencies, scans, golden files | A commit that edits a golden file with the tool it pins; one maintainer reviews everything ([Accepted positions](SECURITY-MODEL.md#accepted-positions-adr-0009)) |
| Operator (insider) | Out of scope | None: the operator holds the process, the logs and the token file | The operator can do anything the process can |

## Trust boundaries

![A data-flow diagram with five numbered boundaries. 1: the client reaches the server edge. 2: the edge passes the call to tool dispatch. 3: dispatch asks a portal through the host allowlist. 4: dispatch reads and writes the private disk cache. 5: the answer returns to the client, scrubbed and in an envelope.](../assets/diagrams/trust-boundaries.svg)

| Boundary | Enforced in | Test | External assumption |
|---|---|---|---|
| 1. Client to server | `crates/tn-mcp-remote/src/auth.rs`, `oauth.rs`, `serve.rs` (remote); none over stdio, where the client launches the process | `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_request_never_reaches_the_tool_surface` | TLS termination, per-address limits and storage of logs are the operator's layer in front |
| 2. Server edge to tool dispatch | `crates/tn-mcp-common/src/instrument.rs` (admission, deadline, scrub, byte ceiling) | `tests/conformance/tests/admission.rs::calls_beyond_the_in_flight_cap_are_refused_at_once_and_never_reach_the_portal` | None |
| 3. Server to portal | `crates/tn-http/src/allowlist.rs`, `tls.rs`; no tool takes a URL from the caller | `crates/tn-http/tests/redirect_allowlist.rs::a_redirect_off_the_allowlist_is_refused_before_the_request_is_sent` | The portal's own correctness; its certificate chain where pinned |
| 4. Server to its disk cache | `crates/tn-cache/src/private.rs` | `crates/tn-cache/tests/private_dir.rs::a_directory_other_users_can_write_to_is_refused` | The directory belongs to the server user |
| 3a. Server to relay, where one is set | `crates/tn-http/src/relay.rs` | `crates/tn-http/tests/relay_route.rs::an_answer_that_no_relay_wrote_is_not_read` | The operator of the relay is honest |
| 3b. Relay to portal | `crates/tn-relay/src/sites.rs`, `robots.rs`, and the allowlist of 3 | `crates/tn-relay/tests/relay.rs::what_the_relay_does_not_carry_is_refused_before_the_site_is_asked` | The tunnel or proxy in front of it ends TLS on the same machine |
| 5. Result to model | `crates/tn-mcp-security/src/sanitise.rs`, `crates/tn-mcp-common/src/backstop.rs` | `tests/conformance/tests/sanitisation_behaviour.rs::no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal` | What the model host does with the text |

## Abuse cases by published capability

Every server declares the tools capability
(`crates/tn-mcp-common/src/identity.rs::only_the_tools_capability_is_declared`, decision
[ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).
The programs that list `read_tabular_resource`, five of the ten, also declare the resources
capability, for one static page that shows that tool's rows as a table
(`tests/conformance/tests/table_preview.rs::resources_are_declared_bare_and_only_beside_the_previewed_tool`,
decision [ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md)).

`tests/conformance/tests/threat_model.rs` fails when a tool of the pinned surface
(`tests/conformance/golden/tool-surface.txt`) has no row below, or when a capability type is
missing from the first table.

| Capability type | Offered | Abuse case and answer |
|---|---|---|
| Tools | Yes, all read-only | Rows below |
| Resources | One static page, on five programs | A caller asks for another address to read a file or a portal: only the page's exact address is served, and the page is a constant compiled into the program (`tests/conformance/tests/table_preview.rs::a_client_is_served_the_one_page_and_nothing_else`). A portal cell tries to run script in the page: the page writes every value as text and names no other origin (`crates/tn-ckan-server/src/widget.rs::the_page_we_wrote_names_no_other_origin`). Nothing to subscribe to; a further page needs a decision record |
| Prompts | **Not offered** | Server-supplied prompt text cannot reach a client |

Every tool is annotated read-only and takes no URL: the server chooses the destination.
Arguments reach the portal named by the tool. Their length limits are enforced at
dispatch ([Argument size limits](SECURITY-MODEL.md#argument-size-limits-213)).

| Tools | What an attacker tries | Control | Test |
|---|---|---|---|
| `search`, `fetch`, `search_tunisian_open_data`, `search_ins_indicators`, `search_interior_datasets` | Plant instructions in titles and notes; make `fetch` retrieve an unintended host; smuggle a secret out in a query | Sanitiser and dispatch scrub; no tool takes a URL from the caller; allowlist | `tests/conformance/tests/sanitisation_behaviour.rs::no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal` |
| `list_portals`, `list_organizations`, `list_themes`, `list_ins_cubes`, `describe_ins_cube`, `get_dataset_metadata`, `get_resource_schema`, `get_interior_dataset`, `get_administrative_divisions`, `list_environment_inventories`, `list_climate_stations`, `list_publications`, `list_publication_issues` | Hidden characters in catalogue text; a scraped link pointing off the allowlist | Same scrub; links filtered through the download allowlist | `crates/tn-http/tests/redirect_allowlist.rs::a_redirect_off_the_allowlist_is_refused_before_the_request_is_sent` |
| `read_tabular_resource`, `query_tabular_dataset`, `read_pdf_resource`, `read_environment_inventory`, `read_publication_table`, `read_publication_text` | A zip bomb, an oversized or pathological spreadsheet or PDF; many concurrent large files | Size, ratio and parsed-byte budgets, with the data of a PDF's pictures overwritten before it is measured or read; blocking pool with two slots and a deadline; files-held cap | `tests/conformance/tests/admission.rs::calls_beyond_the_in_flight_cap_are_refused_at_once_and_never_reach_the_portal` |
| `get_foreign_trade`, `search_public_procurement` | A name of a product, a country or a buyer that carries instructions or hidden characters; words that change the address asked; the name of a person who won a contract | Same scrub; the caller's words are encoded as one value of a fixed address; a winner who is a person is never named, nor is a field this program does not know | `crates/tn-publications/tests/procurement.rs::a_person_who_won_is_not_named` |
| `find_administrative_areas`, `find_containing_areas`, `list_geographic_layers` | A point that makes the program test every outline again and again; a name that carries instructions back in the answer; a list of points sent to learn where a person goes | The outlines are bounded when they are read and each is ruled out by its box first; every name and number in an answer comes from the tables inside the program, and a refused value is scrubbed before it is repeated; no position reaches the log | `tests/conformance/tests/log_content.rs::a_coordinate_reaches_no_line_of_the_log` |
| `find_geographic_features` | A map service that sends a very large or malformed outline, or an error page in place of a map; text in a name or a detail that carries instructions; a caller who wants the program to ask an address of their choice | The answer is capped at 32 MiB and an outline at 250,000 corners, and a file is parsed in a worker process; names and details are scrubbed; every address is fixed in a table, on a list of hosts of its own, and on the shared map host only the paths of two bodies are open | `crates/tn-geo-server/tests/feature_layers.rs` and `a_shared_map_host_is_open_for_one_organisation_only` in `crates/tn-http/src/allowlist.rs` |
| `read_grid_values` | A grid file built to exhaust memory or to keep the program asking: a header that claims a huge image, a block that unpacks to gigabytes, an index that points in circles; a file that is replaced between two reads; an answer that ignores the range and sends the whole file | Size, number of entries, block and unpacked block have limits that are checked before anything is fetched or unpacked for them, and a value may take ten reads at most; parts with different marks of edition are dropped and read again; an answer longer than what was asked for is refused; every address is fixed in a table, and the caller chooses only a layer, a point and a time | `crates/tn-geo-grid/tests/against_gdal.rs`, `crates/tn-http/tests/partial_read.rs`, `parts_of_two_editions_are_never_put_together` in `crates/tn-geo-server/tests/grid_values.rs`, and two fuzz targets |
| `find_geographic_sources`, `get_geographic_evidence` | One question that makes the program ask many publishers; a source that stays silent so that another, chosen by an attacker, answers in its place; a publisher that learns where a person is; words in a source's answer that change the conclusion | A plan is made before the first request and is refused when it costs more than 24 reads; a source is given 60 seconds and the plan is made again at most twice; the sources are a fixed table, a replaced one is named in `substitutions`, and the confidence drops; the plan marks each step that sends the position; the conclusion is written from the program's own sentences and numbers, and a name from a publisher is scrubbed like any other | `crates/tn-geo-server/tests/request_ceilings.rs::no_evidence_costs_more_requests_than_the_ceiling`, `crates/tn-geo-server/tests/evidence.rs::a_source_that_is_silent_is_replaced_and_the_answer_is_worth_less` |
| `get_ins_observations` | Deeply nested XML; a request that makes the INS portal do heavy work | Depth and node caps; request checks; rate limit | `docs/05-architecture/ins-request-checks.md` names the checks |
| `get_climate_observations`, `find_agricultural_cooperatives`, `find_crop_production_data`, `find_cultural_events`, `find_cultural_sites`, `find_taxi_lines`, `find_transport_stops`, `find_water_resource_data` | Repeated paging to extract a whole table; fan-out reads that hammer a portal | Per-call row and page budgets; per-portal rate limit; no extraction detection in v1 (ADR-0007 item 5) | `crates/tn-mcp-remote/tests/edge.rs::the_rate_limit_returns_429_with_retry_after` |

## Abuse cases of the relay

`tn-relay` is no MCP server and offers no tool. It answers one request, `POST /fetch`, and a health check that asks no site.

![Network picture of a relay. Abroad, a program of this project sends its request over HTTPS, port 443, with a token. In Tunisia, on one machine, a proxy or the end of a tunnel receives it, ends the encryption and passes it to tn-relay, which listens on 127.0.0.1, port 8090, and on nothing else. tn-relay reads the file of tokens and the recorded list of sites with their robots rules. It asks the listed public sites over port 443, and those that serve no encryption over port 80. It writes one line for each request to the system journal. No other port of the machine has to be open.](../assets/diagrams/relay-machine.svg)

| What an attacker tries | What stops it | Test |
|---|---|---|
| Use it as an open proxy | The site must be on the recorded list, and the address must be that site's own form: https, its default port, no user name | `crates/tn-relay/src/sites.rs::the_recorded_sites_are_admitted_and_no_other_host` |
| Reach the machine's own network through it | The same refusal of addresses that are not public as in every program, on each redirect too | `crates/tn-http/tests/redirect_allowlist.rs` |
| Make it write to a site | GET, and four queries that only read | `crates/tn-relay/tests/relay.rs::the_four_queries_of_the_statistics_portal_are_carried_and_no_other_post` |
| Overload a small public site | Two requests a second to one site whoever asks, a rate for each token, eight pages at once | `crates/tn-relay/tests/relay.rs::a_token_over_its_rate_is_told_when_to_come_back` |
| Learn from its log what people read | A line has the site and no path, query or address of a caller | `crates/tn-relay/tests/log.rs::the_log_of_a_run_holds_no_path_no_query_and_no_address_of_a_caller` |
| Break it with a malformed request | At most 256 KiB within ten seconds, strict fields | the fuzz target `relay_request` |
| Put its own page in front of a program | An answer without the relay's header is not read | `crates/tn-http/tests/relay_route.rs::an_answer_that_no_relay_wrote_is_not_read` |

## Properties that hold whatever the client does

| Property | Test |
|---|---|
| No code in the family writes to a portal | `tests/conformance/tests/read_only.rs::no_code_in_this_family_can_write_to_a_portal` |
| TLS verification is never bypassed | `tests/conformance/tests/read_only.rs::no_code_in_this_family_bypasses_tls_verification` |
| A redirect off the allowlist is refused before it is sent | `crates/tn-http/tests/redirect_allowlist.rs::a_redirect_off_the_allowlist_is_refused_before_the_request_is_sent` |
| An unauthenticated request never reaches the tool surface | `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_request_never_reaches_the_tool_surface` |
| An `Origin` that is not allowed is `403` whatever the token, and charges no rate limit | `crates/tn-mcp-remote/tests/edge.rs::a_disallowed_origin_is_403_whatever_the_token_and_charges_no_rate_limit` |
| The edge refuses exactly the `Origin` values the library refuses | `crates/tn-mcp-remote/src/origin.rs::the_allowlist_is_read_as_the_library_reads_it` |
| An unauthenticated flood does not consume the quota | `crates/tn-mcp-remote/tests/edge.rs::an_unauthenticated_flood_does_not_consume_the_quota` |
| The removed public mode cannot be configured back | `crates/tn-mcp-remote/tests/edge.rs::the_removed_public_mode_cannot_be_configured_into_an_edge` |
| The tool surface and schemas match the golden files | `tests/conformance/tests/protocol.rs::the_tool_schemas_match_the_golden_record` |
| Tools are the only capability declared, except resources for the one preview page | `tests/conformance/tests/table_preview.rs::resources_are_declared_bare_and_only_beside_the_previewed_tool` |
| No hidden or bidirectional character leaves in a result | `tests/conformance/tests/sanitisation_behaviour.rs::no_tool_returns_a_bidi_or_tag_character_from_a_hostile_portal` |
| A token is never printed | `crates/tn-mcp-remote/src/tokens.rs::debug_never_prints_a_token` |
| No dependency sits below the release that closed its advisory | `tests/conformance/tests/security_floors.rs::no_locked_version_is_below_the_release_that_fixed_its_advisory` |

## Open items

- ADR-0007 decides the remote identity model for static bearer tokens: one class, the client
  application, each with a label. ADR-0021 adds OAuth mode, where a caller is a hash of the
  token's issuer, subject and client. Both are one gate, so the row on the malicious token
  holder covers both.
- The Security Owner has yet to accept or reject the two recorded residual risks, prompt
  injection and the malicious token holder.

## Sign-off

Awaiting sign-off by the Security Owner. Nothing below this line has been reviewed.

| Reviewer role | Reviewed on | Outcome |
|---|---|---|
| Security Owner | not yet | awaiting |

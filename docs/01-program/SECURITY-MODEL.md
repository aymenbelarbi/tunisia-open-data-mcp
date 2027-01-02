# Security Model

<!-- historical-count: the prompt-injection section reports a measurement taken on
2026-08-04 over the twenty-two tools that returned portal-authored text at that date. It is
a dated finding with its own arithmetic, and rewriting the number as the surface grows
would destroy the evidence rather than update it. -->

How the servers defend themselves against hostile content, clients and dependencies. Each threat
names the code that answers it and what that code does not cover. The assets, the attackers and
the abuse of each tool are in [`THREAT-MODEL.md`](THREAT-MODEL.md).

| You are | Read |
|---|---|
| deciding whether to run these servers | [What answers each threat](#what-answers-each-threat), [Accepted positions](#accepted-positions-adr-0009) |
| running one on a network | [Authentication](#authentication), [Repeated-call DoS](#repeated-call-dos) |
| adding a tool | [Prompt injection](#prompt-injection), [Argument size limits](#argument-size-limits-213), [Read-only](#read-only-is-verified-at-run-time-212) |

## Contents

- [How a request is protected](#how-a-request-is-protected)
- [What answers each threat](#what-answers-each-threat)
- [How each threat is answered](#how-each-threat-is-answered)
- [Why every tool goes through the Sanitiser: the 2026-08-04 measurement](#why-every-tool-goes-through-the-sanitiser-the-2026-08-04-measurement)
- [Read-only is verified at run time (#212)](#read-only-is-verified-at-run-time-212)
- [Argument size limits (#213)](#argument-size-limits-213)
- [Re-measuring the PDF guard (#271)](#re-measuring-the-pdf-guard-271)
- [Accepted positions (ADR-0009)](#accepted-positions-adr-0009)
- [Accepted advisories](#accepted-advisories)
- [Advisories closed on 2026-12-07](#advisories-closed-on-2026-12-07)
- [Transport confidentiality](#transport-confidentiality)
- [Capability register (#374)](#capability-register-374)
- [Personal data in relayed rows](#personal-data-in-relayed-rows)
- [Portal file parsing](#portal-file-parsing)
- [Authentication](#authentication)
- [Approval](#approval)

## How a request is protected

![A data-flow diagram with five numbered boundaries. 1: the client reaches the server edge. 2: the edge passes the call to tool dispatch. 3: dispatch asks a portal through the host allowlist. 4: dispatch reads and writes the private disk cache. 5: the answer returns to the client, scrubbed and in an envelope.](../assets/diagrams/trust-boundaries.svg)

Portals, files and arguments are untrusted until they are checked. Five rules follow:

| Rule | What holds it |
|---|---|
| Least privilege | every tool is read only, by a test and by [a check while running](#read-only-is-verified-at-run-time-212) |
| Explicit allowlists | every request to a portal and [every redirect](#transport-confidentiality). Two other hosts can be asked, both named by the operator: the [issuer of tokens](#what-oauth-mode-fetches), in OAuth mode, and a [relay](#the-relay-in-tunisia-698-699) |
| Input checked at every boundary | every argument [declares its size](#argument-size-limits-213), and dispatch refuses a call over it |
| Output checked before it leaves | portal text goes through the `Sanitiser`, and dispatch [scrubs every result again](#prompt-injection) |
| Narrow scope | a capability beyond tools needs a recorded decision and a row in the [register](#capability-register-374) |

## What answers each threat

Each row names the code that implements a control and what it does not cover.

| Threat | The control, and where it lives | What it does not cover |
|---|---|---|
| **Prompt injection** | Portal text is cut to size, stripped of control and hidden characters, and labelled `portal_sourced_text`. Dispatch scrubs every result again. [Detail](#prompt-injection) | Detection: visible hostile text passes, labelled. [Detail](#what-prompt-injection-handling-does-not-cover) |
| **Tool poisoning** | The list of tools is pinned by `tests/conformance/golden/tool-surface.txt`; any rename or addition fails CI. Descriptions are checked for length and shape | A malicious *commit* that also updates the golden file. Accepted, see [Accepted positions](#accepted-positions-adr-0009) |
| **Resource poisoning** | Every download goes through `tn_http::HostAllowlist::portal_family`, built for the URL's own host, and every redirect is checked against the same list. [Detail](#resource-poisoning) | False content in good form; behind an HTTP proxy the address check is the proxy's. [Detail](#what-resource-poisoning-handling-does-not-cover) |
| **Local tampering with the cache or the token file** | The INS cache directory is private (`0700`) and its entries are checked on read. The token file is checked at start and at every reload. [Detail](#local-tampering-with-the-disk-cache-and-the-token-file) | A writer who is the server's own user, or root. No hash is stored |
| **Hidden state abuse** | No business state per connection. The portal registry is shared, and only the server changes it. An HTTP session of an earlier revision holds no business state and is bound to its token. [Detail](#session-abuse-over-http) | One token taking every session. If multi-round-trip calls (SEP-2322) are added, their `requestState` must be treated as untrusted |
| **Log forging** | Text this process did not write never starts a log line: control and hidden characters are escaped in every field. [Detail](#log-forging-through-text-a-client-or-a-portal-sent) | Misleading text without control characters; a log viewer that interprets escapes |
| **Path traversal** | A cache key becomes a file name only as a `SafeKey`: `tn_mcp_security::validate::cache_key` rejects separators, `..`, absolute paths, NUL and control characters. Another path would not compile | Nothing known |
| **File-parser abuse** | Size, ratio and cell limits, a look at the first bytes, a memory model of a PDF before it is parsed, and a worker process for legacy XLS and PDF. [Detail](#file-parser-abuse) | Bugs in the parsers themselves, and processor time only in part. [Detail](#what-file-parser-handling-does-not-cover) |
| **Repeated-call DoS** | A rate per portal, budgets per call, a 30 s parse deadline, one size limit for every answer, a rate of calls over stdio; in remote mode limits per token and 512 connections. [Detail](#repeated-call-dos) | A valid token that makes expensive but legal calls; a client that holds all 512 connections |
| **Supply-chain compromise** | `cargo-deny` (licences, yanked crates, registries) and `cargo-audit` in CI, an SBOM with every release, `Cargo.lock` committed and `--locked` in release builds. A release built by GitHub Actions also carries SLSA provenance; every release so far was built locally and has none ([`RELEASE.md`](../04-ops-reference/RELEASE.md)) | A compromise upstream that no advisory names yet |

One dependency was added for a feature: `pdf-extract`, with its `lopdf`, for the PDF files of the
national catalogue that hold text (96% of a first sample, 66% of a second). Every addition is
recorded in `CHANGELOG.md` with the measurement behind it.

## How each threat is answered

### Prompt injection

![A sequence. The portal's text reaches a tool. The tool passes every string through the Sanitiser, which cuts it, removes hidden characters and labels it as the portal's words. Dispatch scrubs the whole result again, whichever tool built it. The model receives data, a source and caveats in an envelope.](../assets/diagrams/text-scrub.svg)

| Step | What it does | Code |
|---|---|---|
| Clean | Portal text is cut at a limit and loses control characters and hidden formatting: bidi overrides, zero-width characters, tag characters that can hide a sentence behind a visible one, variation selectors, and every code point that Unicode marks default-ignorable | `tn_mcp_security::Sanitiser` over `Budget::sanitize_text`, with one list, `is_hidden_format` |
| Label | The result carries `portal_sourced_text` | the same |
| Errors and caveats | cleaned once each, in `ToolFailure::into_tool_response` and `ResultEnvelope::with_caveat`. Caveats of `fetch` are cleaned the same way | `tn-mcp-common` |
| Links | `list_environment_inventories` and the environment `search` return only links the download allowlist permits, with the query string removed. Those left out are counted in a caveat (#211) | `tn-html-crawl` |
| Notice | A `fetch` document's `text` starts with a notice that its source is not trusted. The type cannot be built without it | `FetchedDocument::new` |
| Scrub again | Every successful result loses the same characters once more, in its text blocks and its structured content, keys included (#335, ADR-0009 option S2) | `tn_mcp_common::backstop` |
| Instructions | The server tells the model to treat portal text as content | each server |

Some details:

| Case | Rule |
|---|---|
| A text that is cut | ends in ` [… truncated]`, inside the limit, and between characters as far as `crates/tn-mcp-security/src/cluster.rs` knows them |
| U+2028 and U+2029 | become a newline (#319) |
| Marks that Arabic needs (ZWJ, ZWNJ, LRM, RLM, ALM) | are kept. Accepted risk: a run of joiners can encode bits, though not text a model reads unprompted |
| Flag emoji of regions | lose their tags |
| The second scrub | cuts nothing, so a clean result comes through unchanged. A change is counted (`results_scrubbed`) and logged with the tool's name, so a tool that relies on it shows |
| Two keys that clean to one name | both stay, the later with `#2` |
| A text block with the JSON escape of a control character | is read as JSON and cleaned |

Tests hold it for every kind of server. They serve portals whose every string carries hostile
characters, call every tool with every argument, and fail if one of those characters comes back in
a result, a tool error or a protocol error:

| Test | Portal it imitates |
|---|---|
| `tests/conformance/tests/sanitisation_behaviour.rs` | a CKAN portal, with its DataStore full and empty |
| `sanitisation_behaviour_others.rs` | the INS XML, the interior ministry's pages, the environment ministry's page and workbooks, the finance ministry's pages, workbook and list of bulletins |
| `a_tool_that_skips_its_sanitiser_is_scrubbed_at_dispatch` in `instrumentation.rs` | a tool that never cleans |
| `sanitisation.rs` | none: it reads the source and accepts a module only if it builds or takes a `Sanitiser` in code |

#### What prompt-injection handling does not cover

Detection is not attempted. A title that says to ignore instructions passes, labelled. A filter that
can be evaded gives false confidence, so this control bounds and labels text and does not call it
safe.

Identifiers lose only hidden and control characters, which no real CKAN identifier holds, so a real
one never changes. Links are written again by the URL parser, which percent-encodes anything hidden
in them.

### Resource poisoning

![The first address and each redirect pass the same checks before a request is sent: the host is on the allowlist, the port is the default one of its scheme, the scheme is not weaker than before, no more than five redirects were followed, and the name resolves to a public address. One failure refuses the request, and the target is never asked.](../assets/diagrams/redirect-check.svg)

Three lists of hosts exist, kept apart so that no side can lead to another:

| List | Hosts | Used by |
|---|---|---|
| Portals | the API host of each portal | every program for the portals |
| Files of the portals | `data.transport.tn`, `s3-data.transport.tn`, `www.commune-metouia.gov.tn`, `www.commune-jendouba.gov.tn`, `www.marchespublics.gov.tn` | the same. Each host has a recorded fixture or a stated owner in the tests of `allowlist.rs` |
| Publishers, `HostAllowlist::publishers` | `www.finances.gov.tn`, `www.energiemines.gov.tn`, `www.onagri.nat.tn`, `www.bct.gov.tn`, `www.marchespublics.gov.tn`, `www.ins.tn`, `ec.europa.eu`, `comtradeapi.un.org`, `www.watchwater.tn` ([ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)) | `tn-publications-mcp` only. HTTPS only, once a second, exact names |

So an address in a portal's metadata cannot send a program to a ministry's website, and a link on a
ministry's page cannot send the publications program to a portal.

| Host taken off the list | Why |
|---|---|
| `openbaladiati.tn`, `app.openbaladiati.tn` (#209) | the first is now an unrelated blog, the second does not resolve |
| `www.cmam.tn` (#384) | no owner on record. A file there is answered without a request, as withheld for ownership, not as dead |

Formats are also allowlisted, and XLSX files are limited in size and ratio against zip bombs
(`tn_tabular::IngestLimits`).

#### What resource-poisoning handling does not cover

False content in good form: a portal that publishes wrong numbers looks like one that publishes
right ones. Behind an HTTP proxy, the proxy resolves the names, so the address check is its to make
([Proxy environment variables](#proxy-environment-variables-bypass-the-address-check-287)).

### Local tampering with the disk cache and the token file

| Object | Refused or skipped when | Code |
|---|---|---|
| INS cache directory (created `0700`) | it belongs to another user, or its group or others can write to it | `crates/tn-cache/src/private.rs`, ADR-0009 decision 6, #320 |
| A cache entry | it is not a regular file, belongs to another user, can be written by others, or is over 64 MiB. Its age is counted from the older of its stored time and its file's time | the same |
| Token file (`TN_MCP_TOKEN_FILE`), at start and at every reload | its group or others can write to it, it is over 64 KiB, or its owner is neither the server's user nor root. Readable by others: a warning | `crates/tn-mcp-remote/src/tokens.rs`, ADR-0007 |

Not covered: a writer who is the server's own user, or root. No hash is stored, because such a writer
can rewrite it too. On Windows only type and size are checked.

### Log forging through text a client or a portal sent

| Where the text goes | What is done | Code |
|---|---|---|
| Any field of the human log format | control characters, line and paragraph separators and hidden formatting are written as escapes, by the list the sanitiser uses (#222) | `one_line_fields` in `crates/tn-observability/src/logging.rs` |
| The name of a tool that a client sends | the same, and cut at 96 characters | `tn_observability::log_safe` |
| The JSON log format | every string is encoded | |

Tests: `foreign_text_stays_on_its_own_log_line_in_the_human_format` and
`a_client_supplied_name_cannot_forge_or_corrupt_a_log_line`, beside the code.

Not covered: text that misleads without a control character, such as a tool name that reads like a
log level. It stays on its own line, inside its field. A log viewer that interprets escapes is
outside this process.

### File-parser abuse

![A downloaded file first meets a size cap, then a look at its first bytes, then a limit on how far it may expand. Legacy XLS and PDF are then read by a worker process that is stopped at 28 seconds or 512 MiB, and other tables in the server within a cell limit. A file that fails a step is refused with the reason.](../assets/diagrams/file-gate.svg)

**A PDF** is measured before `lopdf` or `pdf-extract` sees it (`crates/tn-tabular/src/pdf_guard.rs`):

| What a hostile PDF could do | What is done first |
|---|---|
| hide a bomb in a picture | the data of every picture is overwritten, at the same length. Pictures hold no text |
| inflate without end | its streams are decoded against the same budget, with the filters and predictors that `lopdf` runs |
| fill memory with many objects | every object is charged at what `lopdf` measurably holds for it, against `IngestLimits::max_parsed_bytes` |
| hold one monstrous page | a page over the budget, its forms and font maps included, is skipped |
| be thousands of pages long | only the pages asked for are read, with the first eight to tell a scan from text (`PdfText::pages_parsed`). Ten pages of an 8,000-page file took about 2 s in a debug build, against 28 s for all |
| write endless text | the text of a page stops at the cell limit (32 KiB by default), and the answer at its byte budget |
| multiply glyphs with a font map | a map with more than 512 bytes for one code is refused. A 1,151-byte file held 1.96 GB and now peaks under 300 MiB |
| span huge ranges of widths | ranges over 65,536 codes are refused, and what is written is charged first |
| make the check itself slow | each stream length is looked up once. A file with 20,000 streams that took 85 s in a debug build takes about a second |
| refer to itself | page trees, forms, stream lengths, font maps and Type 1 programs that would recurse are refused |
| hide behind encryption | an encrypted PDF with a cross-reference or object stream is refused unread, as its own dictionaries describe it |
| crash the parser | a panic becomes a readable error |

**A sheet** has a limit on the cells it may expand into, `IngestLimits::max_cells`:

| Format | How it is bounded |
|---|---|
| XLSX | read cell by cell and refused as `SheetTooSparse` past the limit. Its text counts against the byte budget, and its style table is measured before it is opened |
| XLS | its strings and the cells that name them are added up before it is opened (`crates/tn-tabular/src/xls_guard.rs`), at three bytes a character, each sheet once for every entry that names it. Past `IngestLimits::max_uncompressed_bytes` it is refused as `TextTooLarge`. A 1.2 MB file that would hold 7.7 GB is refused in under 300 MiB (`crates/tn-tabular/tests/xls_hostile.rs`). Formulas that cells share are not bounded |

#### What file-parser handling does not cover

| Gap | What limits it |
|---|---|
| Bugs in `calamine`, `lopdf` or `csv` | The limits above reduce them and do not remove them. `unsafe_code = "forbid"` applies to this code, not to theirs |
| The PDF model is a model | Its costs are constants measured for `lopdf` 0.42. It does not cover `cff-parser`, which reads Type 1C fonts |
| Processor time | `pdf-extract` decodes a form each time it is drawn. Two files are parsed at a time; a file waits at most 30 s for a place and runs at most 30 s. A thread cannot be stopped, so an abandoned one runs on and keeps its place |
| The same, for legacy XLS and PDF | none: a worker process reads them and is stopped at 28 s or 512 MiB ([`parser-worker.md`](../05-architecture/parser-worker.md), #369) |

### Session abuse over HTTP

A client of a revision before `2026-07-28` works in a session, named by `Mcp-Session-Id`
([ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md)). The rules are
in `crates/tn-mcp-remote/src/sessions.rs`, each tested over a socket in
`crates/tn-mcp-remote/tests/sessions.rs`.

| An attacker tries to | What stops it |
|---|---|
| use a session id as a credential | every request is authenticated, in a session or not |
| guess an id | it is a version 4 UUID: 122 bits from the operating system |
| use someone else's id | a session belongs to the token that opened it. Another token gets the `404` of an unknown session, so the answer does not say that it exists. The attempt is counted (`sessions_refused_credential`) and logged as `session_refused` |
| read ids in the log | they are not there, unless the operator sets `TN_LOG_UNTRUSTED=1` |
| pile up sessions | at most `TN_MCP_SESSION_MAX` (256) are open. One ends after `TN_MCP_SESSION_IDLE_SECS` (300) without use, or `TN_MCP_PING_MISSES` (3) unanswered pings. Its place comes back even when the client left in the middle |
| get round a limit | `Origin`, token, rate limit, `Host` check and the limit on calls in flight apply as to any request |

Not covered: all tokens share the places, so one valid token can take them all, as fast as its rate
limit allows. The counters and the log show it, and removing the token stops it. Two people who share
a token share its sessions.

### Repeated-call DoS

| Limit | Every server | Over stdio | In remote mode |
|---|---|---|---|
| Requests to one portal | rate and retries in `tn-http` | | |
| Rows and pages of one call | a budget | | |
| Calls in flight | 32, and 16 for one portal | | |
| Files parsed at once | 2, each for at most 30 s | | |
| One call | stopped when its client cancels it, or after ten minutes | | |
| One answer | a limit in bytes, applied in `tn_mcp_common::dispatch` and not in each tool | | |
| Calls a second | | 100 at once, then 50 (`TN_MCP_STDIO_CALL_BURST`, `TN_MCP_STDIO_CALL_RPS`) | per token, with one limit for the whole server behind it. Never per address: behind a proxy all requests share one |
| Size of a request | | | a limit |
| Connections | | | 512. One is closed when it makes no request within ten seconds, pauses that long in its headers or body, stops reading, sits idle between requests, or leaves an HTTP/2 ping unanswered |

Not covered: a valid token that makes expensive but legal calls, since the rate is bounded and not the
cost. And a client whose connections keep making progress can hold all 512, the probes' included,
without a token. Only a proxy that limits connections per client stops that.

## Why every tool goes through the Sanitiser: the 2026-08-04 measurement

On 2026-08-04 the control against prompt injection was measured. It held in the design and not in the
code:

| Of the twenty-two tools that returned portal text | Did |
|---|---|
| fifteen | neither clean nor label |
| three | label without cleaning. `read_pdf_resource` returned raw output under a caveat that called it clean |
| two | clean some fields, and label only when something had been removed |

`get_dataset_metadata` cleaned three of its sixteen text fields and left `title_ar` and `notes_ar`
raw, where a right-to-left override hides best.

`Budget::sanitize_text` was right. Calling it was a choice each tool made for itself. The answer is
`tn_mcp_security::Sanitiser`: one value that every string of a portal goes through, and that remembers
whether it changed anything, so the caveat is derived.

| Part of it | For |
|---|---|
| `json`, `row` | records of a CKAN DataStore, where which field is text depends on the resource |
| `absorb` | tools that read several resources at once |

| Caveat | Says |
|---|---|
| `portal_sourced_text` | always: this text is not trusted, clean or not |
| `partial_coverage` | only when something was removed or cut |

`tests/conformance/tests/sanitisation.rs` names every tool, where its result is built and whether it
returns portal text. No tool is exempt: `a_tool_exempt_from_cleaning_returns_nothing_the_portal_wrote`
keeps that list empty.

## Read-only is verified at run time (#212)

Every tool declares `readOnlyHint`, and `tests/conformance/tests/read_only.rs` searches the source for
names of write operations. Neither sees a name built while running or an HTTP method. So two checks run
code:

| Where | Check |
|---|---|
| In the client | `tn_http::PortalClient::post_bytes` refuses a POST whose path is not in `tn_http::READ_ONLY_POST_PATHS`, with `HttpError::PostNotPermitted`, before a request is made. The list holds the four INS queries: `/WebApi/GetStructure`, `GetDimensionElements`, `GetData`, `GetDataBorders`. Everything else is a GET. An addition passes review |
| At imitation portals | The sweeps of `sanitisation_behaviour.rs` and `sanitisation_behaviour_others.rs` call every tool and record every request. They fail on anything but a GET or an INS query, and on a path that ends like a write (`rating`, `create`, `update`, `delete`, `upsert` and similar) |

Outside that client one file makes a request: `crates/tn-mcp-remote/src/oauth/keys.rs`, which gets an
authorization server's public keys. `read_only.rs` fails when another file builds an HTTP client, or
when that one sends anything but a `GET`.

A recording sees only the requests the fixtures cause. All sweeps also run with every optional argument,
to reach more.

## Argument size limits (#213)

Every free-text, list and map argument declares its size in the tool's input schema. Dispatch refuses a
call over it as `invalid_arguments`, before the tool runs and before any request leaves. The values
follow ADR-0009.

| Argument kind | Limit | Where it is declared |
|---|---|---|
| Any text argument: query, id, slug, column, sort, place, filter value | 256 characters | `tn_mcp_common::limits::text` |
| `tags` | 10 entries, 256 characters each | `catalog.rs`, `limits::list` |
| `indicators` | 20 entries, 256 characters each | `crates/tn-ins-client/src/server.rs`, `limits::list` |
| `fields` | 16 entries, 256 characters each | `limits::list` |
| `filters` | 16 entries, column names and values 256 characters each | `filters::scalar_values` |
| Rows asked of a CKAN portal, whoever calls | 5,000 in one request | `MAX_PAGE_ROWS` |
| Offset asked of a CKAN portal | 1,000,000 | `MAX_OFFSET` |

`tests/conformance/tests/argument_limits.rs` fails when an argument of any tool has no limit, or one
above the ADR's ceiling. Only a string with an `enum` is exempt.
`an_argument_over_its_declared_size_is_refused_before_the_tool_runs` shows the refusal.

### Limits on areas and places (#707)

The outlines of delegations are compiled into the program, and no tool accepts an outline from a caller. The limits
hold while the file is read, before the memory they bound is used:

| What | Limit | Where it is declared |
|---|---|---|
| Corners of one area | 250,000 | `tn_geo::area::MAX_CORNERS` |
| Rings of one area, holes included | 1,000 | `tn_geo::area::MAX_RINGS` |
| Areas in one file | 10,000 | `tn_geo::pack::MAX_AREAS` |
| Corners in one file | 2,500,000 | `tn_geo::pack::MAX_CORNERS` |
| Radius of a search around a point | 1,000 km, brought down with a caveat | `tn_geo::nearby::MAX_RADIUS_KM` |

The test whether a point is in an area reads each corner once, so its time grows with the corners and with nothing a
caller sends. `fuzz/fuzz_targets/geo_areas.rs` builds areas from random bytes.

### Limits on the answers of map services (#766)

`find_geographic_features` and the evidence tool read whole layers of other people's maps. Of each answer:

| What | Limit | Where it is declared |
|---|---|---|
| Bytes of one answer | 32 MiB | `DEFAULT_MAX_RESPONSE_BYTES` in `crates/tn-http/src/client.rs` |
| Requests for one layer | its addresses and pages, fixed in the table; four for a whole question of `find_geographic_features` | `crates/tn-geo-server/resources/features.toml`, `tests/conformance/golden/request-ceilings.txt` |
| Corners and rings of one outline | those of the table above; an outline over them is left out and counted | `tn_geo::area` |
| A service's own error, as a caller reads it | 300 characters, scrubbed | `MOST_OF_A_REFUSAL` in `crates/tn-geo-server/src/features/read.rs` |

An answer that is cut is refused and never read as a shorter layer: the tests cut three recorded answers after every
byte, and change every byte. Names and details are scrubbed like any text of a portal, which
`no_geography_tool_returns_a_hidden_character_from_a_hostile_map_service` in
`tests/conformance/tests/sanitisation_behaviour_others.rs` holds for every kind of place.

### Limits on grids (#752, #753)

`read_grid_values` reads a few bytes of large files that other people made. What a file says of itself is checked before a
byte is fetched or unpacked for it:

| What | Limit | Where it is declared |
|---|---|---|
| First read of a file | 32 KiB | `tn_geo_grid::FIRST_READ` |
| One block, as it is stored | 4 MiB | `tn_geo_grid::MAX_BLOCK_BYTES` |
| One block, unpacked | 16 MiB | `tn_geo_grid::MAX_DECODED_BYTES` |
| Rows or columns of a file | 4,000,000 | `MAX_SIDE` in `crates/tn-geo-grid/src/header.rs` |
| Entries of a header, and bytes of one entry | 256, and 64 KiB | the same file |
| Numbers in one cell | 16 | the same file |
| Reads for one value | 10 | `MAX_SPANS` in `crates/tn-geo-server/src/grids/store.rs` |
| Requests of one call | 120, and four files at a time | `MAX_STEPS` and `AT_ONCE` in `crates/tn-geo-server/src/grids/mod.rs` |

`PortalClient::get_part` in `tn-http` is the one place that asks for a part of a file. A conformance test fails when
another crate sets a `Range` header. The answer has to be the part that was asked for and no longer than that. The same
host list, pace and retries apply as for a whole file. `fuzz/fuzz_targets/geo_grid_file.rs` and `geo_grid_block.rs`
build files and blocks from random bytes.

### Limits on one question (#771, #774)

`get_geographic_evidence` reads several sources for one question, so it has limits of its own on top of those above:

| What | Limit | Where it is declared |
|---|---|---|
| Layers and cells read for one question | 24, and of these 16 cells | `tn_geo::route::MAX_READS` and `MAX_CELLS` |
| Months or years of one series | 12 | `tn_geo::route::MAX_STEPS` |
| Requests of one call | 60, measured with every first source silent | `tests/conformance/golden/request-ceilings.txt` |
| Wait for one source | 60 seconds | `WAIT_FOR_A_SOURCE` in `crates/tn-geo-server/src/evidence/gather.rs` |
| Plans for one question | 3: the first, and two more without the sources that failed | `MOST_ROUNDS` in the same file |
| Findings in one answer | 30 | `MOST_FINDINGS` in `crates/tn-geo-server/src/evidence/answer.rs` |

The cost is worked out before the first request. A question that needs more is refused with `budget_exceeded` and sends
nothing.

## Re-measuring the PDF guard (#271)

The memory model in `crates/tn-tabular/src/pdf_guard.rs` (`SCALAR_COST`, `BYTES_COST`,
`ARRAY_COST`, `DICTIONARY_COST`, `ENTRY_COST`, `STREAM_COST`, `OBJECT_SLOT_COST`,
`PACKED_SLOT_COST` and the constants after them) was measured in a release build on
2026-12-07 against `lopdf` 0.42.0 and `pdf-extract` 0.12.1. The test
`pdf_guard_model_was_measured_on_the_locked_library_versions` reads both versions from
`Cargo.lock` and fails when either differs from `MEASURED_LOPDF_VERSION` or
`MEASURED_PDF_EXTRACT_VERSION`. It does not detect a change of behaviour inside the same version.

On 2026-12-20 `Cargo.lock` names `lopdf` 0.42.0 and `pdf-extract` 0.12.1, the versions the
model was measured on, so no re-measurement was due and none was made.

When the test fails after a dependency update:

1. Build release binaries and run the hostile PDFs of `crates/tn-tabular/tests/pdf_hostile.rs`
   and the seeds in `fuzz/seeds/pdf_text/`, measuring peak resident memory of the parse with
   the guard switched off for the file under test.
2. For each constant, parse a file made only of the value it prices (a number, a one-byte name,
   a dictionary entry with its value, an empty array, a one-entry dictionary, an object slot, an
   object-stream entry) many times and divide the growth in resident memory by the count.
3. Round each constant up, never down, and compare with the constants in the file. Raise any
   constant the measurement exceeds.
4. Run `cargo test -p tn-tabular --locked`: the hostile tests assert the peak memory the guard
   allows.
5. Update `MEASURED_LOPDF_VERSION`, `MEASURED_PDF_EXTRACT_VERSION` and `MEASURED_ON`, and the
   versions and date named in the doc comments above the constants and in this document.

## Accepted positions (ADR-0009)

Five positions are limits, not controls. Read them before you rely on the controls above.
[ADR-0009](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md) decided them on
2026-12-13, and the owner can reverse any of them. A test fails when this section,
[`SECURITY.md`](../../SECURITY.md) or `CODEOWNERS` stops saying them.

| Position | What it means for you |
|---|---|
| Content integrity: the channel and the destination are checked, the content is not | TLS is never bypassed and every hop is checked. But no checksum or signature of a portal file is checked, and well-formed false data cannot be detected |
| On-disk cache: a private directory is the control, and no hash is stored | The directory must belong to the server's user ([checks](#local-tampering-with-the-disk-cache-and-the-token-file)). Someone who is that user could rewrite an entry and any hash beside it |
| Detection: out of scope | There is no malware scan and no search for odd values. Limits, format checks and the weekly drift run judge size and shape, not truth |
| Review of security-sensitive files: an accepted residual risk | The project has one maintainer. `CODEOWNERS` lists the golden files, the workflows, the allowlist, the trust anchors and the security crate, and names the same person on every line. A commit that changes a golden file together with the tool it pins is not caught |
| Outbound arguments: volume is bounded, a short secret is not | Words go to the portal the tool names, two of them without HTTPS. Every free-text argument has a `maxLength` and every list a maximum ([#213](#argument-size-limits-213)). That does not stop a short secret typed into a query. Remote mode refuses the two plaintext portals unless `TN_REFUSE_PLAINTEXT=0` |

## Accepted advisories

`cargo audit --deny warnings` and `cargo deny check advisories` both run in CI, so an
informational advisory fails the build exactly like a vulnerability. Anything accepted is
written down in three places that agree: `.cargo/audit.toml`, `deny.toml`, and this section.

| Advisory | Crate | Kind | Accepted | Revisit |
|---|---|---|---|---|
| [RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192) | `ttf-parser` 0.25.1 | unmaintained, with no vulnerability | 2026-08-04 | when `pdf-extract` publishes past 0.12 (checked weekly by `pdf_extract_has_published_nothing_past_0_12`), or if the advisory becomes a vulnerability or gains a patch, checked weekly by `the_ttf_parser_advisory_is_still_only_unmaintained` |

Both scanners ignore this id, so `security-scan` would report neither condition; the two weekly
tests are the only check.

### What the advisory says

The author has said that `ttf-parser` will receive no more fixes. There is no CVE and no known defect, so
there is nothing to patch. The crate itself forbids unsafe code.

### Why `ttf-parser` cannot be removed here

It comes in through `tn-tabular` → `pdf-extract` → `lopdf` (feature `wasm_js`) → `ttf-parser`. The newest
`pdf-extract`, 0.12, pins `lopdf ^0.42`, and `lopdf` 0.44 still needs `ttf-parser ^0.25.1`. The advisory
names `skrifa` as the successor, a change that only the upstream projects can make.

### What the acceptance bounds

The alternative is to drop `read_pdf_resource` and the 419 PDF files of the national catalogue, 96% of
which held text when measured.

| The cost | What limits it |
|---|---|
| A font parser reads files that nobody vouches for | a size cap, the `%PDF` check, a budget on every stream, and refusal of pages and forms that refer to themselves, all before the parser runs (`pdf_guard` in `tn-tabular`) |
| A defect found in it gets no fix | the condition in the table above, checked every week |

### Why the advisory went unread

It was published on 2026-06-28 and the dependency arrived on 2026-08-03. The security workflow was red for
seven commits while only local checks were read. Since then a failing scan opens an issue labelled
`security-scan`, and an update that the minimum Rust version holds back opens one labelled
`msrv-held-back` (see `COMPATIBILITY.md`).

## Advisories closed on 2026-12-07

The scan reported these from 2026-09-02, and nobody read it for seven weeks (CI-03). Two commits closed
them all: an upgrade, and the rise of the minimum Rust version to 1.89 that `calamine` needed. Whether each
could be reached is the verdict of the audit of 2026-11-27 (SEC-03 to SEC-07; the document is removed, see
`docs/00-index/DOCS-INDEX.md`). `tests/conformance/tests/security_floors.rs` fails if `Cargo.lock` goes back
below a fix.

| Crate | Advisories | Reachable here | Closed by |
|---|---|---|---|
| `calamine` | RUSTSEC-2026-0436, -0628 | **Yes**: the XLS path parses portal files | 0.40 (0.39 needs Rust 1.89) |
| `rmcp` | RUSTSEC-2026-0457, -0461, -0462 | **-0461 yes**, the tool-schema cache in remote mode | 3.12.1; `crates/tn-mcp-remote/tests/unknown_tools.rs` sends 300 unknown names of 16 KB over HTTP and fails if the server keeps them |
| `rustls-webpki` | RUSTSEC-2026-0382 | **Yes**, where the host trust store still carries the distrusted roots | 0.103.17 |
| `rustls` | RUSTSEC-2026-0285, -0346, -0348, -0349 | Low (-0285, -0349); -0346 not called; -0348 not compiled | 0.23.48 |
| `zip` | RUSTSEC-2026-0367 to -0369, -0429, -0545 to -0548 | No: only `ZipArchive::new`, `by_index` and `read` are used | 9.7.3 |
| `quinn-proto`, `quinn-udp` | RUSTSEC-2026-0338 to -0342, -0523, -0524, -0538 | Not compiled (a weak reqwest feature) | `cargo update` |
| `serde_json` | RUSTSEC-2026-0649, -0650 | Published after the audit; not assessed | 1.0.157 |
| `tokio` | RUSTSEC-2026-0386 (unsound) | No `AsyncFd` here | 1.54.1 |
| `url` | RUSTSEC-2026-0592 | No `.origin()` call | 2.5.9 |
| `webpki-root-certs` | RUSTSEC-2026-0383 | wasm32 only | 1.0.12 |
| `webpki-roots` | RUSTSEC-2026-0381 | Declared, never used | removed |
| `chrono` | RUSTSEC-2026-0543 (unmaintained) | Through rmcp only | removed; banned in `deny.toml` |

An advisory that cannot be reached removes the hurry, not the upgrade: upgrading costs less than proving it
again at every change.

## Transport confidentiality

| Portal | Its problem | What is done |
|---|---|---|
| `www.openculture.gov.tn`, `dataportal.ins.tn` | no HTTPS: port 443 resets | read over HTTP, and every answer says so. Anyone on the path can read and change the content |
| `catalog.data.gov.tn` | sends an incomplete chain | the right Sectigo intermediate is pinned |
| agridata, transport, `www.finances.gov.tn`, `www.marchespublics.gov.tn` | their certificates come from Tunisia's national authority, which no common trust store holds | TunTrust Services CA is pinned, for these hosts only |

Certificates are always checked, and CI fails a change that would switch the check off. A TLS handshake does
not ask whether a pinned anchor was revoked, so `security-scan.yml` checks both every week
(`scripts/check-pinned-intermediate.sh`): signed by the expected root, not on its revocation list, and not
within 180 days of expiry (SEC-29). `every_vendored_anchor_is_checked` fails if a third one is added without
a check.

### Plaintext is disclosed, and can be refused

Every answer that crossed the network unencrypted carries a `plaintext_transport` caveat with the host, and
the same as a sentence in `warnings`. The first client built for each such host logs it.

| Mode | By default | To change it |
|---|---|---|
| Remote | nothing is sent unencrypted (#371, ADR-0009) | `TN_REFUSE_PLAINTEXT=0` allows it |
| stdio | the two portals are read | `TN_REFUSE_PLAINTEXT=1` refuses, on the first address and on every redirect (`HttpError::PlaintextRefused`) |

`crates/tn-http/tests/plaintext_refusal.rs` shows both against a local server.

An answer with that caveat also has `"transport": "unencrypted"` under `source`, for code that reads answers.

### A site that serves only plain HTTP enters by name (#691)

On 2027-01-01, 41 of the 90 Tunisian sites that answered in Tunis served no HTTPS.
[ADR-0037](../05-architecture/decisions/ADR-0037-what-may-be-read-and-what-reachable-means.md) lets one be read on four
conditions, and `PLAIN_HTTP_HOSTS` in `crates/tn-http/src/plain_http.rs` holds them. The list is empty today.

| Rule | How |
|---|---|
| Only a name on the list | it must stand on a normal list of hosts too. `tests/conformance/tests/plain_http_evidence.rs` fails when no dated page in `docs/07-reference/` says that the site has no HTTPS |
| HTTPS first, on every request | plain HTTP is tried only when no HTTPS connection can be made. An answer over HTTPS ends it, and so does a refused certificate |
| The answer says so | the caveat, its sentence and `source.transport`, also for a value read earlier and kept in a cache |
| It leaves the list when it serves HTTPS | the live check `a_host_read_in_the_clear_still_serves_no_https` runs every week |
| `TN_REFUSE_PLAINTEXT` applies | the client stops after HTTPS |

The unit tests beside the list go through each rule with a local server.

### The caveat follows the host reached, not the portal that named it

The national catalogue has HTTPS and lists files of other portals, so one of its files can come from
`http://www.openculture.gov.tn/…`. What a portal says about itself says nothing about where its files are.
Two controls follow the address and not the portal:

| Control | How |
|---|---|
| The caveat | `rows::finish` takes the address that was fetched as a required argument. `transport_caveat_live` runs the whole path against the live catalogue |
| The allowlist | `PortalClient::for_host` is built for the address's own host |

### Every redirect hop is checked against the allowlist

A portal chooses where its redirects lead, and a portal's answers are what this crate does not trust. A
`302` could send the client to this machine, into a private network or to a cloud's metadata address, and
the answer would reach the model as portal data. So [the same checks](#resource-poisoning) run on every hop,
before the next request is sent. At that moment a refusal still means something: here the request is the
damage.

| Refusal | Why it is an error of its own |
|---|---|
| `HttpError::RedirectedOffAllowlist`, seen by the model as `HostNotAllowed` | the portal is up. To say "unavailable" would advise a retry that cannot work |
| A redirect to the same host | is followed. Refusing all would break `catalog.industrie.gov.tn`, which redirects every address |

`crates/tn-http/tests/redirect_allowlist.rs` answers `302 Location: http://169.254.169.254/…` and asserts
that the call is refused and the target never asked.

#### A capped chain and an unfollowed 3xx are errors (#210)

| Answer | Result |
|---|---|
| more redirects than the limit | `HttpError::TooManyRedirects` |
| a `300`, a `304`, or a `301` or `302` without `Location` | `HttpError::UnexpectedRedirectStatus`. This client sends no conditional request, so a `304` never answers one |

Neither is retried. Both reach the model as `upstream_rejected`, with the hint to try another resource.

#### A redirect may not downgrade the scheme

`https://catalog.data.gov.tn/…` that redirects to `http://catalog.data.gov.tn/…` stays on the allowlist and
loses the encryption. `HttpError::RedirectDowngradedToPlaintext` refuses it. One function,
`tls::would_downgrade`, answers for redirects and for the first address, and one table,
`TlsProfile::for_host`, says which hosts serve no TLS.

#### The allowlist checks the port and the address behind a name

| Gap below the host name (SEC-22) | What could happen | What is done |
|---|---|---|
| The port | `https://catalog.data.gov.tn:22/` in a record would aim a request at SSH on a ministry's machine | only the default port of the scheme (`HttpError::PortNotAllowed`), on every hop. Tests name a local port as `127.0.0.1:41234` |
| The address | a poisoned DNS answer could point a known name at `127.0.0.1` or `169.254.169.254` | addresses that are not public are dropped from the answer, and the name is refused when none is left (`HttpError::AddressNotPublic`). Names outside the list, in practice the proxy's, are not filtered |

`crates/tn-http/tests/redirect_allowlist.rs` shows both with real sockets.

### Proxy environment variables bypass the address check (#287)

`HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` apply, in either letter case. Measured on 2026-12-19 with
reqwest 0.13.5 (`crates/tn-http/tests/proxy_bypass.rs`), for a permitted name that resolves to this machine:

| Client environment | Result | Proxy stub | Portal stub |
|---|---|---|---|
| no proxy variable | refused, `AddressNotPublic` | 0 requests | 0 |
| `HTTP_PROXY` set | the request goes to the proxy, which answers | 1 request | 0 |

With a proxy, the proxy resolves the names, so the address check does not run. The allowlist and TLS still
apply.

| Decision | Reason |
|---|---|
| Proxies stay supported | some deployments have no other way out |
| The gap is said, not closed | a client built with a proxy variable set logs one warning that names the variables, never their values |
| The proxy must filter by address | it must refuse loopback, private, link-local, shared and metadata addresses for the portals' names. This repository cannot check a deployer's proxy |
| When to reconsider | when a deployment is found that sets a proxy variable without meaning to. The next step would be a setting, off by default |

### The relay in Tunisia (#698, #699)

A program abroad can ask `tn-relay`, on a machine in Tunisia, for a page of a site that gave it no answer
([ADR-0039](../05-architecture/decisions/ADR-0039-route-to-tunisian-sites-from-abroad.md)). Two rules keep it from being a
general proxy: the program sends it only what its own list of hosts admits, and the relay has the same list and checks again.

| On the program's side, `crates/tn-http/src/relay.rs` | On the relay's side, `crates/tn-relay/` |
|---|---|
| off unless `TN_RELAY_URL` is set; a setting that cannot work stops the start | does not start without tokens and a contact address, and listens on this machine alone |
| https, or http to this machine; the relay's certificate is checked | a token for each program, compared in constant time; `401` before the request is read |
| only Tunisian hosts of the lists, without those of `NEVER_RELAYED` | the same hosts, and the robots rules recorded for each |
| the token goes to the relay's address and nowhere else; no redirect of the relay is followed | one request form with fixed fields; a word it does not know is refused |
| an answer without the relay's own header is not read | GET, and the four queries of the statistics portal; redirects only between recorded sites |
| the size limit, the caveats and the parsers are those of a direct answer | the site's certificate is checked; the limits on size, connections and pages read at once hold for everyone |

`crates/tn-http/tests/relay_route.rs` and `crates/tn-relay/tests/relay.rs` test both sides, and a fuzz target sends the relay
malformed requests. What it does not cover: the relay can change a page, as any proxy could, and a program cannot tell.

## Capability register (#374)

Before a capability beyond tools is declared, or a server asks its client anything, it needs a security
decision and a row here
([ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md),
decision 6). The decision covers authorisation, the read-only guarantee, cleaning, the cost in requests, the
client's answers as untrusted input, and the checking of identifiers.
`the_capability_register_matches_what_is_declared_and_called` in `tests/conformance/tests/protocol.rs` fails
when the code and this table differ.

| Capability | Status | Security decision |
|---|---|---|
| `tools` | declared | All tools read only, are annotated so, and pass the sanitisation and identifier guards. |
| `prompts` | declined | F1: tools only in v1. |
| `resources` | declared | One static table-preview page, with no portal text and no portal request. [Detail](#the-resources-capability). |
| `completions` | declined | F1: tools only in v1. |
| `logging` | declined | F1: no client-controlled log level; logs go to the operator. |
| `tasks` | declined | F1: no long-running task state. |
| `experimental` | declined | F1: nothing outside the specification. |
| `sampling` | declined | A server that asks the client's model for text hands portal text a second path into a prompt. |
| `elicitation` | declined | No server asks the user anything; arguments come with the call. |
| `roots` | declined | No server reads client file locations. |

Changing a `declined` row to `declared` is the review step: write the decision in the same change.

### The resources capability

One static page, the table preview of `read_tabular_resource`, on the five programs that list that tool
([ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md)).

| Question | Answer |
|---|---|
| Who may read it? | whoever may call the tools |
| What does it hold? | a constant compiled into the program: no portal text, and no portal data is a resource |
| What does a read cost? | no request to a portal, and none to the client |
| What if another address is asked for? | it is refused |

## Personal data in relayed rows

| Question | Answer |
|---|---|
| Are rows changed? | No. They are given as the portal published them ([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)). No column is left out or masked, and size limits are not a privacy control |
| Which datasets may describe persons? | [The register of 2026-12-18](../07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md) lists them, from fixtures only, with what was not examined. It draws no legal conclusion |
| What do the servers keep, log and cache? | [`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md), with what an operator must provide |

A caller's position is not relayed data. It reaches no log line and no cache key
([`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md#what-is-kept-by-data-class)).

## Portal file parsing

Files are read in small, separate modules, and malformed or oversized ones are refused early. The controls
are under [File-parser abuse](#file-parser-abuse).

## Authentication

"The data is already public" is the argument that ends with an open port. Authentication here protects no
secret. It decides who may spend the portals' capacity through this server, and requests without a limit
have taken the INS portal down once.

| | Static tokens (default) | OAuth mode |
|---|---|---|
| Who issues the token | the operator | an authorization server the operator names |
| How it is checked | compared in constant time | signature, issuer, audience, times, scopes |
| Who the caller is | the token's label | a hash of issuer, subject and client |
| How access is withdrawn | delete the line in the file | the token expires, so give it a short life |
| Record | [ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md) | [ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md) |

Both are one gate in front of read-only tools, never run together, and no token is ever sent to a portal.
There is no exception: a public mode was removed before the first release (ADR-0001, ADR-0007), and a start
with `TN_MCP_AUTH=public` or `TN_MCP_PUBLIC_ACK` is refused.

### What OAuth mode checks

A token is accepted only when all of these hold (`crates/tn-mcp-remote/tests/oauth.rs`, and tests beside the
code):

| Check | Detail |
|---|---|
| Form | a signed JWT of at most 8 KiB |
| Algorithm | on a fixed list, without `none` and without those that share a secret. The key must be of the kind the algorithm needs, so a public key can never serve as a shared secret |
| Signature | verifies with a key the issuer publishes. A token that names a key is checked with that key only. Keys in the token's own header (`jwk`, `jku`, `x5u`) are ignored |
| Issuer | the configured one, character for character |
| Audience | this server's own URI. Letter case of scheme and host, and a last slash, make no difference; another port or path does. So a token for another service cannot be passed on |
| Time | not expired and not from the future, within 60 seconds |
| Scopes | every scope the operator requires, or one the operator said implies it (`TN_MCP_OAUTH_SCOPE_IMPLIES`) |

A refusal names the kind of problem and never a value from the token.

| What remains | Why |
|---|---|
| A stolen token works until it expires | nothing ties it to its client, and this server does not ask whether it was withdrawn. The authorization server sets its life |
| A token must not cross a network unencrypted | the listener is plain HTTP behind a proxy. Beyond loopback, OAuth mode starts only with `TN_MCP_TLS_AT_PROXY=1`, a statement the server logs and cannot check ([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)) |

### What OAuth mode fetches

The issuer's public keys, and the metadata that says where they are:

| Point | Rule |
|---|---|
| Request | a `GET` without a credential or any value from a caller |
| Where | the host the operator configured, or the `https` address it names. Certificates are checked. The portal allowlist does not hold this host, and no tool can reach it |
| Limits | 10 seconds, 256 KiB, no redirect that leaves `https` |
| Can a caller cause one? | by naming an unknown key, at most once a minute |

## Approval

No tool changes anything, so no tool needs an approval at each call. An action that did would be kept out of
the default set.

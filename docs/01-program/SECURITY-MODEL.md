# Security Model

<!-- historical-count: the prompt-injection section reports a measurement taken on
2026-08-04 over the twenty-two tools that returned portal-authored text at that date. It is
a dated finding with its own arithmetic, and rewriting the number as the surface grows
would destroy the evidence rather than update it. -->

This page says how the servers defend against hostile portal content, hostile clients and
hostile dependencies. An operator or a security reviewer uses it to decide whether the servers
are safe to run: each threat names the code that answers it and what that code does not cover.
A contributor adding a tool uses it to see which guards the tool passes through. The assets,
threat actors, trust boundaries and per-tool abuse cases are in
[`THREAT-MODEL.md`](THREAT-MODEL.md); this page says how each control is built.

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

![A request crosses boundary 1 from the client to the server edge, where authentication, rate limits and caps apply in remote mode. Boundary 2 leads from the edge to tool dispatch, which applies admission, a deadline, a scrub and a byte ceiling. Boundary 3 leads from dispatch to the portals, through the host allowlist. Boundary 4 leads from dispatch to the private disk cache. Boundary 5 returns the result to the client after it is sanitised and wrapped in an envelope.](../assets/diagrams/trust-boundaries.svg)

All portals, files, and tool inputs are untrusted until validated. Five rules follow, each
with the code that carries it:

- Least privilege: every tool is read only, and a test and a run-time check hold it
  ([Read-only is verified at run time](#read-only-is-verified-at-run-time-212)).
- Explicit allowlists: every request to a portal, and every redirect hop, is checked against
  the host allowlist ([Transport confidentiality](#transport-confidentiality)). The one request
  to another host is the [fetch of an issuer's keys](#what-oauth-mode-fetches), in OAuth mode.
- Input validation at every trust boundary: every argument declares a size and dispatch
  refuses a call over it ([Argument size limits](#argument-size-limits-213)).
- Output validation before returning structured data: portal text passes through the
  `Sanitiser`, and dispatch scrubs every result again ([Prompt injection](#prompt-injection)).
- Narrow tool scope: a capability beyond tools needs a recorded decision and a row in the
  [capability register](#capability-register-374).

## What answers each threat

A list of threat names is not a control. Each row names the code that implements it and, the
part usually left out, what it does not cover. A long cell links to the section below that
holds its detail.

| Threat | The control, and where it lives | What it does not cover |
|---|---|---|
| **Prompt injection** | Portal free text is capped, stripped of control characters and hidden formatting, and labelled `portal_sourced_text`; dispatch scrubs every result again. [Detail](#prompt-injection). | Detection: visible adversarial text passes through, labelled. [Detail](#what-prompt-injection-handling-does-not-cover). |
| **Tool poisoning** | The tool surface is pinned by `tests/conformance/golden/tool-surface.txt` and fails CI on any rename or addition. Descriptions are checked for length and shape. | A malicious *commit* that updates the golden file too. This catches drift and accident, not a hostile maintainer. Accepted, see [Accepted positions](#accepted-positions-adr-0009) (review of security-sensitive files). |
| **Resource poisoning** | Every download goes through `tn_http::HostAllowlist::portal_family`, built for the URL's own host, and every redirect hop is checked against the same list. [Detail](#resource-poisoning). | Well-formed false content; behind an HTTP proxy the address check is the proxy's to make. [Detail](#what-resource-poisoning-handling-does-not-cover). |
| **Local tampering with the disk cache and the token file** | The INS disk cache directory is private (`0700`) and its entries are checked on read; the token file named by `TN_MCP_TOKEN_FILE` is checked at start and at every reload. [Detail](#local-tampering-with-the-disk-cache-and-the-token-file). | A writer who is the server's own user, or root; no hash is stored. |
| **Hidden state abuse** | No per-connection business state, which the 2026-07-28 stateless core requires. The portal registry is shared by every session; the only thing in it that changes is each portal's status, as the server re-checks the upstream, and no client can set it. A client of an earlier revision has an HTTP session, which holds no business state and is bound to its token. [Detail](#session-abuse-over-http). | One token taking every session. SEP-2322 multi-round-trip would reintroduce this and its `requestState` must be treated as untrusted when it lands. |
| **Log forging through text a client or a portal sent** | Text this process did not write never starts a log line: the human log format escapes control and hidden characters in every field. [Detail](#log-forging-through-text-a-client-or-a-portal-sent). | Misleading text without control characters; a log viewer that interprets escapes. |
| **Path traversal** | Cache keys become filenames, so they are a `SafeKey` or they do not exist: `tn_mcp_security::validate::cache_key` rejects separators, `..`, absolute paths, NUL and control characters. Traversal is a type error, not a review comment. | Nothing known. The newtype is the boundary; a path built any other way would not compile against the cache API. |
| **File-parser abuse** | Size caps, ratio caps and format sniffing before any parse, a memory model of a PDF before the parser sees it, a cell cap for sheets, and a worker process for legacy XLS and PDF. [Detail](#file-parser-abuse). | Parser bugs in the libraries themselves, and CPU time only in part. [Detail](#what-file-parser-handling-does-not-cover). |
| **Repeated-call DoS** | Per-portal rate limits, per-call budgets, a 30 s parse deadline, one response-byte ceiling for every tool, over stdio a rate of tool calls, and in remote mode per-token limits and a 512-connection cap. [Detail](#repeated-call-dos). | A valid token making expensive but legal calls; a client that holds all 512 connections open. |
| **Supply-chain compromise** | `cargo-deny` (licence allowlist, yanked = deny, no unknown registries) and `cargo-audit` in CI; a CycloneDX SBOM with every release, and SLSA build provenance for a release built by GitHub Actions (the local route, which has built every release so far, produces none, see [`RELEASE.md`](../04-ops-reference/RELEASE.md)); `Cargo.lock` committed and `--locked` in release builds. | A compromise upstream of crates.io that predates the advisory. Provenance proves what this repository built, not that what it built was clean. |

The PDF reader is the one dependency added for a feature: `pdf-extract` and its dependency
`lopdf`, for the national-catalog PDFs that carry a text layer (96% of a first sample, 66% of
a second). Each addition is a supply-chain decision and is recorded in `CHANGELOG.md` with the
measurement that justified it.

## How each threat is answered

### Prompt injection

Portal free text is capped and stripped of control characters and hidden formatting: bidi
overrides, zero-width characters, the tag characters that can hide a whole sentence behind a
visible one, variation selectors, and every other code point Unicode marks default-ignorable.
`tn_mcp_security::Sanitiser` does the cleaning over `Budget::sanitize_text`, with one list,
`is_hidden_format`, which also cleans a 4xx excerpt in an error. The result is labelled
`portal_sourced_text`.

A text cut at the cap ends in ` [… truncated]` inside the cap. The cut falls between characters
as far as the rule in `crates/tn-mcp-security/src/cluster.rs` knows them, and the two Unicode
line breaks that are not control characters (U+2028, U+2029) leave as a newline (#319). The
marks Arabic text needs (ZWJ, ZWNJ, LRM, RLM, ALM) are kept as an accepted risk: a run of
joiners can encode bits, though not text a model reads without being told how. Regional flag
emoji lose their tags.

Every tool error's message and suggestion is cleaned once, in
`ToolFailure::into_tool_response`, and every caveat once, in `ResultEnvelope::with_caveat`.
Fetch-metadata caveats are cleaned like the envelope's. `list_environment_inventories` returns
only workbook links the download allowlist permits, with the query string redacted and the
dropped ones counted in a caveat, and the environment `search` tool lists the same links and
no others (#211). Server instructions tell the model to treat portal text as content.

A `fetch` document's `text` starts with the untrusted-source notice. `FetchedDocument::new`
puts it there, and the type is `non_exhaustive`, so no server can build one without it.

**A backstop at dispatch** (#335, ADR-0009 option S2, `tn_mcp_common::backstop`): every
successful result, whichever tool built it, has the characters `is_hidden_format` lists and the
control characters other than newline and tab removed from its text blocks and its structured
content, keys included. The two Unicode line breaks U+2028 and U+2029 become a newline. A text
block holding the JSON escape of a control character is read as JSON and cleaned the same way.
The backstop caps nothing and trims nothing, so a result a tool already cleaned comes through
unchanged (it is idempotent), and the Arabic joiners and direction marks survive. A change is
counted (`results_scrubbed`) and logged with the tool's name, so a tool that relies on the
backstop is visible. Two keys that clean to one name are both kept, the later with a `#2`
suffix. `a_tool_that_skips_its_sanitiser_is_scrubbed_at_dispatch` in
`tests/conformance/tests/instrumentation.rs` drives a tool that never touches the sanitiser.

Behavioural tests enforce the cleaning for all four kinds of server.
`tests/conformance/tests/sanitisation_behaviour.rs` serves a CKAN portal whose every string
carries a bidi override, a tag character and a zero-width space, with its resources in the
DataStore and a second pass with every DataStore resource empty.
`sanitisation_behaviour_others.rs` does the same to the INS portal's XML, the interior
ministry's pages, the environment ministry's page and workbooks, and the finance ministry's pages,
workbook and list of bulletins. Each calls every tool the
server lists, with arguments built from its own schema, and fails if any of the three
characters comes back, raw or escaped, in any result, tool error or protocol error.

Every sweep, for all five servers, also runs with every optional argument supplied. The hostile
text also includes bidi isolates, a byte-order mark and a soft hyphen, and the environment
sweep plants a raw right-to-left override in a workbook link of the scraped page.
`sanitisation.rs` stays as a quick per-module check: it accepts a module only if it builds or
takes a `Sanitiser` in code, not if a comment or `use` line mentions it.

#### What prompt-injection handling does not cover

Detection is deliberately not attempted. The dispatch backstop removes hidden and control
characters only: visible adversarial text, such as a title saying to ignore instructions,
passes through it as through the tools. A filter that can be evaded gives false confidence, so
this control bounds and labels the text and does not claim it is safe.

Identifiers (UUIDs, dataset slugs) are cleaned only of hidden and control characters, which no
real CKAN identifier contains, so a real one is never changed. Links are re-serialised by the
URL parser, which percent-encodes anything hidden in them. Until 2026-12-08 both were returned
exactly as the portal wrote them (SEC-10).

Extending the behavioural test on 2026-12-09 found ten more places where portal text reached
the model raw: INS cube, dimension and indicator ids and a dimension's name; interior slugs and
a governorate in a count disagreement; DataStore field types; a drifted column's name; the CKAN
version and failure reason in `list_portals`, which had been the one tool claimed exempt; and
empty taxi resources named in a caveat. All are now cleaned.

### Resource poisoning

Every download goes through `tn_http::HostAllowlist::portal_family`, built for the URL's own
host, and every redirect hop is checked against the same list (see
[Transport confidentiality](#transport-confidentiality); until 2026-08-20 only the first
request was).

The resource hosts are `data.transport.tn`, `s3-data.transport.tn`,
`www.commune-metouia.gov.tn`, `www.commune-jendouba.gov.tn`, and `www.marchespublics.gov.tn`.
Each has a recorded fixture or a stated ownership basis in `allowlist.rs`'s tests, and the
evidence test has no exception. `openbaladiati.tn` (now an unrelated blog) and
`app.openbaladiati.tn` (NXDOMAIN) were removed in #209, and `www.cmam.tn` in #384 because no
owner is on record. A resource on `www.cmam.tn` is answered without a request, as withheld for
ownership, not as dead.

Publishers' own websites are on a third list, `HostAllowlist::publishers`: `www.finances.gov.tn`,
`www.energiemines.gov.tn`, `www.onagri.nat.tn`, `www.bct.gov.tn`, `www.marchespublics.gov.tn`, `www.ins.tn`,
`ec.europa.eu`, `comtradeapi.un.org` and `www.watchwater.tn` (#564, #600, #602, #595, #612, #606,
[ADR-0024](../05-architecture/decisions/ADR-0024-which-public-sources-are-admitted.md)). The list is
kept apart so that neither side can lead to the other: an address in a portal's metadata still
cannot send a program to a ministry's website, and a link on a ministry's page cannot send the
publications program to a portal. `tn-publications-mcp` uses the list, and no other program does. All are HTTPS only, asked once
a second, and matched by their exact name.

A host is contacted on its scheme's default port only. A family name whose DNS answer holds
only loopback, private, link-local or other non-public addresses is not connected to
(`tn_http`'s `resolve.rs`, SEC-22). Formats are allowlisted, and XLSX is size- and ratio-capped
against zip bombs (`tn_tabular::IngestLimits`).

#### What resource-poisoning handling does not cover

Content that is well-formed and wrong. A portal publishing false numbers is indistinguishable
from one publishing true ones. Behind an HTTP proxy the proxy resolves portal names, so the
address check is the proxy's to make (measured, and warned about at start: see
[Proxy environment variables](#proxy-environment-variables-bypass-the-address-check-287)).

### Local tampering with the disk cache and the token file

The INS disk cache directory is created `0700` and is refused when it belongs to another user
or is writable by group or others. An entry file is skipped when it is not a regular file,
belongs to another user, is writable by others or is over 64 MiB. An entry ages from the older
of its stored write time and its file's modification time (`crates/tn-cache/src/private.rs`,
ADR-0009 decision 6, #320).

The token file named by `TN_MCP_TOKEN_FILE` is refused when writable by group or others, over
64 KiB, or owned by a user other than the server's or root, at start and at every reload. It
is warned about when readable by others (`crates/tn-mcp-remote/src/tokens.rs`, ADR-0007).

Not covered: a writer who is the server's own user, or root. No hash is stored, because such a
writer can rewrite it. Modes mean nothing without Unix permissions, so on Windows only type and
size are checked.

### Log forging through text a client or a portal sent

The rule: text this process did not write never starts a log line. In the human log format
every field of an event and of a span is written by `one_line_fields`
(`crates/tn-observability/src/logging.rs`). It writes control characters, line and paragraph
separators and hidden formatting characters as escapes, using the same list the result
sanitiser uses, `tn_mcp_security::is_hidden_format`. Before 2026-12-19 a value recorded with
`%` was written as it was, so a tool name holding a line break produced a second, forged line
(#222).

The tool name a client sends also passes through `tn_observability::log_safe` before it enters
the span of its call, which cuts it at 96 characters. The JSON format encodes every string.

Tests: `foreign_text_stays_on_its_own_log_line_in_the_human_format` in
`crates/tn-observability/src/logging.rs` and
`a_client_supplied_name_cannot_forge_or_corrupt_a_log_line` in
`crates/tn-observability/src/correlation.rs`.

Not covered: text that is misleading without any control character. A tool name that reads
like a log level stays on its own line, inside its field, and is still shown. A log viewer that
interprets the escapes it is shown is outside this process.

### File-parser abuse

Size caps apply before parsing, decompression ratio caps next, and format sniffing before
dispatch (`%PDF`, zip magic), so a mislabelled resource costs no parse.

A PDF is modelled before lopdf or pdf-extract sees it
(`crates/tn-tabular/src/pdf_guard.rs`):

- The data of its pictures is overwritten first, at the same length. They hold no text, and the
  file that is measured is the file that is read, so a bomb that calls itself a picture has
  nothing left to inflate.
- Its streams are decoded against the same decompression budget, filter chains and predictors
  as lopdf runs them.
- Every object a cross-reference entry points to, and every object-stream entry, is charged at
  what lopdf measurably holds for it against `IngestLimits::max_parsed_bytes`.
- A page that would hold more than the budget to read, its forms and fonts' maps included, is
  skipped rather than parsed.
- Only the pages asked for are extracted, with the first eight beside them to tell a scan from
  text (`PdfText::pages_parsed` says how many). Ten pages of an 8,000-page file read in about
  2 s in a debug build, where reading all of them took 28 s.
- The text of a page is written through a writer that stops at the cell cap (32 KiB by
  default), and the window stops at the byte budget.
- A font map whose destination for one code is over 512 bytes is refused, because a map
  multiplies each glyph drawn. A 1,151-byte file held 1.96 GB and now peaks under 300 MiB.
- A font's width ranges are written out one code at a time before a page is read. A font whose
  ranges span more than 65,536 codes is refused, and what is written is charged to the
  decompression budget first.
- The guard's own work is linear: each stream-length target is resolved once and every
  candidate is charged to the work allowance. A file with 20,000 streams naming one object
  listed 20,000 times took 85 s in a debug build and now takes about a second.
- Anything that would recurse without end is refused: the page tree, forms, chains of stream
  lengths, font maps and Type 1 programs.

A panic inside the PDF parser becomes a readable error. An encrypted PDF with a cross-reference
or object stream is refused unread, because lopdf would decrypt and inflate it in one step with
nowhere to check. Whether it has one is read from its dictionaries, not from offsets a file can
disguise.

A sheet is bounded by a grid cap, `IngestLimits::max_cells`, which limits what it may expand into. XLSX is
streamed cell by cell and refused as `SheetTooSparse` past the cap. Its kept text is charged
against the byte budget, and its style table is measured before calamine opens it.

XLS, which calamine expands at open, is opened with the same cap, and its workbook stream is
read first (`crates/tn-tabular/src/xls_guard.rs`). The shared strings and the cells that name
them are summed at three bytes a character. Each sheet is read from the offset its BOUNDSHEET
gives and counted once for every BOUNDSHEET that names it, as calamine reads it. A workbook
past `IngestLimits::max_uncompressed_bytes` is refused as `TextTooLarge` before calamine
copies a string into any cell. A 1.2 MB file that was a 2.6 GB table, 7.7 GB resident, is
refused in under 300 MiB, asserted in `crates/tn-tabular/tests/xls_hostile.rs`. The formulas
calamine decodes into each cell that shares one are not bounded. Until 2026-12-07 a 1,531-byte
XLSX aborted the process (SEC-01).

#### What file-parser handling does not cover

Parser bugs in `calamine`, `lopdf` or `csv` themselves. Caps mitigate them and do not remove
them. The PDF model is a model: its costs are measured constants for lopdf 0.42, and it does
not cover `cff-parser`, which pdf-extract runs on Type 1C fonts. `unsafe_code = "forbid"`
means a memory-safety bug there is not a memory-safety bug here.

CPU time is covered only in part. The byte budget bounds what is held at once and not how
often work repeats, and pdf-extract decodes a form again each time it is drawn. Every parse
runs off the async workers, two at a time, waiting at most 30 s for a slot and then running at
most 30 s before it is abandoned (`tn_mcp_common::off_the_workers`; the INS client's XML and
the environment ministry's discovery page since 2026-12-07). A thread cannot be killed, so an
abandoned parse runs on, holding its slot, until it ends.

Legacy XLS and PDF are therefore parsed in a worker process, the same executable run again
with a hidden argument, killed at 28 s or past 512 MiB resident, which fails the call and frees
the slot ([`parser-worker.md`](../05-architecture/parser-worker.md), #369). The other parsers
stay in-process and can still be abandoned.

### Session abuse over HTTP

A client of a revision before `2026-07-28` works in a session, named by the `Mcp-Session-Id`
header ([ADR-0022](../05-architecture/decisions/ADR-0022-sessions-for-earlier-revisions.md)).
`crates/tn-mcp-remote/src/sessions.rs` holds the rules, and
`crates/tn-mcp-remote/tests/sessions.rs` tests each over a socket.

- **An id is not a credential.** Every request is authenticated, in a session or not.
- **An id cannot be guessed.** It is a version 4 UUID: 122 bits from the operating system's
  generator.
- **An id cannot be used by someone else.** A session belongs to the token that opened it. A
  request that names it with another token gets the `404` an unknown session gets, so the answer
  does not say that the session exists. The attempt is counted (`sessions_refused_credential`)
  and logged as `session_refused`.
- **An id is not in the log**, unless the operator sets `TN_LOG_UNTRUSTED=1`.
- **Sessions cannot pile up.** At most `TN_MCP_SESSION_MAX` are open (256), and one that serves
  nothing for `TN_MCP_SESSION_IDLE_SECS` (300) is ended. So is one whose client holds its stream
  open and leaves `TN_MCP_PING_MISSES` pings in a row (3) unanswered. A place is taken before the session is
  created and comes back when it has ended, also when the client left in the middle.
- **A session is no way round a limit.** `Origin`, the token, the rate limit, the `Host` check
  and the limit on calls in flight apply to a request in a session as to any other.

What this does not cover: the places are shared by every token, so one valid token can take them
all, as fast as its rate limit allows. The counters and the log lines show it, and removing the
token from the file stops it. Two people who share a token share its sessions.

### Repeated-call DoS

Every server applies these limits:

- per-portal rate limiting and retry-with-backoff in `tn-http`;
- per-call row and page budgets;
- at most 32 tool calls in flight at once, and 16 for one portal;
- parsing on the blocking pool, two files at a time with a 30 s deadline, so slow files cannot
  occupy the async workers;
- every call stopped when its client cancels it, or after ten minutes;
- one response-byte ceiling for every tool, enforced in `tn_mcp_common::dispatch` and not per
  tool, because a limit each tool decides is a limit the next tool will not have.

Over stdio, tool calls have a rate of their own: 100 at once, then 50 a second
(`TN_MCP_STDIO_CALL_RPS`, `TN_MCP_STDIO_CALL_BURST`).

Remote mode adds RPS, burst and body caps at the edge, per token (one bucket for each token
label, in front of one for the whole server) and never per peer address, because behind a
proxy every request appears to come from the proxy. It also allows at most 512 open
connections. A connection is closed if it makes no request within ten seconds of opening, if
its headers or body stall that long, if it stops reading its response that long, if it sits
idle that long between HTTP/1 requests, or if it leaves an HTTP/2 ping unanswered.

Not covered: a caller with a valid token making expensive-but-legal calls. Remote mode's limits
bound the rate, not the total cost. A client that keeps its connections making progress (a
probe request every few seconds on each needs no token at all) can hold all 512 slots, the
probes' included. Only a proxy that limits connections per client stops that.

## Why every tool goes through the Sanitiser: the 2026-08-04 measurement

On 2026-08-04 the prompt-injection control was measured, and it held in the design and not in
the code. Of the twenty-two tools that return portal-authored text, fifteen did neither
half, three attached the `portal_sourced_text` label and skipped the cleaning entirely
(`read_pdf_resource` returned `lopdf`'s raw output under a caveat saying it had been cleaned),
and two cleaned some fields and attached the label only when something had been stripped,
which inverts what the label means. `get_dataset_metadata` cleaned three of its sixteen string
fields, leaving `title_ar` and `notes_ar` raw. A right-to-left override hides best in text that
is already right-to-left.

`Budget::sanitize_text` was correct. Calling it was a decision each tool made separately, the
same shape as the three copies of the accent fold, one of which carried a bug the other two
shared.

The answer is `tn_mcp_security::Sanitiser`: a value you hold, that every portal-authored
string goes through, and that remembers whether it had to change anything so the caveat is
derived and not remembered. It carries `json`/`row` for CKAN's DataStore records, because
which fields of a row are strings is a property of the resource and not of this code, and
`absorb` for the tools that read several resources concurrently.

`tests/conformance/tests/sanitisation.rs` names every published tool, where its result is
assembled, and whether it returns portal text, and fails naming the tool if a module that
should clean does not. No tool claims exemption now. `list_portals` did, on the reasoning that
every field of its result was measured or configured here, until the behavioural test found two
strings the portal wrote (2026-12-09). `a_tool_exempt_from_cleaning_returns_nothing_the_portal_wrote`
pins the empty list, so adding a claim shows up as a diff.

Two caveats say different things. `portal_sourced_text` is unconditional: the text is
untrusted whether or not it needed cleaning. A `partial_coverage` caveat is added only when
something was removed or truncated, which is the rarer and more alarming fact.

## Read-only is verified at run time (#212)

Every tool declares `readOnlyHint`, and `tests/conformance/tests/read_only.rs` scans source
text for names of write operations. Neither sees a name built at run time, another portal's
write endpoint or an HTTP method, so two checks run code:

- At the client, `tn_http::PortalClient::post_bytes` refuses any POST whose path is not
  one of `tn_http::READ_ONLY_POST_PATHS`, the four INS query operations
  (`/WebApi/GetStructure`, `GetDimensionElements`, `GetData`, `GetDataBorders`), with
  `HttpError::PostNotPermitted`, before a request is made. Every other request is a GET.
  A new read-only API that needs a POST is added to that list in review.
- At the fake portals, the hostile-portal sweeps (`sanitisation_behaviour.rs` for CKAN,
  `sanitisation_behaviour_others.rs` for INS, interior and environment) call every tool each
  server lists against a loopback portal that records the method and path of each request
  (`tn_conformance::requests`). They fail on anything other than a GET or an INS query POST,
  and on a last path segment that looks like a write (`rating`, `create`, `update`,
  `delete`, `upsert` and similar). The lexical test stays as a tripwire.

Outside the portal client, one file makes a request: `crates/tn-mcp-remote/src/oauth/keys.rs`,
which gets an authorization server's public keys in OAuth mode. `read_only.rs` fails when another
file builds an HTTP client, or when that one sends anything but a `GET`.

A recording test sees only the requests the fixtures trigger, so a branch with no fixture is
not covered; all four sweeps also run with every optional argument supplied to reach more.

## Argument size limits (#213)

Every free-text, list and map argument declares its size in the tool's input schema, and
dispatch refuses a call over it as `invalid_arguments` before the tool runs, so before any
request leaves the server. The values were set under ADR-0009 on 2026-12-13 (advertised
length starting at 256, never above 1,000; at most 16 entries). Every argument the
conformance suite, the recorded answers and the fixtures send is far inside them.

| Argument kind | Limit | Where it is declared |
|---|---|---|
| Any text argument: query, id, slug, column, sort, place, filter value | 256 characters | `tn_mcp_common::limits::text` |
| `tags` | 10 entries, 256 characters each | `catalog.rs`, `limits::list` |
| `indicators` | 20 entries, 256 characters each | `crates/tn-ins-client/src/server.rs`, `limits::list` |
| `fields` | 16 entries, 256 characters each | `limits::list` |
| `filters` | 16 entries, column names and values 256 characters each | `filters::scalar_values` |

`tests/conformance/tests/argument_limits.rs` fails when any string, list or map in any tool's
input schema has no limit, or one above the ADR's ceiling; the only exemption is a string with
an `enum`. `an_argument_over_its_declared_size_is_refused_before_the_tool_runs` in
`instrumentation.rs` shows the refusal. The CKAN client also caps what it asks a portal for,
whoever calls it: 5,000 rows per request (`MAX_PAGE_ROWS`) and an offset of 1,000,000
(`MAX_OFFSET`).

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

[ADR-0009](../05-architecture/decisions/ADR-0009-handling-untrusted-portal-content.md) decided on 2026-12-13, under the owner's delegation, five positions that are limits and not controls. The owner can reverse any of them. They are stated here so that a deployer reads them before relying on the controls above; `tests/conformance/tests/security_positions.rs` fails when this section, [`SECURITY.md`](../../SECURITY.md) or `CODEOWNERS` stops saying them.

- Content integrity: the channel and the destination are verified, the content is not. TLS is never bypassed and every hop is checked against the host allowlist, but no checksum, signature or fingerprint of a portal file is checked, and well-formed false data cannot be detected. No fingerprints of pinned resources are built. Whether a portal publishes checksums is for its publisher to say.
- On-disk cache: a private directory is the control, and no hash is stored. The directory must belong to the server user; the checks at open are the [local tampering](#local-tampering-with-the-disk-cache-and-the-token-file) checks (#320). A writer who is the server's user can rewrite an entry and any hash beside it, and a keyed MAC needs a stored key.
- Detection: out of scope. There is no malware scan and no value-anomaly detection. Size and ratio caps, format checks and the weekly drift run remain, and they bound resource use and shape; they do not judge whether a value is true.
- Review of security-sensitive files: an accepted residual risk. The project has one maintainer. The golden files, the workflows, the allowlist, the pinned trust anchors and the security crate are listed in `CODEOWNERS` for a future branch ruleset or second reviewer; today the list names the same person on every line, so it adds no second review. A commit that edits a golden file together with the tool it pins is not caught, which is the tool-poisoning residual stated in that row.
- Outbound arguments: volume is bounded, a short secret is not. Free-text arguments go to the portal named by the tool, two of those portals over plaintext. ADR-0009 decision 9 sets a `maxLength` on every free-text argument and a maximum count on every list or map, enforced before any outbound request, with starting values of 256 characters and 16 entries (never above 1,000 characters); issue #213 sets the final values, which [Argument size limits](#argument-size-limits-213) lists. A limit bounds volume; it does not stop a short secret typed into a query. Remote mode refuses plaintext portals unless `TN_REFUSE_PLAINTEXT=0` (#371, see [Transport confidentiality](#transport-confidentiality)).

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

The author has stated `ttf-parser` will receive no further fixes. `patched = []` because there
is nothing to patch: no CVE, no known defect. The crate is itself `#![forbid(unsafe_code)]`.

### Why `ttf-parser` cannot be removed here

The path is `ttf-parser ← lopdf` (feature `wasm_js`) `← pdf-extract ← tn-tabular`.
`pdf-extract` 0.12 is the newest release and pins `lopdf ^0.42`; `lopdf` 0.44 still depends on
`ttf-parser ^0.25.1`, so upgrading would not help even if the pin allowed it. The feature that
pulls it is chosen by `pdf-extract`. The advisory names `skrifa` as the successor, which is an
upstream migration that this repository cannot make.

### What the acceptance bounds

The alternative is dropping `read_pdf_resource`, and with it the 419 PDF resources on the
national catalog, 96% of which carry a text layer, measured before the dependency was added. A
font parser inside a PDF extractor does see untrusted government files, so the exposure is
real. An unmaintained parser gets no fix if a defect is found in it. That is the cost of this
acceptance and the reason it carries a revisit condition and no permanent exemption.

Before the parser run a byte cap, the `%PDF` magic sniff, a budget on every stream lopdf would
inflate, measured on the raw bytes, and checks that refuse a page tree or a form that refers
back to itself (`pdf_guard` in `tn-tabular`). The page and per-page character caps apply to
the parser's output and bound nothing before it: a 1 MB PDF asked for 1 GiB inside lopdf and
aborted the process until 2026-12-07 (SEC-02).

### Why the advisory went unread

The dependency landed on 2026-08-03 and the advisory had been published on 2026-06-28. The
security workflow went red on that commit and stayed red for six more, while local gates were
run and CI was not looked at. The `portal-drift` and `security-scan` workflows are only useful
if someone reads them, so both file an issue for what they find: a failing scan opens one
labelled `security-scan`, and a dependency update the minimum Rust version holds back opens one
labelled `msrv-held-back` (see `COMPATIBILITY.md`).

## Advisories closed on 2026-12-07

The Security scan reported these from 2026-09-02 and nobody read it for seven weeks (CI-03, now
an issue on failure). Two commits closed every one: the dependency upgrade and the MSRV raise to
1.89 that calamine's second fix needed. Reachability is the audit's verdict of 2026-11-27
(`docs/07-reference/AUDIT-2026-11-27.md`, removed; see Removed documents in
`docs/00-index/DOCS-INDEX.md`; SEC-03 to SEC-07).
`tests/conformance/tests/security_floors.rs` fails if `Cargo.lock` goes back below any fix.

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

An advisory that is not reachable is a reason to upgrade without urgency, and never a reason
to skip the upgrade: an upgrade is cheaper than re-proving reachability on every change.

## Transport confidentiality

Two portals serve no HTTPS at all (`www.openculture.gov.tn` and `dataportal.ins.tn` reset
connections on port 443), so their content is readable and modifiable in transit. Certificate
verification is never disabled to compensate, and CI fails any change that reintroduces a
bypass. `catalog.data.gov.tn` serves an incomplete chain and is handled by pinning the correct
Sectigo intermediate.

A TLS handshake does not check a pinned anchor for revocation, so `security-scan.yml` checks
both anchors weekly (`scripts/check-pinned-intermediate.sh`): the Sectigo intermediate and
TunTrust Services CA, the only anchor for agridata and transport. Each must be signed by its
expected root, absent from that root's CRL, and not within 180 days of expiry (SEC-29; TunTrust
added by review CODE-11). `every_vendored_anchor_is_checked` fails if a third anchor is
vendored without a check.

### Plaintext is disclosed, and can be refused

The rule: plaintext is disclosed, never silent. Every result that crossed the network in the
clear carries a `plaintext_transport` caveat naming the host, plus the sentence form in
`warnings`, and the first client built for each plaintext host logs it.

Remote mode refuses plaintext by default (#371, ADR-0009). Unless the operator sets
`TN_REFUSE_PLAINTEXT=0`, a remote server sends nothing in the clear. Over stdio
`TN_REFUSE_PLAINTEXT=1` makes every client refuse a plaintext request before it is sent
(`HttpError::PlaintextRefused`), on the caller's URL and on every redirect hop, so the two
portals above cannot be reached at all. Over stdio the setting is an opt-out, so a deployment
that never set it behaves as before. `SECURITY.md` had described an opt-in that did not exist
until 2026-12-08 (DOC-21).

`crates/tn-http/tests/plaintext_refusal.rs` shows the remote default never reaching a loopback
server, and shows the refused request never reaching a loopback server that the same client,
without the switch, reaches.

### The caveat follows the host reached, not the portal that named it

`read_tabular_resource` once keyed the caveat off the portal profile, which is correct for API
calls and wrong for downloads. The national catalog is HTTPS and harvests the sector portals,
so a resource on `data-gov-tn` routinely downloads from `http://www.openculture.gov.tn/…`.
Those calls returned an empty `caveats` array while the bytes crossed the network
unauthenticated. This was found on 2026-08-03 by calling the live tool and reading
`source_url` next to the empty caveat list. No test covered it, because no fixture had that
shape.

The rule is now structural: `rows::finish` takes the fetched URL as a required argument, so
every path that moves bytes has to answer the question, and `transport_caveat_live` exercises
the whole path against the live catalog.

The host allowlist follows the same reasoning. Downloads go through `PortalClient::for_host`
built for the URL's own host, because a harvested resource legitimately lives elsewhere in the
family. In both controls the portal a resource is listed on says nothing about where its bytes
come from.

### Every redirect hop is checked against the allowlist

This gap was found on 2026-08-20 and fixed the same day. `build_client` set
`reqwest::redirect::Policy::limited(5)` under a comment reading *"Portal metadata is untrusted
and redirects could leave the allowlisted host"*, which caps the hop count and nothing else.
`HostAllowlist::check` ran once, on the URL a caller supplied, and the final URL was never
re-checked.

A redirect chain is chosen by the portal, and portal responses are the untrusted input this
crate exists for. Any portal able to answer `302` could send the client to loopback, into a
private range, or to a cloud metadata endpoint, and the body came back to the model as portal
data, under a TLS profile selected for a different host entirely. The reach was
`read_tabular_resource` and `read_pdf_resource`, whose URLs come from portal metadata to begin
with. Redirect-answering portals exist: `catalog.industrie.gov.tn` is recorded in this
repository as redirecting every URL.

The policy checks every hop against the same allowlist and refuses off-family targets with
`HttpError::RedirectedOffAllowlist`, before the next request is sent, which is the only point
at which refusing means anything, because for this class the request is the damage. The error
is classified with `HostNotAllowed` and not `PortalUnavailable`: the portal is up, this family
declined to follow it, and telling the model to retry would be advice to do the one thing that
cannot work.

`crates/tn-http/tests/redirect_allowlist.rs` drives a real client at a loopback listener that
answers `302 Location: http://169.254.169.254/…`, and asserts both that the call is refused
and that the server was never asked for the target. Restoring `Policy::limited(5)` fails it. A
same-host redirect is still followed, because refusing all redirects would break the portal
that redirects every URL to itself.

A check that runs once, at the edge, does not survive a protocol that lets the other side
choose what happens next. That is why the check runs on every hop.

#### A capped chain and an unfollowed 3xx are errors (#210)

The policy ended a chain at the hop cap with `attempt.stop()`, which hands back the last 3xx
response. The response handler mapped only 429 and 4xx/5xx to errors, so that redirect page,
like a 300, a 304 or a 301/302 without `Location`, came back as `Ok` bytes and was read as the
resource. The policy now raises `HttpError::TooManyRedirects` at the cap, and any 3xx that
reaches the handler is `HttpError::UnexpectedRedirectStatus`. Neither is retried, and both
reach the model as `upstream_rejected` with a hint to try another resource. The client sends no
conditional requests, so a 304 is never an answer to one.

#### A redirect may not downgrade the scheme

The host check alone leaves a gap one layer down, found the same day by reading the new code
against what it claimed. A portal answering `https://catalog.data.gov.tn/…` with
`Location: http://catalog.data.gov.tn/…` passes every assertion above: the host never leaves
the allowlist. What leaves is the encryption, and the `PlaintextNotPermitted` gate cannot catch
it, because that gate runs once, on the URL a caller supplied, before any hop.

`HttpError::RedirectDowngradedToPlaintext` refuses it. It is kept distinct from the
off-allowlist case because the host may be entirely legitimate and only the transport changed.

The rule is one function: `tls::would_downgrade` is called by the redirect policy and by the
caller-URL gate alike, because they ask the same question and a hop the portal chose deserves
no more latitude than a URL a caller supplied. Two copies would drift.

The same fix surfaced a third defect of the same family. The caller-URL gate had been asking
`self.tls_profile` and not the URL's host, so a `PlaintextHttp` client carrying the
family-wide allowlist (which is how `tn-ins-client` is built) was permitted to fetch every
family host in the clear, the pinned one included. One table, `TlsProfile::for_host`, decides
which hosts serve no TLS, and both callers ask it.

#### The allowlist checks the port and the address behind a name

Recorded 2026-11-27 (SEC-22), fixed 2026-12-08. Two gaps, both below the host name every check
above compares:

- The port was never read. `https://catalog.data.gov.tn:22/` or
  `http://www.openculture.gov.tn:6379/` in a resource record names a family host, passed
  `HostAllowlist::check`, and would have been fetched: a request aimed at SSH or Redis on a
  ministry's machine, from this server. A host is now contacted on its scheme's default port
  only (`HttpError::PortNotAllowed`); no recorded resource URL in the family names another.
  The same check runs on every redirect hop, so a same-host `302` to another port is refused
  before it is sent. Tests that serve a fake portal on a loopback port name it as
  `127.0.0.1:41234`, which permits that one port.
- The answer to the name was trusted. A poisoned or split-horizon DNS answer (or, for
  the two plaintext hosts, anyone on the path) could point a family name at `127.0.0.1` or
  `169.254.169.254`, and the request went there. Every client now resolves through a filter
  that drops non-public addresses from the answer for any name on its allowlist and refuses
  the name, with `HttpError::AddressNotPublic`, when none is left. Names not on the list
  (in practice only the HTTP proxy's, which is commonly private) resolve unfiltered.

`crates/tn-http/tests/redirect_allowlist.rs` proves both against real sockets: a `302` to
another port on the same address leaves that port uncontacted, and a permitted name that
resolves to loopback (`localhost`, standing in for a poisoned answer) is refused while the
same server, named by its address, answers. Removing the port check, the resolver, or the
code that reports the resolver's refusal as itself fails them.

### Proxy environment variables bypass the address check (#287)

Measured 2026-12-19 with reqwest 0.13.5, in `crates/tn-http/tests/proxy_bypass.rs`. The
client does not call `no_proxy()`, so `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` (and their
lower-case forms) apply. A forward-proxy stub and a portal stub on loopback, and an
allowlisted name (`localhost`) that resolves to loopback:

| Client environment | Result | Proxy stub | Portal stub |
|---|---|---|---|
| no proxy variable | refused, `AddressNotPublic` | 0 requests | 0 |
| `HTTP_PROXY` set | the request goes to the proxy, which answers | 1 request | 0 |

So with a proxy variable set the guard does not run: the proxy resolves the portal's name,
and what it resolves to is its choice. The allowlist still applies to every name and every
redirect hop before a request is sent, and TLS is still verified end to end, so the exposure
is an allowlisted name that the proxy resolves to a non-public address.

The decision, taken under the owner's delegation: proxy support stays, because a deployment
that reaches the portals only through an outbound proxy has no other way out and the README
and `DEPLOYMENT.md` tell it to set these variables. The bypass is said and not removed. A
client built while a proxy variable is set logs a warning once per process, naming the
variables (never their values, which may hold credentials) and stating that the address check
does not run. The requirement on the deployer is that the proxy filters egress by address:
it must refuse connections to loopback, private, link-local, shared and metadata addresses
for the portals' names. This repository does not enforce that and cannot test a deployer's
proxy. Reconsider if a deployment is found that sets a proxy variable without meaning to:
the next step would be an explicit opt-in setting, default off.

## Capability register (#374)

[ADR-0011](../05-architecture/decisions/ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)
decision 6: before any MCP capability beyond tools is declared, or any server-to-client request is
made, it needs a recorded security decision (authorisation, read-only guarantee, sanitisation, rate
cost, client answers treated as untrusted, identifier validation) and a row here. The test
`the_capability_register_matches_what_is_declared_and_called` in `tests/conformance/tests/protocol.rs`
fails when a server declares a capability whose row says `declined`, when a row says `declared`
and no binary declares it, or when the source calls the matching rmcp API (`enable_prompts`,
`create_message`, `elicit`, `list_roots` and the like) without a `declared` row.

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

One static page, the table preview of `read_tabular_resource`, on the programs that list that
tool, five of the eight ([ADR-0014](../05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md)).
Authorisation is unchanged. The page is a constant that reaches no portal and holds no portal
text. A read costs no portal request, and the server sends the client no request. One exact
address is served and any other is refused. No portal data is a resource.

## Personal data in relayed rows

Rows are relayed as the portal published them
([ADR-0013](../05-architecture/decisions/ADR-0013-personal-data-in-relayed-portal-rows.md)). No
control omits or masks a column, and size limits are not a privacy control. Which datasets and
columns may hold person-level data is recorded, from fixtures only and with what was not
examined, in [the register of 2026-12-18](../07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md).
The register is a survey and draws no legal conclusion. What the servers keep, log and cache,
and what an operator must provide, is in
[`DATA-HANDLING.md`](../04-ops-reference/DATA-HANDLING.md).

## Portal file parsing

Where portals expose XLSX, HTML, or similar files, parse them in small, isolated modules and
reject malformed or oversized input early. The controls that do this are under
[File-parser abuse](#file-parser-abuse).

## Authentication

Most Tunisian open-data portals are read-only public sources, but remote MCP deployments must
still add authentication at the MCP edge.

"The data is already public" is the argument that ends with an open port. Authentication here
protects no secret, because there are none. It decides who may spend the portals' capacity
through this server's retries and caching, and the INS portal has already gone down once
during this project from unthrottled requests.

There is no exception. A public mode that served every request without a credential existed in
an earlier design and was removed before the first release (ADR-0001, ADR-0007). A client that
cannot carry a bearer token cannot reach this server, and a start that still sets
`TN_MCP_AUTH=public` or `TN_MCP_PUBLIC_ACK` is refused with a message that says so.

Two modes exist, never together. In the default one the operator issues static tokens, compared
in constant time ([ADR-0007](../05-architecture/decisions/ADR-0007-remote-edge-identity-and-authorisation.md)).
In OAuth mode an authorization server the operator names issues access tokens, and this server
checks them ([ADR-0021](../05-architecture/decisions/ADR-0021-oauth-resource-server-mode.md)).
Both are one gate in front of read-only tools, and no token is ever sent to a portal.

### What OAuth mode checks

A token is accepted only when all of these hold. The tests are in
`crates/tn-mcp-remote/tests/oauth.rs` and beside the code.

- It is a signed JWT of at most 8 KiB whose algorithm is on a fixed list. `none` and the
  algorithms that share a secret are not on it, and the key must be of the kind the algorithm
  needs, so a public key can never be used as a shared secret.
- Its signature verifies with a key the issuer publishes. A token that names a key is checked with
  that key only.
- Its issuer is the configured one, character for character, and its audience holds this server's
  own URI. The case of the scheme and host and a trailing slash make no difference to the audience;
  another port or path does. A token issued for another service is refused, which keeps a client or
  another service from passing one on.
- It has not expired and is not from the future, within 60 seconds.
- It holds every scope the operator requires, or a scope the operator said implies it
  (`TN_MCP_OAUTH_SCOPE_IMPLIES`). Without required scopes any token of the issuer for this server
  is enough.

A refusal names the class of what is wrong and never a value from the token. The keys in a token's
own header (`jwk`, `jku`, `x5u`) are ignored.

The authorization server is trusted for who gets a token. A stolen token works until it expires:
nothing ties it to the client it was issued to, and this server does not ask whether it was
withdrawn. A short life is the control, and it is set at the authorization server.

An access token must also not cross a network unencrypted. The listener is plain HTTP and a proxy
ends TLS in front of it, so OAuth mode listens beyond loopback only when the operator sets
`TN_MCP_TLS_AT_PROXY=1`, which states that such a proxy is there and that the hop behind it is
private. The server cannot verify the statement; it logs it at start
([`DEPLOYMENT.md`](../04-ops-reference/DEPLOYMENT.md#tls-in-front-of-oauth-mode)).

### What OAuth mode fetches

The issuer's public keys, and the metadata document that says where they are. Each fetch is a `GET`
with no credential and no value a caller sent, to the host the operator configured or the `https`
address that host names. Certificates are verified as for a portal. It has 10 seconds, reads at
most 256 KiB and follows no redirect that leaves `https`. A caller can cause a fetch by naming an
unknown key, at most once a minute. It does not pass through the portal allowlist, which names no
such host, and nothing a tool does can reach it.

## Approval

Avoid broad approval fatigue by keeping sensitive actions out of the default tool set.

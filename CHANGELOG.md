# Changelog

## Unreleased

### Fixed — region hits of `search_ins_indicators` no longer say `measurable: false` (#262)

`search_ins_indicators` accepts any dimension of a cube, but it gave every hit the shape of an indicator. For the region dimension that was wrong. The national key, the regions and the governorates have children, so they were reported as `measurable: false`, and with the line "Source: not stated by the portal", although each is a valid selection that returns values.

- **Now:** a hit in the indicator dimension is unchanged. A hit in any other dimension carries `key`, `name`, `path` and, for a governorate, `ins_code` and `iso_code`, and no `measurable`, `attribution` or `unit`.
- **Output schema:** `measurable` and `attribution` are no longer required fields of a hit. A client that read them for indicator hits sees no change; one that read them for region hits finds them absent.
- The tool description says which fields apply to which dimension.

### Fixed — the climate tools count only what is in the window and say what they did not read (#283)

Three statements in the answers of `get_climate_observations` and `list_climate_stations` were not accurate.

- **Unparseable readings:** a bad `valeur` outside `from` and `to` raised `unparseable_values` and the "left out" caveat, and the caveat's denominator was every row read. Now only rows inside the window are counted, and the caveat names the rows of the window ("1 of 3 rows of this station inside the requested window").
- **Stations left unread:** the station search is one request of 100 datasets. When the portal reports more datasets than it returned, both tools now add a partial-coverage caveat, and a "no climate station matches" error says the index was cut. The portal listed 17 stations at the last survey, so nothing is cut today.
- **Time zone of the bounds:** the portal does not state the zone of the station `Date` values, and no recorded fixture settles it. `from`, `to` and `observed_at` are the portal's own clock times. A bound ending in `Z` is still accepted but is not converted, and the answer now carries a caveat that says so. The `from` description and the tool description state this.

### Fixed — the shared paging and size helpers state only what they know (#308)

Three small traps in the code every server shares. None changed a tool result before.

- **A zero limit:** the shared `page` helper, given a limit of 0, returned an empty page whose `next_offset` was the offset it was given, which a client following it would repeat forever. It now refuses a limit of 0 as `invalid_arguments`. Every tool already takes its limit from a window with a minimum of 1, so no call reached this.
- **The size in a refusal:** when a result was over the response limit, the `budget_exceeded` message gave the number of bytes at the point where counting stopped, so a result several times too large read as barely over. The message now says the result is "more than" the limit in bytes.
- **A clamped limit on a result that is not an envelope:** the note that a `limit` was brought inside its range was added only to envelopes. For any other successful result it is now put in the result's `_meta` under `tn-gov-data/notes`. No tool returns such a result today. Envelopes still carry the note as a `partial_coverage` caveat.

### The disk cache no longer serves entries when the clock reads before 1970 (#286)

A server whose system clock read before the Unix epoch treated every persisted cache entry as brand new and served it without a stale caveat. The cache now serves nothing while the clock reads zero and the data is fetched again. Files of entries already too old to serve are deleted when the cache is opened, instead of being read at every start.

### Persisted cache entries are versioned, and disk writes cannot go out of order (#280)

Entries in the on-disk cache now record a format version; a file in another version is discarded at start and fetched again. A cache key with an upper-case letter is kept in memory only, so two keys differing by case never share a file. A delayed write or eviction can no longer leave an older value on disk or delete the file of a key that was inserted again.

### Changed — nine small leftovers of the older roadmap (#451)

- **One checksum command, for one archive or all of them.** The release-note preambles, `docs/04-ops-reference/RELEASE.md` and the notes script now give `sha256sum -c --ignore-missing SHA256SUMS` and the `shasum -a 256` form for macOS. Without `--ignore-missing` the check failed for anyone who downloaded one archive, because `SHA256SUMS` lists them all. The `shasum` line was run with `shasum` 6.04 on Linux, not on a Mac.
- **The docs check anchors its refuted-endpoint patterns.** `data.transport.tn/api/3` also matched the real host `catalogue-data.transport.tn`, so a document citing the real host needed a marker comment. It no longer does, and the stale marker is gone from the decisions index.
- **The changelog says which versions were never published.** The headings of v0.1.0 to v0.6.0 each carry a line: no tag and no release page exist for them (checked 2026-12-19).
- **`CONTRIBUTING.md` gains "Proving a guard"** (show a new guard failing once, then passing), and the pull request template asks for both outputs. It also records the README's 500-line limit and the guard that fails at 490.
- **The user guide gains "Citing what you found"**: which fields of an answer make a citation, one worked citation, and three limits.
- **Three stale statements corrected:** `Claude.md`'s evidence rule now agrees with the family manifest (the latest re-verification wins); the agridata specification no longer says a closed issue is tracking something; a comment explains why the parse cap (64 MiB) is twice the download cap (32 MiB).

### Fixed — runbooks no longer fetch a trust certificate over plain HTTP (#254)

Two runbooks told an operator to download the intermediate certificate for `*.data.gov.tn` from `http://crt.sectigo.com`, convert it and add it to `/tmp/bundle-fixed.pem`. Every later `curl --cacert` trusted that file. Someone on the network path could replace the download, and another local user could create the file first.

- **Now:** the runbooks take the certificate from the repository (`crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem`), state its SHA-256 fingerprint with the `openssl` command that prints it, and build the bundle in a new private file from `mktemp`.
- **The guard:** `scripts/check-runbook-trust-anchors.sh`, run by `./scripts/check-docs.sh`, fails on a certificate fetched over plain HTTP and on a certificate or bundle at a fixed path under `/tmp`.
- **`SECURITY.md`** now describes every pinned-certificate profile: the Sectigo pin, which `interieur.gov.tn` shares, and the hosts trusted through `TunTrust Services CA` only, with the one name constraint that is dropped and the three that stay enforced. It also says that a release page may not be published yet.

### Added — the contributor guide lists what a tool change touches (#192)

`CONTRIBUTING.md` has a section "Adding or renaming a tool". After the six questions it already asked, it now holds two tables.

- **What a tool change touches:** eleven places, from the golden surface file to the changelog, each with the test or script that fails when it is missed.
- **Rules for names, descriptions and arguments:** fifteen rules. Eleven are held by a named test and four are marked as convention, which the reviewer checks.
- The pull request template links to the section. `tests/conformance/tests/contributor_guide.rs` fails when the heading or a table goes, and when the section names a test that is not defined where it says.

### Fixed — the description length rule measures the author's words (#192)

Every tool whose answer carries source terms gets one sentence appended to its description, 183 characters long. The test that requires a description of at least 80 characters counted that sentence, so a two-word description passed it. The test now measures the description without the appended sentence. No shipped description changes: the shortest has 196 characters of its own.

### Fixed — text a client or a portal sent can no longer forge a log line (#222)

In the human log format, a value recorded as written was written exactly as it came. The tool name of a call is such a value, and it is logged before it is checked against the tool list. A client that sent a tool name holding a line break got a second log line the server never wrote, and a terminal escape in the name reached the operator's terminal.

- **Now:** the human format writes every field of an event and of a span on one line. Control characters, line and paragraph separators and hidden formatting characters (bidirectional overrides, zero-width spaces, tag characters) are written as escapes such as `\n` and `\u{1b}`. The list of hidden characters is the one the result sanitiser uses. This covers text from a portal quoted in an error as well.
- **The tool name** is also cut at 96 characters before it is logged.
- **The JSON format** was not affected: it encodes every string.
- **What an operator sees:** in the human format on a terminal, field names are no longer shown in italics. Values look as before unless they held such characters.
- The rule is in `docs/01-program/SECURITY-MODEL.md`, in the threats table.
- **One new edge between crates:** `tn-observability` now depends on `tn-mcp-security`, for that one list. `docs/05-architecture/dependency-matrix.md` records it.

### Added — every tool is classed as platform or domain (#356)

The product-boundary decision (ADR-0001, decision 4) asked for a table that classes each tool, and for a test that keeps it true. Both now exist.

- **The table:** `tests/conformance/golden/tool-classes.txt`, one line per tool name. A platform tool takes a `portal` argument and works on any portal of its kind, or is the shared `search` and `fetch` pair; `list_portals` is classed platform because it lists the values of that argument. Every other tool is a domain tool, bound to one source.
- **The test:** `tests/conformance/tests/tool_classes.rs` fails when a tool of the published surface has no class, when a line names a tool that no longer exists, and when a class contradicts the tool's recorded arguments.
- **For a reader:** `docs/04-ops-reference/TOOL-REFERENCE.md` names the platform tools.
- No tool changed, and no tool is nominated as strategic: that nomination is the Product Owner's.

### Fixed — two conformance tests no longer leave a gap or a stray directory (#311)

- **The refusal test no longer writes in the working tree.** It created `servers/tn-a-binary-with-no-tool-count/` and removed it at the end. `servers/*` is a workspace glob, so a run interrupted between the two left a directory that broke the next `cargo` command. The test now runs a copy of the generator on a copy of the files it reads, in the system temporary directory. A control render on the unchanged copy comes first and must equal the committed document.
- **The live-test guard sees attributes with arguments.** It compared whole lines with `#[test]` and `#[tokio::test]`, so `#[tokio::test(flavor = "multi_thread")]` was not a test to it. No live test uses that form today. The guard now reports it, and counts `#[ignore]` on the same line, above or below the test attribute.

### Fixed — an INS document that hides a DOCTYPE behind a long comment is refused (#259)

The INS client refuses any XML document that declares a DTD. The check read only the start of the document: its first 256 bytes, or up to the first `>` when that came later. A `<!DOCTYPE` placed after a longer comment passed it.

- **Now:** the check walks the whole prolog, that is the XML declaration, the comments and the processing instructions before the root element, whatever their length.
- **Still accepted:** a comment or a CDATA section that merely contains the text `<!DOCTYPE`. It declares nothing.
- **Checked:** each of the four INS parsers refuses a `<!DOCTYPE` behind a 300-byte comment, and the recorded INS fixtures parse as before.

### Documentation — why the CKAN client offers no SQL query (#218)

The comment on `DatastoreQuery` gave a portal error as the reason the SQL endpoint is not used. The endpoint has answered since 2026-08-17, and the reason was never the error: a SQL string composed by a model is an injection surface. The comment now says so, as the crate documentation already did.

### Fixed — the guard against `curl -k` now catches `curl -sk` (#246)

The repository rule is that TLS verification is never disabled. The guard for shell scripts looked for `--insecure` and for `-k` between two spaces, so `curl -sk` and `curl -fsSk` passed it, and it read `scripts/*.sh` only.

- **Now:** one pattern, in `scripts/check-no-insecure-curl.sh`. It catches the long flag, the short flag alone, and the short flag inside a group of short flags. It reads shell scripts and workflow files.
- **Who runs it:** the `guards` job of `ci.yml`, and so the local gate; and the conformance test `no_script_in_this_repository_disables_certificate_verification`.
- **Checked:** fixtures for `-sk`, `-fsSk`, `-ksS`, `--insecure`, `-k` and an inline workflow line are refused; `--keepalive-time`, `-K` and a `-k` that belongs to another command after a pipe are left alone.
- **Not done:** the other half of #246, keeping tag names and step outputs out of workflow shell text. It concerns workflows that do not run today.

### Fixed — a tool schema that refers to itself cannot crash a server at start (#334)

Each server rewrites its tool schemas into a form every client reads, by putting each definition where it is used. A definition that referred to itself, directly or through another, was expanded without end and overflowed the stack while the server built its tool list.

- **Now:** such a definition is expanded once and the repeated `$ref` is left in place. The portability guard in the conformance suite then fails on that `$ref` by name.
- **No tool has such a schema today:** every recorded tool schema is unchanged.

### Fixed — an INS cube that declares only one year no longer reports a year 0 (#282)

The INS catalogue gives each cube a first and a last year. When only one of the two could be read, the other was stored as 0.

- **What a client saw:** a `declared_period` with a year 0. For a cube with only a first year, `get_ins_observations` also refused every window given whole, as outside the declared range.
- **Now:** a cube has a `declared_period` only when both years were read. With one year, or none, the field is absent or null, and a requested window is not refused on it.
- **Unchanged:** cubes that declare both years.

### Changed — get_ins_observations takes at most 20 indicator keys, stated in the schema (#363)

- **Why.** `indicators` was the only list argument of any tool and had no count cap; only the response-size refusal bounded it.
- **What a caller sees.** The input schema now states `maxItems: 20` for `indicators`. A longer list is refused before the portal is asked anything, with the count and the cap, and a suggestion to split the keys over several calls. The value is a cautious choice; reconsider it if the offline measurements (#147) show another number is better.

## v1.7.0 — 2026-12-19

A minor version: one tool gains a table preview for assistants that support MCP Apps. No tool was renamed or removed, and no result changed.

- **Table preview.** An assistant that supports MCP Apps can show the rows `read_tabular_resource` returns as a table the person can sort. The tool result is the same for every assistant (#445).
- **A second capability on five programs.** The programs that list `read_tabular_resource` now declare `resources` and serve one static page. A client that lists resources sees one entry; no portal data is a resource. `tn-ins-mcp`, `tn-environnement-mcp` and `tn-interieur-mcp` are unchanged.
- **Tool list.** The description of `read_tabular_resource` gains one sentence and the tool gains two `_meta` keys: 210 bytes more in the tool list of each of those five programs.
- **A third-party script is now inside those programs**, with its notices in `THIRD-PARTY-NOTICES.txt` in the archive and in each bundle.
- **Not checked:** no assistant has shown the page. It was checked in a headless browser against the MCP Apps SDK's own host code.

### Added — a table preview for assistants that support MCP Apps (#445)

When an assistant reads a portal file with `read_tabular_resource`, an assistant that supports MCP Apps can now also show the rows as a table. The tool result is unchanged: an assistant without MCP Apps gets the same text and JSON as before.

- **One page, one tool.** `read_tabular_resource` names the page `ui://tn-gov-data/table-preview.html` in `_meta.ui.resourceUri` (and in the older key `ui/resourceUri`), and its description gains one sentence saying the user is also shown the rows. No other tool names a page.
- **What the table shows:** the sheet, the format, which rows are shown and how many were parsed, the producer and the licence as the source states it, the caveats and warnings of the result, and one column per column with its inferred type. The person can sort the rows shown and ask the assistant to open the source file. Cell values are shown as returned; each cell sets its own text direction.
- **Display only.** The page calls no tool, sends no message and loads nothing from any website. Portal text is written as text, never as HTML.
- **A second capability on five programs.** `tn-opendata-mcp`, `tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-openculture-mcp` and `tn-transport-mcp` now declare `resources`, with no option, and serve that one page: `resources/list` returns it, `resources/read` serves it, any other address is refused. `tn-ins-mcp`, `tn-environnement-mcp` and `tn-interieur-mcp` are unchanged and still answer resource methods `-32601`. No portal data is offered as a resource.
- **Decision recorded.** `docs/05-architecture/decisions/ADR-0014-table-preview-page-for-mcp-apps.md` amends the "tools only" decision of ADR-0011 for this one page and answers the six security points that record asks for. The capability register, the threat model and the protocol-feature table say the same.
- **A third-party script is inside the page:** `app-with-deps.js` of `@modelcontextprotocol/ext-apps` 2.2.0, unchanged and pinned by SHA-256. `THIRD-PARTY-NOTICES.txt` records its source and the licence texts published with it, and is now in the release archive and in each bundle. Whether those notices meet the licences' terms is a question for qualified review.
- **Checked on 2026-12-19:** 26 checks in headless Chromium against the SDK's own host code (`scripts/widget-check/check.sh`), all passed, on the page as a built `tn-opendata-mcp` served it (278,214 bytes), including HTML in a cell shown as text and nothing loaded from another origin. The check is run by hand; a unit test fails when the page changes and the recorded check does not.
- **Not done:** no assistant has shown the page; no phone, narrow screen or screen reader was tried.
- `docs/04-ops-reference/TABLE-PREVIEW.md` is the reference page.

## v1.6.0 — 2026-12-19

A minor version: it adds two optional result fields and a new way to install. No tool was renamed or removed, and no result field was removed or retyped.

- **One-file install.** Each of the four servers is also packed as an MCP Bundle (`.mcpb`), for Linux x86_64. The bundles are not signed, and none is built for macOS or Windows yet (#439).
- **Legacy XLS and PDF files are parsed in a worker process** that the server stops when it passes 28 seconds or 512 MiB, so one hostile file cannot take the server with it (#369, #370). A PDF the worker cannot finish is refused from memory for a minute (#437).
- **New result fields.** An INS point with no value says why (`value_state`), and climate observations count the rows whose date could not be read (`unreadable_dates`) (#358, #314).
- **Measured, not estimated.** An offline harness records each tool's latency, bytes and memory, the heaviest legal call of each tool is held to a budget, and response sizes are tabled (#147, #241, #364).
- **Dependencies.** rmcp 3.16.0 and the other lockfile updates, one XML parser (quick-xml 0.42) and scraper 0.29; `lopdf` and `weezl` are held with the reason recorded (#304, #438).
- **Documents.** The README is rewritten and shorter; ten reference documents are edited into plain words; a glossary, a protocol-feature table and a bundle reference are new (#431, #432, #434, #359, #174).

### Added — each server can be packed as one MCP Bundle file (#439)

An MCP Bundle (`.mcpb`) is one file that holds a server and a manifest telling an assistant how to start it, so an assistant that installs bundles needs no unpacked archive and no configuration file.

- **Four manifests in `scripts/mcpb/`**, one each for `tn-opendata-mcp`, `tn-ins-mcp`, `tn-environnement-mcp` and `tn-interieur-mcp`, with one icon. A manifest asks for no setting and passes no environment variable: the servers need no account and no key. The four single-portal programs get no bundle.
- **`scripts/package-mcpb.sh` packs one server.** It starts the program with no network and takes the tool list from the program itself, checks the manifest with the official tool (`@anthropic-ai/mcpb`, pinned at 2.1.2), packs the bundle, unpacks it into a new folder and starts the program from there. It fails if the unpacked program is not executable, does not answer `initialize` and `tools/list`, lists tools that differ from the manifest's, or does not exit when its input closes.
- **`scripts/release-local.sh` packs the four bundles** for each Linux target that passed the smoke test, from the programs it has just tested, and lists them in `release-manifest.txt` and `SHA256SUMS`. Without `npx` the run stays releasable and the manifest says no bundle was packed. A bundle that fails a check is deleted and listed with the reason.
- **Checked on 2026-12-19:** the four bundles were packed from the 1.5.1 Linux x86_64 programs (5.3 MB to 7.0 MB each); each passed `mcpb validate` and each program started from its unpacked bundle and listed the manifest's tools (20, 6, 4 and 5).
- **`docs/04-ops-reference/BUNDLES.md`** says which bundles exist, how to check and open one, what a bundle can do on your computer, and how to build one. The README (Option C), the user guide, the release reference, the release runbook, the deployment notes and the client verification page each say their part.
- **Not done:** no bundle for macOS, Windows or Linux ARM (each needs the program built on that system); no bundle is signed; no install in a real assistant has been recorded.
- `tests/conformance/tests/mcpb_bundles.rs` fails if a manifest names a server that does not exist, asks for a setting, omits the licence or the statement that the project is independent, or if the packaging tool is no longer pinned.

### Fixed — a PDF the worker cannot finish is refused from memory for a minute (#437)

The text of a held PDF is extracted on every call, for the pages asked for. A document that ran the worker to its time limit or its memory ceiling therefore cost a worker process and a parsing slot, for up to 28 seconds, each time the same pages were asked for. A spreadsheet did not have this gap.

- **What changed.** `read_pdf` in `crates/tn-ckan-server/src/rows.rs` keeps an extraction refusal that will repeat with the held file, by the pages asked for, for the cache's 60-second window. The same pages get the same error back without an extraction. Other pages are still tried, and so is a call that found no parsing slot.
- **Bound.** At most 16 page windows are remembered for one file, the oldest going first, and they go when the held file does.
- **Test.** `a_pdf_refusal_that_repeats_is_remembered_for_the_pages_asked` counts how often the extraction runs: once for the same pages asked twice, twice for other pages, for a retryable refusal, with no window, and after the window.
- **Documents.** `docs/06-runbooks/troubleshooting.md` no longer says a PDF is parsed again on every call.

### Changed — the twelve open Dependabot pull requests are settled (#438)

Twelve update proposals had been open since 2026-12-07 with no check run on any of them, because GitHub Actions starts no job on this repository. Each is now applied here, replaced or declined.

- **Dependency updates applied.** `Cargo.lock` and `fuzz/Cargo.lock` take rmcp 3.16.0, tokio 1.54.2, hyper 1.13.1, hyper-util 0.1.22, rustls 0.23.49, tracing 0.1.45 and tracing-subscriber 0.3.24; `Cargo.lock` also takes zip 9.10.0. The tests that pin what the remote edge answers over raw HTTP pass on rmcp 3.16.0 with no answer changed.
- **Six action versions in `.github/workflows/release.yml`.** `actions/attest-build-provenance` v4, `actions/attest-sbom` v4, `docker/login-action` v4, `docker/setup-buildx-action` v4, `docker/setup-qemu-action` v4 and `docker/build-push-action` v7. They were chosen from each action's release notes; no runner executed the workflow with them. `docs/04-ops-reference/RELEASE.md`, section "Action versions", records what the notes say and the two checks left for the first real run.
- **Two updates declined and held.** `lopdf` 0.48 and `weezl` 0.2 cannot be used with `pdf-extract` 0.12.1. `.github/dependabot.yml` now ignores minor and major updates of both crates in the workspace and in `fuzz/`; patch releases still arrive. A test fails if the rule is removed.

### Fixed — comments and one settings row that no longer matched the code (#300)

- **`TN_MCP_READYZ_DETAIL`.** `docs/04-ops-reference/DEPLOYMENT.md` and the settings table in `crates/tn-mcp-remote/src/config.rs` said `1` shows the full readiness report. The code accepts `1`, `true` or `yes`; both now say so.
- **Metrics in remote mode.** `crates/tn-observability` said every binary speaks stdio, so there is nowhere to serve counters, and that remote mode would come later. Remote mode exists and serves them in `/readyz`; the module documentation and the manifest comment now say that.
- **What text cleaning removes.** The comment on `Budget::sanitize_text` listed a few characters. The code removes every control character but newline and tab and every character `is_hidden_format` defines; the comment now points to that one list and names the five invisible characters kept for Arabic text.
- **Already true.** The README says `search` and `fetch` have a different shape. The remote no-token message says authentication cannot be disabled, which is now correct: public mode was removed before the first release.

### Fixed — an error message, a policy sentence and a request count that did not match the code (#307)

- **The unknown-field error of a resource map** listed five field names; the code knows eight, so a maintainer who mistyped `year` or `place` was told the valid keys without them. The list is now built from `Field::ALL`, and the test `the_unknown_field_message_lists_every_field` stops compiling when a field is added without being counted.
- **`docs/05-architecture/state-and-cache-policy.md`** said the resource maps are validated at startup. Nothing checks them at startup: a tool compares a mapped resource with the portal when it is called. The document now says that and names the two files.
- **`docs/04-ops-reference/ENDPOINT-REFERENCE.md`** gave `search_tunisian_open_data` as one request. With a `format` argument it costs two: the first asks the portal how it spells its formats.

### Changed — the architecture document lists every place a new CKAN portal touches (#207)

`docs/01-program/ARCHITECTURE.md` said everything portal-specific was a value looked up by host or by `PortalId`, "never a branch copied into a server". The code also has a table of tools tied to one portal, a function that recognises which portal a copied dataset came from, and four tool modules that name their portal.

- **The section "What varies by portal"** now says that most of it is a looked-up value and the rest is code that names one portal.
- **A new section, "Where a new CKAN portal is added",** lists each place with what it holds and what a fifth portal would add there: the profile, the host allowlists, the rate, retry and TLS profiles, the reuse conditions, the table of portal-bound tools, the task-tool modules, the pinned maps, the per-portal programs, and the conformance lists and golden files.
- **Kept complete by a test.** `tests/conformance/tests/portal_places.rs` fails when a file or a name in the table no longer exists, and when a source file names a sector portal outside its tests without being in the table. Removing one file from the table and misspelling one name made both checks fail.
- **Already true.** The document states no hand-written count of `rmcp` references, and `docs/05-architecture/dependency-matrix.md` names the crates that depend on `rmcp` directly.

### Legacy XLS and PDF files are read in a worker process (#369)

A legacy XLS workbook or a PDF is now parsed by the server's own executable started again in a hidden worker mode, and the worker is killed after 28 seconds or when it passes 512 MiB of memory. A file that makes the parser run away, or aborts its allocation, now fails that one call with `budget_exceeded` and frees the parsing slot; the server keeps serving. Results and refusals are unchanged for every file that reads. Each such read costs about 15 ms more to start. The memory reader is checked on Linux; the macOS and Windows readers are not run by the repository's checks. XLSX, CSV, the statistics XML and the HTML pages stay in the server process. See `docs/05-architecture/parser-worker.md`.

### Measured memory and time of the crafted XLS, PDF and nested XML inputs, and the worker's ceiling (#370)

`docs/05-architecture/parser-worker.md` records the memory and time of the crafted workbooks, PDFs and XML bodies of the code review under the current guards: every crafted file is refused in under 300 MiB, the largest workbook the guards admit peaks at 263 MiB, and starting a worker costs about 15 ms. The worker's memory ceiling, 512 MiB, is set from that table, and a test fails if the document and the constant disagree.

### Parser crates brought to one XML parser and the current HTML parser, with the held ones recorded (#304)

The INS client now reads XML with quick-xml 0.42, the line calamine already uses, so the dependency tree holds one XML parser instead of two, and the HTML crawlers use scraper 0.29. lopdf 0.42, pdf-extract 0.12.1 and weezl 0.1 stay where they are, because pdf-extract 0.12.1 is the latest release and takes lopdf 0.42; the choice to pin, and the reasons and the trigger to reconsider, are in `docs/01-program/COMPATIBILITY.md`, "Parser dependencies". A conformance test now fails if a parser crate goes back below these lines or a second quick-xml returns. Results are unchanged on every recorded fixture.

### Fixed — the deployment guide states the request rates the code applies (#251)

`docs/04-ops-reference/DEPLOYMENT.md` said the HTTP client held each portal to "2–4 requests per second". No code path used that range.

- **What it says now.** Each portal host is held to 5 requests a second, except `catalog.data.gov.tn` at 10 and `dataportal.ins.tn` at 2, with a link to the rate table and its evidence in `docs/04-ops-reference/ENDPOINT-REFERENCE.md`.
- **Kept true by a test.** `tests/conformance/tests/documented_rates.rs` compares every row of that rate table, and the sentence in the deployment guide, with `tn_http::RateProfile::for_host`. It fails when a document and the code disagree, and when a third host departs from the default without the guide naming it. A wrong rate planted in either document made it fail.
- **Also checked.** `docs/01-program/COMPATIBILITY.md` has no sentence saying that only the INS server caches; its failure-semantics section says what is cached and what is not.

### Fixed — four places where reference documents contradicted each other or the code (#252)

- **`docs/07-reference/RECON-2026-08.md`** still marked the interior portal's dataset page address as unknown. It now says the pattern was settled when `tn-interieur-mcp` was built, gives it, and points to `docs/04-ops-reference/KNOWN-LIMITATIONS.md`.
- **`docs/04-ops-reference/OPERATIONS.md`** said "Prefer small, reviewable fixes", which `CONTRIBUTING.md` had already withdrawn as a rule the history does not follow. It now gives the rule as practised (one coherent unit per commit) and links to it.
- **`README.md`** names where the last live probe of each portal is recorded: `docs/04-ops-reference/PORTAL-MATRIX.md`. It already said that no test contacts a portal.
- **`docs/01-program/COMPATIBILITY.md`** no longer says "the fourteen" of variables that were never built; the heading above the sentence carries the count.

### Added — the pull request template asks for the security review of each change class (#376)

ADR-0011, item 7, names four classes of change and what a pull request must show for each. The template had two security lines and named no class.

- **The template** (`.github/pull_request_template.md`) has one item with a checkbox per class: a new or changed tool (golden files read, overlap questions answered, sanitisation tests passing), a new outbound host (the allowlist change named with its evidence), a remote edge change (the edge tests pass), and a parser change (the matching fuzz target named, and run locally before the release).
- **`CONTRIBUTING.md`** has a section, "Security review by change class", with the same four rows and the commands.
- **Kept in step by a test.** `the_template_asks_for_the_security_review_of_each_change_class` in `tests/conformance/tests/ci_parity.rs` fails when either document drops a class. Removing one checkbox from the template made it fail.

### Fixed — the survey script dates its own runs, and the licence comment names the one copyleft licence allowed (#250)

- **`scripts/survey-portal.sh`** wrote `"surveyed": "2026-08-03"` into every survey it produced, whatever the day. It now writes the UTC date of the run.
- **`deny.toml`** said "no copyleft" above a list that allows MPL-2.0. The comment now says MPL-2.0 is the one copyleft licence allowed and names the four dependencies that carry it (`cssparser`, `cssparser-macros`, `dtoa-short` and `selectors`, all reached through the HTML reader's `scraper` dependency). The list of allowed licences did not change, and `cargo deny check licenses` still passes.

### Fixed — the certificate file's header names the hosts and the test that exist (#290)

The header of `crates/tn-http/assets/tuntrust-services-ca.pem` explains why the file exists. Two of its statements were out of date.

- **The hosts.** It said the anchor served two hosts. The code routes three to it: `catalog.agridata.tn`, `catalogue-data.transport.tn` and `www.marchespublics.gov.tn`, a download host found on 2026-08-16. The header now lists all three and names the test that holds the list.
- **The test.** It cited `tuntrust_live.rs`, a file that does not exist. It now names `agridata_verifies_through_the_vendored_tuntrust_anchor` in `crates/tn-http/tests/live_tls.rs`, and says that this is a live test, so nothing in the default run notices a change of chain.
- **Unrecorded figures.** The comment on the environment host's rate in `crates/tn-http/src/rate.rs` quotes latency figures from two runs on 2026-08-06 whose output was never committed. The comment now says so.

### Added — an offline performance harness measures each tool's latency, upstream requests, bytes and memory on the recorded fixtures (#147)

`cargo test -p tn-conformance --test perf_harness -- --ignored report --nocapture` runs the tools and four representative workflows against loopback portals that serve the repository's recorded fixtures and count what they are asked, over the in-memory pipe and over Streamable HTTP. It prints latency percentiles, upstream requests, bytes downloaded, response bytes, rows, CPU time and peak resident memory, repeated-call and eight-caller behaviour, and the handshake and tool-list cost per protocol revision. No portal is contacted. A dated baseline is committed under `tests/conformance/perf/`; a default test fails when a count in it moves, and timings are ranges that are never asserted. No tool output changes. `docs/04-ops-reference/PERFORMANCE.md` has the command and how to read the numbers, and `TESTING-STRATEGY.md` now says what load measurement exists and states the remote edge's limits correctly (one bucket per token label and one for the whole server).

### Added — the heaviest legal call of each tool is measured for CPU time and peak memory and held to a recorded budget (#241)

The performance harness now runs, per tool, the heaviest call the tool accepts on the recorded fixtures (a 29 MB CSV at the cell cap, a 100,000-row workbook, a 200-page PDF, the widest windows, twenty indicators in one call), each in its own process, and records user plus system CPU time and peak resident growth. `tests/conformance/perf/budgets.json` holds a budget per case and build profile; the test `the_heaviest_calls_stay_within_their_recorded_budgets` fails when a case exceeds it, and `a_deliberately_lowered_budget_is_reported_as_exceeded` shows the check fails against a lowered budget. The two inputs at the parser limits run as the opt-in `the_edge_of_the_limits_stays_within_budget`. The budgets are proposals derived from the first measurements, for the Technical Lead and Security Owner to confirm; `PERFORMANCE.md` states how they relate to the 600-second call deadline and the 30-second parse limit. No tool output changes.

### Added — a table of response size per tool and envelope part on the recorded fixtures, with its regenerating command (#364)

`docs/04-ops-reference/RESPONSE-SIZES.md` lists, for each tool the fixtures can drive, the serialised bytes of the whole result, the text mirror, the structured content and its `data`, `source`, `caveats` and `warnings`, at up to three window sizes for the paged tools. `cargo test -p tn-conformance --test perf_harness -- --ignored write_response_sizes` regenerates the table and `tests/conformance/perf/response-sizes.json`; the test `the_response_size_table_is_current` fails when a size or the document's table differs from a fresh measurement. It is the input a per-tool response budget needs. No tool output changes.

### Changed — the deployment guide and the observability reference edited into plain words (#434)

`docs/04-ops-reference/DEPLOYMENT.md` and `docs/04-ops-reference/OBSERVABILITY.md` got the same hand edit as the eight documents of #432, 39 wording edits in all.

- **What changed.** Asides set off by dashes became commas, brackets or their own sentence, and staged openings and filler words were cut. No section moved and no setting, default or limit changed.
- **Two corrections.** The metrics section of `OBSERVABILITY.md` announced three choices and lists four; it now says four. The `uptime_seconds` row of its counter table had dashes for its meaning and its source; it now says the counter holds the seconds since the process started.
- **No fact lost.** A comparison of every number, date, identifier and link target in the old and new text of each document found nothing missing.
- **Measured** with the copy checker, in flags per 100 words, before and after: `DEPLOYMENT.md` 1.65 and 0.65; `OBSERVABILITY.md` 1.91 and 0.53. The score points at passages to re-read; a low score does not prove a document is clear.

### Fixed — numbers and dates are read by one shared parser in every crate (#314)

Spreadsheet cells, climate readings, INS values, place coordinates, Interior capital coordinates and Interior division counts now all read text through `tn_mcp_common::number`, and climate dates through `tn_mcp_common::date`, instead of five separate conversions. A value that is refused has a named reason (`ambiguous`, `percent`, `non_finite`, `code`, `not_a_number`, `empty`) and the portal's text is kept beside it. What changes: INS values read a comma decimal and space-grouped thousands (an ambiguous `1,234` and a percent cell stay text with no value, and an exponent such as `1E3` is no longer read as a number); Arabic-Indic digits read as digits, so a column of them is typed `integer` or `float`; a coordinate with a comma decimal is read as a decimal whatever follows the comma; division counts accept thousands grouped by spaces. `get_climate_observations` now compares `from` and `to` as dates, so a `to` of a year, month or day covers all of it whichever separator the portal uses, and it reports `unreadable_dates`, the rows whose `Date` is not a readable date (left out when `from` or `to` is given, named in a caveat). The output schema gains that one field. The grammar is in `docs/07-reference/value-conventions.md`. A `from` or `to` that has the date shape but is not a real date (`2019-13`, `2019-02-30`) is refused with the same message as any other malformed bound.

### Added — an INS point with no value says why, and a page records which value states each source shows (#358)

`get_ins_observations` points whose `value` is null now carry `value_state` when the portal's text says so: `empty` for a blank, `unknown` for a bare `n/a`, `N/A`, `null` or `-`. A point with a number or other text carries none, and the raw text stays in `raw_value` as before. `not_applicable` and `suppressed` are never written, because no source documents such a marker. The new page `docs/07-reference/value-states.md` lists, per source family, the recorded fixture that shows each of the five states or `not observed`, and a conformance test opens each fixture to check it. The output schema of the INS tool gains the one optional field.

### Added — a glossary and a crosswalk, with a test that every output term is defined (#359)

Two new reference pages: `docs/07-reference/glossary.md` defines the words the tools' answers use as enumerated values (caveat tags, field classes, outcomes, portal reachability and source statuses, frequencies, coverage kinds and the five value states), and lists the first source-only terms the product passes through without defining. `docs/07-reference/crosswalk.md` records how two institutions' words relate, with one of five relations, evidence and a `reviewed` or `unresolved` status. The first entries are the climate stations' `Température` and `HC Air temperature` (related, reviewed) and the two Interior delegation datasets, 264 listed and 274 counted (related, unresolved; the current legal count is left to qualified review). A conformance test fails when an output schema gains an enumerated value with no glossary entry.

### Test: the MCP wire behaviour inherited from the SDK is pinned over raw HTTP (#172)

A new test file, `crates/tn-mcp-remote/tests/wire.rs`, starts the real remote edge and speaks to it with a plain HTTP client and a raw socket: the required-header rejection (`-32020`), the unsupported-version error (`-32022`), the status of each refusal, no `Mcp-Session-Id` in any answer, `405` for `GET` and `DELETE` on `/mcp`, `resultType` on call and list results, the `serverInfo` entry in the `server/discover` `_meta`, and cancellation of a running call when the client closes its connection. An SDK upgrade that changes any of these now fails a test. `docs/01-program/COMPATIBILITY.md` lists the observed answers.

### Test: a second MCP client and the single-portal binaries are covered (#173)

`tests/second-client/run.mjs` drives the TypeScript SDK (1.32.3) through `initialize`, `tools/list` and one `tools/call` of `list_portals` against the real `tn-opendata-mcp` over stdio and over the HTTP edge, with every portal blackholed; the recorded run and how to repeat it are in `docs/07-reference/SECOND-CLIENT-RUN.md`. It is a pre-release step, not part of the CI gate. The protocol and portability suites that check every advertised tool (names, descriptions, annotations, both schemas, schema subset, closed schemas, Rust paths) and the tool-list size budget now also run over `tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-transport-mcp` and `tn-openculture-mcp`, so an unannotated tool in a filtered list fails a test.

### Documentation: protocol-feature support and client-capability behaviour, checked by tests (#174)

`docs/01-program/COMPATIBILITY.md` has a table of every MCP server and client feature (supported, declined for v1, deprecated or not supported) with what a client observes and the test that shows it, a section on how the servers treat clients with different capabilities, and a statement of the oldest revision served (`2024-11-05`). A new conformance test connects a client declaring every capability to all four servers at all five revisions and asserts tool lists and tool results identical to a client declaring none and no request sent by the server; tests fail when a declared server capability, a row of the capability register or a feature of the specification has no table row, when a named test does not exist, or when the stated oldest revision differs from the first one the simulation suite covers.

### Changed — eight documents edited into plain words (#432)

After the README, eight documents were edited by hand: `SECURITY.md`, `CONTRIBUTING.md`, `docs/01-program/ARCHITECTURE.md`, `docs/01-program/COMPATIBILITY.md`, `docs/01-program/SECURITY-MODEL.md`, `docs/04-ops-reference/ENDPOINT-REFERENCE.md`, `docs/04-ops-reference/KNOWN-LIMITATIONS.md` and `docs/06-runbooks/troubleshooting.md`.

- **What changed.** `SECURITY.md` and `ARCHITECTURE.md` were rewritten in full: each upstream weakness has its own heading, the plaintext default is stated separately for a server an assistant starts and for remote mode, lists whose bullets opened with a bold label became tables, and `ARCHITECTURE.md` says which layer "layer C" is. In the other six, each dash used as the connector for an aside became a full stop, a colon, a comma or brackets, chosen sentence by sentence; rules between sections that already have headings were removed; filler words went.
- **No fact changed.** A comparison of every number, date, identifier and link target in the old and new text of each document found nothing missing, except one history note in `SECURITY.md` (what its plaintext paragraph said before 2026-12-08), which this changelog and `docs/01-program/SECURITY-MODEL.md` already record.
- **Measured** with the copy checker used for the README, in flags per 100 words, before and after: `ARCHITECTURE.md` 6.26 and 0.84; `ENDPOINT-REFERENCE.md` 3.43 and 0.34; `SECURITY.md` 2.71 and 0.36; `COMPATIBILITY.md` 2.60 and 1.00; `CONTRIBUTING.md` 2.51 and 0.78; `KNOWN-LIMITATIONS.md` 2.27 and 0.71; `SECURITY-MODEL.md` 2.23 and 0.76; `troubleshooting.md` 2.21 and 0.28. The score points at passages to re-read; a low score does not prove a document is clear.
- **What keeps its dashes.** The headings of `KNOWN-LIMITATIONS.md`, because other documents link to their anchors; the per-portal headings and the changelog-heading example in `COMPATIBILITY.md`; table cells where a dash means "none".

### Changed — the README rewritten in plain words, shorter, with a guard on its length (#431)

- **What a reader gains.** `README.md` went from 499 to 472 lines and reads in the order a first-time user acts: what the project is, questions to ask it, four numbered steps (install, connect, check, first question), how to read an answer, what to do when something goes wrong, then which program to install, the portals and the tools. Troubleshooting moved up, next to the steps it serves. Labels in bold that repeated their own sentence are gone, and the settings a desktop user never touches are no longer in the way.
- **Configuration is stated once.** `docs/04-ops-reference/DEPLOYMENT.md` holds the complete table of environment variables. The README names the few a desktop user is likely to set (`HTTPS_PROXY` and the other proxy variables, `TN_REFUSE_PLAINTEXT`, `TN_INS_CACHE_DIR`, `TN_LOG_FORMAT`) and links to that table. Remote mode keeps what it is, the command that starts it and the warning that the token is its only secret; its settings, limits and endpoints are in the deployment document, as before.
- **Nothing is lost.** Every number, date, variable and setting the old README stated and the new one does not is in a document the README links to: the deployment document, the tool reference, `CONTRIBUTING.md` or the release runbook, which now says that the version passed to `scripts/release-local.sh` is the workspace version in `Cargo.toml`.
- **Guards.** `tests/conformance/tests/documented_tree.rs` now requires the complete variable table of the deployment document only; in the README every variable named must be one the shipped code reads, and the link to the complete table must be there. A new test fails when the README passes 490 lines, ten before its 500-line limit, and its message says to move detail into a linked document and never to delete a fact to fit. `tests/conformance/tests/archive_readme.rs` finds the generated release banner by its own quotation marks, not by a horizontal rule that happened to follow it.
- **Not met.** The issue asked for at most 440 lines. The file is 472: the per-source licence table (30 lines) and the list naming every tool are each required in the README by their own guards, and the sample answer stays because it shows what the product is for.

### Fixed — a table that lost columns to the column cap asks for a caveat (#268)

`TabularTable::needs_caveat` is the check the crate documentation tells callers to use before presenting a table. It left out `dropped_columns`, so a caller relying on it presented a table missing columns as the whole table. It now returns true for that case; a unit test failed on the old code and passes on the new. The servers were not affected: they report dropped columns through their own caveat. The crate description and documentation of `tn-tabular` now describe the PDF reader the crate hosts, and no longer say PDF is "not readable here"; `SECURITY.md` names PDF text among the parsers in scope.

## v1.5.1 — 2026-12-19

Everything merged after the 1.5.0 cut; fixes, tests and documents only, and no tool gained or
lost an argument or a result field. Each server's instructions now end with a short paragraph
saying that the servers show the current view only: no earlier versions, no revisions and no
as-known-at queries. The README and the compatibility policy list what the quality signals
do not measure. A threat model, a data-handling statement and security sections of the
incident runbook are added, with the steps that need a person listed on the owner's issue.
The release check now finds the previous release on `main`, so a release built there is
compared with the one before it.

### The README and the compatibility policy say what is not measured, and a test keeps the quality signals in step (#361)

The README and `docs/01-program/COMPATIBILITY.md` now list what the result envelope does not measure: accuracy, referential integrity, uniqueness, validity of single records, any confidence figure, completeness of a whole dataset, and whether models act on caveats. An empty `caveats` list does not mean the data is correct. Three conformance tests check that every tool's output schema carries `source.retrieved_at`, `warnings` and the caveat tags of the Rust enum, that the README's caveat table matches, and that the list is stated wherever ADR-0004 says. No tool output changed.

### The servers say they show the current view only (#373)

Each server's instructions now end with a "Current view only" paragraph: the tools read what the portal publishes now, keep no earlier versions, and offer no revision, validity-period or as-known-at queries; keep the answer envelope if you need to reproduce a result. The README links to a new section of `docs/04-ops-reference/KNOWN-LIMITATIONS.md`, and a conformance test fails if any of these statements is removed. Only the instruction text and its golden files changed; tools and schemas are as before.

### Fixed — the contract-change check finds the previous release on `main` (#427)

On `main` a release lands as a squash merge titled `Version X.Y.Z: …`, and the check looked only for a tag or a `Cut version X.Y.Z` subject, which exists only on the development branch. Without tags, the 1.5.0 release run on `main` therefore skipped the comparison with 1.4.0 and its manifest says "NOT COMPARED". `scripts/check-contract-change.sh` now accepts either subject, reads subjects only (never message bodies), matches the version's dots literally, and still prefers a tag. Run by hand at the 1.5.0 commit, the comparison with 1.4.0 passes: one reworded description, nothing owed.

### Accepted security positions are written down and pinned (#372)

The security model, `SECURITY.md` and `CODEOWNERS` now state the positions ADR-0009 accepted: portal content is not verified beyond the channel and destination, the disk cache relies on a private directory with no stored hash, malware and anomaly detection are out of scope, review of security-sensitive files rests on one maintainer, and argument length limits are decided but not yet enforced. `CODEOWNERS` lists the sensitive paths. A conformance test fails if any of these statements is removed.

### Threat model added (#225)

`docs/01-program/THREAT-MODEL.md` lists the assets, threat actors, trust boundaries and abuse cases for every published tool, with the control and the test for each, and states that resources and prompts are not offered. Prompt injection and the malicious token holder are recorded as residual risks. The document awaits sign-off by the Security Owner. A conformance test fails when a tool or capability type has no row or a cited test does not exist.

### Data-handling statement (#226)

`docs/04-ops-reference/DATA-HANDLING.md` says what the servers keep, log and cache for tool arguments, results, error reasons, logs, caches, metrics and bearer tokens, lists every logged field, and names what an operator must provide (log retention and access, transport, secret storage, encryption at rest). A test sends a distinctive search string through a real call and fails if it reaches the log outside the clipped failure reason, or if a logged field is missing from the page.

### Security incidents in the incident runbook (#227)

The incident runbook gains a security class and procedures for token compromise (remove the token's line from the token file; no restart needed), a vulnerable dependency or release, and advisory publication, with a table of who is told what. Any duty to notify is left to a qualified legal review. The leak procedure in the deployment guide now points at the `info` event that carries the token label.

## v1.5.0 — 2026-12-19

Everything merged after the 1.4.0 cut. A governorate gazetteer, taken from the statistics
institute's own region dimension, gives each of the 24 governorates its INS and ISO 3166-2
codes: administrative divisions, taxi lines, INS search and INS observations now carry the
codes in their results, and a place filter accepts a code as well as a name. Name comparison
handles Unicode variants, no-break spaces, full-width and Arabic presentation forms. Every
tool's contract is now pinned for all eight programs, with their instructions and one
recorded answer per tool family, and the gate fails when a contract change has no changelog
entry. Seven issues that had been kept open for one unmet point are finished, among them
the hostile-portal sweeps, which now call every tool of all four servers with and without
every optional argument.

**One change tightens behaviour; read this before upgrading.** A `governorate` filter no
longer matches by partial text (#228): `Tunisie` no longer matches `Tunis`, and `Arous` no
longer matches `Ben Arous`. A filter matches a governorate's name, a listed spelling or a
code, or a text in which every word of the filter is a whole word. To migrate, pass the
full name or a code such as `TN-61`; the error for an unknown name lists the known ones.
A wrong place was judged worse than none.

No tool was renamed or removed, and no result field was removed or retyped. Results gained
optional fields (`ins_code`, `iso_code`, `region_ins_code`, `region_iso_code`,
`match_kind`), so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### The CKAN server instructions name TSV, and the README says which client steps were not run (#411)

The instructions a model reads on connect said `read_tabular_resource` reads CSV, XLSX and XLS files; they now name TSV too, which the tool has always read. The README says that the client menu paths and the `claude mcp add` flags were written from the vendors' documentation and not run, and no longer quotes a first-build time that was never measured. The dated audit records and the old setup note point at the reorganised README.

### The golden contract record pins all eight binaries, their instructions and one recorded answer per tool family (#201)

`tests/conformance/golden/tool-schemas/` now holds the whole tool objects (title, description, both schemas, annotations) of all eight binaries; the four single-portal ones, which were pinned by name only, have their own files. `golden/instructions/<binary>.txt` pins each binary's whole `instructions` string, and the new test `the_server_instructions_match_the_golden_record` names the first line that changed and the command that accepts it. `golden/recorded-answers/` holds one complete result envelope for each tool family (catalogue search, dataset metadata, INS, environment ministry, interior ministry), produced through a client from the recorded fixtures with only the loopback address and `retrieved_at` scrubbed, so a reworded caveat or warning fails `recorded_answers.rs`. All of it runs offline. No tool, schema or answer changed. `docs/01-program/TESTING-STRATEGY.md` says how a deliberate change updates the goldens, and that the diff is read in review rather than copied.

### A change to the tool contract needs its changelog entry, and the gate checks it (#202)

`docs/01-program/COMPATIBILITY.md` has a Deprecation convention: a deprecated tool or argument starts its description with `DEPRECATED since <version>: use <name>.` (or `no replacement.`), stays for at least one minor release, and is removed with a `### Breaking` entry in `CHANGELOG.md` that names the binary and the item in backticks and says what replaces it. `scripts/check-contract-change.sh` compares the golden contract record with the last release (read from the changelog headings, found by its tag or its `Cut version` commit) and fails for each removed tool, removed or retyped argument or output field, newly required argument and newly deprecated tool without its entry, and for a removal that never carried the marker. With no release to compare with it prints SKIPPED and says the contract was not compared. It runs in the CI job `contract` (so in `ci-local.sh`), in `release.yml` and in `release-local.sh`, whose manifest records the result. No tool changed.

### `search` and `fetch` are held to the facts the typed tools return, and a new tool answers an overlap checklist (#217)

`CONTRIBUTING.md` has an "Adding or changing a tool" checklist: which layer owns the tool, which existing tool it could be, the verb, the golden files that change, the contract fields it shares, and where it is documented. A new conformance test, `tests/conformance/tests/search_fetch_consistency.rs`, asks the generic `search` and `fetch` and the typed tools the same question of one recorded portal answer and fails when they disagree on the datasets, ids, titles, page links, terms, counts, resources, the harvested-copy caveat, the Arabic title on the interior server, or the window `search` asks a portal for. Three differences remain and are pinned and written in the tool reference: `search` asks each CKAN portal for ten datasets and says so when more matched, the interior and environment `search` return every match, and INS `search` reads cubes only. No tool or answer changed.

### A versioned gazetteer gives each governorate its INS and ISO codes (#224)

The 24 governorates now live in one committed file, `crates/tn-mcp-common/data/gazetteer-governorates.tsv`, with the institute's code and the ISO 3166-2:TN code as separate fields (Sfax is `34` and `TN-61`; the two differ for 17 of 24), the edition (the institute's region dimension of 2024-02-26), validity and replaced-by fields, the institute's stated terms read on 2026-12-19, and an update procedure in `docs/07-reference/gazetteer.md`. Validity dates that no source states are recorded as "not established". Delegations are not seeded: no delegation code was found in a source this repository holds, and the two Interior lists (264 and 274) still disagree.

Results gained a field. `get_administrative_divisions` rows and `find_taxi_lines` lines carry `ins_code` and `iso_code`; `search_ins_indicators` hits on a governorate carry the same two fields; `get_ins_observations` series carry `region_ins_code` and `region_iso_code` when the region coordinate is a governorate. The codes the product adds are declared `merged` in `field_classes`. The places and climate tools name no governorate, so they carry none. The comment that claimed the table was ordered by codes 11 to 83 is corrected, the Interior join's private `Tatouine` workaround is replaced by an alias in the shared gazetteer, and a drift check (`cargo test -p tn-conformance --test gazetteer_drift -- --nocapture`) prints any difference between the gazetteer, the INS region dimension and the recorded Interior pages.

### Place filters match by code and whole words, and say how they matched (#228)

A place name now resolves through the governorate gazetteer to one of three results: a match with its kind (`code`, `name`, `alias` or `words`), an ambiguous result listing its candidates with their validity dates, or none. The folded-substring fallback is gone: `Tunisie` no longer matches `Tunis`, `Arous` no longer matches `Ben Arous` and `Sfax Sud` no longer matches `Sfax`. A name that is not a governorate matches only when every word of the filter is a whole word of the text (`Djerba Houmt Souk` for `djerba`). There is no fuzzy mode.

Results gained a field. With a `governorate` filter, each `find_taxi_lines` line carries `match_kind`; the filter also accepts the codes `34` and `TN-61`. `get_administrative_divisions` uses the same resolver, so a partial name that used to match by containment now returns "no governorate matches" with the list of known names. Callers who relied on partial names lose recall on purpose: a wrong place was worse than none.

### Name comparison handles Unicode variants, no-break spaces and the Tunisian gaf (#229)

The shared `fold` function now normalises before it compares: decomposed accents (`e` plus a combining accent), no-break and other space variants, full-width Latin, Arabic presentation forms such as the lam-alef ligature U+FEFB, and the modifier apostrophe U+02BC fold to the same key as their canonical forms. The gaf `ڨ` folds to `ق`, a recorded lossy merge, so `ڨابس` resolves to Gabès. Displayed text is never altered. The rule table, with each rule marked lossless or lossy, is `docs/07-reference/fold-rules.md`. No new dependency was added.

### Changed — the culture tool description separates rows surveyed from places returned (#264)

- **Why.** `find_cultural_sites` quoted 1,452 rows, but about a sixth of them have no usable name or coordinates and are left out, so a caller counting places came back short of the figure.
- **What a caller sees.** The description of `find_cultural_sites` now says the count is rows surveyed on 2026-08-03, not rows mapped, and that omitted rows are counted, with the reason, in a caveat. Nothing in the result changes. The Interior server's claim about its newest dataset is now checked against the recorded listing.

## v1.4.0 — 2026-12-19

Everything merged after the 1.3.0 cut. The Interior reader keeps the governorate column in
tables with spanned cells, no longer mistakes a real page for the home page, never caches a
refused page, and refuses an extra row such as a totals line instead of joining a 25th
governorate. INS answers are compared with what was asked, an invented dimension id is
refused before any request, and catalogue descriptions keep characters written as XML
references. Every successful result is cleaned of hidden and control characters at
dispatch, and the INS cache folder and the remote token file are checked for owner, mode
and size before use. The tool reference's argument tables and the figures quoted in tool
text are now checked against the tool schemas and their sources, and a client verification
log replaces the unbacked "Tested" labels for Claude Desktop and Cursor.

**Two changes tighten behaviour; read these before upgrading.**

- `get_ins_observations` accepts at most 20 indicator keys (#363). A longer list is refused
  before the portal is asked anything. To migrate, split the keys over several calls.
- In remote mode (`TN_MCP_TRANSPORT=http`) the two portals that serve no HTTPS, INS and
  openculture, are refused unless the operator sets `TN_REFUSE_PLAINTEXT=0` (#371). Over
  stdio nothing changes. To migrate, a remote operator who needs those portals sets
  `TN_REFUSE_PLAINTEXT=0` and accepts that their answers travel unencrypted between the
  portal and the server.

Under the table in [`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md) a narrowed input
is a major change. These two are taken in a minor version because no version had been
published when they merged: as of 2026-12-19 the repository has no tag and no release page.
The compatibility document records the exception and says that after the first published
version a change like either of these takes a major version. No tool was renamed or
removed, and no result field was removed or retyped. It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Fixed — INS answers are checked against what was asked, and an invented dimension id is refused (#261)

- **Why.** The INS portal drops a constraint it does not understand, and nothing compared a response with its request. `search_ins_indicators` also sent any `dimension` it was given to the portal, which answers an unknown id with an empty dimension and a success status; that empty answer was kept in the dimension cache.
- **What a caller sees.** `get_ins_observations` adds a `partial_coverage` caveat when an observation carries a region, indicator or `filters` coordinate that was not requested, or a period outside the requested years; the observations are returned as sent. `search_ins_indicators` refuses a `dimension` the cube does not declare, naming the ones it does, before any request. An empty dimension answer is no longer cached. Whether the live portal ever widens a constraint is not measured; the finding and decision are in `docs/05-architecture/ins-request-checks.md`.

### Fixed — monthly INS data is pinned by tests, border text is kept, and the year bounds are stated as whole years (#263)

- **Why.** The monthly path of the INS client had never been exercised: no monthly response has been recorded, and the borders parser threw away any start or finish text that was not a plain integer.
- **What a caller sees.** `from_year` and `to_year` take `yyyy` only; a month bound such as `3.2014` is refused with a message that says so, and the tool description states it. A monthly cube returns every month of the years asked for, oldest first by year and month, with a `partial_coverage` caveat that the window was in whole years. A start or finish in `m.yyyy` form is read for its year instead of failing the call, and a form that is neither is refused with its text. The monthly fixtures are hand-built and say so; a live recording is still to be made by the owner.

### Fixed — INS catalogue descriptions keep characters written as XML entity or numeric references (#342)

- **Why.** The catalogue reader dropped every `&amp;`, `&lt;`, `&#233;` and CDATA section in a cube description, so text such as `A &amp; B` came back as `A  B` and an escaped line break lost its tag name, under a statement that descriptions are returned as published.
- **What a caller sees.** The five predefined entities, numeric character references and CDATA sections are resolved to the characters they stand for in `list_ins_cubes`, `describe_ins_cube`, search and fetch. A line break the portal wrote as an escaped tag is shown as the text `<br>`, as published. A name that is not a predefined entity, or an invalid numeric reference, makes the catalogue read fail instead of silently dropping text. Declared years written with a reference are read whole.

### Changed — get_ins_observations takes at most 20 indicator keys, stated in the schema (#363)

- **Why.** `indicators` was the only list argument of any tool and had no count cap; only the response-size refusal bounded it.
- **What a caller sees.** The input schema now states `maxItems: 20` for `indicators`. A longer list is refused before the portal is asked anything, with the count and the cap, and a suggestion to split the keys over several calls. The value is a cautious choice; reconsider it if the offline measurements (#147) show another number is better.

### Fixed — Interior tables with row-spanned cells keep their governorate column (#292)

The Arabic delegation table repeats the governorate only on the first row of each group (a `rowspan`), so 250 of its 274 rows came back one cell short and every column after the governorate shifted left. `get_interior_dataset` now expands `rowspan` and `colspan` into every position they cover, so each row has the header's width, and adds a caveat saying how many cells were repeated from a spanning cell rather than published in their own row. Span sizes are capped; a span that cannot be resolved leaves the table ragged and the caveat names the table and the affected rows instead of the old generic wording.

### Fixed — the Interior home-page check no longer misfires, and a refused page is never cached (#293)

The Interior portal answers an unknown slug with its home page, and the server recognised that page by finding the text `/pages/` anywhere in it, so a real dataset or listing page that merely quoted the string was refused as missing. It now counts the navigation links rooted at `/pages/` (the home page has dozens, no real page has any). The check also used to run after the page was cached, so a wrong or not-yet-published slug kept answering not-found for the cache window; it now runs inside the refresh and nothing is stored, so the next request asks the portal again.

### Interior administrative divisions refuse an extra row instead of adding a 25th governorate (#295)

`get_administrative_divisions` now requires each of the four datasets to hold exactly 24 governorate rows. A totals line or any other extra row in a main table stops the tool with a changed-page-shape error naming the dataset and the extra row, instead of being joined as a 25th governorate that doubled the delegation total.

### Interior generic search is covered by the cache-date test (#380)

The Interior generic `search` dates each hit from when its cached index was fetched, in `retrieved_at`, as the other tools do. A controlled-clock test now proves it, and the cache policy document states it.

### The INS disk cache and the remote token file are checked for owner, mode and size before use (#320)

A cache directory the INS server creates is now private (`0700`). One that belongs to another user, or that its group or other users can write to, is refused: the server logs why and keeps the catalogue in memory. A cache entry file that is a link, belongs to another user, is writable by others or is over 64 MiB is skipped with a warning, and an entry now ages from the older of the time stored inside it and its file's modification time, so a forged recent timestamp does not make an old entry fresh. The token file named by `TN_MCP_TOKEN_FILE` is refused at start and at every reload when others can write to it, it is over 64 KiB, or it belongs to a user other than the server's or root; a file others can read is used with a warning. `DEPLOYMENT.md` and the troubleshooting runbook describe each case. The checks need Unix permissions; elsewhere only file type and size are checked.

### Every successful tool result is cleaned of hidden and control characters at dispatch (#335)

Until now a successful result was cleaned only where each tool chose to use the sanitiser. Dispatch now removes hidden-format characters (bidi overrides, tag characters, zero-width characters and the rest of the one shared list) and control characters other than newline and tab from every text block and from the structured content of every successful result, keys included, whatever the tool did. It does not cut or trim anything, so a result a tool already cleaned is unchanged and the Arabic joiners and direction marks are kept. A change is counted in the new `results_scrubbed` metric and logged with the tool's name, so a tool that relies on it is visible. Visible adversarial text is still not detected; the security model says so.

### Remote mode refuses plaintext portals by default (#371)

Over `TN_MCP_TRANSPORT=http`, the two portals that serve no HTTPS (openculture, INS) are no longer reached in plaintext unless the operator sets `TN_REFUSE_PLAINTEXT=0`. Unset, empty or any other value refuses them, `list_portals` reports them as refused, and the error names the switch. Over stdio nothing changes: they are still reached, with the caveat on every result. Setting `0` in remote mode logs a warning at start.

### The tool reference's argument tables are checked against the tool schemas (#239)

`docs/04-ops-reference/TOOL-REFERENCE.md` describes each tool's arguments, which are required, and their bounds and defaults in hand-written tables. A new conformance test in `tests/conformance/tests/tool_contract_page.rs` compares every per-server row with the golden schemas: argument names, required flags, minimum, maximum, default and item caps. It fails naming the tool and the argument, and it fails when a tool has no row. A second test refuses an argument table in the README, which no longer holds one. `CONTRIBUTING.md` says where to update when a schema changes. Defaults stated only in prose, which the schemas do not carry, are not compared.

### INS documentation matches the code (#253)

The limits and data-model documents no longer say that dimension ids are never taken from a tool argument: `get_ins_observations` accepts other dimensions in `filters`, and every id is checked against the cube's declared dimensions before a request is sent, so an unknown id is refused instead of returning the whole 29 MB cube. A test now proves a refused call sends no `GetData` request. `TN_INS_CACHE_DIR` is documented everywhere as keeping the cube catalogue only; the indicator dictionary stays in memory. The crate documentation states six tools and where attribution is enforced.

### Quoted statistics are bound to their measurements (#264)

The figures that tool descriptions, server instructions and result caveats quote (the DataStore coverage percentages, the 1,452 culture rows, the 10,902 stops, the 23 of 35 PDF sample, the agricultural survey counts and the interior dataset count) are now each recomputed from the profile, resource map or constant they come from, and a test fails when the text and its source differ. The agricultural "not reconciled" caveat is built from its survey constants. The interior instructions now date the claim that the newest dataset is from 2022 (measured 2026-08-17). No figure changed.

The tool reference's `find_taxi_lines` row now says what the survey shows: 1,251 lines on 2026-08-03, with 19 governorates having a file and 13 of those files holding lines (it used to say "across 19 governorates"). The culture row says the 1,452 rows are rows surveyed, not all of which map. Both rows are checked against their sources by a test.

### Client support claims need a dated record (#175)

The client table in `COMPATIBILITY.md` no longer says "Tested." for Claude Desktop and Cursor: both read "Expected to work, no dated test recorded", because no run of either product is recorded. A new log, `docs/07-reference/CLIENT-VERIFICATION.md`, holds the dated rows a "Tested." label needs, and a conformance test fails on a "Tested." cell without one. No client has been run from the machine that keeps the repository, and the log says so.

### Client configurations for every v1 target (#190)

`examples/` now has a folder for each client the project names as a target: Claude Desktop, Cursor, any other stdio client (new `generic-stdio/`) and a hosted bearer-token connector (`hosted/` now says what the connector must be given). A conformance test parses every configuration file under `examples/` and checks that it starts a program that ships. No client product has been run with these files, and the client verification log says so.

### Which hosted clients accept a static header credential (#367)

`docs/07-reference/HOSTED-CLIENT-CREDENTIALS.md` records, from vendor pages read on 2026-12-19, that Claude's custom connector accepts an API key sent as an `Authorization: Bearer` header, and that ChatGPT's developer-mode page is unclear on the point. The other client families are marked "Not read". The `COMPATIBILITY.md` hosted row and `examples/hosted/` carry the date.

## v1.3.0 — 2026-12-19

Everything merged after the 1.2.0 cut. A server now refuses excess work at once instead of
queueing it: three settings cap the tool calls in flight, the calls in flight for one
portal and the downloaded files held, and a refused call gets a retryable `budget_exceeded`
error. Each tool call logs per-stage timings at debug level, and the metrics gain response
sizes, in-flight calls and an ordered latency histogram. The drift baseline is safe to share
between processes. In remote mode a call that is running when the server is asked to stop is
answered instead of aborted, and every request leaves one structured security event. The
tool reference says which output fields the interface owns and what each tool does to the
data, and a data-semantics reference states how numbers, nulls, dates and units behave.

No tool was renamed or removed and no tool argument or result schema changed since 1.2.0.
Every server gained three admission settings with working defaults, and a call can now be
refused as busy where it used to wait, so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Fixed — a call running when the server is asked to stop is answered instead of aborted (#299)

Shutdown used to cancel the protocol layer first and wait for connections second, so a tool call already running was aborted at once and its client got a 500; the drain window of `TN_MCP_DRAIN_SECONDS` drained nothing. The server now stops accepting, gives running requests the window, and cancels only what is left when it ends. New tests drive this and the rest of the edge over a real socket: malformed, prefix and wrong-length credentials, concurrent clients holding valid and invalid tokens, and the drain timeout. `serve_until` is a new public function that takes the shutdown trigger as a future; `serve_on` is unchanged.

### Added — the remote edge writes one structured security event per request and one at start-up (#365)

Each `/mcp` request that passes authentication and the rate limit now leaves an `event="request"` line with the boot identifier, the token label, the peer address and the response status; refusals are `event="auth_refused"` (401, no label) and `event="rate_limited"` (429, with the label), and the start-up line is `event="startup"`. The boot identifier, the process start time in seconds since the epoch, is also on every `tool call` line. No event carries the tool, its arguments or a portal payload. The refusal lines keep their fields and gain `event`, `boot` and `status`; their message text is unchanged. `docs/04-ops-reference/OBSERVABILITY.md` lists the events and fields; storage and retention stay the operator's duty.

### The tool reference says which output fields the interface owns and which come from the portal (#203)

`docs/04-ops-reference/TOOL-REFERENCE.md` has a new section, "Which fields the interface owns", with one row per tool: the top-level fields of the answer that this product names and shapes, the ones it passes through from the portal, and which nested fields are the other kind. A client can tell that a place's `name` key is stable while the value in it is the portal's, and that a renamed portal column changes values and column names, not the keys the interface defines. A conformance test checks every tool's row against the published output schemas, so a new tool fails the build until it says which of its fields are which, and a test in `tn-ckan-server` renames a column in a portal answer and shows the keys unchanged and the drift signal raised. No output changed.

### A data-semantics reference states how numbers, nulls, dates and units behave for every tool (#234)

`docs/07-reference/value-conventions.md` is now the data-semantics reference. It gives every tool a result family (DataStore rows, spreadsheet tables, INS observations, climate readings, crawled pages, places and lines, catalogue records, and the others) and, per family, states the type model, the null and empty rules, decimal and thousands handling, precision and rounding, date and period forms and the unit and scale policy. Each statement is marked implemented, intended or unknown and cites the code and the test behind it, or says it is untested. A field dictionary covers the climate reading, the taxi line and the INS series and point, a table says what is done when a file is parsed, at call time and never, and the page states that per-client quotas, tenants and billing are not supported. A conformance test fails when a tool has no family, a cited symbol does not exist or a dictionary disagrees with the published schemas. Two tests record behaviour that was already true: DataStore nulls, empty strings and numbers pass through as sent, and a distance is rounded to hundredths of a kilometre. No output changed.

### The tool reference lists what each tool does to the data, and the decision on a transformations list is recorded (#185)

`docs/04-ops-reference/TOOL-REFERENCE.md` has a new section, "What each tool does to the data": for every tool, the steps it applies between the portal's answer and its result (parsing, grouping, joining, filtering, windowing, type inference, number and date handling), what is returned unchanged beside them, and the function or type in the code that does it. A conformance test fails when a tool has no row or a cited symbol is not in its file. ADR-0004 records that the result envelope does not carry a list of applied transformations in version 1: a step is named in the tool description and on this page, and a value this product calculated or merged is marked in `field_classes`. No output changed.

### Added — the server refuses excess work at once instead of queueing it, and bounds the downloaded files it holds (#161)

- **Why.** Nothing capped the tool calls in flight, a portal that never answered held one connection per caller for up to ten minutes, and a spreadsheet was fully downloaded before its caller asked for a parsing slot, so ten callers asking for ten large files held ten buffers while two were parsed.
- **What a caller sees.** A call that arrives when the server already has `TN_MCP_MAX_IN_FLIGHT` calls running (default 32), or `TN_MCP_MAX_IN_FLIGHT_PER_PORTAL` for the same portal (default 16), fails at once with a retryable `budget_exceeded` error that names the limit; the tool does not run and no portal is contacted. A spreadsheet or PDF read waits up to 15 s for one of `TN_MCP_MAX_FILES_HELD` places (default 4) before it downloads, and is refused, retryable, if none comes free. A request that waits more than 20 s for a portal's rate limit now fails with a retryable error instead of queueing until its whole time budget; it is not counted against the portal.
- **What an operator sees.** The metrics snapshot reports `tool_calls_in_flight`, `tool_calls_refused_busy`, `download_bytes_held` and `download_bytes_peak`. The defaults are first guesses, to be tuned after measuring a real deployment. The spreadsheet parser no longer copies the downloaded bytes a second time.

### Added — per-stage spans, per-tool response bytes and in-flight calls, and an ordered cumulative latency histogram (#170)

- **Why.** A tool call logged one span, so an operator could tell which tool was slow and not which part of it; the metrics had no size or concurrency series; and the latency histogram was a map whose keys serialised out of numeric order, with per-bucket counts a Prometheus exporter could not use.
- **What an operator sees.** With `RUST_LOG=debug` (they are not written at the default `info`, so the log does not grow), each call logs a `stage finished` line with `duration_us` for its `validate`, `upstream_fetch` (host only), `parse`, `sanitise`, `serialise` and `size_check` stages. Each tool's metrics gain `in_flight`, `response_bytes_total` and `response_bytes_max`. `latency_buckets_ms` is now an ordered list of `{le_ms, count}` with cumulative counts (this changes the shape of that metrics field, which is read by no tool). `docs/04-ops-reference/OBSERVABILITY.md` says how P50, P95 and P99 are read from the buckets and how far to trust them.

### Fixed — the drift baseline is written safely by several processes, and a reported change stays reported (#240)

- **Why.** Every CKAN binary on a machine shares one baseline file, each loads the whole file and saves it back, so two started together could lose each other's portals or collide on one staging name, and a failed write left its staging file. A capability change was also recorded in the same call that reported it, so one warning line nobody read made it the new normal.
- **What an operator sees.** The baseline is updated under an advisory lock (`drift-baseline.json.lock`, waited for at most two seconds, then skipped with a warning), through a staging file of its own that is flushed, renamed and removed on failure; stray staging files are cleared by the next update. A portal whose extensions differ from the accepted baseline is now reported at every start until you accept it, with one start under `TN_DRIFT_ACCEPT=1` (or by deleting the file). A change is counted once per process, not at each five-minute re-check. The update runs off the async workers. See `docs/04-ops-reference/OBSERVABILITY.md`.

## v1.2.0 — 2026-12-19

Everything merged after the 1.1.0 cut. Remote mode re-reads its token file while it runs,
counts refused requests, keeps its rate limit per token, limits the total time a request
body may take, and refuses zero limits and placeholder tokens at startup. Every documented
drift signal is now emitted, and a parse that outlives its caller is counted and reported.
The failure policy, the tool-contract conventions and a query-capability table are written
down and checked against the tool schemas; the README lists the licence value observed for
each source.

No tool was renamed or removed and no tool argument or result schema changed since 1.1.0.
Remote mode gained settings and readiness fields, and a remote server whose configuration
has a zero limit or a placeholder token no longer starts, so this is a minor version under
[`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built and checked like the
releases before it, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### The failure policy is written down, and the sibling-portal fallback claims are corrected (#156)

`docs/01-program/COMPATIBILITY.md` now has a Failure semantics section: what is retried, when a stale cached answer is served, when a tool may answer in part (and must say so), and when a call fails, with a per-tool table and the test behind each claim. The documents and the binaries' own documentation said the bundled server can answer from a sibling portal when one is down. It never did: the error names a portal to try and the caller repeats the call. They now say so, and a conformance test fails if the claim returns.

### The tool reference states what `limit` counts, the order and the null rules for every tool (#215)

`docs/04-ops-reference/TOOL-REFERENCE.md` has a new Conventions and exceptions section: what `limit` counts on each tool, how each answer is ordered, how paging continues, the date-range argument names (`from`/`to` for climate, `from_year`/`to_year` for INS, `from_page` for PDFs), units, identifiers, and which output fields are always present, `null` when empty or omitted. A conformance test checks the two per-tool tables against the published tool schemas, so a tool changed without the page fails the build.

### A table states what each tool can filter, sort, project, range and page by, and where it runs (#216)

`docs/01-program/QUERY-CAPABILITIES.md` lists every tool with the arguments it offers for selecting, filtering, searching, sorting, projecting, ranging and paging, whether the portal or the server evaluates them, and the cap that applies. It notes where one name means two things (`filters` is column equality on DataStore reads and dimension equality on INS; climate `from`/`to` apply to the rows already fetched). A conformance test compares the table with the published tool schemas. It describes current behaviour and adds no query operation.

### The README lists the licence value observed for each source (#182)

The README Licence section now has one row per served source: the licence value recorded in the fixtures, where it was read, the observation date (not recorded for most rows) and a link to the terms page. It says which licence each tool returns (CKAN portals per record; Interior the footer's licence title and link; Environment `stated: false`, since its footer names no licence; INS a null licence) and that the section is not legal advice and not reviewed by a qualified lawyer. A conformance test fails when the section names a licence value that no recorded fixture contains.

### The cache policy and runbook match what the code does (#187)

Section 9 of the cache policy and the cache-refresh runbook no longer promise an operator refresh command or refresh on drift. They state expiry with a stale fallback when a refresh fails, a restart to force a refresh, and drift signals as report only. A new section states the single-flight rule: one refresh per key, failures shared, covering fan-out tools. A conformance test keeps the wording and the section in place.

### Changed — the remote edge limits the total time a request body may take to arrive (#297)

- **Why.** The edge cut off a body that stopped arriving, but one sent a byte every few seconds, each inside the ten-second idle limit, held its connection for as long as the whole body took. A few hundred such clients could occupy all 512 connection slots.
- **What an operator sees.** A request body must now arrive whole within `TN_MCP_BODY_SECONDS` (default 30, counted from the end of the headers); a slower one is cut off. Zero is refused at start with an error naming the variable. The ten-second idle limit is unchanged, and a tool call that runs longer than the deadline is not affected: only the arrival of the body is timed. The default is a first value, to be set from real request sizes and durations. See `docs/04-ops-reference/DEPLOYMENT.md`.

### Changed — the remote edge refuses zero limits, trims the transport value and pauses after accept failures (#298)

- **Why.** A rate of `0` meant to switch limiting off became one request a second with no explanation, a body size of `0` could fail every POST, a stray space in `TN_MCP_TRANSPORT` started stdio mode that exits at end of input and looked like a healthy restart, and a persistent accept error such as descriptor exhaustion spun the accept loop and filled the log.
- **What an operator sees.** `TN_MCP_RPS=0`, `TN_MCP_BURST=0` and `TN_MCP_MAX_BODY_BYTES=0` now refuse to start with an error naming the variable (a deployment that relied on the silent coercion must set `1` or a real value). `TN_MCP_TRANSPORT` is trimmed, so `http ` selects HTTP; a value that is neither `http` nor `stdio` logs a warning naming the variable and still serves stdio. After a failed accept the server waits 50 ms, doubling to one second while it keeps failing, and logs the first failure and then one in twenty. See `docs/04-ops-reference/DEPLOYMENT.md`.

### Changed — the hosted example ships no token, and the server refuses placeholder tokens (#248)

- **Why.** `examples/hosted/env.example` carried `TN_MCP_TOKEN=replace-me-with-openssl-rand-hex-32`, which is long and varied enough to pass the strength checks, so a copy edited only in its host setting started a server whose accepted token was written in the repository.
- **What an operator sees.** The example file now has the token line commented out and empty, with the `openssl rand -hex 32` instruction and the `label=token` form; an unedited copy refuses to start with the no-token error. The server also refuses, with its own error that does not print the token, any token containing a known placeholder text (`replace-me`, `change-me`, `your-token` and similar). A test reads the example file and fails the build if it ever carries an accepted token. See `examples/hosted/README.md` and `docs/04-ops-reference/DEPLOYMENT.md`.

### Changed — every drift signal in the operations reference is now emitted, and the interior server reports markup changes (#205)

- **Why.** A health report could show no drift while a portal redesign, a withdrawn resource or a deactivated DataStore table was breaking tools: the interior ministry's server failed each request on a markup change but never counted it, and three of the six documented drift kinds were defined and never emitted.
- **What an operator sees.** `tn-interieur-mcp` now counts a `selector_matched_nothing` drift signal and an incomplete refresh when its listing no longer parses, once per crawl however many callers wait, and once per distinct failure when the four division datasets cannot be joined. `mapped_resource_missing` and `datastore_deactivated` are emitted by the cultural-site, cultural-event and transport-stop tools when the portal refuses a pinned resource and a follow-up `resource_show` says why. The pinned-certificate expiry check now runs at startup in all eight binaries, not only the CKAN ones. `pinned_certificate_no_longer_needed` is removed: nothing probed the chain without the pin, so it never fired. `OBSERVABILITY.md` lists exactly the kinds that are emitted, and a conformance test fails if one is not.
- **What a caller sees.** A CKAN response with an explicit `null` in a dataset or resource field that is always a string, flag, count or list (`title`, `url`, `datastore_active`, `num_resources`, a tag `name`) now reads as that field's default instead of failing the whole page, so one half-filled dataset no longer hides the others. A firewall block page from the national catalogue was already reported as its own error; a test now pins it.

### Changed — a parse that outlives its caller is counted, and a full set of such parses is reported at once (#321)

- **Why.** A spreadsheet or PDF parse whose caller was answered at the 30-second deadline, or cancelled the request, cannot be stopped; it runs on and keeps one of the process's two parsing slots. Two such files stopped all parsing until restart, nothing showed it, and every later caller waited 30 seconds to be told no slot was free.
- **What a caller sees.** When both slots are held by parses nobody is waiting for, a new spreadsheet or PDF read now fails at once with a retryable `budget_exceeded` error that says every parsing slot is held by an abandoned parse, instead of after 30 seconds. A slot held by a caller who is still waiting is waited for as before.
- **What an operator sees.** The metrics snapshot and, in remote mode, `/readyz` report `parse_slots_held` and `parses_abandoned` (`parsing.slots_held` and `parsing.abandoned` in `/readyz`). They are gauges and fall when a parse ends; they carry no file name. The bound on abandoned parses is two, the slot count; a lower bound is the owner's to set after measuring. Ending the parse itself still needs a separate process (#68).

### Changed — the remote edge re-reads its token file, so a removed token is refused within seconds (#219)

- **Why.** Tokens were read once at start, so cutting off a leaked token meant a restart that interrupted every client, and a log line could not say which holder used which token.
- **What an operator sees.** A file named by `TN_MCP_TOKEN_FILE` is looked at every 5 seconds and read again when its modification time or size changes; a token taken out of it is refused with `401` from the next request, inside 30 seconds, with no restart. A file that cannot be read, is empty or holds a weak or repeated token changes nothing: the last good set stays in force and one warning gives the reason. A line may now be `label=token` (otherwise the label is `token-N`); blank lines, `#` comment lines and a byte-order mark are skipped. Logs name the label, never the token. Tokens given in `TN_MCP_TOKEN` still need a restart. `docs/04-ops-reference/DEPLOYMENT.md` now holds the rotation and compromise procedure.

### Changed — the remote edge counts refused requests and logs the peer, with the refusal log sampled (#220)

- **Why.** A client probing with wrong tokens, or one flooding a spent rate limit, left only one raw `WARN` line per request, without the address it came from, and no counter showed it.
- **What an operator sees.** `/readyz` (the full report) and the metrics snapshot carry `auth_failures` and `rate_limited`, counted since start. The `request refused` (`401`) and `rate limited` (`429`) log lines now carry `peer=<address>`, and the `429` line names the token label. The first ten refusals of one kind from one peer in a minute are logged, then one in a hundred, each line saying how many were left out. Nobody is blocked: behind a proxy every client shares one address. The readiness report is built only for a caller who may see it. See `docs/04-ops-reference/DEPLOYMENT.md`.

### Changed — the remote edge's rate limit is kept per token, with a server-wide ceiling behind it (#249)

- **Why.** One bucket served every caller, so a single token holder sending requests in a loop left every other holder with `429` although none of it reached a portal.
- **What an operator sees.** Each token label now has its own bucket of `TN_MCP_RPS` requests a second with a burst of `TN_MCP_BURST`; a holder that spends it is refused alone. One more bucket, the same rate and burst times the number of tokens, caps all holders together, so a deployment with one token behaves as before. At most 1024 buckets are kept and a reload that removes a token drops its bucket. The `rate limited` log line names the token, which bucket was empty and the token's refusal total. Every authenticated request is still charged, `initialize` and `tools/list` included: telling them from tool calls needs the edge to read request bodies, which version 1 does not do. See `docs/04-ops-reference/DEPLOYMENT.md`, "Rate limits".

## v1.1.0 — 2026-12-19

Everything merged after the 1.0.0 cut. Results now carry the producer, the licence as
published and the source's update date; file reads, listings and fan-outs are cached and
bounded; every paged tool refuses an offset past the end in the same way; spreadsheets are
read without silent alteration and say what was cut or guessed; search hits name their
portal and retrieval time; a redirect loop is an error, not data. The README was rewritten
for a first-time user and its reference material moved under `docs/`, and every living
document was read against the code and corrected.

No tool was renamed or removed and no input schema changed since 1.0.0. Results gained
fields that are always present (`source.terms`, and `portal`, `retrieved_at` and `terms` on
search hits) and `list_portals` gained the reachability value `refused`: additions, so this
is a minor version under [`COMPATIBILITY.md`](docs/01-program/COMPATIBILITY.md). It is built
and checked like 1.0.0, by `scripts/release-local.sh`; the gate every change in it passed is
`./scripts/ci-local.sh` on the exact commit.

### Changed — the README rewritten for a first-time reader; its reference material moved to `docs/` (#405)

- **Why.** `README.md` was 1,392 lines in 16 numbered sections: a tutorial on MCP, a 170-line worked example, the reference for all thirty-five tools, portal notes, configuration, troubleshooting and a link collection. It had been patched one sentence at a time and never re-read as a whole.
- **What a reader gains.** The README is 484 lines, in the order a new user acts: what the project is and what to ask it, install, connect, check, a first question; then how to read an answer, which program to install, the portals, the tools used most, configuration, safety, troubleshooting, and where developers go next. Terms are explained where they first appear (MCP, queryable, remote mode). The commands were run: the download check against the 1.0.0 archive, the terminal check that counts the tools, and the remote-mode start line. The sample answer is a real call made on 2026-12-18.
- **Statements corrected on the way.** `TN_LOG_FORMAT` defaults to human-readable only on a terminal. `TN_INS_CACHE_DIR` keeps the cube catalogue, not the indicator dictionary. The servers also honour the standard proxy variables (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`, `NO_PROXY`), which no document said; the README and `docs/04-ops-reference/DEPLOYMENT.md` now do. `read_tabular_resource` reads TSV as well as XLSX, XLS and CSV. The transport portal last answered on 2026-10-05, and `list_portals` gives the failed check's error as the reason, not a date; `docs/04-ops-reference/KNOWN-LIMITATIONS.md` records that it was still unavailable on 2026-12-18. A release build of all eight programs left 0.8 GB in `target/` on 2026-12-18; the old text said "about 3 GB", a figure with no measurement on record.
- **Where the moved material lives.** `docs/04-ops-reference/USER-GUIDE.md` (new): what MCP is, why the servers read files, the worked example, links for learning MCP. `docs/04-ops-reference/TOOL-REFERENCE.md` (new): which question goes to which tool, what no tool does, what every result carries, paging, failures, `search` and `fetch`, and every tool of every server. `docs/06-runbooks/troubleshooting.md`: the full table of symptoms on a user's machine, and where each assistant keeps the log. `docs/04-ops-reference/KNOWN-LIMITATIONS.md`: the sparse search filters. `CONTRIBUTING.md`: what the build enforces, and how to run a live suite. `examples/claude-desktop/README.md` and `examples/cursor/README.md`: where each assistant keeps its configuration file. Sections that only repeated another document (the documentation map, the release-status history, the fixed limits of remote mode, the full limitations table) were dropped in favour of a link to the document that owns the subject.
- **Changes that merged during the rewrite.** The result fields and limits of #149, #151, #165, #167, #184 and #233 had been patched into the old README. They are now in the new one where a reader needs them (the stale caveat, `field_classes`, the covered period in `source.terms`, the 20 seconds a download goes on after a client gives up) and in full in `docs/04-ops-reference/TOOL-REFERENCE.md` and `docs/06-runbooks/troubleshooting.md`.
- **Guards.** `tests/conformance/tests/documented_counts.rs` holds every tool name and each server's tool count to the README and to the tool reference. `tests/conformance/tests/archive_readme.rs` lists the reworded release-status sentence. The copy of the README that ships inside a release archive (`scripts/readme-for-archive.sh`) now says which links lead to the repository and where to get `SHA256SUMS`.

### Fixed — one upstream request has an overall time budget (#149)

- **Why.** The HTTP client bounded the number of attempts and the length of each, never the whole. A portal that accepted a connection and never answered cost five attempts at the full timeout: about five minutes for the CKAN portals and fifteen for the statistics portal, past the 600-second tool deadline.
- **What a caller sees.** One upstream request, retries, backoff and rate-limit waits included, now stops after 270 seconds (twice that, with 60 seconds to spare, fits the tool deadline). The failure is a retryable `portal_unavailable` error that says the time budget, not the attempt limit, ended the request. A `Retry-After` longer than the time left is answered at once instead of waited for. A portal that answers within the budget behaves as before. The value is provisional until the measurement in #241.

### Changed — a cache refresh has a deadline, serves the stale value meanwhile and stops when nobody waits (#151)

- **Why.** After a cached entry expired and a portal degraded, every caller waited behind one shared refresh for its whole retry window although a complete value was in memory, and was told it was stale only afterwards. A refresh whose callers had all gone kept running and kept the key locked.
- **What a caller sees.** A caller holding an expired value that is still inside its grace period now waits at most 20 seconds for the refresh and then gets that value, labelled stale with its age; the single refresh continues and fills the cache for the next caller. A refresh that every caller has cancelled is stopped after 20 seconds. A refreshed value is published to memory before it is written to disk, so a slow disk no longer delays answers. The maximum ages are unchanged.

### Changed — a file that fails in a way that repeats is remembered for a minute (#167)

- **Why.** A spreadsheet or PDF over the size limit, over its parse budget or in an unsupported format failed the same way on every call, and each call downloaded the file again (up to the size cap) and could start another parse that holds one of the two parsing slots, so a client that kept retrying a bad file could starve parsing for every portal in the process.
- **What a caller sees.** The same call within 60 seconds of such a failure now returns the same error at once, with no download and no parse; after the minute the file is tried again. Failures that may come right on their own (a portal that did not answer, no free parsing slot) are never remembered. The window is provisional, and a file the portal has just fixed can stay hidden until it ends.

### Results state the covered period and the declared update frequency (#165)

`source.terms` (and `terms` on each search hit, `metadata.terms` on `fetch`) gains three optional fields: `period_start` and `period_end`, the period a dataset covers, and `update_frequency`, the cadence its record declares. Each is the portal's own text, or `null` when the record states nothing; nothing is inferred and the frequency is not interpreted. The row tools read them from the resource's parent dataset. INS, Interior and Environment state none and carry `null`. There is no overdue caveat and no capture of HTTP `Last-Modified` or `ETag`: frequency is free text and CKAN has no data update date. Tool list sizes grow by about 160 bytes per tool.

### Results declare which fields were calculated or merged here (#184)

The result envelope has a new optional `field_classes` list, absent when empty: each entry gives a path inside `data` (`[]` for each array element) and a class, one of `source`, `transformed`, `calculated` or `merged`. A field that is not listed is the source's own value. `find_cultural_sites`, `find_cultural_events` and `find_transport_stops` list `places[]` as merged and, when a point was given, `places[].distance_km` as calculated; `get_administrative_divisions` lists `governorates[]` as merged. There is no inferred class, and the server emits no AI-generated text. Grouped INS series and the climate decimal-comma value are not yet declared. Tool list sizes grow by about 100 bytes per tool.

### Climate units are never "unknown", and periods and dinar units gain normalised companions (#233)

`get_climate_observations` returns `unit: null` for a reading whose row states no unit, where it wrote the word `unknown`; `list_climate_stations` stops listing that placeholder and says `unit_not_stated: true` instead. Each reading now carries `raw_value`, the text the portal wrote, beside `value`, and `value` is read with the same number grammar as the tabular tools: `47,5` and `4 069 681` read, and an ambiguous `1,234` is no reading and is counted as unparseable instead of becoming 1.234. `get_ins_observations` adds `period_start` and `period_end` (ISO dates) beside each period label for the `yyyy` and `m.yyyy` forms, and `unit_currency: "TND"` beside a `Dt`, `DT` or `millime` unit, with `unit_is_subunit: true` for the millime. Nothing is converted and the text as sent is always kept. Language tags are not added yet. Tool list sizes grow slightly.

### Changed — every living document read against the code after the 1.0.0 release (#406)

- **Why.** The documents were last read as a whole during the audit of 2026-12-11 to 2026-12-13. Since then 1.0.0 was cut and more than a hundred issues merged, and each change fixed only the sentence it touched. Statements elsewhere still described the old behaviour, the pre-release state or work that had already merged.
- **What was read.** The root documents (`CONTRIBUTING.md`, `SECURITY.md`, `Claude.md`), `docs/00-index`, `docs/01-program`, the playbook pages, the ten server specifications in `docs/02-server-specs`, `docs/04-ops-reference`, `docs/05-architecture` (crate boundaries, dependency matrix, cache policy, decision index), the runbooks in `docs/06-runbooks` and the pages in `docs/07-reference`. About 50 documents were changed, with 221 statements corrected. A reviewer then re-checked the changes against the code and fixed four corrections that were themselves wrong.
- **Kinds of correction.** Status and surface: the server specs now describe the tools that exist (MCP-01 has 11, MCP-02 has 16, MCP-03 has six, not four) and no longer call built servers planned. Release facts: `SECURITY.md`, `docs/01-program/COMPATIBILITY.md` and `docs/04-ops-reference/RELEASE.md` say 1.0.0 shipped with checksums and no attestations, and that it was built locally. Numbers and routes: the nonexistent `/livez` route was removed, and the rate defaults, cache lifetimes and tool-list budget were corrected. The runbooks now treat the local gate as the verdict, not a workflow run.
- **Left as they were.** Dated records: the audit set, decision record bodies, `docs/09-archive/`, released changelog sections, and the reverification and recon records in `docs/07-reference`.

### Fixed — a redirect loop or an unfollowed 3xx is an error, not data (#210)

- **Why.** The HTTP client stopped a redirect chain at its hop cap by returning the last 3xx response, and treated a 300, a 304 or a 301/302 without `Location` as a success. A portal that redirects every URL to itself (the parked-portal case on record) could therefore hand its redirect page to the tabular and PDF readers as if it were the resource.
- **What a caller sees.** Such a request now fails with a redirect error (`upstream_rejected`) that says no resource was read and suggests another resource on the same dataset. It is not retried. Redirects that stay on the allowlist are still followed up to the same cap.

### Security — untrusted-content gaps closed (#211)

- **Why.** Four places let portal-authored text or links reach a model without the shared cleaning, or let the tests that guard this pass too easily.
- **What a caller sees.** `fetch` metadata caveats are cleaned of hidden characters like every other caveat. `list_environment_inventories` returns only workbook links a download could reach, with any query string removed, and says in a caveat how many off-host links it left out; the environment `search` tool leaves them out too. The `text` of every `fetch` document now starts with a one-line notice that the text was written by a government portal and is data, not instructions (an additive change to the string; the keys are unchanged).
- **Guards.** The hostile-portal sweep now also supplies every optional argument and checks the `fetch` notice, and the per-module sanitisation ledger no longer accepts a comment or `use` line as proof of cleaning.

### Security — read-only behaviour is enforced at the HTTP client and verified at run time (#212)

- **Why.** The claim that this family cannot write to a portal rested on tool annotations and a scan of source text, which cannot see a method or a path built at run time.
- **What changed.** The shared HTTP client now refuses any POST that is not one of the four INS query operations, before a request is made. The hostile-portal sweeps record the method and path of every request every tool sends and fail on anything but a GET or an INS query POST, or on a path that looks like a write. Nothing a user sees changes.

### Security — `www.cmam.tn` is no longer a download host (#384)

- **Why.** No fixture, recorded URL or document names who owns `www.cmam.tn` or which dataset links to it; one header request on 2026-12-13 answered 200, which shows it is up and nothing more. An allowlisted name is the only control on a portal-supplied resource URL, so it is off the resource allowlist, the transport-security table and the reuse-conditions register.
- **What a caller sees.** A resource on it is answered without a request, as a file this server does not download because no owner is on record (not as a dead host). Other resource hosts are unaffected.
- **Guard.** The allowlist evidence test no longer has an exception.

### `get_resource_schema` returns the portal's own column labels and notes (#235)

When a portal's DataStore describes a column (`info.label`, `info.notes`), each column of `get_resource_schema` now carries them as optional `label` and `notes`, verbatim after sanitising and under the existing `portal_sourced_text` caveat. A column the portal does not describe comes back exactly as before, with neither key; nothing is ever inferred. The tool description also says where the reference lists are found (the `governorates` of `find_taxi_lines`, climate measurements and units from `list_climate_stations`); they are not exposed as MCP resources (ADR-0011). The national server's tool-list budget is raised from 82,500 to 83,400 bytes for the two new output keys and the sentence.

### Hints and argument text are accurate about dead hosts, unsupported features and the default portal (#255)

`query_tabular_dataset` on a file whose host is known to serve nothing now answers with the same "not retrievable" step as `get_dataset_metadata` instead of sending the model to `read_tabular_resource`. An unsupported-feature error now suggests something that fits the feature: reading the file with `read_tabular_resource` when the portal has no DataStore, and asking again without `distinct` (or projecting columns without commas) for the comma-column refusal, whose text no longer carries a run of about thirty spaces; only a missing bulk export still points to `package_search`. The `portal` argument is described as "omit for this server's default portal" instead of claiming a `data-gov-tn` default that single-portal binaries do not have. A test now checks that every tool a resource hint names is served and accepts that resource. The national server's tool-list budget is raised from 83,400 to 83,600 bytes.

### Taxi and place tools no longer drop resources or ignore location arguments (#284)

`find_taxi_lines` with a `governorate` now also reads resources whose title names no governorate (the Djerba and Ben Guerdane lines, both Medenine) and names them in a caveat, and a governorate no title names carries a caveat listing the ones that are named. Coordinate cells with a missing, empty or out-of-range component are refused and counted as dropped rows instead of being read as a wrong place. The place tools return an invalid-arguments failure for a latitude outside -90 to 90, a longitude outside -180 to 180, a negative or non-finite `within_km`, and `within_km` given without a point.

### Numbers and dates in spreadsheets are no longer silently misread (#196)

Text cells now follow one numeric grammar: `4 069 681` (space, no-break space or narrow no-break space grouping) reads as 4069681 and `1 234,5` as 1234.5, while `1,234`, `1,234,567`, `1.234,5` and `1,234.5` can be read two ways and are returned as the text the file has, never as 1.234. The result carries a `partial_coverage` caveat that counts them, and their column is typed `text`. `NaN`, `inf`, `1E3`, `12%` and zero-padded codes such as `01` are text and no longer make a column `integer` or `float`. A whole number in a workbook cell now comes back as an integer, so a year is `2011` as it is from a CSV, and its column is typed `integer` instead of `float`. A date-formatted cell whose number is no date (negative, or past 9999-12-31) is returned as `#INVALID_DATE:<number>` with a caveat instead of `9999-12-31` or `1899-12-31`. A new page, `docs/07-reference/value-conventions.md`, records these rules, the date patterns seen, the Africa/Tunis UTC+1 assumption, and that units and currency are returned as published.

### XLS, XLSX and CSV apply the same column, row and cell caps, and a sheet cut by the column cap is no longer read as empty (#270)

The three readers now share one definition. The column cap counts from column A in all of them: the XLS reader used to count from the sheet's first used column, so a sheet whose data started in column C kept different columns than the same sheet saved as XLSX. A CSV field past the cap sets `dropped_columns` only when it holds something. A sheet whose data lies only past the column cap used to read as an empty sheet in XLSX, after which the next sheet was returned as the first one with rows; it is now returned with no columns and a `partial_coverage` caveat saying columns were dropped. A differential test builds the same content as XLSX, XLS and CSV and compares rows, `truncated`, `dropped_columns` and caveats, and the cap semantics are written in `docs/04-ops-reference/KNOWN-LIMITATIONS.md` and checked against `IngestLimits::default()`. Files with data starting right of column A keep fewer columns in XLS than before.

### Row tools address columns with control characters, and the name resolver stops picking counts and file names (#285)

`query_tabular_dataset` showed a column name with its control characters dropped, so the name a caller saw was not the field and the true name was refused as a filter key (openculture has fields such as `Nombres d'activit\u{82}s 2023`). Such a name is now shown with each control character written `\u{82}`, in `columns` and in the row keys, and that form is accepted in `filters`, `fields` and `sort` and turned back into the portal's spelling before the request; the tool's description of `filters` says so. The column-name resolver no longer returns agridata's misspelled count column `Nonbre_lacs`, or a file-name column such as `Nom_fichier`, as the name column. `read_tabular_resource` and `read_pdf_resource` use the resource's mimetype when its format is an empty string, so a resource with format `""` and mimetype `text/csv` or `application/pdf` is read instead of refused.

### Cut workbook cells are reported, delimited detection is fuzzed, and the tool description names the reading caveats (#382)

A workbook (XLSX or XLS) cell cut at the 32768-byte text cap used to be cut silently, while a CSV cell was counted and named. Workbook cells cut are now counted too and the result carries a `partial_coverage` caveat saying how many. A new fuzz target, `tabular_delimited`, feeds the separator and character-set detection and the delimited reader with arbitrary bytes, read as CSV and as TSV; it starts from semicolon, tab, pipe, Windows-1256 and IBM850 seed files, and is listed in `fuzz/README.md`, the seed script and the fuzz workflow. The description of `read_tabular_resource` now names the caveats a reader can receive: a guessed separator, a guessed character set, cut cells, a comma-and-three-digits number that reads two ways, and a date cell holding no date. The tool schema golden file was updated for that wording; no name or input changed.

### Changed — search hits name their portal and retrieval time, and fetch marks harvested copies (#166)

- **Each `search` hit now carries `portal` and `retrieved_at`.** Both are new fields beside the
  existing `id`, `title`, `text`, `url` and `terms`, on all four servers; `retrieved_at` is the
  time the catalogue the hit came from was fetched, so a hit served from a cache is dated then.
- **`fetch` of a dataset the national catalogue copied from a sector portal says so**, in
  `metadata.caveats`, as `get_dataset_metadata` already did.
- **A sparse-filter coverage caveat follows the portal searched.** Calling the library search
  with a profile and no `portal` argument no longer quotes the national catalogue's figures.

The `read_tabular_resource` description and the `filters` argument text were shortened, with no guidance dropped, so that the tool list stays near its size budget; the budget of `tn-opendata-mcp` is raised from 82,500 to 83,500 bytes for the two new search-hit fields of #166, and the raise is recorded beside the figure in `tests/conformance/tests/protocol.rs`.

### Fixed — `fetch` reads or refuses every resource id a fetched dataset lists, PDFs included (#181)

- **A PDF resource id from a fetched dataset is now read.** `fetch` returns its text page by
  page, ten pages unasked, with the same scan refusal and limits as `read_pdf_resource`.
  Before, it was refused with the message that PDFs cannot be parsed, which was false.
- **Formats no reader handles are no longer offered as fetchable.** A GeoJSON resource, for
  example, is listed with its download link; fetching its id is refused with that link.
- The tabular refusal and the "not queryable" hint no longer say PDFs cannot be read.

### Added — free-text searches that return nothing name the other language to try (#360)

- **An empty free-text search now says so.** The catalogues are written in French and Arabic and
  match words, not meanings. When a search returns no rows, the answer carries a caveat: for a
  query with Arabic letters it suggests the French wording, and for any other query it suggests
  French and Arabic and says an English query must be translated first. `search` on every server
  reports it as a `no_match` entry in `caveats`. No dictionary is built in.

### Paged tools refuse an offset past the end alike, and the Environment `fetch` says when it is partial (#154)

`search_interior_datasets`, `read_environment_inventory`, `read_tabular_resource` and, when DataStore reports a total, `query_tabular_dataset` now refuse an `offset` at or past the end of the answer with `invalid_arguments`, as the other paged tools already did, instead of answering `rows: []` as a success. A client that treated an empty page as the end of the data now gets an error for a stale offset and starts again from 0. The Environment `fetch` returns the default 50-row window of a sheet; when the sheet is longer, the document metadata now carries a `truncated:` caveat giving the rows returned, the rows in the sheet and the `read_environment_inventory` call that reads the rest. The rule is written in `docs/01-program/COMPATIBILITY.md`, and a conformance test fails if a tool skips rows by offset without the shared rule.

### Paging a place listing or a PDF no longer reads the portal again on every page (#157)

The `find_cultural_sites`, `find_cultural_events` and `find_transport_stops` tools now hold the merged, validated listing of a collection for five minutes (a chosen default, not a measured one), so following `next_offset` through a listing reads each pinned resource once instead of once per page; the answer carries the time of that read. A listing is never served stale, and a read in which a resource did not answer or stopped short is not held, so the next call reads again. `read_pdf_resource` holds the downloaded file for the parsed-file window (24 hours), so paging a document downloads it once. INS observation paging stays uncached, because portal downtime must fail clearly and no continuation token is issued in v1; the reason is recorded in `docs/05-architecture/state-and-cache-policy.md`, which also lists the new windows.

### Rows dropped by validation are counted in the result (#158)

`find_cultural_sites`, `find_cultural_events` and `find_transport_stops` now say, in one partial-coverage caveat, how many rows of the pinned resources were left out and why: no usable name, no usable coordinates, or coordinates outside Tunisia (latitude 29 to 38.5, longitude 6 to 12.5), per dataset. `find_taxi_lines` now counts in `resources_read` only the resources that answered and contributed a line, names resources that answered with no column to read in a caveat, and counts rows with no text in a caveat. Before, a count of places or lines was silently short by these rows. The tool descriptions and the README say so.

### Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped (#160)

`list_climate_stations`, the agridata table finders (`find_crop_production_data`, `find_water_resource_data`, `find_cooperatives_data`) and `find_taxi_lines` read one DataStore resource per item. Those reads now go through one shared cache with single-flight (10 minutes fresh, no grace period), so ten identical concurrent calls make one set of requests, and no call has more than 4 reads in flight (provisional until the fan-out budget decision, #144, sets a measured number). A call returns what answered within a 20-second budget and names each read that did not, with its failure kind (`upstream_unavailable`, `deadline` and so on), in the partial-coverage caveat instead of a bare count. The agridata inspection stops reading schemas once `limit` tables are collected. The answer is dated from the oldest cached read. The cache policy and the endpoint reference state the numbers. The public functions `list_climate_stations`, `find_agricultural_tables` and `find_taxi_lines` take the shared cache (`fan_out_cache()`) as an extra argument.

### Climate date windows older than the newest 2,000 rows return rows or state the oldest date read (#188)

`get_climate_observations` with a `from` older than the station's newest 2,000 rows now reads older pages of the newest-first listing by `offset`, one after another, until a row older than `from` has been read, the station has no more rows, or 5 pages (10,000 rows) have been read. Without `from` it still reads one page. The result gains two optional fields: `oldest_observation_read`, the oldest date read, and `window_start_reached`, present when `from` was given. When the ceiling stops the read before `from`, `window_start_reached` is `false` and a `window_not_reached` partial-coverage caveat states the oldest date read; the answer is never presented as complete. The ceiling of 5 pages is provisional: ADR-0006 sets none and it needs a measurement of the portal's cost per page. `datastore_search_sql` is still never called. The tool description, the `from` argument description, the endpoint reference and the README state the reachable range. A page that fails after the first ends the paging and the rows already read are kept, with the failure kind in the caveat. Rows are ordered by `Date` and then `_id`, so rows sharing an hour cannot move across a page boundary.

### Cached file reads no longer call `resource_show`, and the parsed-file key names the portal (#153)

`read_tabular_resource` now asks the parsed-file cache before it asks the portal where the file is. A cached entry holds the resource record's download URL and format and ages with the file (24 hours fresh, 24 hours of grace), so paging through a cached file makes no `resource_show` call, and a file inside its grace is still served, labelled stale, when the metadata call fails. The cache key is now `tabular-<portal>-<resource>` (with the sheet hash when a sheet is named), so two portals that share a resource identifier no longer share an entry; existing entries are re-read once. A file that is re-pointed at the portal can be served for up to the stated maximum age, and the answer says how old it is. `rows::parsed_file_cache` and `read_tabular` now take a `Cache<ParsedFile>`. The cache policy states the rule. `read_pdf_resource` is unchanged.

The source terms of a file (#178) are read once, when the file is fetched, and stored with the cached file, so a cached read costs no `package_show` either.

### Reuse-conditions register for every served source and allowlisted host (#168)

A new register records what each publisher states about reuse of its data: the terms text as published, where it was read, and a review status. It has one entry per served source (the four CKAN portals, INS, Interior and Environment) and one per allowlisted host. Every entry is unreviewed and the register draws no legal conclusion. A conformance test fails when a served source or an allowlisted host has no entry. The README licence section no longer says the data is "most commonly" under an open licence; it points to the register.

### Results carry the producer, the licence as published and the source's update date (#178)

Every result now has a `terms` block (in `source.terms`, on each `search` hit, and in `fetch` metadata): the producer, the licence exactly as the source publishes it (`stated`, `id`, `title`, `url`, or `stated: false` when it publishes none), the id and review status of the entry in the reuse-conditions register, and `source_updated_at`, which is null when the source states no date for the data itself. The CKAN client now reads the licence URL. The fields say what a source states and nothing about what is permitted. The INS attribution sentence says `indicator metadata last edited` followed by an ISO 8601 time instead of the portal's unlabelled `dd/mm/yyyy hh:mm:ss`. Tool list sizes grow by about 750 bytes per tool. INS carries its producer and a `null` licence, not `stated: false`, because its terms page has not been read.

### Joined, reshaped and cached results list their source-terms ids and say when they are derived (#179)

The `terms` block of a result gains `terms_refs`, the register ids of every source that contributed, and `derived`, which is true when this product itself joined, reshaped or calculated the result (the administrative-division join, INS series, place listings, taxi lines and climate stations). A reserved `conditions_text` stays absent until legal counsel approves text for it. A cache entry keeps the register ids of its sources and returns them with the value. The ids are references to register entries: no rule combines them and none of this states what is permitted.

### The release page notes of a local release fit a release page (#394)

`scripts/release-local.sh` wrote the whole changelog section as `release-notes.md`, which for 1.0.0 was 210,266 bytes; a GitHub release page takes at most 125,000 characters and `gh release create` refuses more. The new `scripts/write-release-notes.sh` keeps `release-notes.md` within the limit: when the section is too long it writes a short file (what the release is, the files, how it was checked, where the full changes are) and keeps the whole section in `release-notes-full.md`, to be attached as a file. The release manifest now has a `release page notes:` line, the runbook names the file to pass to `gh release create`, and a conformance test fails if the page file is over the limit.

### The runbook says plainly that the Linux ARM archive is built on an ARM machine (#395)

The local release route has no tested way to build the Linux ARM archive on an x86_64 machine: the distribution's cross compiler targets glibc and the link fails. `docs/06-runbooks/release-local.md` now records that attempt and says the ARM archive is built on an ARM machine, and the README says that v1.0.0 carries no ARM archive.

### A dated register of portal datasets and columns that may hold person-level data (#230)

`docs/07-reference/PERSONAL-DATA-REGISTER-2026-12-18.md` lists, from the recorded fixtures only, the datasets and columns of the agridata, openculture and transport portals, and the catalogue contact fields, that may hold names or contact details of people. Each is classed as organisational contact, possible natural person or unknown, by identifier only and with no value. The register states its method, its coverage, and what it did not examine (the Interior catalogue has no column inventory; the other environment workbooks and the INS cubes were not looked at). It draws no legal conclusion, and the Data Steward's review is recorded as not yet done. No tool output changes.

### The source reconnaissance entry template asks about personal data (#377)

`docs/07-reference/RECON-2026-08.md` section 7 now holds the entry template for a new source, with a personal-data question that uses the classes of the register of 2026-12-18; `CONTRIBUTING.md` points to it. A conformance test checks the question is present.

### The release SBOM is generated from the tag being released (#242)

The `sbom` job of `release.yml` now checks out the ref that the `verify` job resolved, like every other release job. Before, a publishing dispatch run after the default branch had moved on attested an SBOM of the branch head against archives built from the tag. A conformance test now fails if any checkout in `release.yml` outside `verify` lacks the resolved ref, and names the job.

### The tag workflow says plainly that the release workflow is started by hand (#243)

`tag.yml` pushes the tag with the job's token, and GitHub does not start `release.yml` for such a push, although the runbook and the workflow header said it would. Both now say that a maintainer dispatches `release.yml` next (`gh workflow run release.yml -f version=<version> -f publish=true`), and the tag workflow prints that command at the end. A conformance test fails if the runbook claims an automatic hand-off that the workflow does not perform.

### The release container image carries a CA trust store (#244)

The image was built `FROM scratch` with only the binaries, so the platform certificate verifier had no trust anchors and no portal certificate chain could be verified inside it. The image now includes a certificate bundle (Mozilla's roots from a pinned Alpine `ca-certificates` build stage) at `/etc/ssl/certs/ca-certificates.crt`, with `SSL_CERT_FILE` set. The release workflow checks the built image for the bundle before it pushes. Certificate verification is unchanged and stays on.

### CKAN results state the true cause of a failure (#256)

A deep `search` no longer counts a portal job that only waited in this server's own per-host request limit as the portal staying silent: such a source is reported as `failed`, saying it waited for this server's request limit, and a burst of searches can no longer mark a healthy portal unavailable. `get_resource_schema` no longer says a resource "exposes no column schema" when the portal's DataStore call failed; it keeps the answer and adds a caveat naming the failed call. `list_portals` reports a portal refused by `TN_REFUSE_PLAINTEXT=1` with the new `reachability` value `refused` instead of `unavailable`, and the start-up log counts refused portals separately.

## v1.0.0 — 2026-12-18, the first release

The first version with a release. It holds everything since v0.6.0, which was a version
number in this file and never a published release. It is built and checked by
`scripts/release-local.sh` on a maintainer's machine, because GitHub Actions is not counted
on; the gate that every change in it passed is `./scripts/ci-local.sh`, run on the exact
commit. Pre-built archives exist for Linux; macOS and Windows build from source. There are
no build-provenance attestations and no container image in this release.

### Fixed — the generic `search` names portals that failed or timed out, and errors when none answered (#150)

- **An outage is no longer an empty answer.** When every portal failed or ran out of time,
  `search` on `tn-opendata-mcp` returned `{"results": []}` as a success, which a client reads
  as "Tunisia publishes nothing on this". It now returns a retryable `portal_unavailable`
  error that names each portal and why. If every portal refused the same argument, that
  refusal is returned instead. This changes behaviour for a client that relied on the empty
  list.
- **Missed portals are named.** When some portals answered and others did not, the result
  keeps its `results` and adds `source_status` (per portal: `answered`, `no_data`, `failed`,
  `timed_out` or `refused`, with the reason) and a `partial_coverage` entry in `caveats` with
  the reason `source_failed` or `source_timed_out`.
- **A cut window is said.** A portal that holds more matches than the ten it returned is
  flagged by a `truncated` entry (reason `capped`) that gives its total and points to
  `search_tunisian_open_data` with `offset`. Both new keys are absent when the answer is
  complete, so a complete answer looks as before. The window itself is unchanged.

### Fixed — a multi-indicator INS answer names each requested indicator that returned no series (#152)

- **A silent gap is now named.** When `get_ins_observations` is asked for several indicators and
  some come back with no series while others do, the answer used to hold only the series that
  existed and said nothing about the rest. It now adds `source_status`, with one entry per
  requested indicator (`answered`, or `no_data` with the reason `source_absent`), and a
  `partial_coverage` caveat naming the keys.
- **Worded as "no series in this selection".** The key may be a grouping node, or may have no
  data for the chosen region, filters or years; the server does not spend an extra request to
  tell which. Ask for the key alone to find out. A single-indicator call, a call where every
  indicator has a series, and a call where none has are unchanged. The new key is additive.

### Changed — the local run is the gate of record, and it runs the security scan too (#346)

`./scripts/ci-local.sh` now reads `security-scan.yml` as well as `ci.yml` and `docs-check.yml`. It runs cargo-audit on both lockfiles, cargo-deny on both, the software bill of materials, the pinned-intermediate revocation check and the list of updates the minimum Rust version holds back, and prints PASS or FAIL for each step. A scanner that is not installed fails its step and prints the install command; it is never skipped. `CONTRIBUTING.md`, `Claude.md` and the pull-request template now say that a change merges only when this run passes every step on the exact commit, and the template asks for the result first. `docs/06-runbooks/local-gate.md` lists each workflow, what replaces it locally and what no local run covers (the macOS and Windows test runs, the fuzzers, the live portal checks).

### Added — a local release route that builds, checks and packages a release without GitHub Actions (#378)

`scripts/release-local.sh <version>` builds a release on a maintainer's machine and publishes nothing. In order it refuses a dirty tree, checks the version against the workspace and `CHANGELOG.md`, runs `./scripts/ci-local.sh`, builds each target with `--locked`, starts every server binary with no network and requires it to answer `initialize` and `tools/list` and exit, writes `SHA256SUMS`, a merged software bill of materials and the release notes, and records in `release-manifest.txt` what was built and what was not. `docs/06-runbooks/release-local.md` is the runbook, including the publishing step and how to withdraw a release. Pre-built archives are Linux only, and only for targets that were built and smoke-tested; macOS and Windows build from source, and the README says so. Releases from this route carry no build-provenance attestation and no container image. A dry run on the development machine built and tested the glibc rehearsal target but could not build the musl targets for lack of a C compiler, so no musl archive has been produced yet.

### Security — hostile spreadsheet and PDF files stay within their memory and time bounds (#208)

- **A legacy XLS that names one long string from many cells is refused before it is
  opened.** calamine copies a shared string into every cell that names it while it opens
  the file, so a 1.2 MB workbook was a 2.6 GB table and 7.7 GB resident. The workbook
  stream is now read first, the way calamine reads it (each sheet from its offset, once
  for every sheet entry that names it), the characters of every string a cell names are
  summed, and a workbook past the 256 MiB text budget is refused as `budget_exceeded`.
  Text kept from an XLS sheet is also counted against that budget, as it already was for
  XLSX. Shared formulas are still decoded into every cell that uses one and stay listed
  as open.
- **A PDF read extracts only the pages asked for.** The page loop read every page whatever
  window was requested, so ten pages of an 8,000-page file took 28 s. It now reads the
  window and the first eight pages, which tell a scan from a text document, and the page
  count comes from the page tree. `PdfText::pages_parsed` reports how many pages were
  extracted. Whether a document is a scan is now judged from those pages, so a document
  whose first eight pages and requested window are all images is refused as a scan even
  if later pages hold text; asking from a page with text reads it.
- **A page's text stops at its cap as it is written.** A font map that writes a long string
  for one code, drawn many times, held 1.96 GB from a 1,151-byte file before the page was
  cut to 32 KiB. The page now stops at the cap and ends with `[… page truncated]`, and a
  font map whose destination for one code is over 512 bytes is refused before the font is
  read.
- **The PDF guard's own work is linear.** Resolving a stream length walked every candidate
  of its target once per stream, and 20,000 streams naming one object listed 20,000 times
  took 85 s in a debug build. Each target is now resolved once and every candidate is
  charged to the work allowance.
- **`tn-tabular` now depends on `cfb` directly**, the compound-file reader calamine
  already uses at the same version; no new crate enters `Cargo.lock`.

### Fixed — the Interior `search` tool finds Arabic titles, and a failed Arabic read is no longer "both read" (#291)

- **Arabic queries to the generic `search` tool now match.** Its argument documentation has
  always said the query may be French or Arabic, but it matched only the French title,
  category and producer, so an Arabic query returned an empty `results` list. It now reads the
  Arabic listing for an Arabic-script query and matches Arabic titles by slug, the way
  `search_interior_datasets` does; each such hit's `text` begins with `Arabic title: ...`.
  A French query still reads the French listing only.
- **A failed Arabic read is reported as a failure.** For the datasets whose French page is a
  placeholder, `get_interior_dataset` reads the Arabic page; when that read failed, the error
  was dropped and the answer said the Arabic page "carries nothing either. Both were read."
  It now says the Arabic page could not be read, gives the reason, says the Arabic page may
  hold the data and that a repeated call retries. An Arabic page that was read and is empty
  keeps the original wording. The French metadata is still returned.

### Security — two dead openbaladiati hosts are no longer download hosts (#209)

- **Why.** `openbaladiati.tn` now serves an unrelated blog and `app.openbaladiati.tn` does not resolve (measured 2026-08-17, recorded in the code; not re-measured). An allowlisted name is the only control on a portal-supplied resource URL, so both were names a third party could use to feed bytes to the parsers. Both are off the resource allowlist and the transport-security table.
- **What a caller sees.** A resource on either name is answered with the existing dead-host explanation ("not retrievable ... No request was made") as an unsupported-resource error, not as a policy refusal. The `access` hint is unchanged. The other six resource hosts are unaffected.
- **Guard.** A test now fails if any resource host has neither a recorded fixture nor a stated ownership basis. `www.cmam.tn` has no recorded evidence of ownership and is flagged.

### Removed — public mode is gone from the remote edge (#366)

- **Remote mode always asks for a bearer token.** `TN_MCP_AUTH=public` and `TN_MCP_PUBLIC_ACK`, which served every request with no credential, were removed before the first release. A start that still sets either now fails with a message saying the mode was removed and naming `TN_MCP_TOKEN`; any other value of `TN_MCP_AUTH` is still refused. `/readyz` keeps its `auth` field, which now always reads `bearer`. A hosted client that cannot send a bearer token cannot reach these servers. README, the deployment guide, the security model, the compatibility table and the hosted example no longer describe the mode.

### Fixed — CSV reading says when it guessed the separator or the character set, or cut a cell (#195)

- **Semicolon files are read in their columns.** A French-locale export
  (`Gouvernorat;Population;Taux`) was split at its decimal commas into two columns, header
  confidence High, no caveat. A CSV whose commas do not give a steady field count on the
  first lines is now tried with semicolon, tab and pipe, and read with the one that does. A
  `partial_coverage` caveat names the separator. Cell text is never rewritten: `12,5` stays
  `12,5`, so the raw value is recoverable. A TSV keeps its tab.
- **Legacy encodings are named.** A file that is not UTF-8 was decoded as Windows-1252 with
  no word said, so Windows-1256 Arabic came back as Latin mojibake. The reader now scores the
  bytes: Windows-1256 when they decode to mostly Arabic letters, IBM850 (the MS-DOS codepage)
  when they hold the DOS accent bytes, Windows-1252 otherwise. Every such guess is named in a
  `partial_coverage` caveat, and an IBM850 guess also lowers header confidence to Low.
- **Cut cells are reported.** A cell over the 32 KiB cell limit was cut with nothing recording
  it, and a stray opening quote made the rest of a 5,000-row file one cut cell: 50 rows
  returned, `truncated` false. The table now records the cut and a `partial_coverage` caveat
  says how many cells were cut and at what size; when the longest held line breaks it says an
  unbalanced quote is the likely cause and that later rows may be missing. Workbook cells cut
  at the limit are not yet reported.
- **A comment corrected.** The text-folding function's CP850 repair applies to U+0082 and
  U+008A, which Windows-1252 decoding never produces; the comment now says which inputs reach it.

### Fixed — a cached answer reports when its value was fetched, not when it was read (#159)

- **The defect.** A value served from inside its freshness window (24 hours for the INS
  catalogue and parsed files, 12 hours for the crawl indexes) carried no age. The envelope
  stamped it with the time of the call and no caveat, so a day-old cube list, interior
  catalogue, environment inventory or CKAN spreadsheet read was reported as retrieved now,
  and a correction published inside the window could not be told apart from the old value.
  Only a value past the window, served after a failed refresh, was dated correctly.
- **The change.** `Freshness::Fresh` now holds the age, and `source.retrieved_at` on the
  interior, environment, INS and CKAN file read paths is the time the cached value was
  fetched. `fetch` documents on the INS, interior and environment servers inherit it
  (the environment and INS `fetch` read the clock again before). No new field and no new
  caveat: the stale caveat stays for values past the window, and an answer from inside the
  window is simply dated truthfully.
- **Edge cases.** A clock that moved backwards dates the answer at the call. An entry
  reloaded from the persistent INS cache keeps the time it was written. The INS observation
  tools fetch their series on every call, so only a stale catalogue or dimension read moves
  their time back.
- **The guard.** `tests/conformance/tests/cache_freshness.rs` now ages a cache entry with a
  controlled clock on all four read paths and checks the reported time; it fails when a call
  site drops the age. The source-text ledger stays as the cheap half.

### Fixed — the workbook reader no longer hides merged labels, hidden sheets, unopenable sheets or year headers (#194)

- **Merged label cells are flagged.** A label merged over three rows came back on one row
  and empty on the other two, header confidence High, so a filter on the label returned a
  third of the rows with no warning. The reader now counts merged regions of more than one
  cell on the sheet it read (XLSX and XLS), says so in a `partial_coverage` caveat, and
  lowers header confidence from High to Low. Values are not copied across: they stay as the
  file holds them, and the row count is unchanged.
- **A hidden sheet is never the default.** A read with no `sheet` takes the first visible
  sheet with rows. Hidden and very hidden sheets are still listed, a caveat names them, and
  one is read when named or when it holds the only data, with a caveat saying it is hidden.
  The other-sheets caveat now says "the first visible sheet with rows".
- **A sheet that will not open is reported.** A default read that passes over one names it
  in a `partial_coverage` caveat; a named sheet that will not open is a malformed-file
  error instead of "holds no rows". A workbook where no sheet could be read says which.
- **`Gouvernorat,2019,2020` is a header.** A text label followed by four-digit year labels
  keeps its column names and is no longer returned as a data row. Numbers written with
  space, no-break space or narrow no-break space thousands separators (`1 234`) now read as
  numbers. The result also gains `hidden_sheets`, `sheet_hidden`, `unreadable_sheets` and
  `merged_regions` on `TabularTable` (additive).
- **Coverage.** New fixture tests for each case, a TSV test with quoted tabs and Arabic
  text, an XLSM test, and fuzz targets `tabular_tsv` and `tabular_sheet`.

### Changed — the thirteen architecture decisions are taken, and the road to 1.0 is written down (#345)

- **Every decision record is decided.** The owner delegated the decisions on 2026-12-13 and
  can reverse any of them. Each record in `docs/05-architecture/decisions/` keeps the
  audit's proposal and gains a `## Decision` section. Six are `ACCEPTED`; seven are
  `ACCEPTED IN PART`, which means decided except for the points the record lists as open.
- **What was decided, in one line each.** A read-only, provenance-first lookup layer for an
  AI assistant (ADR-0001). Source values stay verbatim; a normalised value only ever sits
  beside the raw one (ADR-0002). Place names resolve through governorate codes; source text
  is never rewritten or translated (ADR-0003). Four quality signals and five date terms;
  reuse terms are relayed as published (ADR-0004). The servers retrieve, they do not
  analyse (ADR-0005). Every result will state its completeness, and a call with no answer
  is an error (ADR-0006). Remote mode serves one operator with static tokens; public mode
  is removed before the first release (ADR-0007). No commercial model, metering or
  multi-tenancy (ADR-0008). Legacy XLS and PDF move to a worker process (ADR-0009). No
  store and no history (ADR-0010). Tools only, with written versioning rules (ADR-0011).
  A 600-second deadline and offline-only stress tests (ADR-0012). Rows are relayed as
  published, with nothing added (ADR-0013).
- **What stays open, and why.** Legal questions about reuse terms and personal data need a
  qualified lawyer (#118, #146). Per-tool size budgets and fan-out caps need measurements
  that do not exist yet (#113, #121). No record draws a legal conclusion.
- **`docs/01-program/ROADMAP-TO-1.0.md` is new.** It holds the rules of work, the order, and
  a checkpoint for every merged change. The README's status banner points to it.
- **Documents only.** The behaviour the decisions call for is built in the issues they
  unblock; each of those changes updates the documents that describe it.

### Security — the dependency scan passes again, covers the fuzz lockfile, and gates a release (#236)

- **The scan was red.** `serde`, `serde_core` and `serde_derive` 1.0.229 were yanked, so
  `cargo audit --deny warnings` and `cargo deny check` both failed. Both lockfiles now hold
  1.0.230. Run locally on 2026-12-13: both commands pass on `Cargo.lock`, and the advisory
  and source checks pass on `fuzz/Cargo.lock`.
- **A release waits for the scan.** `release.yml` gains a `scan` job (the same two commands
  as the weekly scan); `publish` and `image` both need it. Its test, lint and doc-test steps
  now build with `--locked`, like CI.
- **The fuzz workspace is no longer a blind spot.** It has its own lockfile, which nothing
  scanned or updated. `security-scan.yml` now audits it and checks its advisories and
  sources, and Dependabot watches `/fuzz`.
- **Every cargo command in a workflow builds from the lockfile.** Three live-test commands
  in the two portal workflows gained `--locked`. The test that enforces this now reads
  through line continuations and quotes, which is how it found them.

### Fixed — an INS dimension nested too deep is refused instead of ending the process (#258)

- **The defect.** `parse_dimension_elements` accepted any nesting depth. A body nested deeply
  enough parsed fine, and then the recursive walk, or the recursive drop of the tree,
  overflowed the stack. A stack overflow ends the process; no panic containment catches it.
- **A dimension is now refused past 32 levels or 100,000 elements**, with a typed
  `Malformed` error that names the limit. The recorded dimensions are far below both: the
  indicator dictionary nests seven levels and has 7,361 elements, the region dimension five
  levels and 2,374.
- **Walking, looking up and dropping a tree use a stack, not recursion**, so depth can no
  longer exhaust ours even below the cap.
- **The fuzz target does what a tool does.** `ins_xml` now walks and searches the parsed
  dimension as well as parsing it, and also covers `parse_series` and `parse_borders`. Its
  seed corpus gains a dimension nested 2,000 deep.

### Added — an architecture audit of the whole repository, and the backlog built from it (#94)

- **Documents only: no code, test or workflow changed.** The audit is in
  `docs/05-architecture/audit-2026-12/`, its proposed decision records are in
  `docs/05-architecture/decisions/`, and `docs/00-index/DOCS-INDEX.md` lists both.
- **252 architecture questions answered at commit `ce34489`**, in twelve category documents.
  Each answer carries a decision status, an implementation status and an evidence status,
  the evidence itself, an assessment and a target. A CSV register holds one row per question.
- **Current-state and target architecture**, a quality assessment, an architecture risk
  register, a repository-wide code review (177 findings: none critical, 10 high) and a
  technical-debt register (123 items, scored and ranked).
- **Thirteen decision records, every one `PROPOSED`.** None is accepted: each names the role
  that decides and the issue that asks for the decision.
- **The backlog is on GitHub:** 249 new issues (#96 to #344) and three existing ones reused
  (#55, #76, #77), in seven outcome-based milestones, linked parent to child and blocker to
  blocked. `docs/05-architecture/audit-2026-12/github-roadmap.md` mirrors them.
- **What the audit did not do:** test a live portal, measure performance, or give legal
  advice. Licence and data-protection questions are flagged for qualified review. GitHub
  Actions started no job during the audit (#93), so every check it quotes was run locally.

### Fixed — the rest of the second M12 batch's review: series pages, label requests, portals named, and docs that match (#74)

- **A statistics page also stops at 40 series.** The 500-value default was sized for long
  series at about 35 bytes a value, but every series repeats its indicator, attribution,
  unit and coordinate names, about 500 bytes, and a stratified answer is many short ones:
  500 values was some 100 KB. `next_offset` points at the first value left out.
- **Element names are looked up only for dimensions the cube declares.** One request went
  out per attribute name in the portal's GetData response, so the response chose how many
  requests a call made. Tested with an attribute the cube does not have.
- **Every agriculture and places answer names its portal** (`agridata`, `openculture`,
  `transport`), and the agriculture next step says to pass `portal: agridata`: the tools
  that take a dataset or resource id default to the national catalog.
- **The harvest caveat reads as a sentence for every host this server does not read**, and
  the older transport host points to the transport portal rather than calling itself one
  this server does not read. Only `http` and `https` pages are read.
- **The hostile-portal test now reaches coordinate names**, and an offline server test
  pages `get_ins_observations` through its fifteen recorded values and checks each series
  names its region. The live suite checks the same once INS answers.
- **The stamp script refuses a day the month does not have**, such as 2026-02-30, which
  would have stopped the map loading at startup.
- **Docs:** the README says to ask in any language and that the search runs in French or
  Arabic, with the 2026-12-11 counts, as the TOOL-19 entry claimed it did. The flagship
  example and the INS spec say dimension ids in `filters` are checked against the cube,
  not refused. COMPATIBILITY.md says how a breaking change lands before the first release,
  and the TOOL-15 entry maps each old field to its new form. Stale comments corrected.

### Fixed — paging that reads every item once, harvest caveats that are true, and dated maps that cannot lie (review of the second M12 batch, #74)

An adversarial review of TOOL-15, 19, 20, 25, 26 and DOC-10 confirmed 73 findings and refuted 6.
This entry covers the paging, statistics-series, harvest, map-date and PDF ones. Each fix has a
test that fails when the fix is reverted.

- **An `offset` past the end is refused**, naming how many items there are, on every tool that
  pages. It returned an empty success, which `get_ins_observations` had promised never to do;
  `read_pdf_resource` already refused the same mistake. One rule in
  `tn_mcp_common::check_offset`, used by `page` and the INS series pager.
- **A listing sorts the same way on every call.** Places break ties on every field, taxi lines
  are sorted (they were not), and climate readings break ties on unit and value. Two stops
  with the same name kept the portal's order, so a page boundary between them could show one
  twice and the other never. A later page from a call that could not read every resource
  says so: its items may have shifted since the previous page.
- **The three agriculture tools page over resources, not over found tables.** Each call reads
  at most 25 schemas and `limit` reaches 25, so no `offset` could get past the 25th resource.
  Now `offset` is a position in a fixed-order list of resources, and following `next_offset`
  reaches all of them (tested over 32).
- **Statistics series:** values are ordered by (year, month), not as text, so `10.2014` no
  longer sorts before `2.2014`; a series with a label that is not a date keeps the portal's
  order. `NaN` and `inf` are kept as `raw_value` instead of becoming `null` with no text.
  Paging across several series of unequal length is tested.
- **The harvest caveat:** a copy from openculture or agridata whose page gives no id names
  that portal, rather than calling it one this server does not read. The Arabic page is read
  when the French one is not a URL. A trailing slash no longer loses the id. Only a host of
  letters, digits, dots and hyphens is quoted, and the id must be a real UUID. The follow-up
  call is offered only for a portal the server serves, so the national-catalogue-only binary
  points to `tn-opendata-mcp` instead. A sector portal's dataset is never called "the national
  catalog's copy".
- **Map dates:** a `validated` date after today is said to be one rather than read as fresh.
  The 30-day threshold is tested at 30 and 31 days. `stamp-resource-map.sh` refuses a future
  date and stamps only when exactly one test passed with every resource intact; a run in
  which the test name matched nothing used to stamp. A test runs the script against a stand-in
  `cargo`.
- **PDF windows:** pages in the returned window with no text are named, and a window that is
  all scan says so. Whether a file is a scan was decided for the whole document, so reading
  into a scanned annex returned empty pages as a success. The window rules are one function,
  tested without a portal.
- **The interior search's `query` now says to translate an English query**, and the check
  requires that guidance, not just the word "French".
- **Counts corrected:** 16 `query` arguments, not 17; the 4 KB INS figure is for a 31-value
  series built in the recorded shape (the recording holds 15); the README now says 1,440
  copies, 271 of them with a named original.

### Fixed — the cache docs describe the caches that exist (CODE-17, M9 #71); every server names itself and its home (MCP-11, M11 #73)

- **Four cache presets with no caller are gone:** `catalog_metadata`, `datastore_rows`,
  `ins_observations` and `dedup_window`. `state-and-cache-policy.md` gave CKAN metadata
  1 h with 6 h of grace from one of them, and `cache-refresh.md` told an operator to
  refresh a CKAN index that was never built. Both now say CKAN metadata and DataStore
  rows are not cached: every discovery call and row query reaches the portal. The runbook
  also said the interior server was not built; it is, and its crawl index has a row.
- **Every server gives `description` and `websiteUrl`** in `serverInfo`, so a client's
  server picker, a registry and an MCPB manifest say what it serves and link to the
  project. `tn_mcp_common::PROJECT_URL` holds the link.
- **Held by** `every_preset_caches_and_keeps_a_grace_period`, the identity test
  `the_server_says_what_it_is_and_where_it_lives`, and
  `every_server_describes_itself_and_links_to_the_project` over all four surfaces.
- **Not done:** icons (MCP-11), which need an image the project does not have yet.

### Security — the remote edge: tokens from a file, no repetitive tokens, a quieter readiness probe (SEC-24, SEC-25, M10 #72); CODEOWNERS names a real owner (CI-24, M13 #75)

- **`/readyz` answers `{"status": …}` alone to a caller who may not use `/mcp`.** Its
  full report names the exact version, the auth mode and the traffic counters; served
  to anyone who could reach the port, the version said which advisories applied. A
  caller with a valid token gets the report, and so does everyone in public mode, where
  `/mcp` is open anyway and a monitor must be able to see that authentication is off.
  `TN_MCP_READYZ_DETAIL=1` opens it to every caller in bearer mode too (SEC-25).
- **`TN_MCP_TOKEN_FILE`** reads the tokens from a file, one per line or comma-separated,
  once at startup, so they are not in the process environment, where `docker inspect`
  and `/proc/<pid>/environ` show them. Setting it alongside `TN_MCP_TOKEN` is refused,
  and an unreadable file names itself (SEC-24).
- **A token of fewer than 8 different characters is refused**, however long: the length
  rule let 32 `a`s through. A random 32-character hex token uses about 14 (SEC-24).
- **`DEPLOYMENT.md` no longer says rotation needs no downtime.** Tokens are read once,
  so rotating is two restarts; no client is refused during it.
- **`CODEOWNERS` names `@aymenbelarbi`**, where `@maintainers` named a team that cannot
  exist on a personal account, and GitHub reported it as unknown (CI-24).
- **Held by** `an_anonymous_readiness_probe_gets_status_only` (no token, and a wrong
  one), `the_full_readiness_report_can_be_opened_to_anyone`, `a_token_file_is_read`,
  `a_low_variety_token_is_refused`, and `codeowners_names_only_owners_that_exist`, each
  proved by restoring the old behaviour.
- **Not done (SEC-24):** a throttle on failed authentication separate from the request
  quota, sampling of the 401 warning, and holding tokens as SHA-256 digests. Each is
  recorded on the close-out issue.

### Fixed — a single-portal binary lists only the tools its portal serves (TOOL-06, MCP-07, M12 #74)

`tn-agridata-mcp`, `tn-datagovtn-mcp`, `tn-transport-mcp` and `tn-openculture-mcp` are the
bundle's server over one portal. They advertised all twenty tools. On `tn-datagovtn-mcp`
nine could only fail ("portal `transport` is not served here"); on the three without the
national catalog, every tool called without `portal` failed the same way, because the
default was the national catalog whatever the binary served. `list_portals` named
`tn-opendata-mcp` as its source on all of them, and their instructions spoke of four
portals and of a national-catalog fallback some of them do not have.

- **Each binary lists only what its portal serves:** 16 tools on `tn-agridata-mcp`, 13 on
  `tn-transport-mcp` and `tn-openculture-mcp`, 11 on `tn-datagovtn-mcp`. The nine tools
  tied to one portal are `PORTAL_TOOLS` in `server.rs`, and a server built without that
  portal removes them from its router.
- **`portal` defaults to a portal the server has:** the national catalog where it is
  served, otherwise the binary's own. The bundle is unchanged.
- **`list_portals` names the binary that answered**, and the instructions name the
  portals served and drop the fallback where there is none.
- **Pinned in `golden/single-portal-surface.txt`**, kept apart from `tool-surface.txt`,
  whose lines the README's tool counts are checked against. `regenerate-inventories.sh`
  reads both, so `repo-architecture.md` § 4.2 now gives each binary its own count.
- **Held by `single_portal.rs`:** each binary over an in-memory pipe and a portal that is
  never reached; every listed tool, called with no arguments, never answers "not served
  here"; `list_portals` names the binary and one portal; the instructions name its portal.
  Proved by listing every tool again, by restoring the national-catalog default, and by
  restoring the hard-coded name: each fails.
- **Not done:** the `portal` argument's schema still lists all four portals on every
  binary; one the binary does not serve is refused with the portals it does.

### Changed — INS figures come back as series, each attributed once, and can be paged (TOOL-15, M12 #74)

`get_ins_observations` returned one object per value, each repeating the indicator's
name, its attribution line, its unit and a raw value with ten decimal places, beside
element keys with no names (`RDS_DICT_REGIONS_NSO: "0"`). Up to 1,000 of them, the
sanitiser's row cap, and nothing past that could be reached: the one measured cube
returned 9,774 values for one indicator.

- **Migration, old to new** (the shape changed in one step because no release has been
  published; see COMPATIBILITY.md, "Before the first release"):
  `data.observations[]` → `data.series[].points[]`; each value's `period` object
  (`frequency`, `label`, `raw`) → the series' `frequency` and the point's `period`
  (the label); `indicator_key`, `indicator`, `attribution`, `unit` and `coordinates` →
  once per series; `raw_value` → present only when the value is not a number; the
  default cap of 1,000 → a `limit` of 500 by default, up to 1,000, with `offset`.
- **`series` replaces `observations`.** One entry per indicator and combination of the
  other coordinates, with `indicator_key`, `indicator`, `attribution` and `unit` once,
  `coordinates`, `coordinate_labels` naming each element where the cube names it
  (`Tunisie`), the `frequency`, and `points` of `period` and `value`, oldest first. A
  value that does not parse keeps the portal's text as `raw_value`; one that parses no
  longer repeats it.
- **Attribution is still required.** The guard that no type carrying a value can lack
  attribution now checks that every type holding the values requires `attribution` and
  `indicator`, and that the result reaches them only through it. Proved by making the
  field optional.
- **`limit` and `offset` over values**, counted across the series, 500 by default and
  1,000 at most, with `next_offset` while values remain. A series cut by a page keeps its
  provenance.
- **Element names** come from the cube's dimensions, read and cached as
  `search_ins_indicators` reads them. A dimension that cannot be read leaves its keys
  unnamed rather than failing the answer, and its age counts toward the answer's.
- **Measured on a 31-value series built in the recorded `C_NSO` shape** (the recorded
  file holds 15 values, 2000–2014): it serialises to under 4 KB, the attribution
  appearing once. A test holds it, and fails if the raw value comes back. It carries no
  `coordinate_labels`, which a live answer adds: one short name per coordinate.
- **Not checked live:** INS refused this network on 2026-12-11 (`REVERIFY-2026-12-11.md`),
  so the labels and the paging were tested against recorded responses only. The live
  suite, `observations_live`, will exercise them once INS answers again.

### Fixed — the flagship example matches what ships (DOC-10, M12 #74)

`examples/prompts/flagship-path.md`, linked from the README as the place to start, said
PDFs are "refused rather than guessed at", though `read_pdf_resource` has read them since
2026-08-20. It said a DataStore-only server would miss "the other 92%", the complement of
a 7.5% sample superseded in August; against the 3.7% counted on every resource, it is
96%. And it named two non-CKAN servers, when three ship.

- **The example now** reads a PDF page by page with `next_page`, says a scan is refused
  with the reason, gives 96%, tells the reader to search in French or Arabic, and adds
  the interior server: `get_administrative_divisions` and `search_interior_datasets`.
- **The same `~92%`** was in `tn-tabular`'s crate description, and from there in
  `repo-architecture.md`, and in `RUST-SHARED-CRATES.md` and the MCP-01 spec. All say
  96% now.
- **`documented_counts.rs` refuses `92%`** anywhere but the records of the correction,
  the audit among them. Proved by putting it back in the example.

### Added — an answer from a pinned resource map says when the map was last checked (TOOL-26, M12 #74)

`find_cultural_sites`, `find_cultural_events` and `find_transport_stops` read resources
pinned in `resources/openculture.toml` and `resources/transport.toml`. The weekly drift
run checks those maps against the portals, but the result reached no answer: transport's
map was last confirmed on 2026-10-05, and its answers looked as fresh as culture's,
confirmed every week since.

- **Each map carries `validated`**, the date every pinned resource last answered with
  its mapped columns: 2026-12-11 for culture, 2026-10-05 for transport. A map with no
  such date, or one that is not a real `YYYY-MM-DD`, does not load.
- **Every answer returns it as `map_validated_at`**, and past 30 days adds a caveat
  saying how many days old the check is and that a resource added since is not read.
- **`scripts/stamp-resource-map.sh <portal>`** runs that portal's `resource_map_live`
  test and sets the date only if it passes. A portal that does not answer is not a
  pass: the test skips it, and the script refuses to stamp. Run on 2026-12-11, it
  stamped culture and left transport at 2026-10-05.
- **`tn_http::iso_date_to_days`** parses the date, with the day count the HTTP-date
  parser already used, refusing anything that is not exactly a real date.
- **Not done:** the taxi tool reads its dataset live on every call and pins nothing, so
  it has no map to date. The weekly drift run does not stamp the maps itself; the date
  is committed by whoever runs the script.
- **Held by** a test that every committed map is dated and a misdated one is refused, a
  test of the age in days, a fake-portal test of the field and the caveat, and tests of
  the date parser. Each proved by restoring the old code.

### Fixed — every dataset says which portal holds it, and a copy names its original (TOOL-25, M12 #74)

A search hit carried no portal of its own, only the page's, and `get_dataset_metadata`
defaults to the national catalog. A model that dropped `portal` between calls got the
national catalog's copy of a dataset, presented as the dataset itself. On 2026-12-11
1,440 of the national catalog's datasets were copies harvested from other portals:
openbaladiati.tn (772), catalog.industrie.gov.tn (261), openculture (232),
data.transport.tn (136) and agridata.tn (39). A copy can have other resources, another
DataStore status, or downloads on a host that no longer answers.

- **`portal` on every dataset and resource** in `search_tunisian_open_data`,
  `get_dataset_metadata` and the tools that list resources, and the `dataset` argument
  says to prefer the UUID with the portal the result named.
- **A harvested dataset says it is a copy.** The harvester records the original's page
  in the `harvesting_dataset_url_fr` extra; its last segment is the original's UUID,
  which resolved with `package_show` on openculture and agridata that day. The caveat
  names that portal and id and the call that reads the original. Copies from a portal
  this server does not read name the host and what it answers today. Transport's copies
  name `data.transport.tn`, an older host whose ids could not be checked against the
  transport catalogue, which did not answer, so they are not mapped to it.
- **Only a host and a UUID are taken from that page**, so nothing else the portal wrote
  there reaches the caveat.
- **Held by** a recorded harvested dataset (`package_show_harvested_2026-12-11.json`,
  personal fields redacted) read by unit tests and by `get_dataset_metadata` against a
  fake portal, plus tests for a copy from an unread portal and for pages that do not end
  in a UUID. Each proved by removing the caveat or loosening the id check.
- **The tool-list budget for `tn-opendata-mcp` rises to 61,000 bytes**, for these
  fields (60,313).

### Fixed — a long report and a long listing can be read to the end (TOOL-20, M12 #74)

`read_pdf_resource` returned at most 50 pages and always started at page 1. The six
national-catalogue PDFs a live run read on 2026-12-11 hold 46, 67, 91, 93, 106 and 198
pages, so five of them could not be read to the end. The `find_*` tools returned at most
200 rows with no way to ask for the next 200, against 10,902 transport stops.

- **`read_pdf_resource` takes `from_page`** and answers with `from_page` and
  `next_page`, absent once the last page is in the answer. A `from_page` past the end is
  refused with the document's page count, not answered with an empty list. A page left
  unread for its size is reported only when it falls in the pages returned.
- **`offset` and `next_offset` on every `find_*` tool** — cultural sites and events,
  transport stops, taxi lines, the crop, water and cooperative tables — and on
  `get_climate_observations`. The answer is built whole and returned a page at a time,
  through one shared `tn_mcp_common::page`, in an order that does not change between
  calls, so following `next_offset` sees each item once.
- **`search_ins_indicators` keeps no offset, on purpose:** names repeat across its
  seven-level tree, and past ten hits the answer is a narrower query.
- **Held by** a 60-page PDF read from page 51, a 250-stop listing paged 100 at a time
  with nothing missed or repeated, the live PDF test reading on from `next_page`, and
  `paging.rs`, which fails if any tool that takes `limit` or `pages` has no `offset` or
  `from_page`, or never answers with the next position. Each proved by restoring the old
  code or renaming the field.
- **The tool list stayed under its 60 KB budget** (59,919 bytes for `tn-opendata-mcp`):
  the new descriptions were cut to fit rather than the budget raised. TOOL-25 then
  raised it, above.

### Fixed — an English question is searched in French or Arabic (TOOL-19, M12 #74)

The catalogues match words, not meanings. On 2026-12-11 `water` found no dataset on the
national catalog, where `eau` found 128 and `مياه` 43; `rainfall` found none on
agridata, where `pluviométrie` found 92; `health` found 1, `santé` 22. Nothing the
servers said told a model so: "translate" appeared nowhere in their text, and the CKAN
instructions said only that content is French and Arabic. An English-speaking user's
assistant would search `water`, find nothing, and say the data does not exist.

- **Every server's instructions say to translate an English query first**, with
  examples that exist in its own catalogue: `eau` and `مياه` on the CKAN portals,
  `chômage` on INS, whose indicator names are French, `sécurité routière` and
  `السلامة المرورية` on the interior catalogue. The environment server's search matches
  agency acronyms, not topics, so it maps a topic to its agency instead (waste is ANGED).
- **Every free-text `query` argument says what language it takes**, 16 of them, with
  an example where one helps (`barrage`, not `dam`; `musée`, not `museum`).
- **The README** says so where a user looks: under what you can ask, and in the
  troubleshooting row for an empty search.
- **Held by** `english_queries.rs`: each server's instructions must say to translate an
  English query, and each `query` argument must name French or Arabic. Proved by
  removing the guidance from one argument and from one server: each fails. The figures
  quoted are dated and pinned by `dated_figures.rs`.

Not done: the evaluation with English prompts the audit asks for belongs to TOOL-27
(M21 #83), which does not exist yet.

### Fixed — from the adversarial review of TOOL-07, TOOL-10 and TOOL-17: citations (M12 #74)

Five reviewers, each finding challenged by a skeptic, examined the changes from
TOOL-10 to TOOL-17. They raised 33 findings: 24 confirmed and 9 refuted. This entry
covers the eight about citations; the rest follow in their own entries.

- **A resource that cannot be queried no longer cites the query it never ran.**
  `query_resource_rows` on a resource with no DataStore cited
  `datastore_search?resource_id=…`, a call that fails. It now cites the record it read,
  `resource_show?id=…` (CORR-01, SEC-01).
- **The test now reaches the row path.** The citation test's fake portal answered every
  call alike, so the DataStore branch was never taken. It now routes by action: one case
  returns rows and checks the `datastore_search` citation, the other checks the
  `resource_show` one (CORR-02).
- **A station's readings cite that station.** `get_climate_observations` cited the
  agriculture portal's front page for every station. It now cites
  `datastore_search?resource_id=` on the station's own resource, checked live (CORR-03).
- **The docs say which tools still cite the portal.** The README and the TOOL-07 entry
  said only INS did. The tools that merge several resources or a whole subject do too,
  and are now named (DOCS-01). The entry said `fetch` cites a resource's page; it cites
  the file read, as the README says (CORR-09).
- **The interior citations are described as they are.** A search hit cites the French
  page; `fetch` cites the Arabic one for the datasets whose French page is a
  placeholder. The comment, the test and the entry had said the two always agree
  (CORR-08, DOCS-02).
- **Held by** the routed citation test and the live climate assertion, each proved by
  restoring the old citation.

### Fixed — from the same review: Arabic names without their article, and a live test that could fail (M12 #74)

- **`منستير`, `كاف`, `قيروان` and `مهدية` name their governorates**, and so does
  `ولاية صفاقس`. The table's key kept the Arabic article and the word for "governorate",
  so a name written without the article matched nothing, while the divisions tool's
  description and its error said the article was ignored (CORR-05).
- **The live governorate test can fail.** It compared asking by the French name with
  asking by the Arabic one, but both send the same filter, so it compared a request with
  itself. It now asks the portal for each name the catalogue files a governorate under,
  alone, and requires the group to find at least as much, and 23 of the 24 governorates
  to find a dataset, as they did on 2026-12-11. Dropping `Bizert` from the table fails it
  (TEST-02).
- **Five fold arms are tested:** `آ`, `ٱ`, the superscript alef, and the Persian `ی`
  and `ک`. Removing any of them passed every test before (TEST-05, DOCS-10).
- **Docs corrected:** the table's module doc said the catalogue's place names are
  Arabic (DOCS-07); two divisions comments said `fold` leaves Arabic alone (DOCS-09); a
  test had taken over another test's doc comment (TEST-08, DOCS-08); and the
  `spatial_name` description said a governorate is matched "under every name it goes
  by", when the transliterations are never sent (DOCS-11).

### Fixed — from the same review: figures the date check could not see (M12 #74)

`dated_figures.rs` counted a number as a measurement only when a known noun followed
it, so "78 when counted", "210 when counted", "264 against 274" and "220 on the national
catalog" were never checked: removing their dates left it green. It read `2013-2015` as
a month. Words were invisible, so "the subject has sixteen" went out undated. And
`list_portals`' notes, the sparse-filter caveat and the divisions tool's `deeper_levels`
stated figures nothing scanned (TEST-01, TEST-03, TEST-04, CORR-10, DOCS-04 to DOCS-06).

- **Any number is a measurement unless shown otherwise:** a limit or default, a year, an
  HTTP status, a list marker, the 24 governorates, or a count of the resources a tool
  pins. Percentages, `N of M`, `N out of M` and `N/M` are found, and so are number words
  that count what a portal publishes or what it "has" or "found".
- **Every figure found is pinned**, 30 of them, so one the scanner stops seeing fails the
  test, where a floor of 10 let three of 13 vanish.
- **A date is a month from 01 to 12**, not followed by another digit, so `2013-2015` and
  `2015-16` are not dates.
- **Dated:** the cooperative subject's sixteen datasets (2026-08-17), INS's 31 regions
  (2026-08-20), the national catalog's format counts in `list_portals` (2026-08-01), the
  sparse-filter caveat's coverage (2026-08-01), and the row counts in `deeper_levels`
  (2026-08-17). The scanner now also reads the `list_portals` notes and `deeper_levels`.
- **Held by** a self-test case for every phrasing the review named, and proved by
  removing a date from each kind of text and by restoring the old rule and the old
  month check: each fails.

### Fixed — interior datasets can be searched in Arabic (TOOL-18, M12 #74)

`search_interior_datasets` refused any Arabic query, because its index held only the
portal's French listing. The portal publishes the same catalogue in Arabic, under the
same slugs.

- **An Arabic query is matched against the Arabic listing's titles**
  (`/ar/datas/index`, 21 pages, recorded in RECON § 6.3). It is crawled and cached on its
  own, and only when an Arabic query arrives. Results keep the French metadata and add
  `title_ar`, the title that matched; Arabic spelling variance folds away.
- **Live**: `النفاذ` finds 16 of the 210 datasets.
- **Held by**:
  - a test that the recorded Arabic listing parses, with its Arabic total;
  - a URL test for the Arabic listing;
  - an end-to-end test over a fake portal serving both listings, which checks that a
    French query never reads the Arabic one;
  - `an_arabic_word_finds_datasets_by_their_arabic_titles`, live;
  - break-its for the matching, the total and the cache key.

### Fixed — an unaccented word finds what the accented one finds (TOOL-16, M12 #74)

CKAN's full-text search treats accents inconsistently. On 2026-12-11 the national
catalogue found 8 datasets for `petrole` and 14 for `pétrole`, and agridata 66 for `peche`
and 78 for `pêche`, while `évolution` and `evolution` found the same. A model usually
types without accents, and the query went through as typed.

- **A lexicon of the catalogues' own accented words**, `tn_mcp_common::CATALOGUE_SPELLINGS`:
  every accented word in at least 10 of the 4,438 datasets on the three answering CKAN
  portals, less words nobody searches for, plus a few common query terms. Where the
  catalogues use two accented spellings (`maraîchères` 31, `maraichères` 44), both are
  listed.
- **A listed word, under any spelling, is searched under all of them** and its
  unaccented form, as a `text:( … OR … )` filter, because `q` is not a union on this
  portal: `q=(petrole OR pétrole)` found 8, `fq=text:(petrole OR pétrole)` 14. The other
  words stay the ranked query; every word is still required. A query carrying search
  syntax is sent as written. The result lists what was searched in `spellings_searched`.
- **Live**: `petrole` now finds 14 on the national catalogue, where it found 8; `peche`
  finds 86 on agridata, more than `pêche` alone (78).
- **Held by** a test of the split, a recording fake portal that checks the exact `q` and
  `fq` sent, lexicon tests (accented, lowercase, letters only, once), and
  `an_unaccented_word_finds_what_the_accented_one_finds`; each code path proved by
  restoring the old behaviour.

### Fixed — a portal's web firewall is reported as such, not as an outage (M12 #74)

`catalog.data.gov.tn` sits behind a web firewall that judges a request's text. On
2026-12-11 it answered `fq=spatial_geoName:("Sfax" OR "Safaqis")` with HTTP 500 and a
"Web Page Blocked … Attack ID: 20000008" page, while the same two names in the other
order passed. The client read the 500 as the portal failing. It retried five times with
backoff, and the tool told the model the portal was intermittently unavailable and to
retry, though the same request is blocked every time.

- **`HttpError::FirewallBlocked`** is recognised by the block page's own text. Both its
  "has been blocked" and its "Attack ID" line are required, and the page is read only
  when served as HTML. It is never retried and not counted as a portal failure.
- **The model reads `upstream_rejected`**, naming the attack id, saying the request's
  content is the cause and the portal is not down, and suggesting fewer or simpler
  values, one at a time.
- **Held by** a loopback test serving the recorded page
  (`fixtures/http/firewall-block-2026-12-11.html`, client address replaced). It checks
  that one request is made, against an ordinary 500 that is still retried four times. A
  unit test checks the page is recognised and nothing else is, and a mapping test that
  the error is not a retryable outage. Each was proved by restoring the old behaviour.
- **Recorded** in `REVERIFY-2026-12-11.md` § 5, with the requests that were and were not
  blocked, and in `KNOWN-LIMITATIONS.md`. No test triggers the firewall on purpose.

### Fixed — Arabic and French names of a place reach the same data (TOOL-17, M12 #74)

Arabic was compared byte for byte: `أريانة` did not match `اريانة`, and a word with its
vowel marks did not match the same word without them. Nothing bridged scripts, so
`find_taxi_lines(governorate="صفاقس")` found nothing, though the Sfax lines are there
under `Sfax`, and `get_administrative_divisions` reduced any Arabic name to nothing and
matched no governorate.

- **`fold` unifies Arabic spelling variance**: vowel marks, the superscript alef and
  tatweel are dropped; `أ إ آ ٱ` become `ا`, `ة` becomes `ه`, `ى ئ` become `ي`, `ؤ`
  becomes `و`; Persian `ی ک` and both sets of Arabic-Indic digits are mapped. And the
  ligatures `œ` and `æ` become `oe` and `ae`. Every in-memory matcher folds both sides,
  so each gains it, except the interior divisions join, whose key keeps ASCII letters
  only; it reaches Arabic through the table below.
- **A table of the 24 governorates** in `tn-mcp-common`, with French and Arabic names,
  common Latin spellings, and the national catalogue's own spellings. `find_taxi_lines`
  and `get_administrative_divisions` take a governorate in either script.
- **The place filter finds what it was missing.** `spatial_name` is matched exactly by the
  portal, and on 2026-12-11 seven governorates were filed under spellings their French
  names did not match: `Bizert`, `Beja`, `Kef`, `Sidi bouzid`, `Gabes`, `Mednine`,
  `Kbelli`. A governorate is now sent as one OR group of its French and Arabic names and
  those spellings, and a live run finds 23 of 24 under either script (Kasserine has no
  dataset). The field's description, which said its values were Arabic, now says what
  they are.
- **The national catalogue sits behind a web firewall.** It answered
  `spatial_geoName:("Sfax" OR "Safaqis")` with HTTP 500 and a "Web Page Blocked" page,
  where each name alone, and the same two names in the other order, passed. So the group
  carries only the names a dataset can be filed under, never a transliteration, and
  `a_governorate_is_found_under_every_name_it_goes_by` runs all 24 groups against the
  portal. The client still reports such a block as the portal being unavailable; that is
  the next fix.
- **Held by** fold tests (five arms were left untested; see the review entry above),
  the taxi filter in both scripts, every recorded taxi title resolving to a known
  governorate, each governorate found by its Arabic name in the recorded divisions, and
  the exact filter sent for Kébili; each proved by restoring the old code.

### Fixed — a citation names the record, not the portal (TOOL-07, M12 #74)

Every CKAN dataset, resource and row query cited the bare Action endpoint —
`…/api/3/action/package_show`, its query string removed with any credential — which CKAN
answers with an error. Every `search` hit cited that same URL, and interior and INS hits
cited nothing. A citation identical for every record names the portal, not the source.

- **The API call that returned a record keeps the parameter naming it:**
  `package_show?id=…`, `resource_show?id=…`, `datastore_search?resource_id=…`. It is
  built from the portal's base and an id this server holds, not filtered out of a URL, so
  nothing but that id reaches the query string.
- **Datasets and resources carry `page_url`**, their page on the portal:
  `/dataset/<name>` and `/dataset/<dataset>/resource/<id>`. Checked on 2026-12-11 on the
  three CKAN portals that answered: both pages answer 200, and a dataset's page by UUID
  redirects to its page by name. Identifiers are percent-encoded as path segments, so one
  cannot add a path, a query or a fragment.
- **`search` hits cite the record's page.** On the CKAN servers, the dataset's page; on
  the interior server, `/fr/catalog/<slug>`. A live run on 2026-12-11 gave 10, 10, 16 and
  7 hits, each with its own URL. `fetch` cites a dataset's page, or the file a resource
  was read from; on the interior server, the page it read, which is the Arabic one for
  the datasets whose French page is a placeholder.
- **Still citing the portal:** tools that merge several resources or search a whole
  subject (the climate station list, taxi lines, the crop, water and cooperative
  subjects, cultural sites and events, transport stops). No one record answered them.
- **INS says how to cite a cube.** It publishes no page per cube that could be verified,
  and it refused this network on 2026-12-11, so none is guessed: `fetch`'s description
  says so, and a fetched cube's text ends with `Cite as: … cube <id>`.
- **Held by** `every_record_is_cited_by_a_url_that_names_it`, which calls all six citing
  paths against a recorded dataset, `a_citation_cannot_be_steered_by_its_identifier`, an
  interior search test, an assertion on the INS fetch, and `deep_research_live`, which now
  fails when two hits share a URL.

### Fixed — every figure a server's own text states says when it was measured (TOOL-10, M12 #74)

The servers' text quoted measurements with no date: "only 3.7% of the national catalog",
"10,902 stops", "78 statistical cubes", "210 datasets", "28 of 29 sampled". Four months
on, a model could not tell any of them from a live figure. `list_portals` did the same
with its dataset counts, although the profile behind it held each count's date.

- **`list_portals` reports `dataset_count_measured`** beside every `dataset_count`, and
  its description says the count is not live and how to get today's: a
  `search_tunisian_open_data` on that portal with no query or filter returns it as
  `total_matched`.
- **Every measured figure in instructions, tool descriptions and schema descriptions
  carries its date**, across the CKAN, INS and interior servers: DataStore coverage
  (2026-08-17, and a 2026-08 sample for agridata), the culture and transport row counts
  (2026-08-03), the cooperative coverage (2026-08-17), the crop and water schema surveys
  (2026-08-03), the field coverage of the spatial and temporal filters (2026-08), the
  INS cube count (2026-08-01) and its 9,774-observation example (2026-08-20), and the
  interior catalogue's size and its two delegation totals (2026-08-17).
- **The PDF figure is the newer sample:** 23 of 35 national-catalog PDFs had a text layer
  on 2026-12-07, where the description still gave August's 28 of 29.
- **`dated_figures.rs` keeps it so.** Every sentence any server shows the model that
  states a figure must carry a `YYYY-MM` date. As first written it missed most of the
  figures above; the review entry above says how it now finds them.

Not done: a live count beside the recorded one, which would cost one more request per
portal at every check, when one search already gives it.

Also fixed: TOOL-03's `routing.rs` used the refused SQL endpoint's name as an example of
a name that is not a tool. The safety guard that greps the tree for that name would have
failed CI on it since `3d44048`. The example is now `datastore_search`.

### Fixed — from the adversarial review of M16: the tools and the checks behind the docs (#78)

The rest of the review's 32 confirmed findings: the tools, the pin check and the
documents. Each code fix has a test that fails without it.

- **`fetch` on a portal that is down gave advice it could not follow.** It suggested
  trying portal `data-gov-tn`, but an id names its portal and `fetch` refuses it anywhere
  else. It now says the document is read only there, to try again later, or to `search`
  again for the national catalogue's own copy of a harvested dataset. The guard that holds
  every shortcut to `pinned` also holds `fetch` to `for_document`.
- **The interior ministry's totals were missing from `fetch`.** `get_interior_dataset`
  returned them as `published_totals`, but the `fetch` text stopped at the rows. They
  follow under *Published totals:*.
- **A revisit trigger could be "checked" by a helper.** Any `fn` in a live suite counted
  as the check a trigger names; only a `#[test]` or `#[tokio::test]` now does. In a table
  of decisions, each row needs its own check: one row's evidence no longer covers the
  row above it.
- **The `ttf-parser` advisory's reopening condition had no check.** Its decision is to
  accept the advisory while it says only "unmaintained" and offers no patch.
  `the_ttf_parser_advisory_is_still_only_unmaintained` now reads the advisory database
  weekly and fails if either changes. `SECURITY-MODEL.md` names that test and says both
  scanners ignore the id.
- **`41.231.38.254` was dropped too early.** It has left the national catalogue, but in
  August about half its resources were on another catalogue, most likely transport's,
  which could not be checked. It is recorded as dead again, so `access_hint` still warns
  about it; `resource_liveness_live` no longer expects to find it in the national
  catalogue.
- **Documents still called transport live, and dated figures as current.** The reference
  matrix, the family manifest and the MCP-04 spec now say transport has been unreachable
  since 2026-10-12, and the limitation log has rows for that outage and for INS refusing
  the development network. `PORTAL-MATRIX.md` no longer says every figure was re-measured
  on 2026-12-11: each one that was not carries its own date. The smoke tests expect the
  December counts, expect MCP-04 to fail, and expect industrie's 503 where they said 500.
  The README headline is roughly 4,800 datasets, not 4,700, and
  `the_headline_dataset_total_is_the_portal_tables_sum` holds it to §8's own sum. A
  troubleshooting row covers INS refusing a network.
- **Docs claimed more for the parked checks than they do.** Registre answers about one
  week in five, so its reopening condition is attempted weekly, not checked weekly. The
  openbaladiati check fails on CKAN's or DKAN's API answering JSON at `data.` or
  `catalog.`; the spec now says exactly that, and what it would miss. The data-model
  reference no longer gives industrie's 2026-08 diagnosis, refuted since, as current.
- **The second pinned anchor was never checked.** tn-http trusts TunTrust Services CA as
  the only anchor for agridata and transport, and an anchor is no more checked for
  revocation than the Sectigo one. `check-pinned-intermediate.sh` now checks both, each
  against its own root's fingerprint and CRL. TunTrust publishes its root as a bare DER
  certificate, which the script now reads. On 2026-12-11 neither was revoked.
  `every_vendored_anchor_is_checked` fails if a third is vendored without a check.
- **Two of the check's three failures were never tested.** A pin about to expire and a
  fetched CRL past its next update had no failing case. A one-day certificate in
  `fixtures/tls/test-ca/` and a clock the test can set (`NOW_EPOCH`) now cover both, the
  second in both directions, so a date the shell misreads cannot pass for a current CRL.
  A next-update date the shell cannot read is reported as such, not as an expired CRL.
- **On Windows the check could never match a fingerprint.** A Windows openssl writes CRLF
  to a pipe, and every value the script read kept its `\r`. They are stripped now;
  `an_openssl_that_writes_crlf_still_passes` puts a shim that adds them ahead of openssl.
- **`KNOWN-LIMITATIONS.md` said nothing waits for someone to look.** The chain check
  files nothing: a `yes` is a line in the kept log and a notice on the run. It now says
  so.

### Fixed — from the adversarial review of M16: what the weekly runs report, and when (#78)

Three reviewers — code, documents and the drift workflow — each followed by a skeptic,
read the M16 changes. Of 41 findings, 32 were confirmed and 9 refuted; this entry covers
the workflow half. Each fix has a test that
fails without it.

- **Escalating an outage silenced the drift alert.** The report step failed the job
  mid-way, and the next step, the pinned-resource drift alert, had no `always()`. While
  transport stayed escalated, a drifted map would never have been reported. Every
  reporting step now runs whatever failed before it, and the job fails only in its last
  two steps; `every_report_is_made_before_the_drift_job_fails` holds that order.
- **A failing suite reached nobody.** The suites run in a `continue-on-error` step, so a
  parked decision's reopening condition firing, or any suite failing, only wrote an exit
  code into the log. The last step now fails the job naming each failed suite. A
  portal that does not answer still skips, green.
- **A run that did not finish could close the outage issue.** `complete` was set from a
  plain grep for `error: could not compile`, which never matched cargo's coloured output,
  and from any one `test result:` line. A run is now complete only when the suites step
  ran to its end and `scripts/drift-complete.sh` finds every suite it started finished,
  with no timeout and no build error. The script is held to fixture logs, a coloured
  build error among them. An incomplete run never closes the issue, even one with no recorded state.
- **Parked hosts would have been counted as outages.** `parked_live` printed tn-http's
  error as it displays itself, `transport failure contacting <host>`, which is the drift
  run's outage marker. Industrie and registre, which this project does not serve, would
  have been escalated. The skips now say why in other words.
- **An escalation never ended.** When the escalated host answered while another still
  failed, the title naming it and its P1 stayed. A title the run wrote is now reset, and
  the P1 that came with it removed; a person's title and label are left alone.
- **A push closed a revoked-pin issue.** The pin check runs only on the schedule. The
  scan's report counted it as passing when skipped, so the next green push closed the
  issue a revoked pin had opened. A run that skipped it no longer closes the issue.
- **The chain check's lines missed the kept log.** They were appended after the upload.
  They are now written before it, and a `yes` is also a notice on the run.
- **The characterisation pull request needs a repository setting.** Opening one with the
  job's token requires "Allow GitHub Actions to create and approve pull requests", which
  is off by default. CI is now dispatched on the branch first, and a refused pull request
  is a warning naming the branch.
- **#66 was seeded** with the outage's real start, 10 runs since 2026-10-12, before the
  first run that keeps state. A dry run of 2026-12-14's decision on it retitles the issue
  to *unverified for 10 weeks* and fails the job.

### Fixed — a workbook's other sheets are named, and any one can be read (TOOL-05, M12 #74)

`read_tabular_resource` and `read_environment_inventory` read the first sheet with rows
and dropped the other sheet names. Ministry workbooks keep one sheet per year or per
governorate, so a file came back as one year of several, and nothing said there were
others: a truncated answer presented as the whole one. Now:

- every result lists the workbook's sheets in `sheets`;
- a read that named no sheet carries a `partial_coverage` caveat naming the others;
- both tools take `sheet`, matched exactly and then ignoring case. A sheet that is not
  there is refused with the ones that are, and asking a CSV for one says it has none.

The parsed-file cache keeps one entry per sheet. `tn_tabular::parse_sheet` is the new
entry point, `parse` reads the first sheet as before, and `one_implementation.rs` holds
both to running off the async workers. `sheets.rs` builds a three-sheet workbook — a
cover sheet, then a year per sheet — and checks each of these.

### Added — search by publisher and by tag (TOOL-04, M12 #74)

`list_organizations` offered its slugs *for use as an `organization:` filter on
search_tunisian_open_data*, and no such filter existed. Until M11 the argument was
dropped, so the whole catalogue came back as if it had been filtered, and a model reported
it as one publisher's datasets. `search_tunisian_open_data` now takes:

- `organization`: a slug from `list_organizations`. A slug that is not one is refused, with
  a pointer to `list_organizations`.
- `tags`: up to 10, written exactly as `get_dataset_metadata` shows them; a dataset must
  carry every one. A quote or backslash in a tag is dropped, so it cannot break the filter
  open, and an empty tag is refused.

Measured on 2026-12-11: `ministere-industrie` alone is 222 of the national catalogue's
2,946 datasets, and two tags together narrowed 2 datasets to 1.
`a_publisher_filter_returns_that_publisher_only` in `format_case_live.rs` checks every
week that the filter narrows, and that nothing from another publisher comes back.

### Fixed — the text that routes the model names the tools that exist (TOOL-03, M12 #74)

`read_pdf_resource` has shipped since 2026-08-20. For four months after that:

- `get_dataset_metadata` told the model, on every one of the national catalog's 419 PDFs, that the server *does not parse* them and that it should *look for another resource*;
- a unit test pinned that sentence;
- `read_tabular_resource`'s description said PDFs are *refused*;
- `query_tabular_dataset`'s `filters` schema said CKAN's SQL endpoint *returns HTTP 500*, which `KNOWN-LIMITATIONS.md` had refuted on 2026-08-17. The endpoint is unused by design: SQL written by a model is an injection surface.

Now:

- The PDF hint names `read_pdf_resource`, and `read_tabular_resource` points PDFs there.
- The `filters` schema gives the real reason.
- The opendata server's instructions say which tool reads which kind of resource.
- The environment server's instructions name both of its tools.
- `routing.rs` fails when a server's description, schema or instructions names a tool that server does not serve, or when a reading tool is named nowhere.
- `access_hints_route_to_the_tool_that_reads_them` checks each format's hint.

### Changed — the drift run keeps count of an outage and escalates it (CI-05, ISS-24, M16 #78)

`catalogue-data.transport.tn` stopped answering on 2026-10-12. The weekly drift run said
so in #66 every Monday after that, in the same words each time, with no count. Nothing
escalated, and the docs went on calling the portal reachable for two months.

- **The issue keeps state.** Its body records, for each host that did not answer, the date
  of the first failed run and the number of failed runs in a row. Each run reads, advances
  and rewrites that, and the comment for the run gives the count per host.
- **Three weekly runs in a row fail the job.** At three runs, at least 14 days from first to
  last, the issue is retitled `Portal drift: <host> unverified for N weeks` and labelled
  `priority:P1`. Three manual runs in an afternoon do not count as three weeks.
- **Recovery closes it.** A host that answers is dropped, and when none is left the issue
  closes. A run with a suite cut short, or one that compiled nothing, cannot say a host
  answered, so it drops none.
- **What a person wrote in the issue is kept.** The bot owns only the section between its
  markers.
- **The bot signs nothing.** Its comments ended *Generated by Claude Code* although no
  assistant wrote them.
- The logic is `tn_conformance::drift`, run by the `drift-state` binary the workflow calls.
  Its tests replay the transport outage; `drift_report.rs` runs the binary on fixture files
  and checks the workflow's wiring.

### Changed — the portal facts re-measured, four months on (DOC-08, ISS-11, M16 #78)

The README, `PORTAL-MATRIX.md` and the specs were still quoting August's measurements. On
2026-12-11 every weekly live suite was run, and the counts and versions were re-taken.
[`REVERIFY-2026-12-11.md`](docs/07-reference/REVERIFY-2026-12-11.md) records what changed:

- **Re-counted.** `catalog.data.gov.tn` 2,897 → **2,946** datasets and `catalog.agridata.tn`
  1,132 → **1,164**; `www.openculture.gov.tn` unchanged at 328. `PortalProfile`, README §8
  and every document that repeated them are updated and dated.
- **`www.openculture.gov.tn` runs CKAN 2.11.7**, not the 2016-era 2.5.3 the docs described.
  Nothing broke, because capabilities are detected at runtime. Every document that named
  2.5.3 says so, and so does the live TLS test that asserted it.
- **INS refused every request from the development network**, including the request shapes
  RECON verified, and its home page answered 403. GitHub's runners got data on 2026-12-07.
  Recorded, not acted on; the next weekly run will tell whether the API or the access
  changed.
- **`41.231.38.254` has left the national catalogue.** `resource_liveness_live` and the
  host survey both said so. It stays recorded as dead: in August about half of its 122
  resources were on another catalogue, most likely transport's, which could not be checked
  (corrected by the review, CODE-13).
- **The eleven kept drift logs are tabulated.** The openculture map was intact on every
  run, transport has not answered since 2026-10-12, and INS passed every week through
  2026-12-07. `KNOWN-LIMITATIONS.md` § Open unknowns cites them. The interior detail-page
  unknown is closed: it was settled in M5 and the document never said so.
- `PORTAL-MATRIX.md` no longer claims to reflect 2026-08-01.

### Changed — a portal measurement arrives as a pull request with CI, not a push to `main` (CI-29, M16 #78)

`portal-characterisation.yml`, given `commit_fixture`, pushed its fixture to the branch it
ran on, which was `main`. A push made with the job's own token starts no workflow, so the
commit never got CI. It now pushes to `measure/characterisation-<date>-<run>` and opens a
pull request. It then dispatches `ci.yml` on that branch, because a push made with that
token starts nothing, while `workflow_dispatch` (like `repository_dispatch`) is an event it
can start. The commit carries `[no-issue]` and a reason, as
`check-commit-refs.sh` requires. `workflow_hygiene.rs` fails if it pushes to its own
branch again.

### Security — the pinned Sectigo intermediate is checked for revocation every week (SEC-29, M16 #78)

`tn-http` trusts the intermediate that `*.data.gov.tn` omits as a trust anchor. A TLS
handshake never checks an anchor for revocation, so if Sectigo revoked it, this client
would have gone on accepting everything it signs. `scripts/check-pinned-intermediate.sh`
now runs weekly in `security-scan.yml`, and a failure files the scan's issue. It checks
three things:

- the pin is signed by Sectigo Public Server Authentication Root R46, identified by the
  root's SHA-256 rather than by whatever the downloaded bundle claims;
- it is absent from that root's CRL, which must itself be signed by that root and current;
- it does not expire within 180 days.

The script's first version let any root vouch. `openssl verify` and `openssl crl` also load
the system trust store, where Sectigo's root sits, so a bundle with the wrong root passed.
It now points them at an empty store. `pinned_intermediate.rs` uses a throwaway CA that
revokes its own intermediate to show each failure; Sectigo's real CRL revokes nothing of
ours, so it can only show the pass.

The drift run also prints `chain complete: yes|no` for the three pinned hosts. The day one
says yes, the pin can go for it. On 2026-12-11 all three said no.

### Fixed — the interior ministry's totals rows are returned, not dropped (ISS-12, M16 #78)

About a third of the interior portal's dataset pages print a separate one-row totals table
beside the data (`Total | 8924 | 1208 | 12495`). #58 kept it out of `tables`, because
taking it as a second dataset table would give it a header that is really a totals row.
It said so, and deferred the question. Nothing then returned the totals, and nothing said
they existed. `get_interior_dataset` now returns them as `published_totals`, cell by cell,
as published. A page without one returns an empty list, and `tables` is unchanged.

### Added — the conditions that would reopen a parked decision are checked weekly (ISS-09, ISS-16, M16 #78)

Four decisions not to build something each carry a condition for reopening them. Each
was checked by hand when someone remembered, and one had already fired unnoticed:
MCP-08's trigger, *anything other than the database error page*, was met months before
anyone read it again.

`parked_live.rs` checks the four in the weekly drift run:

- industrie answers only 503;
- registre lists nothing open and fewer than fifty entries;
- openbaladiati has no CKAN at `data.` or `catalog.` and no dataset route in its 137 REST routes;
- `pdf-extract` has published nothing past 0.12, the condition for revisiting the `ttf-parser` acceptance.

`revisit_triggers.rs` then fails the build on any *re-check trigger*, *revisit when* or
`Revisit` column that does not name, beside it, a weekly test that checks it, or say
`manual, checked YYYY-MM-DD`. The eleven in the docs now name theirs. The first run, on
2026-12-11, found every condition it could check still unmet. Registre's could not be
checked: it returned 502, as it does about four times in five.

### Fixed — a shortcut over a portal that is down no longer suggests another portal (TOOL-02, M16 #78)

`find_transport_stops` and `find_taxi_lines` read resources pinned on the transport portal.
When it was down, they answered *Try portal `data-gov-tn`*, but they take no `portal`
argument, and since M11 one sent to them is refused. That was the advice for the nine weeks
the portal was dark. The nine shortcuts (culture, transport and agriculture) now say there
is no other portal to try, and that `list_portals` gives the reason and when it was checked.
The generic tools, which do take `portal`, keep the suggestion.

The outage is recorded where the docs claimed the opposite:

- `PORTAL-MATRIX.md` said transport was reachable.
- `ENDPOINT-REFERENCE.md` said its HTTPS was valid.
- `KNOWN-LIMITATIONS.md` and README §8 now carry it.
- `RECON-2026-08.md` records the probes of 2026-12-11. Port 443 is reset after the ClientHello whatever server name is sent, and port 80 does not connect. That rules out a filter on the hostname, but not a filter on foreign addresses.

README §8 also no longer says `data.industrie.gov.tn` is *Drupal 7 with a failed database*,
which `KNOWN-LIMITATIONS.md` refuted on 2026-08-17.

### Fixed — from the adversarial review of the M11 schema changes (#73)

Eight agents reviewed and cross-checked the schema, argument and surface changes; 18 findings
were confirmed and 5 refuted. Each fix has a test that fails without it.

- **Only a count is clamped.** `limit` and `pages` past their maximum still come back
  reduced, with a `partial_coverage` caveat. Every other number outside its advertised range
  is refused, as it was before M11: a negative `offset` used to be answered with the first
  page and a caveat that looked like any other. A fractional value for a whole-number
  argument is refused whatever its size (`600.5` was clamped while `50.5` was refused), and
  a whole number written as a float — `50.0`, which Python bridges send — is read as 50 at
  any size, not only past the maximum.
- **`offset` states its upper bound.** Dropping the non-standard `format: uint32` dropped
  the only statement of its ceiling, so a value a client's validator accepted was refused;
  the ceiling is now `maximum`.
- **A number in `filters` means the text the portal holds.** `3.0` is `"3"` and `1e3` is
  `"1000"`; a number with no plain whole or decimal text is refused, and so is `null`,
  rather than being dropped and widening the query.
- **Climate bounds.** `from` and `to` take `YYYY`, `YYYY-MM`, `YYYY-MM-DD` or a full
  timestamp, with `T` and `Z` accepted. A short `to` covers the whole of its year, month or
  day — `to: "2019"` used to stop at midnight on 1 January. A window whose start is after
  its end is refused. The bounds are checked, trimmed, before the portal is asked, and the
  filter uses the same trimmed text it checked.
- **INS years.** A malformed `from_year` or `to_year` is refused before the catalogue is
  read. When only one bound is given, the other is completed from the years INS actually
  has figures for; the cube's declared period is used only when that cannot be measured,
  and the answer calls it a claim.
- **Docs.** The README's note on where the failure object sits had been split by the count
  paragraph, so it read as if the clamp caveat went in `_meta`; the `portal` argument is
  listed on exactly the tools that take it; OBSERVABILITY says rmcp's own argument
  refusals are logged as `invalid_arguments`; COMPATIBILITY and this changelog say the
  caveat union was loosened, not left unchanged.

### Changed — CI hardened: every job bounded, no token where it is not needed, no input spliced into shell, no lost verdicts (M13, #75)

- **Every job in every workflow has a timeout** (CI-19). The default is six hours; one
  hung macOS leg at that length cost about twice the monthly allowance.
- **Every workflow declares its permissions**; `ci.yml` had none and inherited the
  repository default (SEC-16). **No checkout leaves the token in `.git/config`** in a
  workflow that never pushes (CI-28).
- **No workflow input is spliced into a script** (CI-23). `tag.yml` and `release.yml`
  substituted `${{ inputs.version }}` into shell, so a version string was shell; every
  input now arrives through the environment.
- **A push to `main` keeps its verdict** (CI-15). `cancel-in-progress: false` did not
  stop it: a concurrency group holds one pending run, and a newer one cancels it, which is
  how four commits on 2026-09-03 got none. Each commit to `main` now has a group of its
  own.
- **CI builds from the lockfile**: `--locked` on every cargo command (CI-28).
- **macOS and Windows run on pull requests, by hand and nightly, Linux on every push**
  (CI-18). They were 85% of a push's cost, and their regressions still surface within a
  day.
- **The scan keeps `cargo-audit` between runs** (CI-22): its cache is saved on failure too,
  and the install is skipped when the cached binary is the pinned version. It was compiled
  from source on every run — 351 of 375 seconds.
- **The docs check runs on every pull request** (DOC-28): its path filter missed changes to
  what documents are derived from. The after-pushing runbook gives the commands that read a
  commit's runs.
- **The pull-request template lists what CI runs** (DOC-06, ISS-19): it still listed
  `cargo test --workspace`, the weaker command that let twelve commits go out red;
  `ci_parity.rs` now holds the template to `ci.yml` as it holds `CONTRIBUTING.md`. Issues
  start from a template (`config.yml`, with the private route for vulnerabilities), a drift
  reported by hand carries the label the bot files under, and bug and task reports ask for
  priority and area.
- **Every commit names its issue** (ISS-20): `Refs #NN`, or `[no-issue]` and a reason.
  `scripts/check-commit-refs.sh` checks a range, and CI's `Commit references` job runs it
  on each push and pull request; 133 of 203 commits on `main` since August named none.

`tests/conformance/tests/workflow_hygiene.rs` checks each of these on the files, so a
change that undoes one fails `cargo test` locally; each was proved by undoing it. Not done
here, and why: pinning actions by commit SHA (CI-21, SEC-15) needs the SHAs read from each
action's repository, which this work did not reach; branch protection, CODEOWNERS and the
stale branches (CI-13, SEC-23, CI-24, CI-25, ISS-07) are the owner's.

### Changed — a failure is a result the model reads, and an argument error says how to fix it (MCP-05, MCP-06, M11)

- **An argument a tool refuses is now a tool error**, `invalid_arguments`, with `isError:
  true`, instead of a JSON-RPC `-32602`. The 2026-07-28 revision lists input validation
  among tool execution errors, which clients should show the model so it can correct the
  call; a protocol error carries a message and nothing else, and many clients show the
  model not even that. Eight refusals had written a remedy with `.suggesting` — the
  candidate stations for an ambiguous name, the other half of a coordinate pair, the
  governorates the interior ministry lists, a non-empty list of indicators — and every one
  was dropped on the old path. (`fetch`'s remedy for a malformed id was always in the
  message, for that reason, and still is.) `retryable: false` still says the identical call
  will fail again. Protocol errors are left for an unknown tool name and a server bug.
- **A tool error carries no `structuredContent`.** Every tool declares an output schema,
  the specification says structured content must conform to it, and an error object
  conforms to none. A Cursor bug report confirmed by its staff shows Cursor replacing such
  a failure with its own validation message. The error is now one text block holding the
  same JSON as before — so a client that read `content` sees no change — and the object is
  also under the result's `_meta` at `tn-gov-data/error`, read back by
  `tn_mcp_common::failure_payload`.

**Compatibility.** Code that matched `-32602` for a refused argument, or read error fields
from `structuredContent`, reads the tool result instead. No release has carried the old
shape.

Tests: `crates/tn-mcp-common/src/error.rs` — `a_tool_error_carries_no_structured_content`
over every tool-error kind and `a_refused_argument_reaches_the_model_with_its_remedy`;
`tests/conformance/tests/client_simulation.rs` —
`fetch_refuses_an_id_from_another_server_rather_than_resolving_it` now requires a tool
error from all four servers at every revision. Each fails with its fix reverted.

### Added — tools say they only read, and the surface says it can be cached (MCP-03, MCP-04, MCP-20, TOOL-13, M11)

- **Every one of the 35 tools has a title and read-only annotations**: a human title
  (*Search Tunisian open data*), `readOnlyHint: true`, `destructiveHint: false`,
  `idempotentHint: true`, `openWorldHint: true`. Without them a client applies the
  specification's defaults — not read-only, destructive — and may ask before every call.
  Each tool declares them in its own `#[tool]`, so a tool that wrote would have to say so;
  `tests/conformance/tests/protocol.rs`'s `every_tool_is_annotated_read_only_and_titled`
  asserts all four hints and a distinct title on every tool of every server. The title is
  in `annotations.title` as well, which is the only name a `2025-03-26` client shows.
- **`tools/list` and `server/discover` are cacheable by anyone for five minutes**
  (`ttlMs: 300000`, `cacheScope: public`). The SDK's defaults, `0` and `private`, made
  every 2026-07-28 client fetch a server's whole tool list again on every connection, for
  a list compiled into the binary and identical for every caller. Five minutes, not
  longer, because a redeploy can change the list and nothing can tell a client so: no
  server declares `listChanged`, and a restarted stateless server has no subscription to
  send the notification on, so the TTL alone bounds how long a client acts on a replaced
  surface. (This was an hour until the M11 review found the notification it relied on
  could not be sent.) Older clients are sent neither field. `client_simulation.rs`: `a_modern_client_is_told_the_surface_is_cacheable` (all
  four servers, both methods) and `an_older_client_is_not_sent_cache_hints`.
- **One body for what a server advertises** (CODE-23, part). The four servers each wrote
  the `ListToolsResult` literal by hand, field by field; they now call
  `tn_mcp_common::tool_list`, `advertised` and `discovery` in the new `surface.rs`, so what
  a client is told about caching is decided in one file.

### Changed — output schemas are shapes, and the tool lists are 40% of their size (TOOL-14, M11)

`schemars` copied every maintainer's doc comment on an output type into its schema, and
each of the eighteen enveloped tools on the bundled server inlined the same envelope,
provenance and six-variant caveat union. `tn-opendata-mcp`'s `tools/list` was 136 KB, 106
KB of it output schemas, carrying 72 Rust paths (`tn_mcp_security::redact_url`,
`tn_cache::Freshness::Stale`, rustdoc links) to every client. `portable` now drops every
`description` and `title` keyword from output schemas — a field *named* `title` stays — and
collapses the caveat union to its six tags. The lists are 55, 13, 6 and 11 KB.
`protocol.rs`'s `every_tool_list_fits_its_budget` and
`nothing_advertised_names_a_rust_path` hold them there; `client_portability.rs` now finds
four output unions where it found thirty-one. Every shape but one is unchanged: a caveat
item is now advertised as `{caveat: <one of six tags>}`, without the fields only some
caveats carry. That schema admits everything the old one did, so a client validating
`structuredContent` accepts every answer it did before; a client that generated types from
the old union loses the per-variant fields. What fields mean is where a model reads it —
the tool description, the instructions and each answer's `warnings`.

### Changed — schemas state the limits the code applies, and arguments are checked against them (TOOL-11, TOOL-12, M11)

- **Every count states its window in its schema**: `minimum: 1`, `maximum` and `default`,
  written by `Window::schema` from the constant the tool applies, on all fifteen `limit`
  and `pages` arguments. They advertised `minimum: 0`, no maximum and `default: null`, with
  the real numbers only in prose. `client_portability.rs`'s
  `every_count_states_its_window_in_the_schema` compares every stated window with its
  schema.
- **A count past its maximum is clamped at dispatch and the answer says so**, as a
  `partial_coverage` caveat in `caveats`, `warnings` and the text copy. It was clamped
  silently. `instrumentation.rs`'s
  `a_count_past_the_maximum_is_clamped_and_the_answer_says_so`.
- **A measurement out of range is refused before the tool runs** — latitude past ±90,
  longitude past ±180, a negative distance — from the ranges in the schema, for every tool
  alike (`a_latitude_past_the_pole_is_refused_before_the_tool_runs`).
- **Years are four digits, and one alone is honoured.** `get_ins_observations` took
  `from_year` without `to_year` and dropped it: "since 2010" came back from 1990, with
  nothing said. The missing bound is now the cube's declared limit, and a caveat names the
  year used; a cube that declares none refuses the half window rather than guess.
- **Climate bounds must be `YYYY-MM-DD`, with an optional time.** Compared as text, a
  bound like `2019/01/01` filtered everything out without a word.
- **Filter values may be numbers or booleans.** `{"Annee": 2019}` was refused with "expected
  a string"; it now means `"2019"`, which is what the portal compares. Lists and objects
  are still refused, by column (`tn_mcp_common::filters`).

### Fixed — a log capture that depended on which test ran first

`instrumentation.rs`'s `a_failed_call_is_logged_with_its_kind_and_reason` began failing
every run once another test in the binary refused an argument. While only one tracing
dispatcher exists, `tracing` decides whether a call site is wanted by asking the thread
that reaches it first; a test thread with no subscriber reached `tool call failed` first
and cached "nobody", and the capturing test's subscriber never heard the line. The
capture now keeps a second dispatcher alive, so every subscriber is asked, and rebuilds
the cache. `crates/tn-cache/tests/disk.rs` had the same capture and gets the same fix.

### Fixed — from the adversarial review of the M11 protocol changes

Four reviewers and a skeptic each; nine findings confirmed, five refuted. Fixed:

- **The cache lifetime is five minutes, not an hour.** The hour was justified by
  `notifications/tools/list_changed`, which nothing can send: no server declares
  `listChanged`, and a restarted stateless server has no subscription to send it on. So
  the TTL alone bounds how long a client acts on a list a deploy replaced.
- **Titles are in `annotations.title` too.** `2025-03-26` has annotations and no top-level
  `title`, so a client of it was shown snake_case names.
  `every_tool_is_annotated_read_only_and_titled` asserts both.
- **What a client is served is what the suite certifies.** `list_tools` had become a
  second expression beside `tool_router_surface` in each server; it now serves
  `tool_router_surface` itself, and `client_simulation.rs`'s
  `the_served_tool_list_is_the_certified_one` compares the two whole, as JSON, on every
  server.
- **`fetch` refuses a key its `search` could not have issued with its own remedy.** The
  CKAN `fetch` checked a dataset key with the resource validator, whose remedy said to use
  a resource id from `get_dataset_metadata`; the interior `fetch` borrowed
  `get_interior_dataset`'s, which named `search_interior_datasets`. A client with only
  `search` and `fetch` can call neither. `DocumentId::not_issued` points only at `search`,
  and `fetch_refuses_an_id_from_another_server_rather_than_resolving_it` now runs at every
  revision, with a forged key per server where it can be refused offline.
- **A single-portal server names the portal it serves** when refusing another, and says
  `tn-opendata-mcp` fronts all four. Nine tools read one fixed portal, so on those binaries
  the model may have no argument to change; the refusal said only "not configured".
- **Docs that overstated**: the README example of a `suggestion` used `fetch`, whose remedy
  is in `message`; the CHANGELOG counted `fetch` among the eight dropped suggestions, which
  it never was; `COMPATIBILITY.md` said the whole simulation ran at all five revisions;
  `metrics.rs` and `deep_research_live.rs` still called a refused argument a protocol
  error.

Refuted, with reasons recorded in the review: the README's example error is a real
outage's message beside a real suggestion; a portal URL with no host is refused as
`host_not_allowed` before it could become an internal error; `get_tool` feeds only header
validation that no schema here uses; "thirty-five" counts the family, not one server.

### Changed — an argument a tool does not take is refused by name (TOOL-08, MCP-23, MCP-22, M11)

- **Undeclared arguments are refused**, before the tool runs, with the stray names and
  the arguments the tool does take. `{"organisation": "x"}`, `{"limt": 3}` and `{"lang":
  "fr"}` on a tool that takes none were dropped silently, and the answer came back as if
  they had been honoured. Every input schema now says `additionalProperties: false`, set
  once in `portable`, and `dispatch` enforces it — one place, so a new tool cannot be
  without it, and the three tools that take no arguments are covered too.
  `client_simulation.rs`'s `an_argument_the_tool_does_not_take_is_refused_by_name` runs on
  all four servers at every revision.
- **rmcp's refusal of arguments it cannot read is reshaped** into the family's
  `invalid_arguments` failure, keeping rmcp's words and adding the arguments the tool
  takes, so every failure a model reads has the documented shape. The log now says
  `invalid_arguments` where it said `unstructured`.
- **Input schemas lose what no client can use**: 29 `format`s that are Rust's names
  (`uint32`, `double`) rather than JSON Schema's, and 71 `"default": null`.
  `client_portability.rs`'s `every_input_schema_is_closed_and_uses_only_standard_keywords`.
- **An unknown tool is `-32602`**, as rmcp and the specification's example answer it, not
  `-32600` (MCP-22).
- **Methods no server advertises are pinned as not found** (`-32601`): resources,
  resource templates and prompts, on every server at every revision (MCP-19). rmcp 3.11
  fixed the behaviour; nothing checked it.
- `client_portability.rs` said nineteen unions were left in output schemas; there are 31,
  and `every_output_union_is_one_we_chose` now names each (MCP-21).

**Compatibility.** A call that sent an undeclared argument now fails where it used to
succeed. No release carried the old behaviour; see `COMPATIBILITY.md`.

### Added — the whole tool surface is pinned, not just its names (CODE-18, M11)

`tests/conformance/golden/tool-schemas/<server>.json` holds every tool as served —
title, description, both schemas, annotations — and `protocol.rs`'s
`the_tool_schemas_match_the_golden_record` compares it as JSON. A mismatch names each
differing path per tool (`query_tabular_dataset/inputSchema/properties/query/description
changed`), writes what it saw under `target/`, never into the tree, and prints the `cp`
that accepts it. The baseline: `tn-opendata-mcp` serves 135 KB of tool definitions, 106 KB
of them output schemas; the INS server 33 KB, the interior server 27 KB, the environment
server 14 KB.

### Added — both lifecycles over real HTTP, and examples that use the handshake they name (MCP-02, DOC-22, M11)

- **`tests/conformance/tests/remote_lifecycle.rs`** connects rmcp's own Streamable HTTP
  client to the statistics server behind the hosted edge, through the bearer check, both
  ways: a `2026-07-28` client that discovers and sends no `initialize`, and a `2025-11-25`
  client that initializes. Each lists the tools — read-only annotations, and cache hints
  for the modern one only — and has a stranger id refused as a tool error. Until now the
  edge had only been driven by hand-written `initialize` requests. Neither connects without
  the token.
- **Every hand-run example now shows the `2026-07-28` form.** All nine sent `initialize`
  naming `2026-07-28`, a revision that has no `initialize`; the server answered at
  `2025-11-25`, and the docs contradicted `COMPATIBILITY.md`. The README's install check,
  its troubleshooting probe, `examples/cli`, `examples/hosted` and the troubleshooting
  runbook now send stateless requests — the revision and the client's capabilities in
  `_meta`, and over HTTP the `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers
  rmcp's edge requires. `examples/cli` keeps the handshake, labelled for clients on
  `2025-11-25` or earlier and naming that revision. `examples/cli` also no longer says the
  token cannot be turned off: public mode can.
- `servers/tn-opendata-mcp/tests/first_response.rs` runs the README's new check and the
  runbook's `list_portals` line for line over real stdio, and the old handshake too.
  `tests/conformance/tests/handshake_examples.rs` fails on any document pairing
  `initialize` with `2026-07-28`, and on a snippet file with no stateless request or one
  missing `clientCapabilities`, without which the server refuses it.

### Added — every protocol revision the SDK knows is simulated (MCP-02, M11)

`client_simulation.rs` connected clients at four revisions and skipped `2025-03-26`, where
Streamable HTTP and tool annotations arrived. It now covers all five, and
`every_revision_the_sdk_knows_is_simulated` compares its list with rmcp's own, so a
revision a future SDK learns joins the suite or fails it.
`an_initialize_naming_the_stateless_revision_meets_the_newest_with_a_handshake` checks
that an `initialize` asking for `2026-07-28` is met at `2025-11-25` on every server.

### Security — no connection is held by a client that stops making progress (SEC-17 follow-up, M10 review)

The first fix waited for one byte, timed the headers, and stopped there. Three ways through
it remained, each holding a connection — one of the 512 — for ever:

- **A partial HTTP/2 preface.** hyper reads up to 24 bytes to tell HTTP/1 from HTTP/2, with
  no timer of its own, so a client that sent `P` and nothing more was past the one-byte
  wait and before every timer. The wait is now for a *request*: a connection that has made
  none within the slow-client timeout is closed, whatever it sent. That also closes an
  HTTP/2 connection that never opens a stream, and the connection is watched for shutdown
  from the moment it is accepted, so a silent one no longer delays a graceful stop.
- **A body that never arrives.** Complete headers announcing `Content-Length: 1000`, then
  nothing: hyper's header timer had ended, and nothing timed the body. A request body now
  fails when no frame arrives within the timeout of the last one.
- **A response nobody reads.** A write that makes no progress for the timeout now fails,
  so a client that stops reading is let go.

Each limit is on progress, not on the whole, so a tool call that runs for minutes is
unaffected. Edge tests over a real socket: `a_partial_http2_preface_is_closed` (one byte, then
the first line) and `a_body_that_never_arrives_is_cut_off`, each failing with its guard
removed; unit tests in `slow.rs` for both wrappers, with controls — a body that arrives is
read whole, a reader that keeps reading every nine seconds is served in full.

Also from the review:

- **`TN_MCP_ALLOWED_ORIGINS` entries are checked at start.** The edge's matcher drops an
  entry it cannot parse — `app.example.org` with no scheme, `*` — without a word, so a typo
  refused every page it meant to allow while the startup line said it was served. The server
  now refuses to start on anything but `null` or a scheme, host and port (or `:*`).
- **The docs say what Origin does not do**: the `403` is `/mcp`'s, after the token check;
  and listing an origin is not enough for a page on another origin, because the edge
  answers no CORS preflight — a proxy in front must.
- **The residual risk is stated**: a client that keeps its connections making progress can
  still hold the 512, the probes' included, and only a proxy with per-client limits stops
  that (`DEPLOYMENT.md`, `SECURITY-MODEL.md`, README).

Not changed, after the review's own skeptic refuted them: checking Origin before the rate
limiter would not stop a page draining it (a no-cors request carries no Origin), and the
warning per connection refused at the cap adds nothing an unauthenticated flood could not
already cause through the 401 line.

### Security — refusals are said as refusals; no redirect steps down from HTTPS (DOC-21 and SEC-22 follow-up, M10 review)

- **The INS and ministry servers told the model to retry what cannot succeed.** Every
  transport error became "portal unavailable — wait and retry", retryable: a plaintext
  refusal under `TN_REFUSE_PLAINTEXT=1`, a forged port, a name resolving to a private
  address, a redirect off the family, a rejected certificate. Now only a transient failure
  gets the portal's own retry advice; anything else is mapped by `tn-http`, which says it
  was this family's decision and that a retry will not help.
- **A refused plaintext portal was reported as down.** Under `TN_REFUSE_PLAINTEXT=1` the CKAN
  registry checked openculture like any other portal, failed at once, called it one that
  "did not answer", told the model it would be checked again in five minutes — and did,
  logging, for the life of the process, though the answer could not change. It now has a
  terminal `Refused` status decided at start: never checked, never due, one warning; a call
  to it gets the plaintext refusal, not retryable; `list_portals` reports it unavailable,
  with the reason and a caveat of its own.
- **No redirect steps down from HTTPS.** A hop from an HTTPS family host to
  `http://www.openculture.gov.tn/…` was followed, because openculture may be reached in
  plaintext — and the result was caveated for the HTTPS host asked, saying nothing of the
  plaintext leg. A chain that started encrypted now stays encrypted
  (`RedirectDowngradedToPlaintext`); a plaintext host is reached in plaintext only when asked
  for directly, which is what its caveat describes. This also covers `TN_REFUSE_PLAINTEXT`'s
  redirects without a rule of its own, so that parameter is gone from the client builder.
- **A same-host redirect to another port is refused as `PortNotAllowed`**, with a suggestion
  that says so, not as a redirect "outside the Tunisian open-data family".
- **A plaintext URL to a host that serves HTTPS** is refused by the family's own rule
  (`PlaintextNotPermitted`) before the operator's switch is consulted, so the error no longer
  claims that host serves no HTTPS; the `PlaintextRefused` message no longer claims it of
  any host.
- `troubleshooting.md`, `KNOWN-LIMITATIONS.md` and the README no longer describe plaintext as
  something runtime configuration declares, and the README says what `tn-ins-mcp` still
  serves under the switch.

Tests for each, each failing with its fix removed: the registry never checks a refused
portal and its refusal is not retryable, with a control that checks the same portal when
not refusing; the INS and crawl mappings, with a transient control; an encrypted chain never
steps down; the port redirect is `PortNotAllowed`; a plaintext URL to a TLS host gets the
family's refusal under the switch.

### Security — three gaps in the outbound checks closed (SEC-22 follow-up, M10 review)

- **Two IPv6 ranges IANA marks not globally reachable were taken for public**: the local-use
  NAT64 prefix 64:ff9b:1::/48 (RFC 8215), through which a local translator can reach private
  IPv4 destinations — `64:ff9b:1::a9fe:a9fe` is the metadata address — and the SRv6
  segment-identifier block 5f00::/16 (RFC 9602). Both are refused now, with the dummy
  prefix 100:0:0:1::/64 (RFC 9780).
- **A redirect to a TLS host's dotted name escaped the downgrade check.** The allowlist
  ignores a trailing dot and letter case; the table deciding which hosts may be reached in
  plaintext compared exactly. So a plaintext client redirected to
  `http://catalog.data.gov.tn./` passed the first, missed the second, and followed the
  family's own pinned host into the clear. The check now spells the host as the allowlist
  does.
- **A `host:port` entry naming the scheme's own port permitted nothing**: `localhost:80`
  refused `http://localhost/`, because the URL parser drops a default port. It is permitted
  now, for that scheme only.

Each has a test that fails with its fix removed.

### Security — every invisible default-ignorable character is removed; the kept marks' risk is stated (M10 review)

`is_hidden_format` named the well-known invisible characters and left others that are
invisible in exactly the same way: the unassigned ignorables U+E0080–U+E0FFF after the tag
characters (3,840 code points, enough to carry any byte string, as the variation-selector
supplement can), U+2065–U+206F, the Mongolian free variation selectors U+180B–U+180D and
U+180F, the Khmer inherent vowels, the shorthand and musical format controls, and
U+FFF0–U+FFF8. The definition is now Unicode's own `Default_Ignorable_Code_Point` property,
less the five marks Arabic and emoji need, plus the interlinear annotation marks — and a test
in `hidden.rs` checks it against every `char`, so a range off by one fails.

Its documentation said the five kept marks could not carry a payload. A run of joiners and
non-joiners can encode bits; they are kept as an accepted risk, because stripping them garbles
Arabic, and the doc now says so and why the risk differs from the tag characters', which a
model reads as ASCII with no decoder. `SECURITY-MODEL.md` says the same.

### Security — every server's tools are checked against a hostile upstream; ten more leaks closed (SEC-10, M10)

The behavioural sanitisation test covered the CKAN server only, and even there it never
reached the DataStore: its clients had default capabilities and its one resource was not
loaded, so every row, column and field-type path stopped at "not queryable" before asking
the portal. And it rendered protocol errors with `Debug`, which escapes a hidden character
into `\u{202e}` — a form its check did not look for — so a protocol error could carry one
and pass.

- **All four kinds of server.** `tests/conformance/tests/sanitisation_behaviour_others.rs`
  builds the INS server, the interior ministry server and the environment ministry server
  against loopback upstreams serving this repository's recorded fixtures — the INS XML,
  the ministry's HTML pages, the environment page and its workbook rebuilt in memory —
  with a right-to-left override, a tag character and a zero-width space appended to every
  text node and every attribute the parsers do not key on. Every tool each server lists is
  called, plus calls that reach the deeper paths (a forged cube id, the French placeholder
  that falls back to the Arabic page, delegation names), and every byte that comes back is
  checked. Each server gained an `over` constructor taking a client the caller configured,
  as `CkanClient::over` already allowed; `InterieurClient` and `EnvironnementClient` gained
  the root and page they fetch from, which `with_config` sets to the portal's as before.
- **The CKAN test reaches the DataStore**: its clients' capabilities come from the hostile
  portal's own `status_show`, the recorded resource is marked as loaded, a second pass
  serves every DataStore resource empty, and the test fails unless the DataStore was asked
  at least five times. Errors are checked by their message, not their `Debug` form.
- **Ten leaks it found, fixed**: INS cube, dimension and indicator ids (now cleaned as
  identifiers, which no real one is changed by), and the name and id of a dimension
  observations are split across, in a field and in a caveat; interior dataset slugs, and the
  governorate named in a count disagreement; DataStore field types in `query_tabular_dataset`
  and `get_resource_schema`; the drifted column a place-finder names in
  `resources_unavailable` (and in its log line); the CKAN version and the failure reason in
  `list_portals` — the one tool the lexical check exempted, now exempt no longer; and empty
  taxi resources named in a caveat.
- **Caveats are cleaned centrally** in `ResultEnvelope::with_caveat`, as errors are in
  `into_tool_response`: a caveat's detail quotes the portal often, and each site used to
  decide. Nothing is cut short.

Each fix fails its test when reverted; the taxi names and the INS stratification caveat are
caught by either their own cleaning or the central caveat cleaning, and fail only with both
removed, which the envelope's own test covers. Several of these were found by an adversarial
review of the milestone. `SECURITY-MODEL.md` describes the coverage.

### Security — `TN_REFUSE_PLAINTEXT=1` refuses every plaintext request; `SECURITY.md` corrected (DOC-21)

`SECURITY.md` said operators had to opt into plaintext HTTP and that it was surfaced in
configuration and logs. No switch existed and nothing was logged: plaintext to the two
portals that serve no HTTPS (`www.openculture.gov.tn`, `dataportal.ins.tn`) was simply the
default, disclosed per result by the `plaintext_transport` caveat.

- **An opt-out that exists.** `TN_REFUSE_PLAINTEXT=1` (exactly `1`) sets the new
  `PortalClientConfig::refuse_plaintext`, which every client defaults from, and a plaintext
  request is then refused before it is sent with the new `HttpError::PlaintextRefused`.
  Those two portals cannot be reached at all; the error says why and that a retry will not
  help. (Redirect hops are covered by the rule added the next day: no hop steps down from
  HTTPS, so under the switch, where every request starts as HTTPS, none reaches plaintext.) Unset, nothing changes: an opt-out,
  because refusing by default would take `tn-ins-mcp` and the openculture portal offline
  for every deployment on upgrade. `COMPATIBILITY.md` records it as the one variable whose
  absence is the permissive outcome, and why.
- **The log line the paragraph promised.** The first client built for each plaintext host
  logs it once per process: at `info` saying its traffic travels in the clear and how to
  refuse it, or at `warn` that it will be refused.
- **`SECURITY.md` says what is true**, and the README, `SECURITY-MODEL.md`, `DEPLOYMENT.md`,
  the startup runbook and the hosted env example describe the variable.

Tests: `crates/tn-http/tests/plaintext_refusal.rs` — a refusing client never reaches a
loopback plaintext server that the same client without the switch reaches, and only exactly
`1` refuses; and a mapping test that the port, address and plaintext refusals are not
retryable and say so. Removing the request gate fails its test.

### Security — debug logging no longer writes portal payloads (SEC-26)

At `debug`, rmcp logs every request it receives and every result it sends, whole, so
`RUST_LOG=debug` for a diagnosis wrote untrusted portal text — control characters and all —
into the log pipeline, while `SECURITY.md` promised no raw untrusted payloads in logs.

The shared logging setup in `tn-observability` now writes a line only when two filters both
allow it: `RUST_LOG` as written, and a ceiling that holds the `rmcp` targets at `info`.
Beside `RUST_LOG` rather than a directive inside it, so no spelling lifts it — `debug`,
`trace`, `rmcp=debug`, `rmcp::service=trace`, `debug,rmcp=trace`, a span filter.
`TN_LOG_UNTRUSTED=1` (exactly `1`) lifts it for a protocol diagnosis, with a warning at
startup. This family's own targets follow `RUST_LOG` as before.

`logging::tests::debug_logging_does_not_write_rmcp_payloads` installs the real setup over a
captured writer and emits rmcp's payload line, an rmcp `info` line and one of this family's
`debug` lines inside an rmcp span, for seven spellings of `RUST_LOG`; without the ceiling
each spelling fails on its own. `the_opt_in_lets_rmcp_debug_through` is its control.
`OBSERVABILITY.md`, `DEPLOYMENT.md`, the README and `SECURITY.md` describe the variable.

### Security — portals are contacted on their standard port, and a name that resolves to a private address is refused (SEC-22)

The outbound allowlist compared host names and nothing else. Two gaps sat below it:

- **Ports.** `https://catalog.data.gov.tn:22/` or `http://www.openculture.gov.tn:6379/`
  in a resource record passed the check and would have been fetched. A family host is now
  contacted on its scheme's default port only — 443 for `https`, 80 for `http` — and any
  other is refused with the new `HttpError::PortNotAllowed`, on the caller's URL and on
  every redirect hop. No recorded resource URL in the family names another port.
- **Resolved addresses.** A poisoned or split-horizon DNS answer, or anyone on the path to
  the two plaintext hosts, could point a family name at loopback or `169.254.169.254`, and
  the request went there. Every `PortalClient` now resolves through a filter (`resolve.rs`)
  that drops loopback, private, link-local, shared, unique-local, documentation,
  benchmarking, multicast, reserved and unspecified addresses — an IPv6 address carrying an
  IPv4 one is judged by the IPv4 one — from the answer for every name on its allowlist,
  and refuses the name with the new `HttpError::AddressNotPublic` when none is left. It is
  reported as itself and not retried. Names not on the allowlist (in practice the HTTP
  proxy's, commonly private) resolve unfiltered; behind a proxy the proxy resolves portal
  names, so the check is the proxy's.

**`HostAllowlist::from_hosts` entries may now be `host:port`**, permitting that one port;
a bare host is permitted on its default port only. The tests that serve a fake portal on a
loopback port say which port. IP literals need no change: the production lists hold names
only, and a unit test keeps it so.

Tests: `allowlist::tests::a_non_default_port_is_refused` (the audit's two URLs and three
more), `resolve::tests::a_family_name_resolving_to_loopback_is_refused` and the address
tables with their positive control, and two over real sockets in
`crates/tn-http/tests/redirect_allowlist.rs` — a `302` to another port on the same address leaves that
port uncontacted, and a permitted name resolving to loopback is refused while the same
server, named by its address, answers. Removing the port check, the resolver, or the
recovery of the resolver's refusal fails them. `SECURITY-MODEL.md`, `SECURITY.md` and the
README say so.

### Security — idle keep-alive and quiet HTTP/2 connections are closed; the startup line names the Origin policy

Follow-ups to SEC-17 and SEC-18 found while recording them on #72.

- **HTTP/2 keep-alive pings.** Once an HTTP/2 connection has sent its first frame, no header
  timer applies, so a peer that sent its preface and went quiet, or went away, held its
  connection and one of the 512 permits for ever. The server now pings after twice
  `SLOW_CLIENT_TIMEOUT` of quiet (20 s) and closes the connection if the ping is unanswered
  within one more (10 s). A live client answers and is kept; the connection limit bounds
  those. Edge test `a_quiet_http2_connection_is_closed` sends the preface and an empty
  SETTINGS frame over a raw socket and fails without the pings.
- **Idle HTTP/1 keep-alive connections** were already closed after ten seconds — hyper starts
  its header timer whenever it waits for a request's head — but nothing said so or tested it.
  Edge test `an_idle_keep_alive_connection_is_closed` does, and fails without the header
  timeout.
- **The startup line names the Origin policy** (`origins="every browser Origin refused (none
  listed)"`, or the list served), so an operator who forgot `TN_MCP_ALLOWED_ORIGINS` sees it
  in the log rather than in a browser console. Not on `/readyz`: what an anonymous probe may
  see is an open owner question (SEC-25).
- **Two stale sentences corrected**: the `from_env` table in `config.rs` still said an unset
  `TN_MCP_ALLOWED_ORIGINS` disabled the check, and the `serve.rs` module comment said Origin
  was validated only when origins were configured. `DEPLOYMENT.md` and `SECURITY-MODEL.md`
  describe the idle and ping limits.

### Security — remote mode closes silent and slow connections, and caps how many it holds (SEC-17)

The remote edge had no limit on open connections and no timeout on a connection that sent
nothing or sent its headers a byte at a time: the audit opened fifty that never spoke, and
forty seconds later all fifty were still open — one client, no token needed, spending the
process's file descriptors and memory.

- **At most 512 connections** (`MAX_CONNECTIONS`); one more is closed as soon as it is
  accepted, with a warning. A deployment behind a proxy holds far fewer.
- **Ten seconds to speak** (`SLOW_CLIENT_TIMEOUT`): a connection that sends no byte is closed,
  and a request's headers must arrive within that time. hyper applies its header timeout only
  with a timer, and none was set; and it learns the protocol from the first bytes, so a client
  sending none was held before any timeout of hyper's could start. The first byte is now
  awaited in the connection's own task, so a silent client holds up no other.
- Both are constants, carried on `RemoteConfig` so tests can shorten them, not environment
  variables: a limit that has to be found and set is one most deployments would not have.
- **Edge tests over a real socket**: a silent connection is closed; headers that stop arriving
  are cut off; a third connection past a limit of two is closed at once while the two are
  kept; a client behind a silent one is answered in time. Each fails against the code it
  guards removed — the header test against the original builder, which had neither timer nor
  timeout. `DEPLOYMENT.md` and `SECURITY-MODEL.md` describe the limits.

### Security — remote mode refuses a browser page it was not told about (SEC-18, MCP-08)

The transport specification says a server MUST validate the `Origin` header and MUST answer
an invalid one with `403`. rmcp skips the check when the allowed list is empty, and an unset
`TN_MCP_ALLOWED_ORIGINS` left it empty: a page on any site could call a deployment whose
host it could reach, `Origin: https://evil.example` and `Origin: null` included, and was
answered `200`. Remote mode now always validates. Unset, every request carrying an `Origin`
is refused with `403`; listed origins are served. A request without an `Origin` — desktop
clients, other servers, `curl`, everything that is not a browser page — is unaffected.

**A deployment that a browser page calls directly must now name that page's origin** in
`TN_MCP_ALLOWED_ORIGINS`, with its port or `:*`. Edge tests over a real socket: unlisted
origins, `null` and a localhost page are refused by default while a request without an
origin is served, and a listed origin is served while another is refused; without the
enforcement the first fails. DEPLOYMENT.md, the README and `examples/hosted/env.example`
say so.

### Security — portal text is checked by behaviour, and errors and links are cleaned too (SEC-10, CODE-25)

The sanitisation guard passed a tool if the module assembling its result mentioned
`Sanitiser` — one mention covered every tool in a file, and `fetch` carried a
`clean.text("")` whose only effect was to be found by it. Error messages and links were
outside it altogether, and reached the model as the portal wrote them.

- **Every tool error is cleaned once**, in `ToolFailure::into_tool_response`: its message and
  its suggestion, on both sides of the protocol line. A failure quoting the portal — a format
  it declared, a CKAN error — no longer depends on its own call site remembering to clean.
- **Links are re-serialised** by the URL parser (`catalog::link`) wherever a resource's URL
  is returned — resource summaries and `query_tabular_dataset`'s `download_url` — so anything
  hidden in them is percent-encoded and the link still works. A string the parser refuses is
  cleaned as text.
- **Identifiers are cleaned of what no real one contains.** `Sanitiser::identifier` removes
  hidden and control characters only, and never truncates: a real CKAN id or name is
  unchanged, a forged one loses what it hid, and the change is reported like any other. Dataset
  ids and names in search results and metadata, resource ids, and the agriculture tools'
  resource ids use it.
- **The no-op is gone.**
- **A behavioural test**, `sanitisation_behaviour.rs`: a loopback portal answers every CKAN
  action with the repository's recorded fixtures, every string ending in a right-to-left
  override and a tag character; the real CKAN server is connected to it through the new
  `PortalRegistry::from_clients`; every tool it lists — twenty — is called with arguments built
  from its input schema; and no result, tool error or protocol error may contain either
  character. It also requires the portal to have been asked and the visible word after the
  hidden characters to reach the model in at least five answers (nineteen requests and nine
  tools on the day). Its first run found the leaks the bullets above fix: identifiers in
  `search_tunisian_open_data` and `get_dataset_metadata`, and `download_url`. Switching off
  the central error cleaning fails it on `read_pdf_resource`; every `url` it serves points
  outside the download allowlist, so nothing leaves the machine.

### Security — hidden text is stripped from portal text, by one definition on both roads (SEC-09, CODE-22)

A sentence encoded in Unicode tag characters (U+E0000–U+E007F) is invisible to a person
reading the output and read by the model: "ASCII smuggling", a documented prompt-injection
channel. The sanitiser let it through — the audit's reproduction, a budget title carrying
"Ignore previous instructions" in tags, came out unchanged and reported nothing removed —
and so did variation selectors, the word joiner and invisible operators, and the soft hyphen.
And there were two lists of characters to strip, which disagreed: result text lost
zero-width spaces and kept left-to-right marks, a 4xx excerpt in an error message the
reverse, so the same string was cleaned differently depending on how it reached the model.

- **One definition**, `tn_mcp_security::is_hidden_format`: bidi embeddings, overrides and
  isolates; tag characters; variation selectors and their supplement; zero-width space, word
  joiner, invisible operators and the byte-order mark; the Mongolian vowel separator, the
  combining grapheme joiner and the soft hyphen; interlinear annotation marks; Hangul fillers.
  The sanitiser and `tn-http`'s error excerpt both call it; `tn-http` gains a dependency on
  `tn-mcp-security`, a leaf crate, so no cycle.
- **Five invisible characters are kept on purpose**: zero-width joiner and non-joiner, the
  left-to-right and right-to-left marks, and the Arabic letter mark. Arabic text — half this
  family's data — and emoji sequences use them, and none reorders text the way an override
  does. (This entry first said none could carry a payload; a run of joiners can encode bits,
  so they are kept as an accepted risk — see the 2026-12-09 entry above.) The error excerpt
  used to strip the two marks; it no longer does. Regional flag emoji lose their tags and
  render as a plain flag.
- **Tests.** `unicode_tag_smuggling_is_stripped` reproduces the audit's case and requires
  "Budget 2024" with the removal reported; an excerpt test requires the error road to drop
  the same characters and keep the Arabic marks; `hidden.rs` tests every listed range and
  the five kept. `one_implementation.rs` fails if a file outside `hidden.rs` lists two or
  more of these characters, and checks it can see the list it protects. Each was run with
  the change undone, and failed.

### Fixed — what the review of MCP-09 and CODE-15 found

An adversarial review of the progress heartbeat and the cache changes confirmed nine
findings and refuted one; all nine are fixed.

- **The entry just stored is never the one evicted.** Eviction sorted by write time, read
  before a value was weighed, so a large table stored just after a small one could carry the
  earlier time and be dropped the moment it arrived. Entries are now aged by the order they
  reached the map, numbered under the write lock; entries read back from disk are numbered
  oldest write first. A test stores the second of two entries with an earlier clock and
  requires it kept; sorting by write time again fails it.
- **A progress notification is never written after its call's answer.** The heartbeat ran as
  a future of its own and was dropped when the call ended, possibly with a notification still
  being written, which rmcp could then put on the wire after the response. Notifications are
  now sent inside dispatch's race, with nothing else polled, so each is written before the
  answer can be. This is an ordering guarantee by construction, not one a test can provoke.
- **INS says what it is waiting on.** `get_ins_observations` reported "fetching the INS
  catalogue" for the whole of its observation download, because the catalogue, answered from
  the cache, had set the phase last. The download and the coverage query name themselves.
- **The documents say what cancellation and the deadline stop.** A call's own work stops; a
  refresh of a shared cache — a spreadsheet, a workbook, a catalogue — runs to its end in a
  task of its own, since other callers may be waiting on it, and fills the cache. Over
  Streamable HTTP, `notifications/cancelled` cannot be tied to a call and is answered `202`;
  closing the connection is what stops a remote call. `COMPATIBILITY.md`, the README and the
  dispatch documentation said otherwise.
- **Figures corrected.** Downloads stop at 32 MiB, the HTTP client's cap on any response, not
  64 MB; the interior ministry's pages are 40 to 250 KB of HTML, not a few kilobytes.

### Added — a remote server is checked not to keep the tool names it is asked for (SEC-04)

RUSTSEC-2026-0461 was an rmcp cache of tool schemas, keyed by name and never emptied, that
filled for names that did not exist: a remote deployment could be grown until it was killed
by asking for tools with fresh names, behind any token or, in public mode, behind none.
rmcp 3.12 closed it on 2026-12-07; nothing checked that it stayed closed.
`crates/tn-mcp-remote/tests/unknown_tools.rs` now sends 300 `tools/call` requests, each for
a different made-up tool sixteen kilobytes long, over a real socket to the real edge, after
checking that such a request reaches the handler and is answered as an unknown tool. The
resident set must grow by less than half of the 4.7 MiB that keeping the names would hold;
it grew by nothing in three runs. A positive control then holds the same amount in the test
and requires the measurement to see it, and a handler that keeps every name it is asked for
fails the test, having grown the server by 4.9 MB. Linux only, in a binary of its own, on one
thread. The audit asked for this test to fail on rmcp 3.1; that version no longer builds
against this tree, so the leaky handler stands in for it. `SECURITY-MODEL.md`'s advisory
table names the test.

### Added — the weekly scan reports updates the MSRV holds back (SEC-28)

The resolver is MSRV-aware: `cargo update` keeps each crate at the newest version that
builds on `rust-version`, and a security fix published only above it would sit there
unseen, since cargo-audit sees a vulnerability only once it is in the advisory database.
The weekly Security scan now has a job, *Held back by the MSRV*, that lists every version
`cargo update --dry-run --verbose` reports as needing a newer Rust and keeps one issue
labelled `msrv-held-back` open while there are any, closing it when there are none. It
reports and never fails the scan. On 2026-12-08 nothing was held back. The job's script was
run against a mocked GitHub client in its four states (nothing held back with and without an
open issue, something held back with and without one); `ci_parity.rs` fails if the job
loses its schedule, its query, its permission, or either half of its issue handling.
`COMPATIBILITY.md` and `SECURITY-MODEL.md` describe it.

### Fixed — a cache hit no longer copies the value, and parsed files are bounded in bytes (CODE-15)

Every cache hit cloned the whole value: paging through a parsed spreadsheet copied the
entire table to return fifty rows, on every page. And the only bound on the parsed-files
cache was a count — sixty-four tables, each of up to five million cells — so its worst case
was tens of gigabytes.

- **Values are shared.** A cache stores each value once in an `Arc`, and `get` and
  `get_or_refresh` hand out that `Arc`: a hit costs a reference count. `Cache<T>` no longer
  requires `T: Clone`, so it cannot copy a value at all. The on-disk format is unchanged
  (serde's `rc` feature writes the `Arc` as its value), and INS's persisted catalogues load
  as before.
- **Byte budgets.** `ByteBudget` weighs each value as it is stored, on the blocking pool,
  and the oldest entries go until the rest fit; a value heavier than the whole budget is
  kept alone, so paging through a large table does not re-download it for every page. The
  CKAN servers' parsed tables, the environment ministry's workbooks and the interior
  ministry's pages have 256 MiB each (`presets::PARSED_FILES_BYTES`), and INS dimensions
  128 MiB. `TabularTable::approximate_bytes` and `DimensionElements::approximate_bytes` do
  the weighing; `Cache::held_bytes` reports the total.
- **Ties break in insertion order.** Ages are whole seconds and the map's order is random,
  so of two entries written in the same second the one evicted was a coin flip, and could be
  the entry just written. They now go oldest-written first.
- **Tests.** Two reads of one key return pointer-equal `Arc`s; a budget drops the oldest
  until the rest fit; an oversize value is kept alone and goes when the next arrives;
  same-second entries go in order, over twenty fresh caches; the two weighers grow with what
  they hold, the indicator tree's nested levels included; and each of the four budgeted
  caches is built with its budget. Each guard was run with its line removed, and failed.
- **Documents.** `state-and-cache-policy.md` §4 has a table of every cache's entry and byte
  bounds and says why values are shared; the shared-crates playbook and the policy's own
  documentation say the same. The cache's documentation had two accessors' comments run
  together; they are separated.

### Fixed — what the review of CODE-09 found

An adversarial review of the counters and the stop-answering watcher confirmed fourteen
findings (three more were refuted); all are fixed, each with a test that fails without it.

- **An answer between failures starts the count again.** A 404 or 409 is the portal
  answering, but it left the run where it was, so timeout, 404, timeout, 409, timeout marked
  a portal that had answered twice as one that had stopped. Every failure that came with an
  answer — a 4xx, a refused redirect, a body over its cap — now resets it, as a success does.
- **A portal that only `search` asks is noticed too.** `search` cuts each portal off at
  twenty seconds, long before its client's retries end, so the client never reported it and
  a portal that accepted connections and never answered was searched, and waited for, for
  ever. A portal cut off at the budget is now counted against the same three
  (`PortalRegistry::went_unanswered`); after three searches it is skipped, and the next
  search does not wait for it.
- **A redirect from HTTPS into plain HTTP is refused as itself.** Only the allowlist refusal
  was recovered from `reqwest`'s error, so this one came back as a transport failure: retried
  four more times, reported as an unreachable portal, and counted towards marking it as one
  that had stopped.
- **`upstream_failures` counts the portal failing, not the caller being wrong.** Every
  request that gave up was counted, 404s for ids a model guessed included, so a healthy portal
  read on `/readyz` as a failing one. `HttpError::is_portal_failure` now decides: unreachable,
  server errors or rate limiting past the retries, a refused certificate.
- **`upstream_retries` is documented as what it counts**: retries, not requests — one
  answered on its fourth attempt adds three. The observer's contract says which requests it
  hears (every one that was sent, refused redirects and 4xx included).
- **The stop-answering reason keeps its cause.** "transport failure contacting X after 5
  attempt(s)" did not say whether that was a timeout, a refusal or DNS; the reason now carries
  the causes.
- **The CKAN servers' portal clients are proved to report.** `serve` handed its counters to
  the registry with nothing checking it; the wiring is now a function with a test of its own.
- **A test that could not run on a freshly booted Windows runner.** It stepped `Instant` ten
  minutes into the past, and on Windows `Instant` counts from boot. It failed `main`'s Windows
  leg on b0492eb; it now steps forward instead.

### Added — a long call says it is still working (MCP-09)

Reading a file off a portal can take minutes, and until now a client heard nothing until the
end: one with a request timeout — the TypeScript SDK's default is sixty seconds — gave up on
calls that were working, and one without could not tell a slow portal from a hung server.

- **`notifications/progress` every five seconds**, to a request that carried
  `_meta.progressToken`, until it is answered. `progress` counts the notifications; `message`
  says what the call is doing and for how long, e.g. "downloading and parsing the file (35 s
  so far)". A call that answers sooner sends none. It runs in `tn_mcp_common::dispatch`
  beside the deadline and the cancellation, so every tool of every server has it.
- **Tools name their slow steps** through `tn_mcp_common::progress::phase`: downloading and
  parsing a spreadsheet or workbook, downloading and extracting a PDF, fetching the INS
  catalogue or a dimension, finding the environment ministry's workbooks, reading the
  interior ministry's dataset list and pages. Phases are `&'static str`, so a progress
  message is never built from portal text.
- **Tests.** Over a real client and server, a 1.5 s call with a 200 ms heartbeat reports at
  least three times before its result, with one token, rising progress and the phase the
  tool set; a quick call reports nothing. Without the heartbeat the first test hears none;
  without the phase in scope its message is the generic one.
- **Documents.** `COMPATIBILITY.md` has a section on long calls (progress, cancellation and
  the ten-minute deadline), and the README's troubleshooting table a row for a client that
  gives up after a minute. Cancellation itself was already in place (CODE-07); MCP-09's
  other half needed no change.

### Fixed — the counters move, and a portal that stops answering is noticed (CODE-09, TOOL-09)

Three of the five process-wide counters — `upstream_retries`, `cache_hits`, `cache_misses` —
were published in the shutdown snapshot and had no caller outside their own unit test. The
hit ratio an operator read was always empty and the retry count always zero, against portals
that retry constantly. And a portal that answered its startup check and then stopped stayed
"available" for the life of the process: every call to it waited out its retries, and
`list_portals` said it was up.

- **`tn-http` tells a transport observer about every request it sends** — each retry, each
  answer, each failure that stood — through
  `PortalClientConfig::observer`. `Metrics` is one, counting `upstream_retries` and a new
  `upstream_failures`.
- **`tn-cache` feeds the counters through `Cache::counted_in`.** A lookup answered from a
  fresh entry is a hit; one that waited on a refresh, its own or another caller's, is a miss.
  Stale answers and discarded partial refreshes are counted too, as `cache_stale_served` and
  `cache_incomplete_refreshes`. The environment ministry's discovery now records a page
  listing fewer workbooks than expected as a partial refresh; `record_incomplete` had no
  production caller before.
- **Every server wires all of it.** INS, the two ministry servers and the CKAN servers hand
  their `Metrics` to every HTTP client and every cache they build. The CKAN server's download
  clients, a process-wide `static` that reported to nobody, are now a `Downloads` the server
  owns. A test per server fails if one of its caches or its client does not report into that
  server's own counters; two were checked by removing one wire each.
- **`/readyz` reports them** while the process runs, as `upstream` (`retries`, `failures`)
  and `cache` (`hits`, `misses`, `stale_served`, `incomplete_refreshes`), beside `calls`.
- **A portal that stops answering is marked unavailable.** Each portal's client reports to a
  watcher of its own as well as to the counters. Three requests in a row that fail after
  their retries — timeouts, refused connections, 5xx — with nothing answered between them
  mark the portal unavailable, with the last failure as its reason, and it is checked again
  five minutes later like any other. A 404, a malformed body or an off-allowlist host does not
  count: those came from a portal that answered. Download failures do not count either: a
  download that times out on a large file says nothing about the portal's API.
- **Tests.** `counters_move_when_their_events_happen` drives a real retried request (503,
  then 200, on a local socket) and a cache asked twice into one `Metrics`. Cache tests count a
  miss then a hit, a stale answer and a discarded refresh, and check an uncounted cache moves
  nothing. Registry tests stop a portal after three failures and bring it back on its
  re-check, reset the count on an answer, ignore failures that came from a portal that
  answered, and check that the server's counters hear the portal clients. Each was run with
  the line it guards removed, and failed.
- **The documents.** `OBSERVABILITY.md` now has a table of every counter and what feeds it;
  `DEPLOYMENT.md` describes the `/readyz` counters; the startup runbook describes a portal
  that stops answering; the cache policy names the counter behind its refresh trigger; the
  dependency matrix shows `tn-http` and `tn-cache` depending on `tn-observability`. The
  README's troubleshooting table has a row for a portal that turns unavailable mid-session,
  and its remote-mode section points operators at the `/readyz` counters.

### Fixed — the Windows leg compiles again, and Windows compilation is checked before a push

The test module in `crates/tn-cache/src/disk.rs` held one test, gated to Linux because only
Linux has `/dev/full`. On Windows and macOS the module compiled empty, its `use super::*` was
unused, and CI's `RUSTFLAGS="-D warnings"` made that an error: `main`'s Windows leg failed on
2a740a2 (run 48160702487) after the local gauntlet had passed every step. The module is now
gated as a whole.

The local gauntlet could not have seen it, so `scripts/ci-local.sh` now compiles every target
of the workspace for `x86_64-pc-windows-gnu` under CI's `RUSTFLAGS` whenever that target and a
MinGW C compiler are installed. Without them the step is skipped and the summary names what
is missing; `--windows` makes that a failure. Put back the old gate and the step fails with
the `unused import: super::*` CI reported. `CONTRIBUTING.md`, the README and the
after-pushing runbook say how to install the two tools.

### Fixed — one rate limit per portal, and no client for a refused host (CODE-16)

- **A portal's API calls and file downloads spend from one token bucket.** The bucket lived
  in each HTTP client, and a portal had two clients: the CKAN client and the download client
  for the resource files on the same host. Mixed metadata and file traffic could reach twice
  the rate `rate.rs` measured and recorded for that portal, which is what those
  evidence-based profiles exist to prevent. `PortalClient::for_host` now takes the host's
  bucket from a process-wide map in `tn-http`, so every client built for a host shares it.
  Only allowlisted hosts enter the map, which keeps it as small as the allowlist.
  `PortalClient::with_profile` still gets a bucket of its own, because the characterisation
  harness measures what a host's limit should be and cannot be bound by it.
- **A download from a host off the allowlist is refused before a client is built.** It was
  refused only when the request was sent, after a client had been built and kept for that
  host, so the download-client map grew with every host portal metadata named, refused ones
  included.
- **Tests.** Two clients for one host share a bucket, two hosts do not, a refused host never
  enters the map, and a profile-built client keeps its own; a refused download host gets
  `host_not_allowed` and no client. With the sharing removed, the allowlist gate removed or
  the early refusal removed, the matching test failed.

### Fixed — a failure says why, to the operator and to the model (CODE-10)

A failed call was logged as `tool call failed` and nothing else. The model was told
"transport failure contacting catalogue-data.transport.tn after 5 attempt(s)", which
restates the question, because `thiserror` prints one level and the cause underneath —
"operation timed out", "connection refused" — was dropped. And a retry was a `debug` line,
invisible under the default filter, so a portal that answered on its fourth attempt looked
exactly like one that answered on its first.

- **The failure log carries `kind` and `reason`.** For a tool error, the tag and message
  the model reads; for a protocol error, the JSON-RPC code and message. The reason is cut
  at 300 characters, on a character boundary. A tool error without the family's payload is
  logged as `unstructured` with its text: rmcp 3.12 answers arguments it cannot deserialise
  that way, before any tool of ours runs.
- **The model reads the cause.** A transport failure's message now ends with what caused
  it, for example "transport failure contacting 127.0.0.1 after 1 attempt(s): operation
  timed out". reqwest's own layer is skipped, because it prints the whole request URL with
  its query string, which this family strips from everything a model sees.
- **Retries are logged at `info`**, with host, attempt, delay and error. They are bounded by
  the retry policy, so this cannot flood.
- **A binary that will not start says why.** The five CKAN binaries flattened their startup
  error with `anyhow!("{e}")`, which keeps the top line only, so a remote start without a
  token printed "remote mode configuration" and nothing else. `serve` now returns
  `StartupError` and the binaries take it with `?`, so every cause prints; a test starts the
  real binary without a token and reads its stderr, and failed with the flattening
  restored.
- **Tests.** A real request against a listener that never answers must reach the model with
  "timed out" and without its query string; the old `to_string()` failed the first check,
  and walking reqwest's layer failed the second. Two conformance tests capture what a failed
  call logs over a real MCP pipe, one structured and one not; with the fields removed, both
  failed. Writing the second showed that an older test had misread its own scenario: it
  said a call failed because no portal was configured, when rmcp had refused the argument
  `datagovtn`. Its comment now says what happens.

### Fixed — one crash no longer turns the INS disk cache off for good (CODE-29)

The disk cache's ownership was the lock file's *existence*: created exclusively at open,
deleted on drop. `Drop` does not run when a process is killed — `SIGKILL`, an OOM kill, an
abort — so one crash left `.owner.lock` behind, and every later start of `tn-ins-mcp` found
its `TN_INS_CACHE_DIR` "owned" by a process that no longer existed. It fell back to memory
with a warning, and the catalogue was never persisted again until someone deleted the file
by hand. The policy document promised something louder: that the next start would fail
with an actionable message. Neither was right.

- **Ownership is now an operating-system lock** (`File::try_lock`, stable since Rust 1.89,
  this workspace's MSRV). The kernel releases it when the process ends, however it ends, so
  a crash leaves nothing to clear. A second live process is still refused with
  `CacheError::AlreadyOwned`, whose message no longer tells anyone to delete the file.
- **The lock file is never deleted.** Deleting it on drop would let one process lock the old
  file while another created and locked a new one at the same path, and both would own the
  directory. A clean close empties it instead, so a file that still names a process when the
  lock is taken was left by one that crashed, and that takeover is logged at `info`.
- **Writes are synced and staged separately.** Each write goes to a staging file of its own,
  is synced, and is renamed over the entry; on Unix the directory is synced after it. Two
  writes of one key shared `<key>.json.tmp`, so one could rename the other's file away and
  that write was lost, with a warning. Staging files an interrupted write left behind are
  deleted at open.
- **Tests** (`crates/tn-cache/tests/disk.rs`). One re-runs its own test binary as a child that
  takes the lock, kills it outright, and reopens the directory: refused while the child
  lives, taken over once it is killed. Others cover a lock file left by hand, a clean restart
  that is not called a takeover, 32 concurrent writes of one key that must all persist, and
  stray staging files. With the old ownership restored, the two takeover tests failed; with
  the shared staging name, the concurrent test failed three runs out of three; without the
  cleanup or the emptying, their tests failed.
- **The documents.** `state-and-cache-policy.md` §2, the startup runbook and the INS server
  specification now describe the lock the code takes, including that on Windows the refusal
  cannot name the holder, because the lock blocks reading the file.
- **Upgrading.** A binary from before this change holds no operating-system lock, so an
  upgraded `tn-ins-mcp` started beside a running old one takes the shared directory over.
  Stop every server using a cache directory before starting the upgraded one.
- **A refusal is retried for a second before it is believed.** Windows releases a killed
  process's locks after a delay that depends on system load, so a server restarted right
  after a crash could be refused by the process it replaced and run from memory until its
  next restart. Found by review; Windows-only, and not reproducible here.
- **Found by review afterwards: a failed write was reported as written.** The staging write
  used `tokio::fs::File`, whose `write_all` returns before its background write finishes
  and whose `sync_all` stores that write's error instead of returning it. On a full disk a
  truncated staging file was reported as written and renamed over the complete entry, and
  the directory sync made the loss durable. The write now runs with `std::fs` on the
  blocking pool, where both calls report. A test writes through the same function to
  `/dev/full` (Linux), which fails every write with `ENOSPC`; with tokio's path restored,
  it reported success.
- **A guard that disagreed with its own documentation.** The conformance test that ties every
  `TN_*` variable to README § 10 and `DEPLOYMENT.md` says it scans shipped code only, but it
  walked every `crates/*/tests` except `tn-http`'s, so the test-only `TN_CACHE_TEST_HOLD_DIR`
  above failed it as an undocumented server setting. It now scans each package's `src` as
  shipped and its `tests` as harness, as documented; a variable added to shipped code
  without documentation still fails it.

### Fixed — the CKAN servers answer at once, and a portal that comes back is used again (CODE-08, TOOL-09, DOC-05)

The bundled server awaited every portal's `status_show`, retries included, before it read
its first request. On 2026-11-27, with `catalogue-data.transport.tn` unreachable, as it had
been on most weekly runs since October, the README's own "check it runs" pipeline printed
nothing for 53 s. An MCP client with a shorter `initialize` timeout would give up on a server
that was about to work. And a portal down at startup stayed down for the life of the
process, so a remote deployment started during an outage reported that portal unavailable
for weeks after it came back.

- **Portals are checked in the background.** `initialize`, `tools/list` and `list_portals`
  answer whatever the portals are doing. A portal still on its first check is reported as
  `reachability: connecting`. A call to it waits up to ten seconds for that check, then
  answers `portal_unavailable`, which is retryable, rather than waiting out its retries.
  `list_portals` gives first checks three seconds: long enough for a healthy portal, which
  answers in under two, and short enough for the piped check in `examples/cli`. rmcp 3.12
  drops a call five seconds after its client closes stdin, so with ten seconds that check
  printed nothing.
- **A portal that is down is checked again**, every five minutes on a timer and by the
  first call that needs it once five minutes have passed. One that comes back is logged as
  `portal recovered`, used without a restart, and compared with the capability baseline,
  as it would have been at startup. A portal down for weeks logs one warning, not one
  every five minutes.
- **`list_portals` says when.** Each portal carries `reachability` (`connecting`,
  `available` or `unavailable`) and `checked_at`. Its coverage caveat now separates the
  portals that did not answer from those still connecting, and no longer says "at startup".
- **`/readyz` reads the portals when it is asked**, through a new
  `tn_mcp_remote::PortalReporter`, instead of reporting a list taken once at startup. Each
  portal there also carries `checked_at`.
- **`search` asks every portal at once**, each with 20 s. It asked them one after another,
  so a portal that had stopped answering held every search for its whole retry budget,
  40 to 50 s in the drift log, before the next portal was asked at all. The deep-research
  contract has no field to say which portal was left out, so the log does.
- **The tests.** `servers/tn-opendata-mcp/tests/first_response.rs` starts the real binary
  behind a proxy that accepts every connection and answers none, so every portal is
  blackholed and nothing leaves the machine. `initialize` and `tools/list` answered in
  27 ms; with the old `await` restored, nothing arrived in five seconds and the test
  failed. A second test sends the piped check and closes stdin; it failed with a ten-second
  wait. Eight registry tests and three `list_portals` tests on a paused clock cover the
  rest: a portal down at T0 coming back on the timer, or on a call that is due and not
  before; a call waiting for a check, but only ten seconds; five concurrent calls starting
  one check; a check that panics leaving the portal unavailable rather than `checking` for
  ever; and the observer. Seven were run with the line they guard removed, and failed. A
  test of the helper `search` uses, with one job that never answers, shows it costing
  exactly its budget, 20 s, where asking in turn cost 30. (Until the review below, this
  line said a test showed `search` itself doing so; none did.)
- **The documents.** The startup runbook said per-portal binaries "should exit non-zero";
  they never did, and it now says what they do. README, `examples/cli`, the deployment,
  observability and endpoint references, and the security model no longer say the
  registry is fixed at startup.

Not done here: noticing that a portal which answered has since stopped. It stays
available until it answers again, and its calls fail with the transport's own error. That
needs the HTTP client to report its failures, which is CODE-09's work.

**Found by an adversarial review of this change (2026-12-08), and fixed:**

- **A silent portal was re-checked back to back, and every call to it waited ten
  seconds.** Re-checks were paced from when a check *started*. A portal that accepts
  connections and never answers takes about five minutes a check — five attempts of 60 s —
  so the next check was due the moment one ended, and every call, and every `search`,
  waited the full ten seconds for whichever check was running. Re-checks are now paced from
  when a check *ended*, and a call waits ten seconds only for a portal's first check, three
  seconds (`WAIT_FOR_RECHECK`) for a re-check it started itself, and not at all for one
  someone else started. Each was tested by restoring the old behaviour: paced from the
  start, a portal whose checks take four minutes was checked again within six; waiting for
  every check, a second call waited ten seconds.
- **`search` had no test of its own.** It now has one: four portals on local sockets, three
  of which accept the connection and never answer, and one that serves a recorded
  `package_search` answer. With a 400 ms budget it answered in about 450 ms with the
  answering portal's datasets; asking in turn, it took 1.2 s and failed.
- **A check stopped by a panic left `checked_at` unset and logged nothing.** It now records
  the time, as any ended check does, and warns.
- **Claiming a check is now tested on eight threads at once.** The concurrency test ran on
  one thread, where no check-then-set could interleave; the new one fails against a claim
  that reads and then writes.
- **The binary test passed quietly when the proxy was not used**, and then proved nothing: a
  portal asked directly answers in under two seconds, inside the five allowed. It now fails
  if the blackhole never saw a connection.
- **A process could stay open after its session for the resolver's timeout.** Dropping the
  runtime joins its blocking pool, where portal checks resolve host names, so on a network
  that drops DNS queries the README's piped check printed its answer only 10 to 20 s later.
  The five CKAN binaries now run through `tn_ckan_server::run_binary`, which shuts the
  runtime down with a one-second limit. Not covered by a test: none here can make a
  resolver hang.
- **Documents.** `tn-ckan-client` still said capabilities were detected once at startup;
  `ENDPOINT-REFERENCE.md`'s request counts did not mention the re-check a call can start;
  and `examples/cli` and the README said every entry carries `unavailable_reason`, which a
  portal still `connecting` does not.

### Fixed — callers queued behind a failing refresh no longer each retry the portal (CODE-06)

The cache's single-flight shared only a success. When a refresh failed, each caller queued
behind it took the lock in turn, found the cache still empty and tried the portal again:
five callers made five attempts against a portal that had just refused, each with its own
retries. That is the thundering herd the single-flight exists to prevent, arriving one
caller at a time.

- **A failure is now shared with the callers already waiting for it.** The refresh records
  how it ended before it releases the lock, and a caller that queued before it ended takes
  that failure as its own answer: the last complete value inside its grace period if there
  is one, otherwise the error. The test sends five concurrent callers at a refresh that
  fails, and counts one attempt; with the old cache it counted five.
- **A failure is not cached.** A caller that arrives after the failure ended tries again,
  so a portal that recovers is used at once. The second test proves it.
- **The error type now has to be `Clone + Sync`.** The INS server converts its error to a
  `ToolFailure` inside the refresh, and the environment ministry's server wraps its own in
  an `Arc`; both answer exactly as before.
- **Found by review afterwards.** The environment ministry's server emitted its "page
  redesigned" drift signal where each caller's error was converted, so once a failure was
  shared with every waiting caller, one redesign observed once was counted once per caller.
  It is now emitted inside the refresh, which runs once per fetch of the page. No test
  covers it: the server's client cannot be pointed at a fake page. And the rule that a
  caller arriving after a failure tries again was untestable through the cache's public
  API, so `failed_since` now has a unit test of its own; with its `seen` comparison
  removed, it failed.

### Fixed — a cancelled call no longer cancels the work other callers wait for, or leaks

The adversarial review also read the call handling that landed with 81392d6, which drops a
call's future when its client cancels or its deadline passes. Dropping is new, and four of
the eight findings came from code written when a future always ran to its end. Each fix with
code in it has a test that failed with the defect restored.

- **A dropped call left its cache gate behind for ever.** The single-flight gate was
  released by plain code after the refresh's `await`, which a dropped future never reaches,
  so every caller-chosen key a client abandoned mid-refresh stayed in the map. The release
  is now a guard's `Drop`, which runs on every path, a panic included, and counts its
  holders explicitly rather than reading `Arc::strong_count`.
- **A cancelled caller threw away the refresh everyone else was waiting for.** The refresh
  ran inside the first caller, so cancelling it cancelled the crawl or the parse, and the
  next caller started again from nothing; under a client timeout shorter than the crawl,
  the interior catalogue was never cached. The refresh now runs as a task of its own: a
  caller that stops waiting leaves it to finish and fill the cache, and the callers behind
  it are answered from there.
- **A parse that waited for its slot was started with no time left.** One 30 s deadline
  covered the wait and the parse, so a parse that waited 29.8 s was abandoned after 0.2 s,
  kept its slot for its whole run, and was reported as too costly to read. The wait and the
  parse now have 30 s each.
- **"Try again" beside `retryable: false`.** No slot in time is now marked retryable,
  through a new `ToolFailure::retryable`: the file was never read, and a client that trusts
  the flag gave it up.
- **A cancelled call counted as a protocol error,** logged at `warn` as a failure, which
  the dashboard reads as a broken client. It is now its own outcome, `cancelled`, logged at
  `info`, in the per-tool counters and the health report.
- **INS parsed up to 32 MiB of XML on an async worker.** Its four response parsers, and the
  environment ministry's discovery page, now run through `off_the_workers_keeping`, a form
  of `off_the_workers` for parsers with an error type of their own. The conformance guard
  lists all nine parsers now, and named all five call sites before this change.
- **The deadline's rationale was false for INS,** whose 180 s timeout lets one request
  retry for fifteen minutes. The ten-minute deadline stands; the documents now say it can
  cut an INS request short.
- **The cancellation test could pass without the cancellation.** Its call shared the
  deadline test's one second, so on a loaded machine the deadline could drop it. It now
  has a minute, and it also checks the call is counted as cancelled.

### Security — the PDF guard, reviewed: all eleven findings closed, and parsing charged

The same adversarial review found eleven ways past the PDF guard, ending in the aborts it
exists to prevent. Each is closed. Fifteen tests in `crates/tn-tabular/tests/pdf_hostile.rs`
cover them, and each failed against the guard as it was at c34bc7a: the file was read or
failed some other way, and two of them overflowed the stack. Unit tests in `pdf_guard.rs`
cover the two that need no file (a predictor row past `u128`, a huge `/W` field).

- **Decoding as lopdf decodes.** A PNG predictor's rows, not the raw decoder output, now go
  to the next filter in a chain; a predicted `[Flate Flate]` object stream inflated
  unmeasured before. ASCII85 wraps an overflowing sum and decodes on, as a release build of
  lopdf does, rather than stopping. A predictor row too large for any integer saturates
  instead of panicking. The bytes each decoder reads are charged to the scan's work, so
  three hundred dictionaries over one mebibyte of spaces no longer cost three hundred
  uncharged passes.
- **Encryption decided from dictionaries, not offsets.** An encrypted file is refused when any
  stream could be read as a cross-reference stream or an object stream. The old rule read
  `startxref` as digits from byte 0, and lopdf reads a signed offset counted from the first
  `%PDF-`, so both disguises passed. The old rule also read outline items' `/Prev 1234 0 R` as
  offsets, which refused the 22 MB PDF specification, an encrypted file with classic tables;
  it is now read in full.
- **Parsing charged, not just decoding.** lopdf holds about 120 bytes for a number and over 600
  for an empty array; four megabytes of `[]` became 1.2 GB. The scan now reads every
  cross-reference section as lopdf does, charges each entry, and charges every object an
  entry points to, and every entry of an object stream's index, at measured costs, against a
  new limit, `IngestLimits::max_parsed_bytes` (1 GiB). A table listing one object two hundred
  times is charged two hundred times, because lopdf collects all two hundred before removing
  duplicates. On eight real documents the charge was 17% to 28% over lopdf's measured peak.
- **Cross-reference streams checked.** `/W [0 0 0]` makes lopdf count to `/Size` without
  reading, and a huge `/W` element is allocated before anything is read; both are refused.
- **Chains of stream lengths walked.** `/Length 2 0 R`, where object 2 is compressed in the
  stream being read, made lopdf recurse until the stack overflowed: through an object stream
  it forgets what it is already reading. A cycle, or a chain more than 16 deep, is refused.
- **A page is charged for what reading it holds.** Its content, every form it draws, and every
  character map and Type 1 program its fonts make pdf-extract parse, read by a scanner that
  follows lopdf's content grammar without building it. A form drawn by a seven-byte page was
  not charged before. The limit is now memory, 256 MB, at about 600 bytes per operation,
  which replaces the sixty-fourth of the budget in content bytes below: 4 MiB of `q Q` parses
  to 1.2 GB, and passed that rule, while a 26 MB image costs 26 MB, because lopdf stops at its
  first byte, and was skipped by it. Three real documents had pages wrongly skipped that way.
- **Recursion the guard missed.** A page whose `/Resources` is not a dictionary inherits its
  parent's, as pdf-extract does, so a self-drawing form found there is refused. Font maps
  and Type 1 programs nested more than 64 deep are refused: their parsers recurse once per
  bracket. A character map whose ranges span more than 262,144 codes is refused: its parser
  writes each code out, four billion for `<00000000> <FFFFFFFF>`.

Measured on 38 real PDFs on 2026-12-07 (35 from the national catalog, an arXiv paper, the PDF
specification and a W3C sample): every verdict matched the reader's before this change except
the specification's, now read. The module documentation says what the model does not cover:
CPU time, and `cff-parser`, which pdf-extract runs on Type 1C fonts. The complete answer is a
child process under an address-space limit, an owner decision (#68).

The PDF fuzz target ran ten minutes on the new guard under the same 512 MB limit: 185,477
runs, nothing found, peak 304 MB.

The same sample counted scans: 12 of the 35 catalog PDFs had no text layer, where the
2026-08-03 survey found 1 of 29. Both figures are now stated where the old one was.

### Security — three more ways a small XLSX could exhaust memory, closed

An adversarial review of the containment work found that the XLSX cell cap counted cells and
not bytes. The review used four independent finders, and two skeptics tried to refute each
finding. Each of the three gaps below was confirmed, reproduced in a test, and proved by
restoring it.

- **One shared string in every cell.** A cell naming a shared string costs about 22 bytes in
  the file whatever the string's length. The streaming reader converted each cell through
  calamine's `Data`, which copies the whole string, so 5 million cells naming one 32 KiB string
  would keep 164 GB. Cells are now converted from the reference, cut to the cell cap before
  anything is copied. The text a sheet keeps is charged against the byte budget as it is
  read, and refused as `TextTooLarge` past it. Test: 4,000 such cells under an 8 MiB budget,
  which returned the whole table without the charge.
- **One address repeated.** Every occurrence of a cell was kept until the sheet ended. Cells
  are now keyed by position, so a repeat replaces the earlier value, which is what the old
  dense read showed too.
- **The style table.** calamine copies each style's number format, font, fill and border
  into it when the workbook opens, before any cap here can apply. 100,000 styles naming a
  1 MiB format code is about 100 GB from a 3 MB file. The zip pre-check now measures
  `styles.xml`: the count of `xf` records times the longest run between two `<`, which bounds
  any attribute value. A table past the budget is refused unopened, as
  `StyleTableTooLarge`. Test: 10,000 styles naming a 64 KiB format under 8 MiB, which opened
  without the check.

Two regressions from the streaming reader are fixed with them. Rows were padded from column A
rather than from the first occupied column, so a table at D1 gained three empty leading
columns. A row written out of order above the first row seen was dropped. Both have tests
that fail on the old framing. XLS has the same per-cell copying: calamine copies a shared
string into each cell and decodes a shared formula into each cell that uses it, while it
opens the file. That is not bounded yet, and `KNOWN-LIMITATIONS.md` and `SECURITY-MODEL.md`
now say so.

### Security — a PDF page too large to parse is skipped instead of parsed into gigabytes

Fuzzing led here, though not by finding a crash. The PDF target kept passing its 512 MB
ceiling, and the cause was AddressSanitizer's quarantine (below), not this code. Measuring the
real cost of a large page in a release build, to rule that out, found a real problem. The
decompression budget bounds the bytes a page's content inflates to, not what parsing them
costs. pdf-extract turns content into operations, each a heap object. A page of text operators
inflating to 16 MiB peaked at 861 MB, and one of 30 MiB at 1.6 GB, about 53 times the content.
The 256 MB budget would have let one page cost about 13 GB.

So each page may now use a sixty-fourth of the budget: 4 MiB by default, where a page just
under it peaks at 221 MB. A page past that is not refused. It is **skipped**: it comes back
empty in its place, `PdfText::skipped_pages` names it, and `read_pdf_resource` says so in a
`partial_coverage` caveat. Text pages are tens of kilobytes, so the pages this catches are
maps and engraved drawings, and the rest of the report is still read. A 16 MiB page is now
skipped in 4 ms with no rise in memory. A document whose every page is skipped is refused
with that reason, rather than misreported as a scan. A page's size counts repeated
references, so one stream listed 64 times is charged 64 times. The tests were run with the
share set to 1 and with repeats counted once, and fail both ways. Superseded the same day by
a limit in memory rather than content bytes, above.

### Added — fuzz targets for every parser of portal files and pages (SEC-20, CODE-12)

`fuzz/` is a cargo-fuzz crate outside the main workspace, so the release build, the dependency
policy and the MSRV check never see it. It has six targets: XLSX, XLS and CSV through
`tn_tabular::parse`, the PDF reader, the INS portal's XML parsers, and the interior ministry's
HTML parsers. CKAN's JSON, read by `serde_json`, has none. The corpus is seeded from the
recorded portal files and from `fuzz/seeds/`, the audit's reproductions. Those are the far-cell
and sparse XLSX, the 596-byte panic PDF, a 16 MiB flate bomb, a form that draws itself, and a
French and Arabic text PDF. A finding is an abort, a timeout, memory past the limit, or a
panic in this repository's own code. A dependency's panic is not a finding: the servers
already contain it, and so does `fuzz/src/lib.rs`, whose `contained` every target calls. `.github/workflows/fuzz.yml`
runs each target for ten minutes every Sunday on a dated nightly. Locally on 2026-12-07 each
target ran ten minutes under a 512 MB limit and found nothing. The runs were XLSX 996,619, XLS
2,346,453, CSV 147,315, INS XML 55,272, interior HTML 5,017, and PDF 142,839 on the code with
the page skipping above.

Two settings were learned by tripping the memory limit on bookkeeping. cargo-fuzz builds
with AddressSanitizer, whose default 256 MB quarantine of freed memory made one pass over the
PDF corpus peak at 574 MB. At zero quarantine it peaked at 86 MB, and no single input passed
74 MB. The workflow sets 32 MB. The fuzz limits are also the shipped ones divided by eight, so
crossing 512 MB means an input cost about sixteen times its budget rather than that it was
large and legal.

### Fixed — parsing no longer holds the async workers, and a call stops when cancelled or too slow (SEC-08, CODE-03, CODE-07)

Every parser this family runs on portal bytes is synchronous: calamine, csv, lopdf, pdf-extract
and scraper. Each ran inline in an `async fn` and held a Tokio worker for the whole parse. In a
release build the audit measured 3.04 s for its sparse workbook and 3.49 s for a 1.5 MB PDF.
The five call sites that parse portal files or pages per call now go through
`tn_mcp_common::off_the_workers`: the two spreadsheet reads, the PDF read, and the interior
ministry's listing and dataset pages. It runs the parse on the blocking pool with at most
two at a time. It answers `budget_exceeded` after 30 s waiting for a slot, or 30 s parsing (two
separate deadlines since the review below; one shared deadline started late parses with no
time left). A parser panic becomes `unsupported_resource`. A thread cannot be killed, so an
abandoned parse keeps its slot until it actually ends. That bounds how many can pile up, and
the documents now say so. A guard in `one_implementation.rs` fails if any of those parsers is
called outside the helper. Unwrapping the interior listing call makes it name the line. The
environment ministry's single discovery page is still parsed inline in the client layer: it
is one fixed page, not a file chosen by the caller.

`dispatch` now races each call against the client's cancellation and a deadline, and drops
the loser. rmcp cancels a request's token when the client sends `notifications/cancelled`,
but it never drops the handler. Until now a cancelled call ran to its end, downloads and
parses included, for a client that had gone. The deadline, `TOOL_DEADLINE`, is ten minutes, a
backstop rather than a promise. Most portal requests may take five minutes under the retry
policy (five attempts of up to 60 s); INS, at 180 s an attempt, may take fifteen, and the
deadline cuts it short. The value a client can rely on is an owner decision (#68). A call past the deadline
is a `portal_unavailable` tool error the model can read.

Each new test was run with the defect restored. In `tn-mcp-common`, a 10 ms timer on a
one-worker runtime fires on time while a 1.5 s parse runs, and took 1.50 s with the parse on
the async worker. Slow parses are abandoned, a panic returns its slot, and an abandoned parse
holds its slot until it stops. In `instrumentation.rs`, the test server uses a one-second
deadline. A ten-second call is answered as too slow, after 10.0 s with the deadline arm
disabled. A call the client abandons at 200 ms is dropped well inside the deadline, and kept
running with the cancellation arm disabled.

### Security — a PDF can no longer abort the server (SEC-02, CODE-02, CODE-20)

`read_pdf_resource` handed the bytes to pdf-extract, which hands them to lopdf. lopdf inflates
streams with no limit, and it does so before a page is read. It inflates the cross-reference
stream while it parses the xref, and every object stream while it loads. The page and
character caps applied to the parser's output. `SECURITY-MODEL.md` and `deny.toml` said they
applied before the parser, which was false. The audit's PDF of about 1 MB asked for 1 GiB and
aborted the process. A 638-byte PDF panicked inside pdf-extract.

A PDF is now measured before the parser sees it. A new module, `pdf_guard`, decodes every
stream from the raw bytes, as lopdf would decode it, into a sink that stops at the 256 MB
budget. That covers Flate with lopdf's raw-deflate fallback, LZW, ASCII85, chains of them, and
the PNG predictor's row allocation. The scan finds each stream's dictionary with a small
tokenizer that follows lopdf's rules for strings, comments and `#`-escaped names. Every `obj`
keyword is parsed forward on its own, so a decoy cannot throw the scan out of step. After
loading, each page is charged for the content lopdf joins for it, so a stream listed a
thousand times costs a thousand times. A panic inside the parser is caught and becomes
`Malformed`. A budget refusal reaches the model as `budget_exceeded`.

Encryption needed a decision. lopdf 0.42 decrypts with the empty password while it loads. In
the same step it inflates every object stream a cross-reference stream points into, with no
hook in between, and until then the bytes are ciphertext. So an encrypted PDF indexed by a
cross-reference stream is now refused unread (`PdfError::EncryptedObjectStreams`). An
encrypted PDF with a classic `xref` table is still read, and every stream is measured after
decryption. How many portal PDFs fall in the refused group is not measured. `pdf_survey` now
prints the reader's verdict for each file so the next live run counts them.

Testing found an abort the audit had not. pdf-extract recurses into form XObjects and up
`/Parent` and guards neither, so a form that draws itself overflowed the stack. A stack
overflow aborts the process: it is not a panic, and nothing catches it. The page tree and the
forms each page draws are now walked first, and a loop or nesting deeper than 32 is refused.

The repository had no PDF at all (CODE-20). `crates/tn-tabular/tests/pdf.rs` and `crates/tn-tabular/tests/pdf_hostile.rs` build
every document in memory with lopdf, so each fixture is visible in source. The text cases are
French in WinAnsi and Arabic through a Type0 font with a ToUnicode map, plus a scan, a
2-character stamp on a scan, and the page cap. The hostile cases are the panic, Flate,
object-stream, cross-reference-stream and ASCII85-around-Flate bombs, one stream listed 64
times, an encrypted bomb, the encrypted cross-reference-stream refusal, and four loops. The
controls must still read: an encrypted classic file, a modern file with object and
cross-reference streams, and forms nested three deep. Run against the old path, every hostile
test fails. The four loop tests each abort their process, run one at a time. The 1 GiB bomb
is built in milliseconds by repeating one sync-flushed deflate block, because compressing
300 MiB took 19 seconds in a debug build. The file is 1,063,402 bytes, and refusing it
leaves peak resident memory where it was: 8.3 MB before and after (debug build), because the
scan counts what it decodes and keeps none of it. It takes 24 ms in a release build. The test
asserts the audit's threshold, under 300 MB.

`lopdf`, `flate2` and `weezl` become direct dependencies of `tn-tabular`. All three were already
in `Cargo.lock` through pdf-extract, and the lockfile gains three edges and no new crate. CPU
time is not bounded by this change: pdf-extract decodes a form again each time it is drawn.
The next entry bounds it for the caller.

### Fixed — a tool that panics is answered instead of abandoned (CODE-05)

A panic inside a tool unwound out of the request's task, and nothing answered the request. The
client waited for ever, and no metric moved, because the counters are updated after the call
returns. This family's lints deny `panic` and `unwrap` in its own code, but the parsers it runs
on portal files are dependencies, and they panic on hostile input: a 638-byte PDF panics inside
pdf-extract. `tn_mcp_common::dispatch` now catches the unwind for every tool in every server.
It answers with an `internal` error naming the tool, counts it as a protocol error, and logs the
panic message at `error`. The message is not sent to the caller, because it can quote the file
being parsed. `a_panicking_tool_is_answered_and_counted` drives a real client against a tool
that panics. It gets an answer within a second, the counter moves, and the same connection
serves the next call. Without the catch, the test times out. `tn-mcp-common` gains a
dependency on `futures`, which the workspace already used.

### Security — a `Retry-After` date can no longer pin a thread for hours (CODE-04)

A 429's `Retry-After` may be an HTTP date, and the conversion to seconds summed the days of
every year from 1970 to the one the server wrote. The year is the server's to choose:
`Wed, 21 Oct 99999999999999 07:28:00 GMT` was about 10^14 iterations on a Tokio worker, from
one response. The test for it did not finish in 30 seconds on the old code. The year is now
held to RFC 9110's four digits (1970 to 9999), and the day count is closed-form
(Hinnant's `days_from_civil`), checked against counting on every first of the month from 1970
to 2400. The same change stops `31 Feb` and `29 Feb 2026` being accepted as dates. Before,
any day up to 31 passed in any month, and the wait was computed from a date the portal never
wrote.

### Security — a 1.5 KB workbook no longer aborts the server (SEC-01, CODE-01)

XLSX sheets were read with calamine's `worksheet_range`, which allocates the dense bounding
box of every cell a sheet names before any cap here applies. A 1,531-byte workbook holding
`A1` and `XFD1048576` asked for 512 GiB and aborted the process. That reproduced on calamine
0.36.1 and on 0.38.0, so no upgrade fixed it. XLSX is now streamed cell by cell
(`worksheet_cells_reader`) and kept sparse. Cells past the column cap and rows past the row
budget are never stored, and the kept region is expanded only if its area fits the new
`IngestLimits::max_cells`: 5 million cells, 120 MB at 24 bytes a cell. Otherwise the sheet is
refused as `TabularError::SheetTooSparse`, which reaches the model as a `budget_exceeded` tool
error that names the sheet and its span. The audit's two reproductions are now tests. The
far-cell file parses as the one cell inside the caps, and reports the dropped column. `A1` plus
`SR100000`, which cost 2.7 GB through the old path, is refused at once. Both fail on the old
path.

Legacy XLS has no streaming reader: calamine expands every sheet when the file is opened, and
its own ceiling is 100 million cells. XLS is now opened with `max_cells` passed down, and a
workbook past it is refused as the new `TabularError::WorkbookTooLarge`.
`fixtures/far-cell.xls`, 5,632 bytes with `A1`, `A2` and `IV65536`, cost the whole
65,536 × 256 grid before; it is now refused at open, and parses when the cap admits it.

The cap also refuses a genuine table larger than 5 million cells (100,000 rows and a header,
50 columns wide, is 5,000,050). `KNOWN-LIMITATIONS.md` records that, and the tool error tells
the model to give the user the download URL. A failing tabular test now prints the table's
size instead of the table, after one break-it run printed 64 MB.

### Documentation — what was flagged, what reached this code, and what closed it (SEC-07)

`SECURITY-MODEL.md` gains *Advisories closed on 2026-12-07*: all 31, by crate, with the audit's
reachability verdict and the version that closed each. The reachable ones were calamine on the
XLS path, rmcp's tool-schema cache in remote mode, and rustls-webpki where the host trust store
still carries the distrusted roots. On 2026-12-07 the Security scan ran green on a real runner
for the first time since September: run 47822272981, with cargo-audit, cargo-deny and the SBOM
all passing. A `Cargo.toml` comment that said all three rmcp advisories reached this family is
corrected to the one the audit showed, and the upgrade entry below now gives the zip count from
the database (eight).

### Fixed — the drift report called a portal unreachable when it had answered (CI-04, TOOL-01)

`portal-drift.yml` found unreachable hosts by grepping its log for `contacting <host>` or
`from <host>`. The `from` half matched the *success* caveat
`Fetched from www.openculture.gov.tn over plain HTTP`, so openculture was reported unreachable
on runs where all nine of its pinned resources validated, and #66 was opened on it. Two other
messages that mean "the host answered", a response over the size cap and a page that was not
UTF-8, would have produced the same false report. The extraction is now
`scripts/drift-unreachable.sh`, which counts only `transport failure contacting <host>`.
`tests/conformance/tests/drift_report.rs` runs it against a fixture log holding every one of
those line shapes, under the BSD shim as well, and checks that the workflow calls the script.
Restoring the old pattern reports four hosts where one was unreachable.

### Added — guards that keep the closed advisories closed (SEC-06, SEC-19, CODE-21)

`tests/conformance/tests/security_floors.rs` fails `cargo test` if `Cargo.lock` goes back
below the first release that fixed any of the 31 advisories closed on 2026-12-07. Each floor
is the advisory's own `patched` bound from the RustSec database. The test also fails if
`chrono` or `webpki-roots` comes back, and `deny.toml` now bans `chrono` outright. A lockfile
regression fails the commit that makes it, not a weekly scan. The same file checks that both
scanners accept the same advisories, and that `SECURITY-MODEL.md` argues each one. That check
found a drift the moment it ran: cargo-deny's default `unmaintained` scope is direct
dependencies only, so it had never examined the accepted `ttf-parser` notice two levels down
and reported the acceptance as "advisory-not-detected". `deny.toml` now reads the whole tree
for unmaintained and unsound crates, as `cargo audit --deny warnings` does, and the acceptance
carries its reason in a structured `{ id, reason }` entry. `cargo deny check` passes all four
checks with no advisory warnings.

### Added — Dependabot for Cargo and GitHub Actions (SEC-14, CI-20)

Twenty-eight advisories with published fixes accumulated from September to December, and no
update was ever proposed. `.github/dependabot.yml` now opens weekly pull requests for both
ecosystems, with minor and patch bumps grouped into one. Dependabot does not read
`rust-version`, so a bump that needs a newer compiler fails the MSRV job, and that failure
means a decision, not a fix. Dependabot *alerts* are a repository setting only the owner can
enable (owner decision 4 in #68). README § 12 now answers whether dependencies are checked.

### Added — a failing Security scan files an issue (CI-03, ISS-01)

The scan failed on every run that reached a runner from 2026-09-02, and nothing alerted for
seven weeks: a scheduled failure notifies only whoever's settings say so. A new `report` job
runs after the three scan jobs, whatever they concluded, outside pull requests. On failure it
opens one issue labelled `security-scan`, or comments on the open one, naming the failed jobs
and the advisory IDs cargo-audit printed. On success it closes the issue. `ci_parity.rs` fails
if the job loses `always()`, its `issues: write` permission, its wait on all three jobs, or
either half of open-and-close.

### Security — MSRV 1.88 → 1.89, to take calamine's fix for RUSTSEC-2026-0628

RUSTSEC-2026-0628 (high, 7.5; published 2026-11-24) is a denial of service in calamine's XLS,
XLSB and ODS record parsers: crafted files cause panics and unbounded allocations. Those parsers
read spreadsheets that government portals serve, the untrusted input this project exists for.
It is fixed in calamine 0.39, which requires Rust 1.89. The workspace MSRV moves to 1.89, and
calamine to 0.40. The alternative was an advisory ignore, which this repository does not use
for vulnerabilities, and since no release has ever been published, no user builds with 1.88.
`cargo audit --deny warnings` now reports **nothing**, for the first time since September, and
`cargo deny check advisories bans licenses sources` passes all four. Both were run locally
before this commit. The rationale and the rule for future raises are in a new
`COMPATIBILITY.md` section, *Minimum supported Rust version*. The CI job, `CONTRIBUTING.md` and
the README name 1.89. This was owner decision 30 in #68 (keep 1.88 or move), taken here because
a security fix forced it.

### Fixed — a third BSD difference: `sed` brace groups

With awk and `wc` fixed, the next macOS run (47819726393) reached a step that had never run
on macOS: the generator's purpose-line extraction, `sed -n '2,12{/^# ./{s/^# //;p;q;}}'`. BSD
sed wants a `;` between the two closing braces and refused the GNU spelling ("extra characters
at the end of } command"). Unlike BWK awk, BSD sed has no Linux package to test against, so the
line is awk now, which the BSD shim does cover. `derived_docs.rs` fails on any `sed` brace
group in `scripts/`. The check reads only the quoted script of a real `sed` word, so `parsed`,
`${BASH_SOURCE[0]}` and a BRE interval `\{0,1\}` are not flagged. Restoring the old line fails
it.

### Security — the dependency upgrade the Security scan had asked for since September (SEC-03 to SEC-07, MCP-01, CODE-21)

The Security scan failed on every real-runner run from 2026-09-02, reporting 28
vulnerabilities and 2 denied warnings. Nothing alerted, so nobody acted. Against the advisory
database of 2026-12-07 the old lockfile reports 31 vulnerabilities and 3 denied warnings,
including two serde_json IDs and a second calamine one published since the audit. After this
upgrade `cargo audit --deny warnings` reports one, calamine RUSTSEC-2026-0628, which needs
calamine 0.39, which needs Rust 1.89; that is the next entry.

- **rmcp 3.1 → 3.12.1.** Closes RUSTSEC-2026-0457, -0461 and -0462, including the unbounded
  tool-schema cache that remote mode exposed. 3.12 also makes `chrono` optional, so the
  unmaintained `chrono` (RUSTSEC-2026-0543) leaves the tree. `ServerInfo` and `ClientInfo`
  are now `ServerConfig` and `ClientConfig`.
- **calamine 0.36 → 0.38, zip 8 → 9.** Closes RUSTSEC-2026-0436 (a CFB/OLE2 panic and
  unbounded allocation on the XLS path) and the eight zip IDs. zip 9 now checks each entry
  against its declared size, so an archive lying about its size is stopped there, before this
  crate's own budget is reached. Both defences remain, and the test accepts either refusal,
  provided it is about size.
- **`cargo update`**, MSRV-aware, so every version builds on 1.88. rustls 0.23.48 and
  rustls-webpki 0.103.17 close the TLS-stack IDs; url, tokio and the rest move within semver.
- **`webpki-roots` removed.** It was declared and never used.
- **One TLS provider.** rustls 0.23.48 deprecated `ring::default_provider` (no post-quantum key
  exchange). The pinned-TunTrust client now uses aws-lc-rs, the provider reqwest already used
  for every other host, and `ring` is no longer compiled.

The upgrade also changed what the protocol tests could prove. rmcp 3.2 answers an
`initialize` that asks for `2026-07-28` at `2025-11-25`, because the stateless revision has no
`initialize`. The client harness now connects the way a real client of each revision does:
`initialize` up to `2025-11-25`, and `server/discover` at `2026-07-28`. `client_simulation.rs`
now runs its whole suite at four revisions, including the first wire-level test of the
stateless one. `identity.rs` asserts the pin rather than its difference from rmcp's `LATEST`,
which is now the same version. The README, `COMPATIBILITY.md`, `ARCHITECTURE.md` and the
handbook name the new versions.

### Fixed — Windows checked the tree out as CRLF and printed paths with backslashes (CODE-14)

With `--no-fail-fast`, the Windows leg reported every failure at once (run 47817485695): 67 of
74 test binaries passed, and nine tests failed across seven, for two causes. There was no
`.gitattributes`, so the checkout converted to CRLF, and the suites that parse this
repository's own files (`ci.yml`'s jobs, `release.yml`'s jobs, a derived document compared
byte for byte) found nothing to parse. `.gitattributes` now stores and checks out every text
file as LF. Recorded portal fixtures are exempt, because they are evidence and eleven of them
have the portal's own mixed line endings; `git add --renormalize` changes no file. Four ledger
checks also compared `crates\…` against ledgers written as `crates/…`.
`tn_conformance::relative()` now gives `/`-separated paths on every platform, and those suites
use it.

### Fixed — BSD `wc` padding broke the derived-docs generator on macOS

With the awk fix in place, the next macOS run (47817485695) failed in `derived_docs` on a
second BSD difference. `wc -l` on macOS prints `      20`, not `20`. The padded count went
into a `name:count` pair, `wc -w` then counted it as two words, so the single binary sharing
a dependency set read as two and the tool-count table refused to render. Other counts in the
same script already stripped the padding; these three did not. They are counted in awk and by
the shell now, and `package-release.sh` strips its one remaining `wc -l`. The shared test shim
became `tn_conformance::bsd_tools_path()`, BWK awk plus a `wc` that pads as BSD's does, and
`ci-local.sh --bwk-awk` became `--bsd-tools`. Restoring the old script under the shim
reproduces the macOS runner's exact message on Linux.

### Fixed — five documents and a test said there were no runners, seven weeks after they returned (DOC-01, CI-16, ISS-02)

The README banner, `RELEASE.md` (twice), `tag.yml` and `KNOWN-LIMITATIONS.md` said no
Actions runner had been allocated since 2026-09-14. Runners came back on 2026-10-05 and have
run every week since, and `archive_readme.rs` held the README and `RELEASE.md` to the same
false date. Availability changed four times in three months, and every dated sentence about it
went false, so the documents no longer state it. The README banner points at #55 and the
roadmap instead. `after-pushing.md` keeps the dated history, including the second recovery and
the seven weeks nobody noticed it. `KNOWN-LIMITATIONS.md` records what nine weekly drift runs
actually show. The date-agreement test is replaced by one that fails if any of these documents
says, in the present tense, that the repository has no runners; restoring the old README
sentence fails it.

### Added — `scripts/ci-local.sh`: what CI runs, run here

It parses `ci.yml` and `docs-check.yml` and runs every `run:` step locally, job by job, under
the workflows' own `env:`. That includes the three *Safety guards* greps, which no documented
command ran. It reports each step and carries on past a failure. It keeps no list of its own,
because the failure it exists to prevent is a copy that stopped matching: twice, a local
gauntlet reported green on a tree CI failed. `--job` runs one job, `--list` prints the steps,
and `--bwk-awk` runs under the awk macOS ships. `ci_parity.rs` fails if it stops finding a
step `ci.yml` runs (proved by teaching its parser to skip the MSRV step). Its first full run
caught a clippy lint in the commit before it, before anything was pushed. README § 14 and
`CONTRIBUTING.md` now point at it; README § 14 previously listed a weaker set of commands than
CI runs.

### Fixed — the job named *MSRV (1.88)* compiled with 1.94 (CI-14, CODE-13)

It installed 1.88 and then ran plain `cargo check`, and rustup gives `rust-toolchain.toml`
(pinned to 1.94, the build toolchain) precedence over the toolchain the action installs. So
the MSRV had never been checked in CI, and `ci_parity.rs` compared the text of the command
and certified it. The job, and the documented gauntlet, now run
`cargo +1.88 check --workspace --all-features --locked`. Nothing overrides a toolchain named
on the command. A new test reads `rust-version` from `Cargo.toml` and fails unless the MSRV
job's check selects exactly that toolchain. The workspace was checked with 1.88 locally before
this commit, so this is the first time the MSRV has actually been verified.

### Fixed — two scripts behaved differently under the awk macOS ships (AUD-02)

`regenerate-inventories.sh` passed each rendered region to awk with `-v`. The BWK awk that
macOS ships as `/usr/bin/awk` refuses a `-v` value containing a newline, so every macOS CI
run of `derived_docs` failed (job 140757115691), and `--check` told a Mac user that two
current documents were stale. `check-release-tag.sh` had the quieter version of the same
defect: `-v` escape-processes its value, BWK awk turns `\.` into `.`, and the dots in the
version became wildcards on macOS, so `0.7.0` matched a `## v0x7x0` heading there and
nowhere else. Both values now go through `ENVIRON`, which every POSIX awk reads verbatim.
New tests run both scripts under BWK awk wherever it is installed (`original-awk` on Linux),
so the class fails locally before a macOS runner sees it; reverting either script makes its
test fail with the runner's own message.

### Fixed — a safety-guard step matched its own test, and Windows ran no shell script (CI-01, AUD-03)

`ci.yml`'s *No datastore_search_sql* step grepped every `.rs` file, including
`read_only.rs`, which names the action on purpose because it is the list. It failed the
first CI run on `main` in months (run 46073930763). The 2026-09-17 fix for the identical TLS
self-match had replayed one of the three steps. The step now skips `read_only.rs`, as its
Rust twin and the write-operation step do, and all three greps skip `target/`, as the Rust
twins do. `read_only.rs` now runs **every** step of the *Safety guards* job against the tree
with bash, so a step that matches the repository's own guards fails `cargo test` locally,
before a runner sees it. Restoring the old step reproduces CI's failure exactly.

Five conformance suites ran their scripts with a bare `bash` and passed them canonicalised
paths. On Windows, `std::process::Command` searches the system directory before `PATH`, so
the bare name can resolve to the WSL launcher, and `canonicalize` yields `\\?\C:\…` paths
that Git Bash cannot open. On 2026-11-27 every `archive_readme` test that ran a script failed
on Windows with an empty stderr. `tn_conformance::bash()` now finds Git Bash (or `TN_BASH`),
`tn_conformance::posix_path` converts the paths, and a guard fails on any new bare call.

### Fixed — a red CI leg reported its first failure and hid the rest (AUD-04)

`ci.yml` ran `cargo test` without `--no-fail-fast`, so cargo stopped at the first test binary
that failed. On the first CI verdict on `main` in months (run 46073930763), macOS started 24
of the 54 test binaries Ubuntu ran and Windows 17. Each leg named one failure, and what the
rest would have said on those platforms was unknown. Both `cargo test` steps, and the
documented gauntlet, now carry the flag. `ci_parity.rs` fails if either step loses it; the
existing parity test already fails if the document does.

### Added — a whole-repository audit, and the roadmap built from it

`docs/07-reference/AUDIT-2026-11-27.md` records a read-only audit of the tree as it stands at
`f2901cd`: seven dimensions examined in parallel (security and supply chain; CI and release;
MCP protocol and distribution; tool surface and portal reality; code and tests; documentation;
issue hygiene), plus what was found while re-checking them by hand. Each of its findings
cites a file and line, a command and its output, or a workflow run, and each is assigned to
exactly one roadmap milestone, M7 to M21, tracked as GitHub issues #69 to #83 under the
roadmap tracker #67.

It is recorded here because what it found is not a backlog of polish. The Security scan has
failed on every real-runner run since 2026-09-02 and nothing alerted; `main` has had no CI
verdict since 2026-08-06; the first CI run will fail on a safety-guard step that matches its
own conformance test; a 1,531-byte workbook aborts a server process; and half of the drift
report's "unreachable" entries were a regex matching a success message. None of that is fixed
by this entry — it is the record the fixes will cite.

Two parts did not complete and the document says so: the state-of-the-art comparison, and an
automated adversarial pass over the findings, both stopped by usage limits. Every claim the
roadmap issues state as fact was re-checked by hand instead, and the document lists those
checks. Files the findings propose but that do not exist yet are written as new files with
their destination, so the path guards keep meaning what they say.

The audit's own commit then got the first CI verdict on `main` since 2026-08-06, run
46073930763, with real runners on every job, and the document now records it. The predicted
safety-guard failure happened. So did two failures nobody predicted, because they cannot
happen on Linux. On macOS, the derived-docs generator passes a multi-line region through
`awk -v`, which the BWK awk macOS ships refuses (AUD-02). On Windows, five conformance test
files run `bash` by bare name and get nothing back (AUD-03). Neither leg's verdict is complete:
`cargo test` stops at the first failing test binary, so macOS started 24 of the 54 that Ubuntu
ran and Windows 17 (AUD-04). All three are M7 work. The Security scan on the same commit
reports the same 28 vulnerabilities as the week before.

### Fixed — CI was red on every commit of 2026-09-03, on the merits, for two weeks

The runners came back on 2026-09-03 and nothing noticed, so nothing read what they returned.
**CI failed on all three platforms and stayed red.** `Format`,
`Clippy`, `MSRV` and `Rustdoc` passed; `Test (ubuntu/macos/windows)` failed at
`cargo test --workspace --all-targets`, `Safety guards` failed at its TLS step, and
`Security scan` failed `cargo audit --deny warnings`. Three separate defects, each with a
cause worth writing down:

- **Dead fields under CI's feature set.** `Target::portal` and `Target::probe` in
  `portal_characterisation.rs` were read only inside `#[cfg(feature = "live-tests")]`. CI does
  not pass `--all-features`, so both compiled out, the fields became dead, and `-D warnings`
  made that an error. The repair is not an `allow`: two tests now read the fields and check
  something worth checking — that each probe URL addresses the host its measuring client is
  built for, and that naming one portal in `TN_CHARACTERISE_PORTALS` selects exactly one.
- **A guard whose own source matched the pattern it greps for.** `read_only.rs` stored the
  forbidden TLS shapes as whole string literals, so the workflow's grep found four lines in
  it — three needles and the sentence explaining the fourth. The literals are split with
  `concat!` now, which removed the reason the guard skipped its own file, which closed a hole:
  a bypass written into the conformance suite was the one place it did not look.
- **Two advisories in the lockfile.** `h2` 0.4.15 → 0.4.19, past RUSTSEC-2026-0258, and
  `chacha20` 0.10.1 → 0.10.2, off a yanked release. Both transitive; neither tool runs
  locally, which is why `after-pushing.md` says to read the workflow result.

**The reason none of it was seen is a fourth defect, and the worst of them.**
`docs/06-runbooks/after-pushing.md` opens by saying to read the workflow result for the commit
you just pushed. It was added that morning, second of the twelve commits, and not followed for
any of them — the exact failure it was written about, in the session that wrote it.

### Added — a TLS guard that reads comments, because the workflow's does

`no_code_in_this_family_bypasses_tls_verification` exempts documentation, on the argument its
twin states outright: the difference between doing the thing and explaining why the thing is
not done. A grep has no such argument. The two guards therefore disagreed about exactly one
category of line, and that category is where the failure lived — one of the four matching lines
was a doc comment.

`no_rust_file_spells_a_pattern_the_workflows_tls_step_greps_for` scans every `.rs` file with no
comment exemption and no file exemption, comparing whitespace-stripped lines so the workflow's
`[[:space:]]` classes are honoured. It caught its own explanatory sentence on its first run —
writing *about* a banned shape reproduces it, which this repository keeps rediscovering.

### Added — the local gauntlet is now the one CI runs, and a guard holds it there

The commands in `CONTRIBUTING.md` were weaker than the workflow in two ways that both mattered.
`ci.yml` sets `RUSTFLAGS: "-D warnings"` for every job and the document set no flags; `ci.yml`
runs `cargo test --workspace --all-targets` and the document said `cargo test --workspace`,
which compiles the same source without the test targets CI builds. A tree that fails CI passed
the documented gauntlet, which is how twelve commits were reported green. A third gap was
quieter: `cargo test --workspace --doc` runs in CI and had never been run here at all.

`tests/conformance/tests/ci_parity.rs` extracts every `cargo` invocation from `ci.yml` and
fails if `CONTRIBUTING.md` does not carry it, and separately checks that the document names
the `RUSTFLAGS` value the workflow sets. Nothing is copied into the test — a third copy is
exactly what cannot catch the workflow moving. Proved three ways before being trusted: by
deleting a documented command, by deleting the flag, and by adding a step to `ci.yml` that
nothing documented.

The list is seven commands rather than eight, for a reason found while checking it:
`check-docs.sh` runs `regenerate-inventories.sh --check` itself, so listing both was one
command counted twice.

### Changed — five documents said runners had been absent since 2026-08-06

They came back on 2026-09-03. Every push that day got a real run — real `runner_id`s, full
step lists, a CI run of twelve minutes and forty-three seconds — the last job to reach a runner
ran on 2026-09-07, and by the scheduled scans of 2026-09-14 they were gone again, finishing in
three seconds with `runner_id: 0` and no steps at all. `README.md`, `CONTRIBUTING.md`,
`RELEASE.md`, `after-pushing.md` and `tag.yml` all still asserted the four-week-old state, and
nothing in the tree could have noticed otherwise.

They now record the measured history. Two claims changed meaning rather than just dates:

- The README banner said a red Actions tab *"says nothing about the code"*. That was true of
  jobs that never started and false of the ones that ran; here it has meant both, a month
  apart, and the banner now says which is which and how to tell.
- `RELEASE.md` and `tag.yml` attributed `tag.yml` never having executed to the runner
  shortage. It was also never dispatched during the days runners were available, so that is
  no longer the whole reason.

`after-pushing.md` gains the harder half of its own advice: it already said to ask whether a
red job ran at all, and now says to ask the opposite question too, with the 2026-09-07
`Security scan` — runner `1000005008`, nine steps, a genuine `cargo audit` finding — as the
control for what a job that really ran looks like.

### Changed — the branch holding the project's first seventeen days now says so

`main`'s history begins **2026-08-17**. Everything before it — the initial upload, the M0–M5
build, the TunTrust TLS work, the interior server — lived only on a branch called
`tmp-ref-probe`: 98 commits from 2026-07-31 to 2026-08-16, starting at the root commit, with
**no overlap** with `main` at all.

The name reads as debris from the tag-403 investigation. It is not, and that inference nearly
cost the branch — this session proposed deleting it on exactly that reading, and only checking
what it contained stopped that. Nothing shippable is lost by ignoring it (`main` supersedes it
in content; the only files unique to it are four `.gitkeep`s and two documents now in
`09-archive/`), but it is the sole record of how the project got to its seventeenth day.

It is now also `history/pre-2026-08-17`, and `repo-architecture.md` § 16 records what each
branch is, so the next reader does not have to reconstruct it.

**The old name could not be removed, and why is new information about #56.**
`git push origin --delete tmp-ref-probe` returns **HTTP 403** on the `POST /git-receive-pack`
— the same refusal a tag push gets. The agent proxy's failure ring is empty across the
attempts, so this is GitHub refusing rather than the environment, matching the evidence #56
already records.

Two things follow. **The 403 is not tag-specific**: it refuses a branch deletion while
permitting a branch creation, since `history/pre-2026-08-17` was pushed without complaint
minutes before. Allowing refs to be created and refusing to let them be removed is a
permissions shape, which points at the GitHub App's `contents` permission rather than at a
tag-protection rule — narrowing the two candidates #56 lists to one.

And **`git push --delete` prints `Everything up-to-date` as its last line**, after the 403
above it. It exits 1, so a caller checking the status is fine; a caller reading the last line
is told the opposite of what happened. This is the trap `--dry-run` set for the tag push,
recorded in #56, wearing a different command — and it caught this session once before the
exit code was checked.

### Changed — v0.6.0 cut, and the version swept everywhere it is load-bearing

`## Unreleased` had grown to **fifty-nine entries** since v0.5.0 on 2026-08-20 — a release's
worth of work, and past the size at which a section reads as a set of notes rather than a
wall. It is now `## v0.6.0 — 2026-09-03`, and the workspace is at `0.6.0`.

**No tag was pushed and nothing was built.** The direct route is still refused with an HTTP
403 (#56) and the workflow route still has no runner (#49), so this is the sixth version
prepared without publishing, and `RELEASE.md` now says six and records that cutting the
section was a documentation act rather than a shipping one.

The version is load-bearing in more places than the manifest, and they move together:
the twelve literals in `Cargo.toml` — the workspace version plus the eleven internal
dependency pins, which must match or a publish cannot resolve — the lockfile, and **eight
archive filenames in the README**: the five-row download table, the `tar -xzf` line, the
`install` line and the Windows path inside a JSON snippet. A missed one is not cosmetic:
`readme-for-archive.sh` rewrites archive names to the version being built, and
`a_stale_archive_name_is_found_whatever_the_major_version_and_however_many_per_line` fails on
a leftover. Proved by leaving one behind and watching it named with its line number.

`check-release-tag.sh 0.6.0` resolves the new section, which is the gate `release.yml` would
consult if a runner ever existed to run it.

## v0.6.0 — 2026-09-03

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

### Added — `missing_docs = "deny"`, and the thirty-nine it reported are written

I measured this lint last commit and argued against enabling it: 37 of the 39 items are
CKAN response passthrough fields whose names look like their own documentation, so the lint
seemed to buy 37 tautologies sitting beside neighbours carrying real findings — an Arabic
title arriving as a flat sibling rather than a language dict, a field id with a stray space
in it. That was overruled, and **the objection turned out to be right about the risk and
wrong about the remedy.** The fields had things worth saying. The lint is what made anyone
say them.

A sample of what was written rather than waived:

- **`metadata_modified`** is when the *record* was last edited on the portal. A deploy or a
  bulk re-import moves it without the data changing, so it is not a freshness signal —
  which matters here, where 187 of the interior ministry's 210 datasets describe 2013–2015
  under records loaded in 2016.
- **`site_url`** is what CKAN believes it is served from, and this client deliberately does
  not build requests from it: a portal-supplied URL is portal-controlled input, and the
  hosts come from the allowlist instead.
- **`site_title`** is read for diagnostics and never for routing, because a repurposed
  domain keeps its old title — which is exactly how a WordPress affiliate blog still
  answers to the name of a municipal data portal.
- **`num_resources`** is the portal's own count; `resources.len()` is what actually
  arrived, and the two are not required to agree.
- **`error_emails_to`** is read and never surfaced to a model: it is a third party's
  address and a tool result is not the place for it.

`deny` rather than `warn`, because a warning in a workspace this size is a thing nobody
reads. Proved by deleting one comment and watching the crate refuse to compile.

**Thirteen more appeared once the lint met `--all-targets`**, which `cargo check --workspace`
alone does not build — all of them enum-variant fields in the portal-characterisation
harness, whose variants were documented while their payloads were not. Allow-listing that one
file was the tempting move and was refused: the fields turn out to disambiguate rather than
repeat, which is the same lesson the 37 taught. `Halt::LatencyKnee` carries three numbers and
now says which is the rung, which is that rung's p95, and which is the sequential baseline it
is a *ratio* to — the knee being a ratio and not a wall-clock figure is the whole reason
portals an order of magnitude apart at rest can share one threshold. Where a
field genuinely has nothing to say beyond its name, the standing instruction is to name the
CKAN action it comes from — still more than silence.

### Fixed — README § 8 promised every figure was dated, above a column that carried no date

The sentence under the portal table has said since it was written that *every figure above is
a measurement with a date rather than an estimate.* The DataStore-coverage column was: its
figures come from `DatastoreCoverage::Measured`, which carries a `measured` field. **The Size
column was not.** `PortalProfile.dataset_count` was a bare `u32` with no date anywhere near
it, so the claim was true of one column and false of the one beside it.

That asymmetry is not hypothetical here. The catalogue size is the figure that read as
current while being superseded — `2_898` survived in shipped code and in `list_portals`
output until a guard went looking — and it was the undated one on the row. The coverage
figure next to it, which had a date, was corrected and propagated.

`dataset_count_measured` now sits beside `dataset_count`, in the same `YYYY-MM-DD` form the
coverage field already uses, so two dates a reader compares are not written two ways. README
§ 8 gains a **Counted** column, and `the_portal_sizes_and_their_dates_match_the_profile`
checks both the number and the date against the profile.

**Scope is four of the seven rows, and the guard says so in its own message and its doc.**
Only the CKAN portals have a `PortalId` and therefore a typed source; the INS, environment
and interior rows are measured facts with nothing to check them against. Stating that is half
the guard — this repository has twice found tests named for more than they did, a liveness
check that fired only on total death and a workaround guard reading a frozen fixture, and an
unstated scope is how both read as broader than they were.

Break-its: a size in the README the profile does not hold, and a date changed in the profile
and not the README. Each red, naming the host and the expected value.

The file's module comment said it held guards for *two* documents. It holds three now, and
says so — noted because that sentence going stale is the same defect one level down, in the
file whose subject is documents that stop matching the tree.

**And the superseded-figure guard caught this commit's own doc comment**, which named the
stale catalogue size while explaining that it was the figure which drifted. Fifth time this
session that writing *about* a banned figure reproduced it; the rule is describe, do not
quote, and it applies to a guard's own documentation like anything else.

**A consequence of cutting v0.6.0 mid-session, found while fixing that.** The count guards
read the changelog's `## Unreleased` slice and stop at the next `## v` heading, so every
entry folded into `## v0.6.0` after the cut has been **outside** their scope — four commits
of changelog prose that nothing checked. Audited rather than assumed: the post-cut entries
contain exactly one count claim, *two documents in `09-archive/`*, which is right and is not
a checked noun anyway. Nothing slipped. But the ordering lesson stands — **cut the version at
the end of a session, not in the middle**, or the entries written afterwards are unguarded by
construction.

### Fixed — the retry budget was guarded in one direction, and one constructor ignored it

Two gaps around `RetryPolicy`, both closed by copying what the rate profile next door
already does.

**`RateProfile::config_for_host` handed out `RetryPolicy::default()`** where
`PortalClient::for_host` twenty lines away in `client.rs` applies `RetryPolicy::for_host`.
**Latent, not live:** its only caller is `tn-ins-client`, passing `dataportal.ins.tn`, which
has no per-host budget — so the two were identical and correcting it changes no behaviour
today. It would have gone live the moment a second host earned a budget, and the caller would
have quietly got the default while everyone else got the right one. Recorded as latent rather
than sold as a fix, because a fix nobody can observe is a claim.

**Nothing asked whether a host had been considered.**
`a_host_with_its_own_retry_budget_is_one_this_family_contacts` proves a budget is reachable.
The question underneath it — *has anyone looked?* — had no answer: a portal added to the
allowlist inherited five attempts silently, and a default nobody chose is indistinguishable
from a default somebody measured.

The rate side solved this already, and its own note says why the shape wins: a list of
members goes stale silently, while a list of *exceptions* checked against the real registry
fails loudly when a portal is added, and the only way to quiet it is to decide.
`DEFAULT_BUDGET_CONSIDERED` is that list for retry — the eight API hosts on the shared
default, each with why five attempts suit its failure shape — with
`every_api_host_has_a_budget_or_a_reason_for_the_default` and
`the_default_budget_reasons_cannot_outlive_their_hosts` as the pair, mirroring
`every_api_host_either_carries_evidence_or_says_why_not` and
`the_excuse_list_cannot_outlive_the_excuses` exactly. Two knobs, the same coverage question,
no reason to check them differently.

**The reasons are mostly an absence of evidence, said plainly.** The default suits a host
whose failures are independent; registre has its own budget because its are not — ~17%
availability in correlated bursts, where more attempts inside one burst buy nothing and a
longer window buys everything. For the other eight, no failure shape has been recorded that
the default does not fit. That is a weaker claim than a measurement, and dressing it up as
one would be the thing this repository keeps deleting. The guard's own message says so: *"no
failure shape observed" is an acceptable reason; silence is not.*

Three break-its. A new API host with neither a budget nor a reason — and the output is worth
keeping, because **both** guards fire on it, the rate one and the retry one, which is the
symmetry the commit is for. A reason left behind for a host that later gains its own budget.
A reason for a host removed from the allowlist. Each red on its own case.

### Fixed — the specs' § 8 advertised a module layout and fourteen settings, none of which exist

`## 8. Rust crate architecture` in each spec is the M0 plan, written before the code. Two
specs already said so — MCP-08 and MCP-09 carry a banner reading that none of it was built
and the names exist nowhere in the tree — and five did not, under a heading a reader takes
for as-built.

**Thirteen module names across six specs name nothing**: `domain.rs`, `resourcemap.rs`,
`spatialindex.rs`, `cataloguecache.rs`, `fileingest.rs`, `backenddetect.rs`,
`inventorycrawl.rs`. MCP-01, 02, 04, 05 and 07 now carry the banner the other two already
had, each saying what shipped instead — one `tn-ckan-server` for all four CKAN portals
rather than a crate each, `resource_map.rs` for `resourcemap.rs`, `taxi.rs`/`places.rs`/
`agri.rs`/`climate.rs` for `domain.rs`, and no `spatialindex.rs` at all because the radius
search is a bounds check over five pinned resources rather than an index.

**Worse than the module names: fourteen environment variables that do not exist**, listed
under a bare *Environment variables* heading in four specs, with nothing marking them as
unbuilt. These are settings a reader could try to set. `COMPATIBILITY.md` already recorded
the decision against them — a portal hostname is a security control rather than
configuration, and a rate or TTL knob added before anyone reports a problem is a knob tuned
by guessing — but that section was titled for **three** variables from MCP-01 while eleven
more of the same shape sat in three other specs. It now covers all fourteen in a table by
spec, adds the three the original list did not judge (`_LOG_LEVEL`, which `RUST_LOG` already
does; `_RESOURCE_MAP_PATH` and `_ACTION_PATH_PREFIX`, each an internal that turned out not
to be a setting), and each spec points at it. MCP-03 needed nothing: it had already recorded
its own two and what became of them, which is the treatment the other four now have.

**A correction to this section's own earlier note.** The *Known and not touched* paragraph
below said every dated status heading reads 2026-08-03 while its contents carry facts from
the 15th to the 17th. Measured per block rather than asserted, that is true of **four** —
MCP-01, 02, 07 and 08 — and false of three: MCP-03, 04 and 05 carry nothing later than their
heading, so their date was right and they are untouched. The four are now dated for what
they contain.

**The guard added two commits ago caught this commit's own prose on the first run.**
`every_source_path_a_document_names_exists` failed on `tn-ckan-server/src/server.rs` in the
MCP-01 banner — a path one directory short of the file, missing its `crates/` prefix. That is
the identical defect it was written for: `TESTING-STRATEGY.md` had named
`tn-mcp-remote/tests/edge.rs` the same way. Written while explaining that a document should
not name things that do not exist.

**The cited-path guard was considered for widening and deliberately left alone.**
`every_source_path_a_document_names_exists` skips bare basenames because eight `main.rs`
make existence the wrong question, and a basename matching nothing anywhere would be
checkable. But the phantom names are *kept* under their new banners, as the record of what
was planned — so the widened guard would fail on precisely the seven documents this commit
makes correct, and would need an exemption list for them. An exemption list is how a rule
rots. The banner is the fix; the guard stays narrow, and this paragraph is why.

### Added — the doc comments now build, and a gate that keeps them building

This workspace carries roughly 4,000 lines of doc comment across 37,000 lines of source, and
**nothing had ever rendered them.** There was no `cargo doc` step in any of the seven
workflows, no `[package.metadata.docs.rs]` anywhere, and no lint. `cargo test --workspace
--doc` runs the examples inside those comments, so the code in them was checked; the
documentation they form was not.

Run for the first time with warnings denied, it **failed on eleven defects across seven
crates** — every one of them invisible without it:

- **Two links resolve to nothing.** `[`Sanitiser`]` in `tn-mcp-common` names a type in
  another crate without its path, and `[`RateProfile::for_host`]` in `tn-http` names a type
  re-exported from a private module. Both render as literal square brackets in the output,
  which reads as a typo rather than a broken reference.
- **Nine public docs link to private items** — `PER_HOST`, `LATENCY_BUCKETS_MS`,
  `check_archive_safety`, `EXPIRY_WARNING_WINDOW` and five more. Each renders as plain text
  for exactly the reader the doc is public *for*, while looking like a working link in the
  source. The two unresolved links are fixed; the nine keep the name and drop the link,
  because a public document should not offer to navigate somewhere its reader cannot go.

`cargo doc --workspace --no-deps --all-features` under `RUSTDOCFLAGS="-D warnings"` is now a
CI job and the seventh command in `CONTRIBUTING.md`'s workflow — which also said *six* while
listing six, and had said *three* until two commits ago. Proved by restoring one defect of
each class and watching the build refuse.

**`[package.metadata.docs.rs] all-features = true`** on the three crates whose public surface
is gated behind an `mcp` feature — `tn-ckan-client`, `tn-http`, `tn-tabular`. docs.rs builds
default features, so without it the rendered pages would omit the MCP half and look complete.
The other eight have nothing hidden and do not carry it: adding it for symmetry is what
`crate-boundaries.md` says not to do.

**`tn-html-crawl` had the thinnest crate documentation in the workspace** — seventeen lines,
the only one under twenty — while hosting two MCP servers and nine tools, neither of which it
mentioned. A reader arriving from the tool surface found a document about crawling three
websites. It now says what it contains and why the servers live there rather than in
one-portal crates of their own.

**`missing_docs` is measured and deliberately not enabled.** It reports 39 items: 37 struct
fields in `tn-ckan-client`, one method, one function. The fields are CKAN response
passthroughs — `site_title`, `license_id`, `metadata_created` — whose names are their
documentation, and the neighbouring fields that *do* carry comments carry substantive ones
about this corpus, such as an Arabic title arriving as a flat sibling rather than a language
dict. Turning the lint on would demand a sentence for each, and the honest sentence for
`site_title` is "the site title". That trades a real signal for 37 tautologies, so the lint
stays off and the count is recorded here instead of being rediscovered.

### Fixed — the README sold a server it then hid, and told readers to send a log it never located

Six corrections, each verified against the tree.

**`tn-interieur-mcp` was systematically dropped from the sections a reader uses to decide.**
§ 2 — *what you can actually ask*, the table whose stated job is letting you judge whether
this is useful — held twenty-one questions and **not one** about the interior ministry, whose
server ships five tools over 210 datasets. § 16's list of data sources named six portals and
omitted `opendata.interieur.gov.tn`. The server was sold in § 3, drawn in the § 3 diagram, and
documented at length in § 7, so it was not missing: it was missing from precisely the two
places a reader looks before committing. Three questions and the portal link are added.

**A count that was right and a quantifier that was not.** The multi-server configuration
example said it gives an assistant *all 30 tools*. The JSON below it configures three servers
— 20 + 6 + 4 — and 30 is exactly right for those three. The family serves 35. The count guard
passes it because 30 is a legitimate subset sum, which is the point worth recording: this is a
class no numeric check reaches, because the number is true and the word *all* is the lie. The
example now configures the fourth server and says 35.

**The one diagnostic the README asks for, it never explained how to obtain.** § 10 says logs
go to stderr and § 11 ends by asking you to open an issue with the stderr output — and nothing
anywhere said where stderr lands when a desktop client started the process. A reader following
that instruction had no way to follow it. § 11 now names the file for Claude Desktop on macOS
and Windows, the pane for Cursor, and gives the one-line pipe that runs a server by hand,
which is the fastest way to see a startup failure a client reports only as a disconnection.

Three smaller ones. A reference to `KNOWN-LIMITATIONS.md` was written as a bare code span
where every other document reference in the file is a link — and `check-docs.sh` validates
only real link targets, so that one was unguarded by construction. The same sentence dated a
server to *M5*, internal milestone vocabulary appearing nowhere else in a user-facing
document. And § 15's documentation map linked four program-level documents but never
`docs/01-program/README.md`, the file whose entire job is to say what order to read them in —
the leaves without the index. The contents table also stopped one row short of the licence.

### Fixed — a dependency matrix that claimed to be derived from the tree, and was not

`docs/05-architecture/dependency-matrix.md` opened with a banner saying it was derived from
the tree and should be regenerated rather than edited, above a `cargo metadata` one-liner and
a date. **Nothing derived it and nothing regenerated it.** It carries no generated region, is
not a target of `scripts/regenerate-inventories.sh`, and had no check of any kind — while its
own header recorded that its per-crate tool counts had drifted once already.

It had drifted again. `the_dependency_matrix_names_every_internal_edge`, run against the
untouched document, found **two edges missing, both into `tn-mcp-security`** — from
`tn-tabular` and from `tn-ckan-client`. Both are optional dependencies arriving with the
`mcp` feature, and in each case the row already named the *other* mcp-feature edge and
dropped this one. The crate they point at is the one whose entire premise is that security
decisions live in a single findable place, so a matrix that hides two edges into it
understates exactly the thing it exists to show. Both rows now name the edge and say what it
is for: sanitising an error message that quotes the file, or the portal's own words, before a
model reads it.

**A guard rather than a generated region**, because the table's third column is the reason
each edge exists, a generator cannot write that, and moving the prose out to make the table
renderable would discard the only part a person needs. The edges have a mechanical answer;
the reasons do not. So the edges are checked and the prose stays written. The banner now says
it is hand-maintained and names the test — an unenforced claim of derivation is worse than an
honest admission, because a reader who believes it stops checking.

The mermaid diagram above the table gained the same two edges, and the text now says plainly
that the diagram is a sketch and the table is the checked copy — the guard reads one and not
the other, and an unstated boundary is how the last omission survived.

### Added — the configuration tables are now tied to the code

README § 10 and `DEPLOYMENT.md` are two hand-maintained copies of one fourteen-row table of
environment variables, with nothing binding either to the code or to each other. A variable
added to a server and documented in one of them would have looked complete from whichever
side the reader arrived on.

`every_environment_variable_the_code_reads_is_documented` scans `crates/*/src` and
`servers/*/src` for `TN_*` string literals and requires each to appear in both documents, and
each `TN_*` in either document to be read by shipped code. **They were exactly right when
this was written** — fourteen, matching in all three places — and saying so plainly is better
than dressing a regression guard up as a fix. What was missing was anything keeping them so.

Test-harness variables are out of scope by construction, and there is a real one:
`TN_CHARACTERISE_PORTALS` narrows the concurrency ladder and is set by a workflow. It
configures a measurement, not a server, and requiring it in a user-facing table would start
the exemption list that makes such rules rot.

Six break-it proofs. A variable added to shipped code, named by neither document; a row
deleted from README alone; a variable renamed in one document and not the code; an edge
removed from the matrix; an edge added that no manifest declares — each red on its own case.
The sixth found a defect in this guard's own documentation: the comment claimed that
documenting a harness variable would fail, and it passes, because both directions skip the
harness set deliberately. The code was right and the prose describing it was wrong, which is
the failure this file exists to catch, committed inside the file that catches it. The comment
now says what the code does.

### Fixed — two index documents had stopped indexing, and one still called itself the index

`scripts/check-docs.sh` enforces `DOCS-INDEX.md` in both directions — an entry with no file,
and a file with no entry. It runs only the **first** of those against
`00-MCP-FAMILY-MANIFEST.md`, and that asymmetry did what asymmetries do.

**The manifest was seventeen documents behind.** Everything in `05-architecture/`,
`06-runbooks/` and `07-reference/` was added after it and it never noticed, because a file
that exists without a manifest entry is invisible to the only check the manifest gets. It
opened by calling itself *the index for the Tunisia MCP documentation suite*, which stopped
being true the day layer 05 was created.

Fixed by demotion rather than by catching up. `DOCS-INDEX.md` is the enforced index and there
is no reason for a second one; the manifest's real job is the portals — which exist, what
became of each, which spec covers it — and it now says that, along with why its layer
grouping is not a complete list of anything.

**Its shared rules sent every reader to `RECON-2026-08.md` alone**, with the instruction that
no spec may state a base URL not verified there. `REVERIFY-2026-08-17.md` re-tested fifty of
RECON's claims sixteen days later and refuted thirteen. A rule pointing at the first document
and not the second is a rule that certifies superseded facts, so it now names the pair and
says the pair is the current answer. The family-status heading, dated 2026-08-01 above a table
carrying a 2026-08-17 correction, says so too.

**`Documentation-Tree-Summary.md` maps every numbered directory**, and
`docs/MCP-Server-Engineering-Handbook.md` is in none of them — it sits at the root of `docs/`,
being general MCP practice rather than anything about Tunisia. A reader using that table as
the map could not find it, which is the same failure `DOCS-INDEX.md` records happening to that
file once already: unreachable from the index for two milestones. It is named there now. The
same paragraph's claim that nothing is generated into the doc tree is narrowed to what is
actually true — nothing is generated as a whole *file*; marked regions inside existing
documents are.

### Changed — the build playbook was instructions for a build that finished

`docs/03-build-playbook/` held five `CLAUDE-CODE-*` documents telling a coding agent how to
build this family: a four-phase build order, an environment setup, a task format, a checklist
and a review rubric. The build finished. Each phase resolved, and two of them resolved
differently from the way the playbook describes — its Phase 2 prescribes four CKAN servers
where one crate serves four portals by profile, and its Phase 4 prescribes verification for
two portals of which one was refused on content and one is parked dead.

**Retiring them was not uniform, and treating it as uniform would have buried working
knowledge.** Two of the five were not finished plans:

- **The checklist** carried the rule that local gates are not CI, the account of a security
  advisory that stayed red for seven commits because each was reported green from a local run,
  and the three signals that tell a failing job from one where no runner ever started — which
  is the repository's current condition and has been since 2026-08-06. It is now
  `docs/06-runbooks/after-pushing.md`, a procedure in the directory for procedures, and it
  says plainly that this is the live state rather than a hypothetical.
- **The task spec** contained the only measured claim in the directory: that its own
  instruction to produce small reviewable diffs was not followed, with the median commit at
  roughly 1,100 lines over ten files. That moved to `CONTRIBUTING.md`, next to the
  aspirational sentence it corrects, so the rule and its refutation are in one place.

The other four are in `docs/09-archive/`, each with a header naming what superseded it, in the
format the two documents already there use.

Three things found while updating the referrers:

- **`CONTRIBUTING.md` listed three commands as the workflow.** Every commit in this repository
  runs six — the MSRV check, the documentation-tree check and the inventory regeneration were
  missing from the file that tells a contributor what to run, in a repository where no runner
  has executed since 2026-08-06 and that list *is* the verification rather than a pre-flight.
- **`crate-boundaries.md` § 4 hand-drew the whole documentation tree**, and named the five
  files this commit moved. It was stale three further ways. The file's own § 5 says a second
  copy of that list is how the tree went stale the first time, and its § 8 says duplicating an
  inventory is what produced the drift — so the tree is deleted and points at the two
  documents that own it, which is what the file already argued for twice.
- **The index check found the rename and not the moves.** `00-MCP-FAMILY-MANIFEST.md` named
  all five documents; `check-docs.sh` flagged only the checklist, because the other four still
  match by basename from `09-archive/`. Matching by basename rather than path is a known
  weakness of that check and it is exactly what a move-to-archive slips past.

### Changed — the two program docs a new reader is sent to first described a plan, not the build

`docs/01-program/README.md` is current and correct, and its reading order sends every new
reader to `ARCHITECTURE.md` and then `TRANSPORTS.md`. Both were written before the code
existed and never rewritten. Between them 75 lines, in the imperative future tense — a
recommended project model, a packaging model that *should* be one thing, a local process that
*should* be the default install story. Nothing in them was false; they simply described an
intention, under headings a reader takes for a description.

The sharpest instance was a citation. `crates/tn-mcp-remote/src/lib.rs` opens by naming
`TRANSPORTS.md` as its authority for stdio being the default and the primary install story,
and `config.rs` names it again on the `Transport` enum — while the crate doc was 2.4 times
longer than the document it deferred to and carried the env vars, the auth model, the health
probes and four explicit non-goals that `TRANSPORTS.md` never mentioned. The authority was
thinner than the thing citing it, and no guard can see that, because no test reads tense.

**`ARCHITECTURE.md`** is now a description. What is identical in all eight binaries is a
table of seven invariants, each naming where it lives and what would break it; what varies is
the short list of things looked up by host or portal id. The abstract stateless/stateful/mixed
categories are replaced by the four real server implementations and the state each actually
holds. The four non-goals are stated as achieved properties rather than prohibitions, with the
evidence: the domain modules of the CKAN server contain no reference to the MCP SDK at all —
every one of them is in `server.rs`, the boundary — which is a property a reader can check in
one command.

**`TRANSPORTS.md`** is now the contract the two citations are entitled to assume: both
transports as built, how the choice is made and why an unrecognised value falls back to the
mode that cannot be exposed to a network by accident, what the remote edge is responsible for,
why the health probes deliberately do not go red when a portal does, and the four non-goals
with their reasons.

Neither document restates what another owns. The inventory stays in the generated regions of
`repo-architecture.md`; the configuration values stay in README § 10 and `DEPLOYMENT.md`. The
non-goals moved *into* `TRANSPORTS.md` and *out of* the crate doc, which now points at the
file it already cited rather than keeping a second copy — writing them in both places would
have been this repository's own founding defect, committed in the pass that exists to remove
it.

### Changed — the documents that this session's commits and `7ad447c` left stale

Each item verified against the tree rather than taken from a survey on trust. One survey
claim — a duplicated sentence in `RELEASE.md` — was wrongly dismissed in planning as not
reproducing, and does: the paragraph saying the tag workflow is blocked was inserted into the
middle of another, and the sentence it interrupted survived as a second copy. Gone.

- **`RELEASE.md`** never named `readme-for-archive.sh` and described the archive README as a
  copy. It now says what the generator does, that `package-release.sh` runs it, and that
  `archive_readme.rs` holds it to each promise; the artifact table no longer types a binary
  count; and the runner-outage date is written once, the second copy citing the first, since
  the guard holding the README to that date reads every copy it can find.
- **`TESTING-STRATEGY.md`** had no category for the guards that hold prose to the tree. It has
  one, with the two rules those guards were paid for, and a third from the entry above this
  one: a unit test that names a portal host asks the policy object and never opens a socket.
- **`Claude.md` and `CONTRIBUTING.md`** now say that a number in prose is a claim the suite
  checks, where a superseded figure goes, and that the README's fences are read by packaging.
- **Four sentences contradicted `7ad447c`**, the per-host retry budget. `client.rs` said the
  retry policy was honoured untouched because none of it is per-portal, twenty-four lines
  above the line that makes it per-portal; `rate.rs` and `portal_characterisation.rs` still
  cited `RetryPolicy::default` as where registre's ten attempts live; `KNOWN-LIMITATIONS.md`
  said the same and pointed at #62 as open. All four point at `for_host` now, and
  `REVERIFY-2026-08-17.md` keeps its finding, dated, under a resolved note.
- **`REVERIFY-2026-08-17.md` said `decisions_live.rs` re-runs six figures.** The file holds
  more than that and had deleted its own count for the reason its module note gives; the
  copy outside it survived. The number goes, and the reason is written where it stood.

### Fixed — a unit test reached the live culture portal on every offline run

`rows.rs` had a test asserting that harvested sibling hosts pass the download allowlist. It
asked by calling `download()` on `https://<host>/f.csv` for three real hosts and accepting any
error but `HostNotAllowed`, on the theory — written in its own comment — that the request would
fail without a network. There was a network. Every `cargo test` since the test was written on
2026-08-17, including every gauntlet run this file records since, fetched from `catalog.agridata.tn`, `www.openculture.gov.tn` and
`openbaladiati.tn` for real; the second serves no HTTPS at all, so each run made five attempts
with backoff against it, and the agent proxy's failure ring shows the shape — five closed
tunnels seven seconds apart, once per run. The test passed whether the hosts answered or not,
so nothing in its verdict said what it was doing.

`live_gating.rs` had predicted exactly this in its own doc comment: a test that reaches a portal
without ever claiming to be live is invisible to it. It was found by asking the proxy which host
an offline run was talking to and bisecting by timestamp, not by any guard.

The allowlist a download is held to is now one function, `download_allowlist()`, which the
client builder and the test both call; the test asks it directly and no longer needs a runtime.
Proven two ways: the proxy's most recent failure against the culture portal did not move across
a run of the crate's unit tests, which finished in a fraction of a second where the retries
alone had taken half a minute; and shrinking the allowlist to the national catalog alone turns
the test red naming the first sibling it refuses.

### Fixed — three spec status blocks called a tool not built that the ledger says ships

Every spec carries a `## 0.1 Implementation status` block restating what became of the tools
its § 5 asked for — a second copy of the ledger in `COMPATIBILITY.md`. The ledger has been
guarded since the day a prescribed name was found with no outcome; the blocks never were, and
they drifted. MCP-04 described the collective-taxi tool as still unbuilt while `find_taxi_lines`
sat in the golden surface and in README § 7. MCP-02's table gave the crop and water tools the
same status while a paragraph sixty lines down in the same file described them shipping, and
omitted the cooperatives tool altogether. Anyone auditing "what is left" from the specs would
have been sent to build three tools that exist.

**`every_status_block_agrees_with_the_ledger`** in `documented_counts.rs` closes the gap in both
directions. It parses the ledger — a row opens with *ships as*, *merged into*, *not built* or
*not a tool*, and any other opening is a panic naming the row, so a new phrasing must be
classified on purpose rather than slip past — then reads each spec's block. A status table is
judged by its status cell alone, because the Notes cells are narrative and MCP-01's describes a
row that used to say otherwise; prose is whitespace-collapsed, so a claim wrapped across a line
is still a claim; and every name the ledger says ships must be mentioned in its spec's block at
all. Scope follows `PRESCRIBED`, hoisted to module level, so MCP-06 — whose ledger rows are
descriptive rather than named — is out by construction, and adding a name to the table without
a ledger row fails the key-set assertion rather than widening anything.

Measured on the untouched specs first: MCP-02's two rows, MCP-04's sentence and MCP-04's three
unmentioned names, with MCP-01, MCP-03, MCP-07 and MCP-08 not named — the negative control. Then
seven breaks on the corrected tree — the spec restored to its committed text, a ledger row
flipped to refused while the spec still names the tool, a row reworded to *shipped as*, the
trigger wrapped across a line, a status cell naming the wrong tool, a refused row's cell naming
a tool, a name added to `PRESCRIBED` — each red on its own case. Two of the breaks were first
applied to the wrong lines, because the ledger rows had moved three lines down under the edit
that names this guard; a break that does not fire is a break to redo by content, not a pass.

Four more sentences in the blocks were wrong about facts the same file records, and are
corrected with them: MCP-02 counted two domain tools where five ship, and headed its table with
issue #28 where the ledger's own complaint is that the blocks were written from #28 rather than
§ 5; MCP-07 gave `getfilemetadata` the reason the ledger records as an assertion that did not
hold, and now carries the measured reason and its revisit trigger; MCP-08 diagnosed the portal
with the connection failure registre showed rather than the 500 and 503 its own § 2 measured.
`COMPATIBILITY.md` names both guards, and the doc comment on
`every_prescribed_tool_has_a_recorded_outcome` no longer carries a tally that went stale within
a fortnight of being written.

**Known and not touched.** Every dated block heading says 2026-08-03 while the block's contents
carry facts measured on 2026-08-15, 16 and 17. And § 8 of six specs names source files the tree
does not contain — bare basenames, which the cited-path guard leaves out of scope on purpose.
Both are the same disease outside § 0.1, recorded here rather than skipped in silence.

### Fixed — the ledger sent readers to a test file that never held its guard

`COMPATIBILITY.md` said `every_prescribed_tool_has_a_recorded_outcome` lived in
`tests/conformance/tests/protocol.rs`. It has lived in `documented_counts.rs` since the first
commit that contains either file; the sentence was written in that same commit and has been
wrong for as long as it has existed. `TESTING-STRATEGY.md` pointed at
`edge.rs` by a path one directory short of the file. Nothing checked either:
`check-docs.sh` resolves markdown links, the conformance suite checked counts, and a path in
backticks was prose to both.

Two guards, in `documented_counts.rs`. **`every_source_path_a_document_names_exists`** — every
backticked path with a `/` and a `.rs` ending resolves to a file; bare basenames are out of scope
on purpose, since eight `main.rs` make existence the wrong question. **And it would have passed
the ledger's error**, because `protocol.rs` exists — the citation was wrong about which file
holds the function, not about a file. So
**`every_test_a_document_places_in_a_file_is_defined_there`** takes every phrase of the shape *identifier, in,
file* and requires some file the citation could mean to define that identifier.

Both walk `published_documents()`, split out from `published_prose()` **without** the
`historical-count` filter — that filter hides `COMPATIBILITY.md`, which is where the defect was.
A guard walking the prose list could not have seen the thing it was written for.

Run against the untouched documents first: exactly those two, nothing else. Then each broken
its own way — the old path restored, the identifier misspelled, the directory dropped — and each
named.

### Fixed — three claims in the README and three in this changelog that the review caught

- **§ 9 said PDFs were *"96% of a 29-file sample"*** — a form the entry two commits later
  declared illegitimate while claiming both remaining renderings said 28 of 29. This one was
  written in the same push. It says 28 of 29 now, and that entry says what is actually true.
- **§ 3's diagram still carried four tool counts** that duplicate the table twenty lines above
  it, under a caption claiming the diagram showed only topology and that § 8 records *when* each
  portal was measured, which § 8 does not. The counts are gone and the caption promises what the
  sections hold.
- **The banner said the code was *"tagged-and-ready"*.** There is no tag — the runbook it links
  two lines later opens by saying so. The version is prepared; that is what it says.
- **In this changelog:** a cross-reference said *"above"* for a paragraph 1,250 lines below;
  *"four places → one row"* for the registre fact overstated — § 13 says it once, § 2 and § 8
  still do, so three; and a sentence in the released `v0.5.0` section had been edited to satisfy
  a guard that never reads released sections. It is restored to what it said.

### Fixed — the archive guards passed on phrases the README no longer contained, and the generator re-committed the mistake its own header records

The review of the previous commits, continued into `archive_readme.rs` and the generator:

- **Five of `REPOSITORY_ONLY`'s six phrases matched nothing.** The list was written from the
  README four releases would have shipped, and the README moved on — *"awaiting its tag"*,
  *"is the way in"* and three more occurred zero times. So the guard for "a repository-only
  sentence leaked into the archive" was passing on an empty set while the previous commit added
  three new repository-only sentences to the fence and listed none. The list is the fence's
  live sentences now, matched over collapsed text, and a new test insists every entry occurs in
  the repository README — a dead phrase fails it, proved.
- **The generator said *"all eight programs"* as a literal**, in the Option A block, in the
  file whose header records that exact literal as the reason `SERVERS` is counted from the tree.
  Nothing checked the new block. The sentence is gone — the banner already states the count,
  from the tree — and the count guard now asserts the generated Option A block states no program
  count at all. Proved by putting the literal back.
- **The version guard had three holes**: first match per line only; a search string that named
  the `0.x` family, so a stale `1.0.0` would be invisible once the workspace reached `1.1.0`;
  and a `Cargo.toml` read that took the first `version = "` regardless of section, right only
  because `[workspace.package]` happens to come first. All three are in a helper now, and the
  case the real tree cannot stage — `1.1.0` against a stale `1.0.0`, two names on one line —
  is proved on a synthetic README.
- **The date guard was line-based, one commit after the line-wrap lesson.** A reflow moving the
  date to the next line broke it, loudly but pointlessly; and it read the first of `RELEASE.md`'s
  two copies of the date, so editing the second alone left the documents disagreeing under a green
  build. It reads collapsed text and every copy now. Proved both ways: the second copy drifted
  alone is named, with both dates; the reflow passes.
- **`collapse_whitespace` moved to `tn_conformance`**, the crate whose module note exists to
  stop each test binary carrying its own copy of the same helper — which is what the previous
  commit had started.

### Fixed — the count guards had holes of the kind they were written to close, and their prose was wrong

An adversarial review of the four previous commits found every guard added in them carrying at
least one hole of the shape it was built to catch, and two described wrongly in their own
documentation. In `documented_counts.rs`:

- **The line-wrap fix was applied to one matcher and not its neighbours.** `states_count`
  collapses whitespace; the superseded-phrase ban and the source-comment server-count guard still
  matched per line with `contains`, in the same file, in the same commit that declared the lesson
  a rule. `"1,251 lines across 24 governorates"` is 34 characters of prose and wraps. Both match
  over the collapsed file now. Proved by wrapping that phrase across two lines: named.
- **Bold markers were the next wrap.** This README bolds numerals — `**192 of 5,157**`,
  `**all eight programs**` — so the bolded nineteen before the word was invisible for the
  same reason the wrapped one had been. `collapse_whitespace` drops emphasis markers. Proved: the bolded form is named.
- **The `N tools` rule forced ordinary English to be rewritten**, and collapsing whitespace
  enlarged that class. A count below the smallest server's surface cannot be a claim about a
  surface, so the ban now starts at that floor — derived from the tree, four today — and *"two
  tools reported the same event"* is legal again while the wrong nineteen is not. Proved both ways.
- **The `HISTORICAL_COUNT` doc comment told a false story on both facts.** It cited a sentence
  as living in the unreleased changelog that lives in the released `v0.5.0` section — located on
  a stale checkout, then edited, which the file's own rule says is the wrong repair for released
  history — and claimed a marker there would have silenced the section. The changelog is pushed
  outside the loop that honours the marker; a marker there does nothing. Rewritten with what is
  true, including that it was wrong.
- **The new unit test had been inserted between a guard's doc comment and the guard**, so
  twenty-four lines of documentation described the wrong test. Moved. *"Both `2,898`s"* in that
  doc now says all three; *"gives 19"* in a comment says 26, which is what the README says;
  `spellings_of` no longer relies on `Vec::dedup` seeing adjacent repeats; `states_number`'s doc
  no longer claims a resource-id protection it does not have.

### Added — the README says why there is no release, not just that there is none

The banner said *"Alpha, and no release has been published yet"* and stopped there. A reader
arriving at this repository sees an empty Releases page and an Actions tab that is entirely
red, and the available inference is that the code does not build.

It builds. **Publishing a release needs a GitHub Actions runner, and none has been allocated
to this repository since 2026-08-06.** Workflows still trigger and still fail — within about
five seconds, with no runner assigned and zero billable time — so the red tab is a billing or
settings condition and says nothing about the tree. That is now in the banner, with the issue
that tracks it and the runbook that holds the mechanics.

**It arrives with its guard, because it is a second copy of a date `RELEASE.md` already
held.** `the_readme_and_the_release_runbook_agree_on_when_runners_stopped` extracts the date
from the claim-bearing sentence in each document and requires them equal. The date is extracted
rather than written into the test, because a literal there would be a third copy and would pin
both documents to the test instead of to each other.

### Fixed — the archive README named one release in its banner and a different one in its table

`readme-for-archive.sh` substitutes two fenced regions and passes everything else through.
The download table, the `tar -xzf` line, the `install` line and the Windows config path are
in the passed-through part, with a version literal written into them by hand. The workspace
is at 0.5.0; those literals said 0.4.0. So `readme-for-archive.sh 0.5.0` produced a document
whose banner read *"This is release v0.5.0"* directly above a table listing
`tn-gov-data-mcp-0.4.0-*.tar.gz` — telling a reader holding one archive to unpack another, in
the one file `archive_readme.rs` exists to get right.

**Its guard could not see it.** `the_archive_readme_names_the_version_it_ships_with` asserts
the requested version *appears*. A second version appearing as well satisfies that test
exactly as well as one version does. The new
`the_archive_readme_names_no_version_but_its_own` asserts the property the fix actually has:
one release is named, and it is the one asked for.

The version belongs to the build, so the build supplies it — the generator rewrites archive
filenames on the way through, and `readme-for-archive.sh 1.2.3` now produces `1.2.3`
throughout. The repository copy is kept honest separately by
`the_repository_readme_names_the_workspace_version`, because a stale literal there can no
longer reach a release but can still tell a reader of this repository to download a file that
will never exist.

**And § 4 told the reader both things at once.** Three lines after *"Nothing is published yet,
so this path is not open today — skip to Option B"* came *"Go to the Releases page and
download the archive for your machine."* The download instruction was outside the fence, so
both copies got it: the archive's, where it is true, and the repository's, where the paragraph
above it says the opposite. It is inside the fence now and the generator emits it, so each copy
says only what is true of that copy. The generator's *"see § 2"* cross-reference — which
pointed at *"What you can actually ask"* rather than the verification steps in § 4 — cites the
section by name instead.

### Changed — the per-portal sizes were in the diagram and the table, and once disagreed

§ 3's diagram labelled each portal with its dataset count, and § 8's table states the same
seven numbers with coverage, transport and a link. Until 2026-08-20 the two disagreed about the
national catalogue by one dataset — a divergence that exists because the number was written
twice, which is this repository's founding complaint appearing in its own README.

The diagram keeps the topology, which is what § 3 is for — *which program reaches which
portal* — and the sizes live in § 8 alone.

### Fixed — § 2 gave a reason for refusing SQL that stopped being true on 2026-08-17

*"The portal's SQL endpoint returns HTTP 500; it is also safer without it."* § 13 has it the
right way round and current: `datastore_search_sql` is refused **by design**, because SQL
written by a model is an injection surface, and the upstream breakage that coincided with that
decision was repaired on 2026-08-17. A reader who checked § 2's claim would find the endpoint
working and the stated reason false, with the real reason nowhere in view.

Also in that pass: `registre.data.gov.tn`'s six records were described in four places, **twice
within § 13 itself**, four rows apart. § 13 says it once now; the sentences in § 2 and § 8 stay, so three
places rather than one. And the scanned-PDF measurement was written
as *"28 of 29 sampled"* in § 2 and *"96%"* in § 13 — one measurement, two renderings, which is
the shape the 7.5%-against-3.72% correction was about. A percentage taken over 29 files claims
a precision the sample does not have. The README's renderings are one now, 28 of 29 — three
of them, because the commit before this one had written *"96% of a 29-file sample"* into § 9's
table two commits before declaring the form illegitimate. Six other documents still say 96% and
are not touched here; 28/29 is 96.55, so 96 was a truncation as well as an over-precision.

### Fixed — P0: `list_portals` told every model a figure this repository had declared superseded

`PortalProfile::of(DataGovTn)` carried `dataset_count: 2_898`. `PortalReport` copies that field
verbatim, and `list_portals` returns `PortalReport` — so **every model that asked this family
how large the national catalogue is was told 2,898**, the number a sweep on 2026-08-20 had
already replaced with 2,897 in seventeen places. Two shipped code paths disagreed about one
portal: `catalog.rs`'s sparse-coverage table has said `2_897` throughout, so the caveat and the
portal report were describing different catalogues.

**The ban that exists to prevent exactly this could not see it.** `SUPERSEDED` listed the
string `"2,898"`, and the guard walks Rust as well as markdown — but Rust writes the number
`2_898`, and a ban on one spelling of a number is a ban on one spelling of a number. The
changelog entry recording that sweep says the figure *"appeared exactly twice"*. There were
three. The third is corrected **below**, in the `v0.5.0` entry that made the claim.

**This is the second instance of one lesson in one file, which is what makes it a rule.** The
wrapped tool count and this both come from a guard that knew what to look for and not how the
text is written. So superseded *numbers* are now a separate list from superseded *phrases*, and
each entry generates the three spellings this codebase uses — plain, comma-grouped and
underscore-grouped — rather than the one whoever wrote the ban was looking at.

**The new matcher was wrong twice before it was right, and both versions passed the suite.**
The first treated `,` as never a boundary, to stop `2,897` matching inside `12,897` — which
made a Rust trailing comma part of the number, so `dataset_count: 2_898,` was rejected as a
match and the guard passed on the one line it was written for. The second expanded over
separators unconditionally, with the same result. A separator continues a number only when a
digit follows it. Both were found by restoring the defect and watching the guard stay green,
which is the only reason to do that, and the boundary rule now has a unit test naming every
case that distinguishes them: trailing commas, table cells, embedded digits, identifiers.

### Fixed — a markdown line wrap hid a wrong tool count for as long as the guard existed

`documented_counts.rs` bans any `N tools` phrase whose N is not a real surface size. It found
the phrase by lowercasing the document and searching for a literal with exactly one space in
it. Markdown wraps prose. § 5's sentence introducing the multi-server config block ended a line
on the numeral and began the next with `tools:`, so the file held a newline where the guard
required a space, the literal never appeared, and the guard written specifically to stop a wrong
tool count in the README passed it every run.

**The number was wrong by eleven.** The config block directly below that sentence enables three
servers — 20 + 6 + 4 = 30 — and the sentence promised a figure matching no combination of
anything this family serves. It now says 30.

`states_count` collapses whitespace before matching now. The guard was never wrong about what to
look for; it was wrong about what a document looks like, which is the harder half, because a
green run and a run with nothing to find are the same run.

**Proved in both directions, because "the guard now passes" proves nothing here.** With the
defect restored: the old literal matcher reports 13 passed, and the whitespace-insensitive one
fails naming `README.md` and the phrase. That pair is the evidence — one of them can see the bug
that shipped and the other cannot.

**It found a second one immediately, in the changelog entry written the previous day.** The
`## Unreleased` section is guarded, and it described a label inversion measured on 2026-08-04
as affecting a pair of named tools — an ordinary true sentence, which the rule forbids because 2
is not a surface size. That entry was committed the day before without re-running the suite
after the edit, which is exactly how it survived. Both it and one wrapped sibling are reworded
rather than exempted.

**Writing this entry triggered the guard a third time**, because the first draft quoted the
offending sentence verbatim. That is not an argument against the rule — a changelog is prose
like any other, and the rule's whole point is that prose stating a count is a claim whoever
reads it will believe. It is an argument for describing a banned phrase rather than reproducing
it, which is what this paragraph now does.

**Rewording was the right repair, and `<!-- historical-count: -->` would have been the wrong
one** — worth writing down because it looked like the obvious tool. That marker is tested with
`text.contains(...)`, so it disables count checking for **the entire file**, not the line that
needed it. Spending one on the changelog would have silenced the guard across the section where
new counts are actually written. Now recorded in the marker's own doc comment.

### Fixed — two more README rows that a shipped tool had made false

`read_pdf_resource` ships, is documented at § 7 with its arguments, and § 13 says it handles the
96% of PDFs with a text layer. Two rows had not been told: § 9's resource table said PDFs were
*"not supported in v1"*, and § 11's troubleshooting row gave that as the cause of a PDF failing
to read, with *"None yet"* as the fix. Both predate the tool.

The troubleshooting row was the more misleading of the two: it named the wrong cause, so the
reader had nothing to act on. It now names the real one — the file is a scan with no text layer,
which `read_pdf_resource` refuses rather than returning empty — and gives the only true remedy,
that 28 of 29 sampled national-catalog PDFs *do* have a text layer, so another resource is worth
trying.

### Fixed — the `success: false` branch cannot fire on either portal that answers

`tn-ckan-client`'s `NOT_FOUND_TYPES` was introduced by *"CKAN reports a missing dataset as
`success: false` with HTTP 200, so the status code cannot be used to tell absence from
rejection."* That is the documented CKAN Action API convention and it is **false for both
portals in this family reachable from a TLS-intercepting network.** Fourteen probes on
2026-08-21 — seven actions each against `catalog.agridata.tn` and
`catalogue-data.transport.tn` — returned a 4xx every time: 404 for a missing dataset,
resource, organisation or DataStore table; 409 for a bad `limit`, a repeated `fq` and a
malformed SQL query. Not one answered 200.

A 4xx never reaches that list: `get_json` fails on the status before the envelope is
deserialised, so `CkanError::Api` is never constructed and what classifies a missing dataset
is `tn_http::mcp`'s `404 => NotFound` — the same answer by a different route, which is why
this went unnoticed.

**The branch stays.** "Unreachable from this network" is not "unreachable": five of the
seven portals cannot be measured from here, `catalog.data.gov.tn` — the national catalog,
the largest CKAN deployment in the family — among them, and 200-with-`success: false` is
what CKAN documents. Deleting a defensive branch on two portals' worth of evidence would
trade a few lines against a missing dataset surfacing as an unexplained rejection. What
changes is the comment, which now says what was measured, and
`live_ckan.rs::a_missing_dataset_is_a_4xx_not_a_two_hundred`, which records it — so a portal
that starts answering 200 shows up as a failing test rather than as a sentence quietly
becoming true again. Run against both portals: passes.

### Fixed — a guard that knew two of six cache receivers

`no_tool_reads_a_cache_without_offering_to_refresh_it` forbids calling `Cache::get` where
`get_or_refresh` belongs — the difference between serving stale data for a whole grace window
and attempting a refresh first. It looked for `cache.get(&` and `parsed.get(&`: the two
receiver names that happened to appear at the sites being fixed the day it was written.
There are **six** cache-typed fields in this workspace — `index`, `pages`, `workbooks`,
`parsed`, `catalogue`, `dimensions` — so four of them could have called `get` directly in
front of the guard without it noticing.

Nothing does today, which is what made it hard to see: it passed for exactly the reason it
would have passed with the rule deleted. The receivers are derived from the `: Cache<…>` and
`: Arc<Cache<…>>` declarations now, so a seventh cache field is covered the moment it is
declared rather than when someone remembers a list. Proved by planting a bare `index.get(&`
in the interior server: the widened guard names the file, the line and the receiver; the old
one saw nothing.

Widening it also found something immediately — `server.rs`'s reopen test, which reads a
cache with `get` on purpose, because "this entry survived a restart" is a statement about
`get` and cannot be made through `get_or_refresh`. The old rule skipped test modules by
accident, through a receiver name it did not know. It skips them on purpose now.

### Fixed — the README said `portal_sourced_text` means the text was altered

It does not. The caveat is attached wherever portal prose reaches an answer, whether or not
anything was cleaned; alteration is reported separately as a `partial_coverage` naming what
was removed. The README said *"Free text from the portal was capped or had control
characters stripped"* in its caveat table and *"labelled with `portal_sourced_text` when text
is altered"* in its FAQ — two places, the same inversion.

It matters because it inverts what a client should conclude from the caveat's **absence**.
Under the README's reading, no `portal_sourced_text` means nothing was altered, so the prose
is clean; under the real one it means there is no portal prose in the answer at all, and
says nothing about safety. `SECURITY-MODEL.md` has this right, and records the same
inversion as a defect measured on 2026-08-04, where a pair of tools *"attached the label only
when something had been stripped, which inverts what the label means."* The README had it back.

### Fixed — P0: three of four INS parsers read a failure as an empty answer

This portal answers **HTTP 200 for failures**, so the body's status attribute is the only
real signal — and that attribute lives on the root element. Each parser therefore reads it
from inside a `match` arm on the root's name, which means a document that never carries that
root is never status-checked. It was not refused either: every parser reads to EOF and
returns whatever it accumulated, and for such a document that is nothing.

`parse_series` returned `Ok` with **zero observations**. A `<Fault>` body, an HTML error
page that happens to parse, or a renamed root all arrived there and came back out as a
statistics tool reporting that an indicator has no data — a claim about Tunisia, not a parse
result, and one the caller has no way to distinguish from the genuine article.
`parse_dimension_elements` returned a dimension with no elements and no name. `parse_borders`
failed, but only by accident and with the wrong message: no root means no `<Start>`/`<Finish>`
either, so it told an operator to look for two numbers inside an element that was never there.

**The rule already existed, correct, in the fourth parser.** `parse_structure` has carried a
`root_checked` flag and a `Malformed` error for as long as it has existed. Three siblings
written to the same shape were written without it, and nothing could see the difference —
which is this repository's recurring defect shape exactly: not a fact copied and left to
diverge, but a rule decided separately at each of several indistinguishable sites. So the
remedy is the one that has worked here before: one `xml::require_root`, called by all four,
and a scan that fails when a parser calls `reject_dtd` and not `require_root`. Four
behavioural tests prove each parser refuses; the scan is what catches a *fifth* parser
written next month, which is the case the four cannot see.

### Fixed — P1: `search_ins_indicators` returned ten of two hundred and said nothing

`Elements::search` ranks every node in the dimension and then takes the first `limit`. The
count it discarded went with them, so a caller asking for ten matches out of two hundred got
ten — in a shape indistinguishable from a dimension that contained exactly ten. A model shown
that takes the best of ten as the best there is.

The tool already had a caveat for the *opposite* case, an empty result, which is the less
misleading of the two: nothing announces itself. This is the third time this family has
fixed the same silence — the tabular column cap and twice in the CKAN tools — so it is fixed
the same way it was there: `Caveat::Truncated`, the variant every other truncating tool in
the workspace attaches, so a client that handles truncation handles this too. The exact
number the caveat cannot carry is a new `total_matched` field on the result, because
"matched 200, showing 10" is what a caller needs to decide whether to narrow the query, and
a caveat sentence cannot be read programmatically.

`search` returns a `SearchHits` now rather than a bare `Vec`, which is what makes the count
available at all. Two guards, and the pair is the point: one proves a truncated search
reports what it left out, the other that a search exactly filling its limit claims nothing —
a guard that fired whenever `matches.len() == limit` would attach a truncation caveat to a
complete answer, telling a model to distrust something correct.

### Fixed — P1: two columns that sanitise alike became one

`Sanitiser::row` cleans a DataStore record's keys as well as its values, which is right —
column names are portal-authored text like anything else. It then collected the pairs into a
map. Cleaning is lossy on purpose, so two columns whose names differ only in the characters
being removed — `Total` and `Total` with a trailing bidi override — arrive at the same name,
and the map keeps whichever came last. Fewer columns came out than went in, with no error, no
caveat naming it, and nothing in the shape for a caller to notice. `Sanitiser::json` had the
same hole for nested objects.

Both are lossless now: a name already taken gets ` (2)`, ` (3)` and so on, skipping any
suffix a portal column already uses. The suffix is deliberately ugly, because it is not a
name the portal chose and a caller reading `Total (2)` should be able to tell. Four guards,
each catching a different way to get it wrong — reverting either site, and a suffix that
ignores the names already present.

### Fixed — P0: both of `tn-cache`'s maps grew for the life of the process

`Cache` keeps two `HashMap`s and neither had a way to shrink. The in-memory map had exactly
one `remove`, inside `invalidate`, which a runbook calls and nothing else. The per-key
refresh-gate map — `Arc<Mutex<()>>` per key, the thing that collapses a thundering herd into
one upstream call — had no `remove` at all, and `invalidate` does not touch it. So a
long-running server's memory grew monotonically with the number of **distinct** keys it had
ever seen, and nothing in the public surface could have shown it.

**The in-memory map was not even bounded by what it could serve.** An entry past
`ttl + max_stale` cannot be handed to a caller — `StoredEntry::freshness` returns `None` for
it — and it stayed resident anyway. Expiry alone would not have been enough either: a burst
of distinct reads inside one TTL is all fresh, all servable and all resident, so there is a
count as well as a clock. `CachePolicy::max_entries` defaults to 256, sized against the key
spaces this family actually has rather than against a memory figure — the interior portal's
210 datasets and the environment ministry's seven workbooks fit whole. The one genuinely
unbounded key space is the national catalog's resource ids, whose values are parsed tables
measured in megabytes, and `rows::parsed_file_cache` narrows its own bound to 64 rather than
making the preset's other two callers pay for its shape.

Eviction runs under the write lock the insert already holds, so it adds no locking: expired
entries go first because they are garbage by the policy's own definition, and only if the
map is *still* over its bound does anything a caller could have used get dropped — oldest
first, because that is the one closest to expiring anyway.

**Bounding memory alone would have been a bound a restart undoes.** `Cache::open` reads
every file in the directory back into the map, so evicting from memory while leaving the
file behind means the next open loads it again. Evicted entries are deleted from disk too —
outside the lock, best-effort and logged, on the same reasoning as the write in
`insert_complete` — and `open` sweeps after loading, because the bound is new and the cache
directories are not.

**The first version of the gate fix leaked on the only path that mattered.** The release was
written after an early `return` taken by callers that find the value already filled — which
is precisely what contention looks like: of eight callers for one key, one refreshes and
seven return there. The gate map therefore survived every herd, which is the only traffic it
exists to handle. It is a branch now, so the release runs on every path that got past the
lock, and the entry is removed only when this task is the last holder — checked with both the
guard and the local clone dropped, so a count of one means the map's own copy and a
concurrent refresher's entry stays for it to find.

Seven guards, each proved by reproducing the defect it forbids. Removing the `evict` call
leaves 40 of 40 fresh inserts resident under a bound of four; reversing the eviction order
alone keeps the oldest and fails the ordering guard while the bound guard still passes;
restoring the early `return` leaves five gate entries from five herds while the serial gate
test passes — that pair is the point, since the serial test is what a first attempt would
have written and it cannot see this bug. `entry_count` and `in_flight_count` are public
because "does this grow without bound" was a question nothing else could answer, and the
answer used to be yes.

### Fixed — P0: the host allowlist governed only the first request in a redirect chain

`build_client` set `reqwest::redirect::Policy::limited(5)` under a comment reading
*"Portal metadata is untrusted and redirects could leave the allowlisted host."* The
comment names the threat exactly. `limited(5)` caps the hop **count** and nothing else,
`HostAllowlist::check` ran once — on the URL a caller supplied — and the final URL was
never re-checked. There was no test.

**A redirect chain is chosen by the portal, and portal responses are the untrusted input
this crate exists for.** Any portal able to answer `302` could send the client to
loopback, into a private range, or to a cloud metadata endpoint, and the body came back to
the model as portal data — under a TLS profile selected for a different host. The reach
was `read_tabular_resource` and `read_pdf_resource`, whose URLs come from portal metadata
to begin with. Not hypothetical: `catalog.industrie.gov.tn` is recorded in this repository
as redirecting every URL it is given.

Every hop is checked now, and an off-family target is refused with
`HttpError::RedirectedOffAllowlist` **before the next request is sent** — the only point at
which refusing means anything, because for this class the request *is* the damage.
Classified with `HostNotAllowed` rather than `PortalUnavailable`: the portal is up, this
family declined to follow it, and the retry a `PortalUnavailable` suggestion invites would
refuse again for the same reason. It carries its own suggestion, because the useful reading
is narrower than "this portal misbehaved" — one *resource record* points off-family, so a
sibling resource usually works.

**Proved against a real socket, because the policy cannot be unit-tested.**
`reqwest::redirect::Attempt` cannot be constructed outside `reqwest`, so
`redirect_allowlist.rs` drives a real client at a loopback listener answering
`302 Location: http://169.254.169.254/latest/meta-data`, and asserts both that the call is
refused **and that the server was never asked for the target** — a refusal after the fact
would not be a fix. Restoring `Policy::limited(5)` fails it. A second test holds the other
edge: a same-host redirect is still followed, so this is not "refuse all redirects", which
would break the portal that redirects every URL to itself.

`HostAllowlist::from_hosts` was one of the items #56 recorded as an unused `pub` — offered
API with no in-tree consumer, documented *"for tests"* with no test calling it. It is what
these tests are built on.

**The first version of this fix checked the host and not the scheme, and that gap is
closed in the same Unreleased section rather than quietly.** A portal answering
`https://catalog.data.gov.tn/…` with `Location: http://catalog.data.gov.tn/…` stays inside
the allowlist by every test above and still moves the exchange onto the wire in the clear —
and the `PlaintextNotPermitted` gate cannot catch it, because that check runs once, on the
URL a caller supplied, before any hop. Which is the same failure this entry is about,
reappearing one layer down in its own remedy. `HttpError::RedirectDowngradedToPlaintext`
now refuses it, distinctly from the off-allowlist case because the host may be perfectly
legitimate and only the transport changed.


**The lesson is the one the security model keeps relearning**, and it is recorded there: a
control that runs once, at the edge, does not survive a protocol that lets the other side
choose what happens next. The comment proved the risk was understood; the enforcement was
never written.

### Fixed — four defects in `tn-http` that a read of the shipped code found

None of these were found by a test failing. They came from reading the crate against what
its own doc comments claim, which is the only way to find a defect whose shape is *the code
and its description disagree* — and all four are that shape.

**The 4xx excerpt was documented as redacted and was not.** `body_excerpt`'s doc comment
has said *"a short, redacted excerpt"* since it was written; the code took the first 200
characters verbatim, `Display` rendered them into the error message, and `mcp.rs` handed
that to the model. So the one prompt-injection control this project has was bypassed by any
portal able to answer 4xx — and the sanitisation conformance suite could not see it, because
that suite checks *result assemblers* and this is the error path. `redact_excerpt` now
strips control and bidirectional-override characters, collapses whitespace, and **then**
truncates. That order is the point: cutting first and cleaning after lets a stripped prefix
pull unseen bytes into view, which is its own test. It redacts formatting and does not
pretend to detect intent — `SECURITY-MODEL.md` is explicit about not attempting that, and
the test asserts the words survive.

**`Retry-After` read one of the two forms RFC 9110 permits.** An HTTP-date —
`Retry-After: Wed, 21 Oct 2026 07:28:00 GMT`, exactly as legal as `3600` — failed
`parse::<u64>()` and fell through to a one-second default. Both halves of that were wrong:
the client hammered a service that had asked for an hour, and the error told the model the
portal had asked for one second. Worse, `max_retry_after` exists precisely to refuse a wait
that is too long, and it could never fire on that form, because the value had already been
rewritten to one second before it was compared. Both forms are read now, a date already
past is a zero wait rather than an underflow, and a value that is neither is reported as
unreadable rather than invented.

**`read_capped` built its transport errors with a literal `attempts: 1`.** A connection
reset mid-body — the documented reason `opendata.interieur.gov.tn` has retries at all —
reported *"after 1 attempt(s)"* however many had actually been made, with the true count
sitting in a variable one stack frame up. The same defect shape this crate already fixed
once for `CertificateRejected`.

**The plaintext gate asked the client's profile instead of the URL's host.** A client is
built with a profile chosen for one host, but the allowlist it carries spans the whole
family — so `PortalClient::for_host("dataportal.ins.tn", HostAllowlist::portal_family(), …)`,
which is how `tn-ins-client` builds, was a `PlaintextHttp` client permitted to fetch **any**
family host in the clear, the pinned one included. `TlsProfile::for_host` is the table that
decides which two hosts serve no TLS, and it was never consulted. Proved by a test that
watches that exact client reach `http://catalog.data.gov.tn` before the fix.

That last one and the redirect-downgrade rule above are the same question — *does this move
the exchange into the clear* — so they are **one function**, `tls::would_downgrade`, called
from both sides rather than two copies to keep in step. This crate has been bitten once
already by a fact kept in two places that stopped agreeing; the caller's URL and a hop the
portal chose get the identical rule, and a redirect gets no more latitude than a caller.

### Fixed — P1: `find_transport_stops` read 2,137 of the 10,902 stops it advertises

Measured, not estimated: 1,000 + 1,000 + 91 + 14 + 32. Two of the five pinned resources
hold more rows than one page — the `Référentiel national d'arrêts` has 8,148 and the
TRANSTU reference 2,617 — and the read took one 1,000-row page from each and stopped. The
other **8,765 stops were never fetched, and nothing in the answer said so.**

**The failure is not the truncation, it is the silence.** `matched` counts the rows that
arrived, so "3 stops within 10 km of Sfax" was returned with exactly the confidence of a
complete answer when the true figure was whatever the unread 80% held. A short answer a
caller can see is short is a different thing from a wrong answer.

**The cause is a comment that was true when it was written.** `ROWS_PER_RESOURCE` carried
its own justification — *"the largest pinned resource has 929 rows and the whole map is
1,519, so this reads everything rather than paging"* — and that is a correct description of
`openculture.toml`, which it was written for and still fits. Then `find_transport_stops`
was pointed at the same function against `transport.toml`, and nobody revisited the
constant, because nothing had to fail for it to become false. One page still came back,
the rows in it were real, and every assertion in the live suite passed. The tool's own
description has said *"10,902 stops"* the whole time.

So the constant is a page size now, the read pages to the end of each resource, and a
resource that is not read whole says which one and by how much, as a `PartialCoverage`
caveat naming both numbers. **Measured after the fix: 10,898 of 10,902 mapped, in 6
seconds** — the four missing rows are dropped at the coordinate and name checks, which is
what those checks are for.

Three things keep it fixed, rather than one:

- The live suite asserts coverage against **the map's own declared totals** rather than a
  literal, so editing `transport.toml` moves the expectation instead of invalidating the
  test. Restoring the single-page read fails it at 2,137 and prints the caveats naming both
  short resources. The assertion it replaces was `matched > 0`, which 2,137 satisfies.
- A unit test refuses any map declaring a resource larger than the ceiling, so a future
  30,000-row resource fails at `cargo test` instead of shipping and quietly caveating a
  fifth of an answer. The ceiling is a backstop against a portal that *grew*, not a budget
  the maps may be written past.
- `taxi.rs`, the sibling module in this same crate, has always emitted a caveat when it
  hits its own read cap. The pattern was known here; `places.rs` simply never got it.

### Fixed — P1: two or more search filters made `search_datasets` fail outright

Not "returned too much" — **`HTTP 409`, every time.** CKAN's action API does not forward
query parameters to Solr, it interpolates them, so two `fq` values arrive as a Python list
and land in the Solr query as a list *literal*:

```text
+capacity:public ["organization:\"sonede\"", "res_format:\"PDF\""] -dataset_type:harvest
```

Solr reads `[…]` as a range query, cannot parse it, and answers `400`; CKAN relays that as
`409` with `"__type": "Search Error"`. **Measured on `catalog.agridata.tn` and
`catalogue-data.transport.tn`, 2026-08-20** — both refuse.

`catalog.rs::build_filters` emits up to six filters: `groups`, `res_format` and four sparse
scheming fields. So the entire filtered half of the family's most-used tool had been
returning an error to any caller who combined a theme with a format, and no test had ever
sent more than one filter.

The filters now go out as **one** `fq`, each clause parenthesised and joined with an
explicit ` AND ` — not the bare space CKAN's own web UI emits. A space means AND only while
Solr's `q.op` is `AND`; on a portal configured the other way the same string silently
becomes an OR and the answer is too wide, which is worse than the error it replaces.
Verified on both portals that `(res_format:"CSV") AND (res_format:"JSON")` returns 0 where
either clause alone returns 116 and 20. A single filter is still sent verbatim, so the
common case is byte-for-byte what every recorded fixture was captured against.

A live test sends the pair that used to `409` and asserts the narrowing as a *relationship
between counts* rather than against a recorded number — the portal's contents change, but
"a second filter cannot widen the result" holds whatever it holds. Reverting to repeated
`fq` fails it with the Solr error quoted verbatim.

### Fixed — P0: the decompression-bomb guard read a number the attacker writes

`check_archive_safety` summed `entry.size()` across the zip central directory — the
uncompressed size each entry **declares** — and decided from the total. Nothing verifies
that field. Overwriting it is one 4-byte store per entry, and it changes no compressed
data at all.

**Measured 2026-08-20 on a purpose-built workbook.** A 1.2 MB XLSX holding 364 MB of
compressible sheet XML is correctly refused:

```
refusing to decompress: 364001523 bytes from 1237215 (ratio 294:1) exceeds the configured limits
```

The **same bytes**, with each declared size rewritten to 4096, passed the check and were
expanded in full — 294× amplification and 54 seconds of CPU. Every input to the safety
decision was under the control of the party the check exists to defend against. A cheap
check that reads a field the attacker writes is not a cheaper safety check; it is a slower
way of having none.

Entries are now expanded to a byte sink under a running budget, and the ratio computed
from bytes actually produced. Nothing is retained — the peak cost is one 64 KiB buffer
whatever the archive — and the read **stops at the budget** rather than measuring how far
past it the file goes: the hostile file above is now refused in 5.9 seconds instead of 54.

`calamine` decompresses again when it opens the workbook, so a legitimate file is expanded
twice. That is bounded on both ends, by `max_input_bytes` going in and
`max_uncompressed_bytes` here, and it buys the only version of this check that a hostile
file cannot answer for itself.

The guard builds both archives, rewrites the declared sizes in the test body where a
reader can see how little it takes, and asserts they are refused alike. Restoring the
declared-size check makes the second half fail while the first still passes — the exact
shape the defect had.

### Fixed — P0: Excel date cells came back as the day count, typed `Integer`

`Data::DateTime` carries an `ExcelDateTime`, and calamine's `Display` for it writes the
raw serial. So a cell holding 2023-03-15 became the string `45000` — and
`infer_column_type`, seeing a column of digits, declared it **`Integer`**. Two harms from
one line: a date no reader can read, and a *declared type* inviting arithmetic on a day
count whose epoch appears nowhere in the answer.

Both now render as ISO 8601, which is what `Data::DateTimeIso` has always done in the same
`match` — this is the sibling variant being made to agree, not a new idea, and the MCP
layer serialises it identically either way. A date with no time stays a date rather than
gaining a `T00:00:00` the spreadsheet never asserted; a duration renders as elapsed time
and is not wrapped into a clock, because `36:00:00` is a real value in that column.

The epoch arithmetic is `to_ymd_hms_milli`'s, not ours — it is public, needs no `chrono`
feature, and already handles the 1904 date system and 1900's phantom leap day, which are
exactly what a hand-rolled version gets subtly wrong. The tests check anchors that can be
verified by hand (serial 1 is 1900-01-01, serial 45000 is 2023-03-15) and assert that
nothing rendered still parses as a number.

### Fixed — P1: one damaged byte re-encoded the whole file

`decode_text` read `if had_errors { windows_1252 }`, and `had_errors` is true when **any**
byte sequence in the input is invalid. So a 10 MB Arabic CSV that is good UTF-8 apart from
one truncated character — a portal export cut mid-sequence, which is ordinary damage in
this family — was re-decoded end to end as Windows-1252, and every Arabic character became
mojibake. Nothing failed. The answer was simply wrong, in a way that reads as the portal's
fault.

The fix needs no threshold to tune, because the evidence is already in the data: bytes
that **successfully** decoded as non-ASCII UTF-8. Long runs of valid multi-byte sequences
do not occur by accident in Windows-1252 text, where every accented byte is a lone high
byte and therefore invalid UTF-8.

| Input | Decoded non-ASCII | Replacements | Verdict |
|---|---|---|---|
| Arabic UTF-8, one byte damaged | thousands | 1 | UTF-8, damage kept visible |
| French Windows-1252 | 0 | one per accent | Windows-1252 |
| ASCII with one stray high byte | 0 | 1 | Windows-1252, and identical anyway |

When UTF-8 wins the replacement characters stay in the output. A `U+FFFD` in a cell is the
truthful rendering of a byte that was damaged before this crate saw it. A real
Windows-1252 export is still recovered — that is what the fallback is for, and it has its
own test.

### Fixed — P1: columns past the cap vanished without a word

Both read paths carried `.take(limits.max_columns)` and nothing recorded that the take had
taken anything. `TabularTable` now carries `dropped_columns`, surfaced as
`PartialCoverage` rather than `Truncated` — `Truncated` reports row counts, and using it
for columns would name the wrong dimension.

Rows and columns are different losses. Rows are cut off the bottom, which a reader expects
and can page past. Columns vanish from the **shape** of the answer, so a model asked what
fields a dataset has is handed a complete-looking list that is not the list — worse than a
short answer, because nothing in it invites a second look.

### Fixed — P1: a CSV starting with `,,` renamed every column

The workbook path has skipped leading blank rows since it was written; the CSV path never
did. The `csv` crate drops genuinely empty *lines*, so the gap only showed for a line of
separators: `,,` is three blank fields, not an empty line. That row became the header —
every column renamed `column_1`, `column_2`, `column_3`, and the real header returned as a
data row. The two read paths now agree.

### Investigated — reported as a defect, and it does not reproduce

The row cap was reported as being charged for leading blank rows, so that a truncated
table would report `truncated: false`. **Checked on 2026-08-20 against purpose-built
workbooks** — three empty leading rows, and a title in `A1` above a blank gap — and both
report `truncated: true` with the correct count, before and after any change.
`calamine`'s `worksheet_range` trims empty rows off the start of the range, so the
`.take()` never saw them, and the `csv` crate skips empty lines for the same reason.

The count is on rows *kept* now anyway, because the version that does not depend on
somebody else's trimming was one line away and that dependency was nowhere written down.
Recorded as a latent edge removed, not a bug fixed. Investigating it is what turned up the
`,,` defect above, which is real.

### Fixed — P0: INS observations were a cross product presented as a series

`get_ins_observations` constrained the indicator dimension, and the region dimension when
one was given. **Every other dimension of the cube was left unconstrained**, and this
portal answers an unconstrained dimension by expanding it — so the response is the cross
product, flattened into one list.

**Measured 2026-08-20 on `OBJ6943049`, *Projection de la population*** — dimensions
`Régions`, indicator, `Genre`, `Tranche d'âge`. One indicator key, three years, no other
filters: **1,782 observations**, 54 sharing each year, distinguished only by opaque
numeric coordinates like `OBJ6943089: 27968549`. A model reading the first figure for 2014
as *the* projected population gets one age band of one sex in one region, with nothing in
the answer marking it as such. This is not an edge case: **71 of the portal's 78 cubes**
carry Custom dimensions.

Three changes, and the order matters — the last is what makes the first two reachable:

- **`filters`**, a new argument mapping dimension id to element key, so a caller can
  constrain the rest. Validated by the same `validate_against` that catches a mistyped
  region dimension, for the same reason: an unrecognised id is not rejected by the portal,
  it drops the filter and returns the whole cube.
- **`stratified_by`** on the result, naming each dimension the answer is actually split
  across, with the cube's own label — `Genre`, `Tranche d'âge` — and how many elements of
  it appear. Detected from the response rather than the cube's declared shape: a dimension
  that exists but holds one element splits nothing, and reporting it would cry wolf on 71
  cubes.
- **A caveat** saying the figures share periods, that reading one as the value for its
  period would be wrong, and which dimensions to pass in `filters` to get a single series.
  Constraining them then collapses the split, which the live test checks — a caveat that
  gives advice has to have that advice work.

### Fixed — P1: `indicators: []` asked for the entire cube

The argument has been documented *"At least one"* since it was written and nothing enforced
it. `Selection::validate_against` cannot catch it either — that check refuses dimension ids
the cube does not declare, and an empty list produces **no dimensions at all**, so there is
nothing for it to object to. The request went out unconstrained: the 251,141-observation,
29 MB response that `validate_against`'s own doc comment cites as the reason it exists,
reached through the one input it cannot see.

Refused now, before anything is sent, and the message says why an empty list is not a
request for the default.

### Fixed — P1: "Omit for the national total" was a wrong instruction, not a vague one

`region`'s documentation said flatly *"Omit for the national total"*. Measured on two
cubes: on `C_NSO` the answer does come back with `RDS_DICT_REGIONS_NSO: "0"` — Tunisie —
exactly as promised, which is presumably why it was written. On `OBJ6943049` the same
omission returns **all 31 regions**.

It sends no region constraint; what the portal does with that is per-cube. The wording now
says so and names both measurements. When a region does expand it appears in
`stratified_by` with its caveat, so the case the old wording got wrong is now the case the
answer describes.

### Fixed — P2: the no-data caveat blamed the indicator, including when it was fine

`Outcome::NoSuchSelection` always said *"the indicator key may be a grouping node rather
than a measurable leaf"* — including on a call whose indicator had just been resolved
successfully out of the dimension elements a few lines above, and whose empty part was the
region or a `filters` key. Sending a model to re-check the one component known to be good
is worse than saying nothing. When the selection has more than one part, the caveat now
names all of them and says to vary one at a time.

### Fixed — P0: the sanitisation audit had never looked at the failure path

The 2026-08-04 audit that put a `Sanitiser` into every tool returning portal text looked
at **result assemblers** — what a tool returns when it succeeds — and the conformance suite it left
behind has held that line since. A tool *failure* is also a string the model reads, and
nothing checked those at all.

Of the four `impl From<E> for ToolFailure` conversions in the workspace, **three passed
portal-authored text straight through**:

- **`tn-http`** put the first 200 bytes of any 4xx response body into the message, under a
  doc comment calling it *"a short, redacted excerpt"*. Fixed earlier the same day; it is
  what started this.
- **`tn-ckan-client`** rendered `CkanError::Api` as `"{portal} rejected {action}:
  {message}"`, where `message` is CKAN's own string — reachable on any call a portal chose
  to reject, on all four portals.
- **`tn-tabular`** rendered parser messages, and parsers quote the file: `calamine` names
  the zip entry it could not find, and a workbook names its own entries.

Each was written by someone who knew the rule. The suite could not see any of them,
because the rule was written about the success path and the failure path is a different
function in a different file.

**`ERROR_PATHS`** is now a ledger beside `ASSEMBLERS`, recording for each conversion
whether its `Display` can carry portal text, where that text is cleaned, and the field
that makes it necessary. Cleaning need not happen in the conversion —`tn-http` redacts at
construction, in `client.rs`, which is *earlier* and therefore better, because the raw
bytes never enter the error value at all — so the ledger names a file and a needle rather
than assuming one place.

The half that makes it durable is `every_conversion_is_in_the_ledger`, which scans the
crates for `impl From<…> for ToolFailure` and fails on one nobody has classified. Absent
from the ledger is exactly what all three defects looked like. It matches the impl header
only, never a doc comment discussing one — `tn-mcp-common`'s `error.rs` explains at length
why a blanket impl was rejected, and counting that sentence is the mistake the live-suite
scheduling guard made twice.

### Fixed — P1: three more places where the same string was cleaned and not cleaned

All three carry portal text past a `Sanitiser` that is already in the function.

- **`interieur_server.rs`** ran `dataset_type`, `category` and `producer` through
  `clean.optional` for the `datasets` list, and the **same fields** raw through `distinct`
  into `available_types`, `available_categories` and `available_producers` — six lines
  apart in one struct literal. The raw copy is the one a caller reads to decide what to
  filter on. Now deduplicated *after* cleaning, so two values differing only by a stripped
  control character do not appear as two filter options, one of which matches nothing.
- **`catalog.rs::access_hint`** interpolated the portal's `format` into *"Format `{other}`
  is neither DataStore-queryable nor…"*, eight lines above `summarise_resource` cleaning
  that identical field into `format`.
- **`rows.rs::not_queryable`**, the degradation path, put `format` into the answer raw,
  interpolated it raw into `next_step`, and handed `finish` an empty caveat list — so the
  result carried no `portal_sourced_text` label either. Every sibling outcome in that
  module cleans and labels. This is the *common* case: roughly 96% of the national
  catalog's resources are not in the DataStore.

### Fixed — P1: `format` was uppercased, and `res_format` is matched byte for byte

`search_tunisian_open_data(format: …)` sent `res_format:"{}"` with `to_ascii_uppercase()`,
on the reasonable-looking theory that formats are written in capitals. Solr's `res_format`
is a **string** field, matched exactly, and its contents are whatever the person who
uploaded the resource typed.

**Measured on `catalog.agridata.tn`, 2026-08-20:**

| Query | Datasets |
|---|---|
| `res_format:"word"` — as the portal stores it | **7** |
| `res_format:"WORD"` — as the tool sent it | **0** |
| `res_format:"XLSX"` | 776 |
| `res_format:"xlsx"` | **0** |

That portal declares thirteen formats and **four are not upper case**: `word`, `GeoJSON`,
`ODS`, `JPEG`. Nine of thirteen worked by luck; the other four returned "nothing here"
about resources the portal was holding, and `GeoJSON` is the one a caller is most likely
to want.

The spellings cannot be guessed, so they are asked for: one `rows=0` facet query over
`res_format` before the search. The caller's string is matched case-insensitively against
what the portal reports, and the filter is built from **the portal's own spelling** — or
from all of them when a portal stores both `CSV` and `csv`, with a caveat saying so.

When nothing matches, the call is **refused with the list of formats the portal does
have**, spelled as it spells them. An empty result for a format a portal never uses is
indistinguishable from an empty result for one it uses and this call spelled wrongly, and
the caller cannot tell which without the list.

`SearchQuery::faceting` and `PackageSearchResult::facet_values` are new in `tn-ckan-client`
to make that request. `search` is now `pub` so the live suite can drive it, and
`format_case_live` is scheduled in `portal-drift.yml` like every other live suite.

The unit test that covered this asserted `res_format:"CSV"` from `format: "csv"` — it
asserted the uppercasing, so it *encoded* the defect. Rewritten to check what
`build_filters` still decides, plus that it does not guess a format filter at all.

### Added — `ToolFailure::suggestion()`

`kind()` and `message()` had accessors; the suggestion did not. So every `.suggesting(…)`
in the workspace was **unverifiable from outside the crate that wrote it**, and the
suggestion is the half of a failure that decides what the model does next: a test could
assert a call was refused and not that the refusal was useful. Found while writing the
test above, which needed to check that a refusal costing a facet request spent it on
advice.

### Fixed — P1: a column whose name contains a comma broke the whole query

CKAN's `fields` parameter is a comma-delimited string with **no escape**, so it re-splits
whatever it is handed. Measured live 2026-08-20 on openculture resource
`815055b3-d334-467e-b51d-c08f0d4a905c`, whose columns really are
`["_id", "gov_name_f", "gov_id", "musees,sites et monuments", "Visites"]`:

```text
fields=gov_name_f,musees,sites et monuments
  -> HTTP 409  {"fields": ["invalid value \"sites et monuments\""]}
```

The whole query failed — including the column that was fine — and the model was told a
column **it never named** was invalid, which is advice it cannot act on about a string it
did not write. Three of the 6,529 column ids recorded under `fixtures/ckan/` contain a
comma, across two portals. `models.rs` already says of these ids *"Do not reconstruct or
normalise these"*, and `filters_json` protects the **filter** path by serialising to JSON;
the projection path was left on a delimiter join.

The projection is done in the client now for exactly those cases: whole rows are fetched
and the columns selected locally, so the caller gets precisely the columns it named. The
only thing that changed is where the selecting happened, which is not a property of the
answer. `distinct` is refused rather than emulated — CKAN applies it across the table and
this sees one page, so a local version would answer a narrower question under the same
name. A column the resource does not have is still refused, as `CkanError::Api` with
`error_type: "Validation Error"`, which is what CKAN itself sends: the local path must not
be a way to get a different answer.

### Fixed — P1: a byte offset from a folded string, used on the unfolded one

`governorate_of` did `fold(title)`, found `gouvernorat` in the folded copy, and sliced the
**original** at that index. `fold` shifts byte offsets three separate ways: it trims
leading whitespace, it lowercases, and it maps two-byte accented characters onto one-byte
ASCII.

So `Réseau — Gouvernorat de Béja` yielded a governorate of **`t de Béja`** — reproduced
exactly by restoring the old line. And when the shifted index is not a character boundary,
`get` returns `None` and the line comes back with no governorate at all. Both failures are
quiet: one is a name no filter will match, the other is a line that vanishes from a
governorate search.

Searched in the original now, case-insensitively. `gouvernorat` is pure ASCII, so accent
folding has nothing to do with *finding* it.

The prefix strip had the same shape and is fixed with it: the list held `de `, `De `,
`d'`, `d’` and `D'` — five of the eight spellings it would need — so `GOUVERNORAT DE SFAX`
came back as `DE SFAX`. Compared case-insensitively now. Enumerating capitalisations is
the same mistake as uppercasing `res_format`: the portal chooses the case, and no list
stays complete.

### Fixed — P2: the published date carried the breadcrumb's separator

Each interior breadcrumb item is
`<li><a>2022/08/19</a> <span class="divider">|</span></li>`, and the selector took the
`<li>` — so `published` came back as `2022/08/19 |` on every dataset the portal lists,
from a field whose own documentation says `YYYY/MM/DD`. Nothing parses it in this tree, so
the pipe travelled all the way to the caller, where it is not a parse failure but a date
that will not parse. The selector takes the anchor now, and trailing separators are
stripped as well, so a portal that moves the divider inside the anchor does not
reintroduce it.

### Fixed — P1: every download built a new client, and with it a new rate limiter

`rows.rs` called `PortalClient::for_host` on **every download**. The per-host token bucket
lives inside the client, so each call got a fresh bucket with its full burst available —
which means the rates this family measured, argued about and recorded in `rate.rs` never
applied to the one path that fetches whole files. `read_pdf_resource` and
`read_tabular_resource` could be called in a loop and the limiter would agree every time,
against the requests that cost a portal the most.

The limiter is not the only cost: a new client is a new connection pool and a new TLS
configuration, so every download also paid a fresh handshake to a host it had just spoken
to.

One client per host now, held for the process, because a rate limit that resets is not a
rate limit. Checked by pointer identity rather than by timing requests — a timing test
would be a slow test of `governor`, and what broke here was not the limiter but whether
anything kept it.

### Fixed — P1: the drift workflow's failure mode was silence

All thirteen live suites ran under one `timeout-minutes`, and a GitHub job timeout kills
the **whole job** — including the accounting step whose entire purpose is to report how
much was actually verified. So "the suites took too long" produced no log, no artifact and
no verdict, from the workflow built to end silence about drift.

**Timed 2026-08-20, the first time all of them were run and measured — and the first thing
to say about the numbers is that they vary by two to three times between runs.**
`transport_live` measured 97s and 265s on two runs an hour apart; `resource_liveness_live`
measured 610s and 1347s. They characterise the portals' variance, not the suites' cost, and
a table of single-run figures would read as a precision that is not there.

What is stable across runs:

| Suite | Seconds, order of magnitude |
|---|---|
| `resource_liveness_live` | **600–1400** — the whole budget, on its own |
| `transport_live`, `interieur_live`, `resource_host_survey_live` | 100–300 |
| `climate_live` | ~100 |
| everything else | under 30 |

One suite is in a different class from all the rest — it fetches every one of agridata's 53
resources — so this was not hypothetical slack. The 20-minute per-suite cap covers both
measurements of it.

Each suite gets its own 20-minute `timeout` now, and the exit code is written into the log
where the accounting step reads it: a suite that runs long costs itself and **says which
one it was**, rather than costing the eleven after it and saying nothing. The job budget
is raised to 75 minutes, because 50 was never derived from anything — but the number is
not the fix.

`set +e` around that one pipeline rather than the `|| true` it replaces: the step runs
under `bash -e`, so a failing suite would abort the loop, and `|| true` also resets
`PIPESTATUS`, which is the exit code being read. The whole function was exercised directly
against a failing suite and a timed-out one before being committed, because a workflow
that cannot be run here is otherwise only checked by parsing.

The report also prints per-suite wall clock, so the budget above stays derived from
measurement rather than from the last time someone guessed.

### Fixed — P1: five of seven caches served stale data dated *now*

`tn_cache::Cache::get_or_refresh` serves the last complete value when a refresh fails.
That is deliberate and right — a ministry website being briefly down should not turn a
working answer into an error — and it logs a warning saying so. It returns `Cached<T>`: a
value **and** its freshness.

**Five of the seven call sites took `.value` and dropped `.freshness` on the floor.** Two
consequences from one discarded field:

- no `Caveat::Stale`, so the model was not told the portal had not answered;
- **`retrieved_at` stamped with *now***, because that is what the surrounding code had to
  hand — so the answer stated a fetch time at which nothing was fetched.

The second is the worse one. A missing caveat is an omission; a timestamp naming a moment
when nothing happened is an assertion, and `retrieved_at` documents itself as *"When it was
fetched"*. A caller checking freshness the way that field invites was told the data was
current. The whole interior catalogue — a 21-page crawl — could be a day old and the answer
said it had just been read.

**The reasoning was already written down, at one of the two sites that got it right.**
`rows.rs` carries a paragraph explaining that serving a cached value while claiming the
portal was asked *"said something untrue to the model"*. It is correct and thorough, and it
is in one of the two files that did not need it. That is this repository's recurring shape
one level down from the one #56 names: not a fact copied and left to diverge, but **a rule
decided per call site**, where the sites are indistinguishable and nothing enumerates them.

`ResultEnvelope::from_cache` and `DocumentMetadata::from_cache` do both halves from the one
fact: subtract the age from `retrieved_at`, attach `Caveat::Stale`. They take a `Duration`
rather than a `Freshness` because `tn-mcp-common` does not depend on `tn-cache` and should
not start — the envelope is the MCP vocabulary and the cache is one of several things that
can produce a value for it. `tn_cache::Freshness::stale_age()` is the other half.

Two sites now combine **two** ages with `max()`, because an answer is only as fresh as its
oldest part: `get_ins_observations` rests on the cube catalogue *and* the dimension
elements that supply every figure's attribution, and `read_environment_inventory` rests on
the workbook discovery *and* the parsed workbook. Citing the newer half would be the same
misdating in a subtler place.

**Three `search` tools cannot report it, and that is on the record rather than silent.**
`SearchHits` is `{ results }` and nothing else, by contract — a deep-research client reads
that array by position and there is nowhere to put a caveat. Each of the three binds the
age to `_cannot_report_staleness` with the reason beside it, so the gap is a decision and
not an oversight repeated. `fetch` carries `metadata` and does report it.

**The sixth site was half-fixed, and fixing the other five is what exposed it.**
`read_tabular_resource` has attached `Caveat::Stale` since it was written — one of the two
that read the freshness at all — and that was only half: the caveat said the file was hours
old while `retrieved_at`, two fields away, said it had just been fetched. Correcting the
five that said nothing left this the only place in the tree contradicting itself **inside a
single answer**, which is a worse state than either half alone. It goes through
`from_cache` now, so the caveat and the timestamp come from one fact and cannot disagree.

`tests/conformance/tests/cache_freshness.rs` is the ledger, in the shape that has worked
several times here: `CACHE_SITES` records what each file caches and the needle proving it
reads the freshness, and `every_get_or_refresh_is_in_the_ledger` scans the crates and fails
on a call site nobody has classified. Absent from the ledger is exactly what all five
defects looked like.

**The first version of that guard did not work, and breaking it is how that was found.**
Its needle was `stale_age` alone — which also matches the *parameter* of every `from_cache`
call and the local variable holding the result, so deleting the read and passing `None` left
it green. The needle is `freshness.stale_age()` now, receiver included.

`provenance.rs` failed the moment the first server switched, which is the behaviour that was
wanted: its rule is a closed list of constructors rather than a pattern, so `from_cache` had
to be named. A *fifth* way to build an envelope still fails there.

### Fixed — four caveats that described something other than what happened

A caveat is advice a model acts on. These four were not merely vague.

**`get_climate_observations` advised the one argument that cannot work.** The row-cap
caveat said *"narrow with `measurement` or `from`/`to` to reach older observations"*.
`measurement` is sent to the portal as a DataStore filter, so it does. `from` and `to` are
**not**: they are applied by `within()` to the rows that already arrived, so narrowing by
year filters the same recent window and can only return fewer of the rows the call already
had. A caller following that advice tries it, gets less, and has no way to see why.

They cannot be pushed down — CKAN's `datastore_search` filters are exact-match, a date
range is not expressible, and the comparison that would express it needs
`datastore_search_sql`, which this family declines to open. So the sentence now names the
argument that works and says plainly that the other two do not, rather than offering three
remedies of which one is real.

**`find_agricultural_tables` reported 403 datasets and had looked at 200.** One request of
`rows=200`, with `datasets_matched` taken from Solr's true count. The remedy offered was
*"narrow with `query` to reach them"* — and `query` never reaches Solr: it is applied by
`matches()` to the titles already in hand, so it filters the same 200. **The datasets past
row 200 were unreachable through any argument the tool accepts, while the result named
their existence.**

The search pages to the subject's real size now, up to a 1,000-dataset ceiling — five
requests at most, one for a small subject. `datasets_considered` is a new field beside
`datasets_matched`, because the difference between them is the fact the answer used to
omit: only one of the two numbers was there, so nothing distinguished 403-matched from
403-read. When the ceiling is reached the caveat says so and does **not** offer `query`,
which cannot reach a dataset the search never returned.

**A vanished transport resource told the operator to edit the culture portal's map.**
`Validation::describe` hardcoded `resources/openculture.toml` in both of its arms, and
`find_transport_stops` validates five *transport* resources through the same function. Each
resource carries the file it was loaded from now, stamped at load — the file name is a
property of where the map is, not something each entry should repeat.

**The sparse-filter caveat quoted the national catalog's numbers at every portal.**
`SPARSE_COVERAGE` was measured on `catalog.data.gov.tn` and its 2,897 datasets;
`search_tunisian_open_data` takes a `portal` argument. So filtering `spatial_geoName` on
transport produced *"restricts the search to the 53 of 2,897 datasets that declare it (1.8%
of the catalog)"* — about a catalog holding 136. A statistic attached to the wrong
population, given to a model as a measurement.

The remedy is not to guess the other three. Searching the national catalog gets the
measurement, named as the national catalog's; searching anywhere else gets the true and
more useful statement — that the field's sparseness **there** has not been measured, and
that the figure this project holds is not a claim about that portal.

**Fixing the caveat left the half a model reads first.** One measurement was stated in
three places: the constant, the three argument descriptions, and the tool description. Only
the constant feeds the caveat; the other two are schema text, read *before* a model decides
to call, and both still said *"Present on ~21.7% of datasets"* as though every portal had
been counted. Now qualified, and guarded — the new test reads the schema a client is
actually served, rather than the source, so a doc comment that stopped reaching the schema
does not pass.

**And `fetch` on the CKAN server re-stamped the clock.** It copies `read_tabular`'s
caveats — including `Caveat::Stale` — into `DocumentMetadata` and called
`DocumentMetadata::new(…, SystemClock.now_unix(), …)`, putting a timestamp of *now* beside
a caveat saying the file was hours old. The same shape as the interior server's `fetch`,
found the same way and fixed the same way: inherit `envelope.source.retrieved_at` instead
of reading the clock a second time. `DocumentMetadata::new`'s own doc warns that a second
caller formatting its own timestamp is how two timestamps in one answer come to disagree.

### Fixed — P1: the interior crawl was capped at a page count, not at the catalogue

`stated_total` reads the paginator's *"affichage de 10 enregistrement(s) sur 210"* off every
listing page, and the crawl compared it **only against zero**. The loop ran
`for page in 1..=LISTING_PAGES`, a frozen 21.

So a portal that grew to 250 datasets would be read to 210, and every count in the answer —
`total_in_catalogue`, the `available_types`/`categories`/`producers` facet lists, the tool
description's own *"210 datasets"* — would report the first 210 as the whole catalogue,
while the page said otherwise on each of the 21 pages that were read. The under-count
caveat could not fire either: it is `total_in_catalogue < EXPECTED_DATASETS`, and 210 < 210
is false.

The crawl pages to the portal's stated total now, re-read on **every** page so a catalogue
that grows mid-crawl is read to its new size, and clamped at `MAX_LISTING_PAGES` so a
portal reporting a nonsense figure costs a bounded crawl. `LISTING_PAGES` becomes the
fallback for a page whose paginator cannot be read at all, which is what it was always
suited to be.

**And the prose was bound to the constant**, which nothing had done: the tool description
and `INSTRUCTIONS` both state the catalogue size as a literal in a static string, so a
portal that grew would have left two sentences telling a model a number the code no longer
used. A string cannot interpolate a constant in an attribute, so the binding is a test:
the number has to appear, and it has to be `EXPECTED_DATASETS`. Changing the constant alone
now fails by naming the string that was left behind.

### Fixed — P1: metadata rows were labelled with a CSS class

`parse_detail` keyed the `#infodata` table by the **icon's `class` attribute** —
`icon-map-marker`, `icon-calendar` — and `MetadataField::label` documented itself as *"The
portal's own label for the field"*. `fetch` renders those pairs straight into the document
text a model reads, so `Couverture géographique: Tunisie` arrived as
`icon-map-marker: Tunisie`.

The justification was that the label text is unusable — *"one cell carries a stray
`</span>`, another a trailing space"*. Both true, and both what `collapse` and `trim` are
for. Read out of the committed fixture, the eleven labels are `Titre`, `Description`,
`Type`, `Catégorie`, `Nombre de Vues`, `Notes`, `Date de création`, `Date de modification`,
`Producteur de données`, `Couverture Temporelle` and `Couverture géographique` — every one
of them the word a reader wants.

The icon class stays as the fallback for a row whose label cell is genuinely empty, which
is the case the original worry was about. Nothing matched on the class keys, so nothing
downstream had to change. All eleven interior live tests still pass against the portal.

### Changed — two superseded drafts archived, and four specs that named things that do not exist

`Claude.md` has always said *"superseded drafts go in `docs/09-archive/`, which is created
when first needed"*, and `check-docs.sh` names that directory in its own error message as
the remedy. It had never been needed. It is now.

**`IMPLEMENTATION-WALKTHROUGH.md` and `PORTAL-BY-PORTAL-IMPLEMENTATION.md`** were the M0
build order, written before any of it existed, and they had been prescribing the opposite
of what happened for months: *"Implement MCP-07 and MCP-09"* (MCP-09 was decided not to be
built — six records, three of them test data), *"Implement MCP-06 and MCP-08 only after
backend verification"* (MCP-06 shipped; MCP-08 is parked, 503 on every path). Archived with
a note saying what superseded each claim, and de-indexed. Kept rather than deleted, because
a plan and what became of it are both part of the record.

**Four specs named crates, modules and states that are not in the tree:**

- **MCP-08 § 8** lists a `tn-industrie-mcp` crate and a `backenddetect.rs`; neither exists.
- **MCP-09 § 8** lists `tn-registre-mcp`, `inventorycrawl.rs`, `cataloguecache.rs`; none exist.
- **MCP-10** still called `app.openbaladiati.tn` reachability **UNKNOWN** — resolved
  2026-08-17 as NXDOMAIN from the zone's own nameservers, so no longer window would have
  helped — and still described its resource count as *"from a sample"*, superseded by a
  full census of 1,194 resources across the two hosts.
- **`limitation-log.md`** carried *"Interior portal detail-page URL pattern undetermined —
  Open"* while `tn-html-crawl` crawls all 210 of those pages and a live suite re-checks the
  census.

Each is marked with what is actually true rather than rewritten, because the parked
decisions themselves are unchanged and their reasoning is still the record.

### Fixed — the examples quickstart failed both of its first two steps from a clone

`examples/README.md` opened *"**1. Get a binary** — from Releases, or build one"* (with
`Releases` linked to a page that has nothing on it),
followed by a `sha256sum -c` of an archive the reader does not have. There is no published
release, so the Releases page is empty: **step one and step two both failed for anyone
starting from a clone, which is everyone.**

It is the one file that has to be true in two places with opposite premises.
`package-release.sh` copies `examples/` into every archive with `cp -r`, and
`readme-for-archive.sh` rewrites only `README.md` — so the marker substitution that keeps
the repository README honest never reached this file, and the guards protecting the archive
README never looked at it.

Rewritten so building from source leads, the Releases link carries the caveat, and the
verification step says who it is for. `the_examples_readme_is_true_from_a_clone_as_well_as_from_an_archive`
holds it there; reverting the wording and removing the build command each fail it.

### Added — a per-host retry budget, closing the last open item on #62

`retry.rs` recorded a contradiction against itself and the obstacle to fixing it: the
module note says registre needed roughly ten attempts and a 2026-08-17 re-measurement put
it at **~17% availability in correlated bursts**, while the default gives five — *"raising
it is not a one-line change because the ceiling is shared with every other portal."*

`RetryPolicy::for_host` unshares the ceiling, so the objection is gone. The default stays
five and is now the right number for the hosts that answer rather than a compromise
between them and the one that does not.

**Correlation is the part that matters, and the reason the obvious fix is the wrong one.**
When failures cluster, more attempts inside a single burst buy nothing; a longer *window*
buys everything. So registre gets eight attempts **and** a 20-second ceiling — roughly a
32-second window against the default's eight. `the_named_host_gets_both_more_attempts_and_a_longer_window`
asserts both, and fails on exactly the tempting half-fix of raising the count alone.

Bounded on purpose: this host holds six records, three of them test data, and an assistant
is waiting on the call. **Unvalidated against the live host** — nothing in this workspace
fetches `registre.data.gov.tn`; it is an API host with no client, and the number follows
from the recorded failure shape rather than from a run that got through. Said plainly
rather than left for a reader to discover.

Guarded like its neighbour `a_host_excused_from_rate_evidence_is_never_a_ladder_target`:
`a_host_with_its_own_retry_budget_is_one_this_family_contacts` refuses an entry for a host
the allowlist does not carry, so a rename cannot leave a budget silently applying to
nothing. All three proved by reproducing what they forbid.

### Fixed — a retry budget written down as a fact about a government portal

`portal-matrix.md` said registre was **"Unreachable since 2026-08-03"**. Its sibling
`PORTAL-MATRIX.md` said *"transport failure after 5 attempts"* — which is the same event
described honestly, and names the budget. `retry.rs` had predicted the divergence in so
many words: *"a description of this budget being exhausted, not of the host being absent."*

One document stating our own configuration as a property of someone else's server, while
the document next to it gets it right, is this project's signature defect with an
unusually clear victim: a reader deciding whether to build against that portal.

## v0.5.0 — 2026-08-20

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

Everything below was previously under `## Unreleased`, which had grown to 1,471 lines
across 53 sections on top of a v0.4.0 that was never published. The theme, if there is
one, is the project turning its own recurring defect on itself: **a claim outrunning its
check**. Roughly half of what follows is guards that could not fail, figures that
disagreed with each other, and reasons that had stopped being true — found by sweeping for
the shape rather than by tripping over an instance.

**Not published.** `v0.5.0` was tagged locally and its push was refused with HTTP 403, the
same block that has held `v0.1.0` through `v0.4.0`. See *the tag-ref 403* below.

**Three** earlier local tags were deleted at the same time — `v0.1.0`, `v0.3.0` and
`v0.4.0`. `v0.2.0` was prepared but never tagged even locally, so there was nothing to
delete; `281d451`'s subject says *"four stale local tags"* and overstates by one, which is
this project's own recurring defect landing in a commit subject that cannot be amended once
pushed.

They named commits whose release notes no longer describe the tree, they were on no remote,
and their only remaining effect was to make `check-release-tag.sh` refuse those versions
under its *tags are not moved* rule. Every commit they pointed at is an ancestor of `main`
— checked before deleting — so nothing is unreachable.

### Fixed — three defects in this changelog, and one in the script that reads it

Cutting the version turned up four things, three of them in the notes themselves.

**One paragraph described one commit with three different numbers.** It read *"Ten
defects"*, then *"The four in `#64 O-1`'s new optional-source path"*, over **six** bullets
— while `fbf9d26`'s own subject says **twelve**. The commit body reconciles it (ten found
by reviewers, two more found while verifying, and the changelog split those two into their
own section without saying so), and nothing said that here.

**The `#58` interior-table fix had two near-identical `###` sections**, the second a
shorter earlier draft. This release page would have reported one fix twice.

**A heading said "eight more" over a body saying "the other fourteen … Sweeping them"**,
with nothing indicating which number the section delivers.

**And `check-release-tag.sh` could not read a large release section.** It extracted the
heading and body with `printf '%s\n' "$SECTION" | head -n 1` and `| tail -n +2`. Under
`set -euo pipefail` that dies of **SIGPIPE** once the section is big enough that `head`
exits before `printf` finishes: the pipeline reports 141, `set -e` aborts, and the script
prints **nothing at all** — no message on stdout, none on stderr.

Every release before this one was small enough to get away with it; this section is
roughly 1,500 lines and is the first that was not. So the guard standing between a typo
and a permanent tag worked on small releases and failed silently on the first big one, in
the file whose own header argues that *logic which only executes inside a CI run is logic
whose first execution is also its first test*. With a runner, `release.yml`'s `verify` job
would have failed with an empty error.

Split with parameter expansion now, no subprocess and no pipe.
`a_changelog_section_larger_than_a_pipe_buffer_is_still_read` drives a 2 MiB section
through the script and checks that `--notes` returns the whole body and stops at the next
heading; restoring the pipes fails it with exactly the empty output above.

### Fixed — nine live suites nobody ran, and two fixture directories claiming a corpus (#65)

**`portal-drift.yml` was written to end the state where a guard exists and never runs**, and
then thirteen `*_live.rs` suites accumulated while it named four. The nine it missed
included `interieur_live` (11 tests, 44 assertions) and `decisions_live`, which re-runs the
counts that closed six decisions — the newest guards, and the most expensive to get right.

All thirteen are scheduled now, per crate because `--test` names a target.
`timeout-minutes` goes 25 → 50: `interieur_live` alone reads all 210 interior detail pages
and `resource_liveness_live` fetches every one of agridata's 53. The workflow's header also
still said `resource_map_live` *"has existed and never run"*; it has run twice, both green.

`every_live_suite_is_named_in_the_drift_workflow` refuses a suite that is written and never
listed. **Two drafts of it were wrong in opposite directions.** The first asked whether the
workflow text contained the name anywhere — dropping `interieur_live` from the run list left
it green, because the header comment still mentioned it. The second read line by line and
missed every suite sitting at the end of a backslash-continued list, since that line ends
`; do` rather than `\`. It strips comments, joins continuations, and looks only at commands
naming a test target. All three shapes now fail it, including the one that defeated draft
one.

**And two fixture directories held nothing.** `crate-boundaries.md` states the rule —
*"A fixture directory with no fixtures is a claim that something was tested"* — and nothing
enforced it. `fixtures/json/` and `fixtures/xml/` held a `.gitkeep` and nothing else. Both
formats *are* recorded, JSON under `fixtures/ckan/` and XML under `fixtures/ins/`, so the
empty pair asserted a second corpus that was never gathered. Removed, with
`scripts/.gitkeep` and `tests/conformance/.gitkeep`, which held open directories containing
seven scripts and seventeen suites. `no_fixture_directory_is_empty` enforces the rule the
document had been stating on its own.

### Changed — three things the tree asserted that are no longer true (#65)

**The tag-ref 403 is not gone, and a `--dry-run` saying so is the trap.**

This entry originally claimed the block had lifted, on the strength of `git push --dry-run
--porcelain origin refs/tags/v0.4.0` completing and reporting `[new tag]`, exit 0. **That
was wrong**, and pushing `v0.5.0` for real a few hours later refused with `HTTP 403` and
landed nothing.

The mechanism, traced with `GIT_TRACE_CURL`:

| | Requests | Result |
|---|---|---|
| `--dry-run` | `GET /info/refs?service=git-receive-pack` | **200 OK**, prints `[new tag]`, exits 0 |
| real push | the same `GET`, then `POST /git-receive-pack` | GET **200**, POST **403 Forbidden** |

A dry run performs the ref advertisement and computes locally what *would* happen. It
**never sends the POST carrying the ref update**, which is the request that is refused — so
it reports success on a push that cannot happen, and would do so however firmly the tag
were protected. It was never evidence about this at all; it exercises a request that was
never blocked.

The 2026-08-16 measurement stands unchanged, and `RELEASE.md` and `tag.yml` say so again,
now with the reason a dry run cannot test it. `tag.yml`'s rationale is valid — it is the
route around a refusal `GITHUB_TOKEN` is not subject to — but it has still never executed,
because it needs a runner and none has been allocated since 2026-08-06. **Both routes to a
published tag are shut**: the direct push by the 403, the workflow by the runner shortage.

**`tls.rs` said "Both HTTPS profiles use the platform verifier". There are three, and the
one it omitted does the opposite.** `TlsProfile::TunTrust` supplies a hand-built
`ClientConfig` whose root store holds a single anchor — narrower than the platform store,
not wider. The heading was written when there were two profiles and stayed after the third
arrived, in a doc block that exists *because an earlier version of it got this wrong*.

**And the cryptographic provider differs by profile, which nothing recorded anywhere.** The
workspace asks for `rustls` with `ring`; `reqwest`'s `rustls` feature resolves to
`__rustls-aws-lc-rs`. Both are in every binary's graph. `TunTrust` verifies under **ring**,
named explicitly in `builder_with_provider`; `Pinned` and `Standard` verify under
**aws-lc-rs**, through reqwest. The explicit `ring` is not decorative — with both provider
features enabled, `ClientConfig::builder()` has no unambiguous default and panics unless a
process-wide provider is installed. Written down in `tls.rs` with what it means in
practice: a CVE in either affects these binaries, and a suite difference would show on
agridata and transport but not on data.gov.tn.

### Removed — two workspace dependencies nothing used, and a guard so it cannot recur

`async-trait` and `wiremock` sat in `[workspace.dependencies]` referenced by no member
manifest and no line of Rust — `wiremock` under a `# --- dev ---` heading, which reads as
*the test doubles this workspace uses* and named a crate nothing had ever imported. Neither
reached `Cargo.lock`, so nothing was compiled or audited; what they cost was a reader's
belief that this workspace mocks HTTP.

`every_workspace_dependency_is_used_by_a_member` walks the member manifests and refuses an
entry with no consumer. Its first draft read every indented continuation line of a
multi-line dependency as a dependency of its own and reported `"json",` as unused; it keys
on column zero now. Proved by putting `wiremock` back, by breaking the manifest split, and
by breaking the member walk.

### Fixed — issue hygiene, with the evidence attached

#56 **closed** — its only open item was the tag-403, and the measurement above clears it.
#49 retitled: the tag half has cleared, the runner half has not, and it gains the
consequence nobody had written down — **76 pushes to `main` with no CI verdict**. #55
corrected: *"the Windows leg has never run either"* is false (run `30831245975`, 2026-08-03,
25 minutes, success), and its NASM question is answered — `prebuilt-nasm` is enabled on
both `aws-lc-rs` and `aws-lc-sys`, so NASM is not required. #39 given the six operational
documents that had never received its correction. #62 reconciled against what actually
landed, including the `retry.rs` contradiction it named that is **still outstanding**.

### Fixed — ten figures that disagreed with each other, and a ban so three cannot come back (#65)

A sweep cross-checked every duplicated number in the tree. The larger half of the result is
that the tree is consistent — `5,137`, `1,667`, `210` in 48 places, `274`/`264` in 23,
`3.72%` / `192 of 5,157` in 17, and every piece of arithmetic checked sums. These are what
it found that did not.

**Road safety: 39 against 41.** Re-measured 2026-08-17 across all 210 catalogue titles as
**41 datasets, 29 naming 2013 or earlier**. The superseded 39 survived in the MCP-06 spec,
in `interieur_server.rs`'s own module documentation — *shipped code, on the very server
that refuses the tool* — and, worst, in `REVERIFY-2026-08-17.md` as *"exactly 39 datasets"*,
in the document dated the day the 41 was taken, under a heading listing what that
re-verification had confirmed.

**The national catalogue: 2,898 against 2,897.** `2,898` appeared twice in prose, against
seventeen agreeing places including a unit-test assertion. Both were introduced *inside the
two commits titled "DataStore coverage is 3.72%, not 7.5% — corrected in all fourteen
places"* — an unrelated digit altered while rewriting the cell beside it.

**This paragraph said "exactly twice" and there was a third**, corrected on 2026-08-21: Rust
writes the number `2_898`, the ban written here matched only the comma spelling, and the third
copy was the one `list_portals` returns. See *"`list_portals` told every model a figure this
repository had declared superseded"* above.

**industrie: HTTP 500 against 503.** `REVERIFY` refuted both halves of the recorded
diagnosis on 2026-08-17 — it is 503 on every path, eleven consecutive times, and
`/robots.txt` returns 503 too, so *"Apache is healthy and only the database is broken"* has
nothing behind it. The refuted version was still in six living documents with no correction
note: `KNOWN-LIMITATIONS.md`, `troubleshooting.md`, `startup.md`, `ENDPOINT-REFERENCE.md`,
`PORTAL-MATRIX.md` and `endpoint-catalog.md`. The MCP-08 spec had its correction *below*
the stale text, so a reader met the wrong version first; there is a forward pointer now.
**And its re-check trigger had already fired** — *"if it ever returns anything other than
the database error page"*, eight lines under a note saying the database error page is gone.

**`taxi.rs` said 24 governorates**, contradicting its own module header two functions above
(21 resources, 20 active) and `README.md` (19). 24 is Tunisia's governorate count, not this
dataset's coverage.

**MCP-02 still refused a tool that ships.** *"`listagriculturalcooperatives` is not built,
and the number is why — the portal holds one cooperative dataset."* It holds 14 across 13
governorates, and 16 under the tool's union; `cooperative` finds one because the portal
titles them `mutuelle`. Sound reasoning applied to a count produced by asking the wrong
word, which is what `decisions_live.rs` now exists to prevent.

**Three unhedged "every one" claims**, all derived from a 20-URL-per-host probe. One is a
caveat a model receives at runtime — `taxi.rs` told callers *"every resource in
`taxis-collectifs`"* when the 21st is not DataStore-active and was never examined.
`catalog.rs` had the correct phrasing all along.

Plus `README.md` giving the industrie count two ways in one file (280 is a full-text hit
count, 221 the organisation), its *"every figure above is a measurement"* claim narrowed to
what it can carry, and `read_tabular_resource` written without underscores in three
runbooks. The MCP-01 spec keeps `readtabularresource` — that is the prescribed name, and
line 27 is the table mapping it to the shipped one.

**A ban, in the style the tree already uses**, so the three most-copied of these cannot
return: the exact superseded strings, walked over Rust as well as markdown because two of
them lived in source. Proved by putting each back — every one fails the named test and
names its file and line.

**One correction to the plan this came from.** It said `decisions_live.rs`'s
`Tolerance::Within(0.3)` "lets the stale figure pass" and should be narrowed. That
conflates two things: the tolerance governs re-measurement of the *live* count, where ±30%
on a ministry crawl is deliberate, and 39 is within 5% of 41 so no plausible tolerance
would have caught it. A document disagreeing with a recorded decision is a documentation
defect, and the ban above is what catches it. The tolerance is unchanged.

### Fixed — eight guards that could not fail, found by sweeping for the shape (#65)

A tree-wide sweep for the defect this project keeps producing — *a claim outrunning its
check* — found eight more, and they share one form: **negative controls that re-implement
the rule inline over a string literal instead of driving the guard.** The lesson took in
the code and not in the tests written to protect it.

**`rate_evidence.rs`, three of them, in the file that keeps configured rates below measured
capacity:**

- `a_partial_re_run_does_not_erase_the_runs_before_it` built a set from every run's keys
  and then asserted each run's keys were in it — true by construction, for any input. Its
  second assertion, that a union is at least as large as its largest member, is set theory.
  Under the latest-only lookup it is the **sole guard against**, it would have iterated a
  smaller map and passed. It now counts the fixture files on disk itself and compares the
  lookup against that, then against the newest run's contents.
- `the_guard_would_notice_a_rate_above_its_evidence` asserted `20 > observed` and
  `3 <= observed` two lines after asserting `observed == 3` — constants folded at compile
  time, against a comparison retyped here rather than the one the guard makes. The rule is
  now a function both call.
- `with_no_measurement_recorded_every_host_says_so` opened with an early return that fires
  every time and always will, because measurements are only ever added. Its body had never
  run. The property is now asserted where it is live: on the `_ =>` arm every host outside
  the profile table gets — which matters more, since the national catalog harvests the
  sector portals and a resource URL can name a host no profile knows.

**`read_only.rs`** had the comment exemption written out **three** times: inline in the
write guard, inline in the TLS guard, and retyped as a local closure inside the test that
exists to pin it *"exactly this wide and no wider"*. One function now, and the control
drives it over every documentation shape in the tree and both code shapes. Narrowing and
widening the rule each fail it.

**`provenance.rs`** and **`sanitisation.rs`** drove `.contains` over literals; they drive
the real predicates and the real `any_module_contains` now.

**Two deleted rather than repaired.** `tool_surface.rs`'s `tool_names_fit_the_specs_shape`
checked five invented names declared in the same file — `protocol.rs` runs that predicate
over every shipped name. `tuntrust_chain.rs`'s `the_hostname_is_not_what_the_constraint_rejects`
asserted that `"catalog.agridata.tn"` ends with `".tn"`; three other tests already prove
the claim by varying the constraint set with the hostname held fixed. Both leave a note
saying what proves the thing instead.

**And two reconnaissance scripts wearing `#[test]`.** `openculture_survey.rs` carried
recorded counts under a comment reading *"a term that now returns far fewer is itself a
finding"* and only ever printed them; it asserts them now, distinguishing a portal that did
not answer from one that answered with less. Run live: all four still hold exactly — 52,
45, 30, 18 — with 95 queryable resources. `reachability.rs` had **zero assertions**, every
failure path a `println!`.

**The reachability fix was wrong the first time, and the check caught it.** It asserted
that `PortalClient::for_host` builds, on the stated grounds that this fails for a host
outside the allowlist. Probing a host outside the allowlist proved otherwise — the client
builds fine, because enforcement is in `check` at request time. Allowlist membership is now
its own assertion, and it fails in 0.10s without touching the network.

Every fix proved by reproducing what it forbids. Two of the fixes broke other guards while
being written — a synthetic fixture that looked like a real module, and then the comment
explaining that, which quoted the pattern being scanned for.

### Fixed — a shipped tool no reader of the README could find (#65)

`README.md` § 7 is headed *"all thirty-five tools"* over `#### tn-opendata-mcp (20 tools)`.
**Both numerals are correct** — the golden surface holds exactly 35, split 20/6/5/4. The
table underneath held seventeen rows plus a note about `search` and `fetch`, and
**`find_agricultural_cooperatives` appeared nowhere in the file at all.** A shipped tool
that nobody outside this repository could discover, sitting behind two perfectly accurate
headings.

The count guards could not see it. `documented_counts.rs` asserts the README *contains*
the strings `(20 tools)` and `thirty-five tools`, and never looks at what is underneath —
so the number and the list were free to disagree. `every_tool_the_family_serves_appears_in_the_readme`
now asks the question the numerals cannot: is each name there. Backticked, because that is
how the README writes a tool name and matching bare would let the prose word "search"
satisfy the check for the tool.

**And the same gap in the other direction.** Those guards walk markdown only, so five Rust
doc comments put the server count at one more than `servers/` holds — `tn-cache`,
`tn-http`, and three `tn-mcp-common` modules including the rationale for the instructions
text every client is sent. `no_source_comment_claims_more_servers_than_the_tree_holds`
walks the Rust sources and refuses counts larger than the real one. Only larger: "four
servers" is a true statement about a subset, and ordinals are untouched, so
`archive_readme.rs`'s *"a ninth server would have shipped an archive holding nine
binaries"* — a counterfactual, and the reason that guard exists — still reads as written.

Both proved by reproducing what they forbid: deleting the README row, restoring a "nine
servers" comment, and breaking each walk fail the named test and only that test.

### Fixed — a ban justified by a defect that was fixed three days later (#65)

`datastore_search_sql` was recorded on 2026-08-01 as returning HTTP 500 with a 39 KB HTML
error page. **Re-tested 2026-08-17 it answers HTTP 200 with `"success": true`** and a real
result set, three times running. `KNOWN-LIMITATIONS.md` and `REVERIFY-2026-08-17.md`
recorded that correctly and nothing else did.

**The ban is unchanged, and never depended on the endpoint being broken.** Arbitrary SQL
composed by a model is an injection surface whether or not the portal serves it, and
nothing in this family opens one. What changed is that this stopped being a limitation of
the portal and became a decision of ours — and a refusal recorded as somebody else's
defect is a refusal that gets reversed the day the defect is fixed.

The superseded reason had reached fourteen files, three of which were not documentation:

- **`ci.yml`'s error message** — what a contributor sees when the build fails on them.
- **`read_only.rs`'s own doc comment and assertion text.** The guard that enforces the ban
  explained it with the reason that had evaporated.
- **`smoke-tests.md`** carried it under *"Negative checks — these must keep failing"*, and
  that check now fails in the wrong direction. It is removed rather than inverted: there
  is nothing left upstream to smoke-test, because the reason is a property of this project
  and `read_only.rs` checks it offline on every `cargo test`.

Plus `README.md` — which was already correct — two `tn-ckan-client` doc blocks,
`COMPATIBILITY.md`, `ENDPOINT-REFERENCE.md`, `MCP-01`, `MCP-05`, `limitation-log.md`,
`troubleshooting.md`, `repo-architecture.md`, `RUST-SHARED-CRATES.md`, and a dated
correction block in `RECON-2026-08.md`, which keeps its original measurement because it is
the evidence base.

**And a guard, whose first version could not catch the thing it was written for.** It
asked whether the correction appeared anywhere within 25 lines of `datastore_search_sql`,
and it **passed with the old paragraph restored** — an unrelated `2026-08-17` further down
the same document laundered the claim. Widening or narrowing the window only changed which
reintroduction slipped through. It now anchors on the stale sentence and asks whether the
correction sits beside *it*, which is the question that discriminates. Proved against four
shapes: the reverted document paragraph, the reverted assertion message, the smoke check
coming back, and a broken tree walk. Each fails the named test and names its file and line.

The rewrite also found a copy the first pass had missed — the assertion message inside the
ban itself, which is the one a developer reads at the moment they are deciding whether the
rule still applies.

### Fixed — a tag pushed today could never have been published (#65)

`release.yml`'s `publish` and `image` jobs were gated on `github.ref_type == 'tag'` and
nothing else. That is correct while runners exist and a trap while they do not, which is
the state this repository has been in since 2026-08-06: a tag's one push-triggered run
dies within seconds for want of a runner, GitHub's only recovery is re-running that run,
and re-run eligibility expires. **The tag is permanent and tags are never moved, so the
release becomes unreachable by any route** — the state `v0.1.0`, `v0.3.0` and `v0.4.0`
would have been in had their pushes succeeded.

`workflow_dispatch` now takes a second input, **`publish`**, off by default. The ordinary
dispatch is unchanged: a dry run that proves the build without minting anything. Turned
on, it resolves the ref to `v<version>`, checks that tag out, and runs `publish` and
`image` against it.

**Checking the tag out is the point, not a detail.** A dispatch runs from a branch, so a
publishing dispatch that did not switch refs would verify, build, package and attest the
branch head and then upload it under the tag's version — wrong the moment it exists and
permanent afterwards. It is also why the tag's existence needs no separate check: if it
does not exist, the checkout fails.

**And one answer replaced three.** `build` carried its own `if ref_type == tag` branch,
and `publish` and `image` each re-derived the version from `GITHUB_REF_NAME`. That is the
shape nearly every defect in this project has had — one fact written in several places
with nothing able to notice when the copies disagree — and here it was also simply wrong:
`GITHUB_REF_NAME` names the *branch* on a dispatch, so the recovery path would have run
`gh release create main` and pushed `ghcr.io/…:main`. On the one path that only ever
executes when something has already gone wrong.

`verify` now resolves the version, tag name, publish decision and checkout ref once and
exports them; nothing below reads `GITHUB_REF_NAME`. Three guards in `release_tag.rs`,
each proved by reproducing what it forbids: restoring either `if: github.ref_type ==
'tag'`, flipping the input to `default: true`, putting `GITHUB_REF_NAME` back into
`image`, dropping one of `verify`'s outputs, and removing `image`'s `ref:` each fail the
named test and only that test.

**Not exercised.** This needs a runner like everything else in that file. What is proven
is that the guards hold and the document parses; a real run is not.

### Fixed — the review's untriaged tail: eight more, mostly in the newest guards

The adversarial review produced 26 findings and verified only the top two per dimension;
the other fourteen were never triaged. **Eight of those fourteen were real** and are fixed
below; the rest did not survive being checked. *(The heading and this paragraph disagreed
until 2026-08-20 — "eight more" over "the other fourteen … Sweeping them", with nothing
saying which number the section delivers.)*

- **The `Last-Modified` guard could conclude from one workbook** — or from seven error
  pages, whose headers are a TYPO3 error document's, not a workbook's. It now requires a
  success status, treats a *missing* header as its own finding rather than a "(none)" group
  with one key, and skips below five of seven answering.
- **The live misspelling guard could not tell "the ministry fixed `Tatouine`" from "the
  coordinates dataset did not answer"** — under O-1's partial answers, a missing source
  would have failed the test and prescribed deleting a workaround still needed. It skips
  unless all four sources answered.
- **Two Unreleased entries disagreed about the serving floor** — one said 9 of 12 in the
  present tense, the next said the constant was gone. The earlier now says it was
  superseded the same day.
- **REVERIFY contradicted itself twice and overclaimed once**: "every one of its 274 rows
  states a count" three lines after describing the blank cell (it is 273 of 274);
  `text:energie`/`text:mine` "both land on 274" against 275/274 recorded elsewhere for the
  same date; and "every figure in this section is now re-derived" where the guard asserts
  row counts, the set of five, the 25 and the 20 — not column widths or `<tr>` counts,
  which are now named as unasserted. The old-selector census column is likewise marked as
  a dated one-off rather than something any guard re-runs.
- The census guard's `13 − 5 == 8` assertion was arithmetic given its own premises and is
  now a print; the compile-time no-op check left the network test for the offline one; the
  capitals-only spine now asserts the `Tatouine` spelling its doc claims; and the census
  cost note attributes ~90 seconds to measurement rather than to 5 rps arithmetic that
  gives 47.

### Fixed — the fixes for #64 were reviewed the same way, and ten of them were wrong

Five reviewers over the four commits above. **Ten defects, all in code written hours
earlier to prevent the class of defect they belong to.** Six of them are in `#64 O-1`'s new
optional-source path, and those are the ones a caller would have seen:

*Three numbers described this one commit and no two agreed. This paragraph said "Ten
defects" and then "The four in `#64 O-1`'s new optional-source path" over six bullets;
`fbf9d26`'s subject says **twelve**, which its body reconciles as ten found by the
reviewers plus two more found while verifying the fixes. Those two are the section below,
**a recoverability claim that was sampling luck, and 263 against 262** — so ten is right
for this section and twelve for the commit. Corrected 2026-08-20, and it is the count
guards' own failure mode arriving in the changelog that documents them.*

- **A source that answered and joined to nothing summed to `Some(0)`.** Totals were gated on
  the source having *parsed*, never on it having *contributed* — and `key_of` is how these
  four datasets are matched, with six rows already spelt differently across them. One
  spelling change and the tool serves a national imada count of **zero**, which is the exact
  confusion `Totals`'s own doc says it refuses. Gated on contribution now, with
  `Divisions::joined` reporting how many governorates each source reached and a caveat when
  one reaches none.
- **The headline caveat announced disagreement whenever both datasets answered — including
  when they agree.** *"The two delegation datasets disagree … differing in 0 of the 24
  governorates"*, contradicting itself in one sentence, on the day the ministry fixes the
  thing this tool was built to report.
- **And announced *"only one answered"* when neither did**, calling unchecked figures that
  do not exist.
- **The refusal message was formatted and discarded.** It went through
  `crate::mcp::to_failure`, which attaches its suggestion **only** on the `SoftNotFound`
  arm; every error `assemble` returns is a `ShapeChanged`. So a portal that was simply down
  reached the caller as `UpstreamRejected`, *not retryable*, described as *"the page markup
  changed and the parser needs updating"* — advice under which a model does not retry a site
  that is merely having a bad afternoon.
- **Provenance cited the 264 listing as the source of the 274 headline.** The first fix
  replaced an unconditional citation of the delegation-count dataset with `read.first()`,
  and `read` is in `SOURCES` order, whose first element is the listing. One wrong citation
  swapped for another, on the path that actually runs. It cites the spine now.
- **Portal text reached the model unsanitised inside error messages.** `ShapeChanged` embeds
  the page's own header cells; the `Sanitiser` was applied to results and not to refusals,
  which is the half a hostile page would use. Fixed in `mcp.rs` so every server gets it, and
  whitespace is collapsed there too — `Budget::sanitize_text` keeps `\n` deliberately,
  correct for a dataset description and wrong for a one-sentence error.

And four in the liveness rework, three of which were introduced by the fix itself:

- **`max(probe, family)` under-counts a split sample.** The two instruments are asked about
  the same twelve URLs and can succeed on different ones — a host mixing `http://` and
  `https://` splits them by construction. Six and six on disjoint halves is a host that
  served all twelve, reported as six. Counted per URL now.
- **The "two independent samples" were one sample run twice.** The second sample offset by
  `len / (take * 2)`, which is **zero for every host under 24 URLs**; two of the recorded
  hosts hold exactly 20. It takes the unsampled URLs first now, and where a host is too
  small for that it says plainly that the second pass is a retry in time, not a different
  selection.
- **The sampler could never look at the last 1/12 of any host.** `i * len / take` starts each
  bucket at its left edge, so a 1,200-URL host had its final hundred structurally
  unreachable. Midpoints now.
- **The agridata host correction was a literal string replace**, so a URL it failed to match
  — an uppercase scheme, a port — was fetched unrewritten, refused for being plaintext, and
  counted against the portal. Parsed now, and anything unrewritable is dropped and reported
  rather than blamed.

Two of the review's own conclusions were wrong and are recorded because the corrections are
the interesting part: `tried.max(1)` was already superseded, and the sanitiser does **not**
strip newlines — it keeps them on purpose. The first guard written for that asserted the
absence of `\n` written as an escaped backslash inside an ordinary string, so it tested a
two-character sequence nothing touches and stayed green with the sanitiser removed entirely.
**A guard written to catch guards that cannot fail could not fail.**

### Fixed — a recoverability claim that was sampling luck, and 263 against 262

**`agridata.tn` is 45% recoverable, not "roughly two thirds".** The finding that those
resources answer under `catalog.agridata.tn` was recorded from a sample of **eight** — 5 of
8 — and the guard written for it asserted more than half. Counting **all 53**: 24 answer.
Fewer than half, so the guard's threshold was one the population never met, and it had been
passing on which twelve URLs happened to be drawn. Two draws during this work gave 7/12 and
4/12 around that true 45%. There are only 53 URLs, so the check now fetches every one and
the sampling question does not arise.

**And `annuaire-des-municipalites` was 263 rows in two files and 262 in two others.** The
`<tr>`-versus-rows correction landed in `REVERIFY` and `divisions.rs` — including the
caller-facing `deeper_levels` strings — while `interieur.rs` and the changelog kept the
header-inclusive figure. So the tool told a model 262 while the parser comment that produced
the number said 263, and one of those 263s was an assertion message that interpolates
`rows.len()` and then names a different number as the expectation. Corrected to 262 and 140;
the only guard on either was `rows.len() > 200`, which both satisfy.

### Added — the accent trap is now mechanical, and the liveness bar is measured (#62, #64)

**Two things were left open with "no good guard exists". Both were wrong.**

**#62 item 2 — fold accents in measurement.** The reasoning against a guard was that `fold`
only *removes* accents, so folding a query cannot discover the accented spelling the query
missed. True, and beside the point: **the portal can be asked instead.**
`the_recorded_queries_are_not_beaten_by_their_own_accents` generates every single-accent
respelling of every term in every recorded decision query and asserts the recorded query is
no narrower than any of them. Under `q=cooperative` it fails, naming `coopérative` and the
count it returns — which is exactly how `listagriculturalcooperatives` was refused wrongly.
Under `text:mutuelle` it passes. It does not demand accent-free queries, because
`text:petrole OR text:pétrole OR text:hydrocarbure` is the query in this file that got
accents *right*, and any such rule would condemn it.

The accent table lives in `tn_mcp_common::accent_variants`, beside `fold`, because
`one_implementation.rs` failed the build when it did not — *"these files carry their own
accent map"*. That guard was written for three copies of accent **folding** that disagreed,
and its heuristic cannot tell a copy from an inverse; it was right anyway. A unit test
asserts every generated variant folds back to the word it came from, which is what makes the
two tables one fact rather than two opinions.

Its first version ran all four queries against `catalog.data.gov.tn` while `COOPERATIVES`
belongs to agridata — measuring a different portal from the one the decision rests on, in
the check written to stop exactly that. Caught only because two tests in the file printed
different counts for the same query, 14 against 15.

**#64 O-2 — the serving floor.** The first fix replaced *"at least one body"* with a
constant, nine of twelve, and the honest note on it was that nine was a judgement with no
evidence. It is gone. Each host is now held to **the ratio it was itself recorded at**, less
a one-URL tolerance, and a host that falls short is **re-sampled** before it is condemned —
which is what lets the tolerance be one URL rather than an invented band. All three serving
hosts measure 12/12, so the bar is 11, and the run prints it beside what each host did.

### Changed — a refusal that rested on an assertion now rests on a measurement (#62)

#62 asks for three things alongside the `decisions_live.rs` suite that closed its item 4:
write the query down, fold accents when measuring, and give every closed decision a date and
a re-check trigger. The MCP-08 and MCP-09 refusals now carry all of that. **One row did
not.**

`getfilemetadata` was refused with *"the file list already carries the metadata"* — a claim
about the portal, checkable, and never checked. It is not quite true: the HTTP responses
carry a `Content-Length` and a `Last-Modified` that the list drops.

Measured by requesting all seven inventory workbooks, 2026-08-17: sizes run 17,377 to
38,390 bytes, and **every one reports `Wed, 14 Jan 2026 14:43:54 GMT`, identical to the
second.** That is a deploy stamp, not a revision date. So the refusal is stronger than the
reason it gave: a `getfilemetadata` returning that header would hand a model a date it would
read as *when this inventory was last updated*, which the portal does not know — and size is
the only other thing on offer, where `read_environment_inventory` already returns the row
count.

`the_ministry_publishes_no_per_file_revision_date` is the re-check trigger: it fails the day
the seven stop being identical, which is the day the tool becomes worth reconsidering.

It uses a bare `reqwest` client because `PortalClient` returns bytes rather than headers.
That is faithful **here and nowhere else** — this host is `TlsProfile::Standard`, so a
system-store client sees what the family sees. Against the pinned or TunTrust hosts it would
be the mistake `resource_liveness_live.rs` records making three times.

### Fixed — four guards that could not fail on what they named (#64)

A guard that cannot fail reads as coverage. Four of them:

**The resource-liveness classification passed on one file in twelve.** `Verdict::Serves`
meant *at least one sampled URL returned a body*, on the reasoning that the question was
"dead or not dead". `catalog.agridata.tn` carries **1,627 resources — a third of the
national catalogue** — and at one-of-twelve it would have kept its recorded verdict and
passed green with roughly 1,500 files unreachable. The counts were printed for a reader to
notice; nothing asserted them. The first fix set a flat floor of **9 of 12**; the entry
below (*the accent trap is now mechanical…*) supersedes it the same day — each host is held
to the ratio it was itself recorded at, less one URL, so the bar is 11 of 12 today. Either
way, anything between the bar and zero is `Degraded`, which matches no recorded value and
therefore always fails with the ratio. Every serving host measured 12/12 on 2026-08-17.

**A recorded host below 20 resources stopped being checked at all.** `WORTH_SAMPLING`
exists so a *new* host has to be big enough to be worth classifying; it was applied to
recorded hosts too, and two of them sit at exactly 20. One dropped resource and
`ORPHANED_HOSTS` would have gone on telling callers their files are not retrievable with
nothing left to notice if that changed. It now gates unrecorded hosts only.

**A host that left the catalogue could never be reported.** The loop walks the hosts the
catalogue names, so a recorded host with nothing left is never iterated — the one flip this
file promised to catch in "either direction" that it structurally could not see.

**And the sampler took a prefix in a narrow band.** `step_by(len / SAMPLE)` degenerates to
a stride of 1 below `SAMPLE * 2`, so a host with 23 URLs was sampled as its first 12 —
exactly the publisher bias the function exists to avoid, at exactly the sizes the fix above
makes newly reachable. It now spreads by index at any length.

**`every_worked_around_misspelling_is_still_one_the_portal_publishes` read a fixture.**
It claimed to fail *"if the ministry fixes `Tatouine`, so the workaround cannot quietly
outlive the defect"*, and it read a recorded page that will contain `Tatouine` for as long
as the file exists. The offline test now states what it does check — that the entry is not
a no-op, that `key_of` routes through it, and that the fixture and the workaround still
agree — and a live test of the same name asks the portal.

**And one guard's prose named the wrong datasets.** `a_governorate_is_found_under_every_spelling_the_portal_uses`
said a verbatim join *"finds 20 of 24 and reports the other four as having no imada count
and no capital"*. Measured: the imada dataset misses **none** — it spells every governorate
exactly as the spine does — the coordinates dataset misses **2** (`Le kef`, `Tatouine`) and
the listing dataset misses **4** (`Béja`, `Kef`, `Gabès`, `Kébili`). Six across two sources,
and the one the old text put first needs no folding at all. The counterfactual is now
computed in the test rather than told in the doc.

Each proved by reproducing what it forbids: a floor of 13 of 12, a sampling gate of 1,000,
a recorded host that is not in the catalogue, the old prose asserted as a number, and a
`MISSPELLINGS` entry for a spelling nobody publishes.

### Fixed — one retired dataset refused a call the other three could answer (#64)

`get_administrative_divisions` joins four interior-portal datasets. `GovernorateRow` has
modelled every count as `Option` since it was written — the type says a source can be
absent — and **none of them could ever be `None`**, because the tool `?`'d on each of the
four fetches in turn and `assemble` took all four unconditionally. If the ministry renamed
or withdrew any one of them, a caller got `NotFound` while three quarters of the hierarchy
was still published. `NotFound` from this tool reads as *"Tunisia has no administrative
divisions"*.

It now answers from whichever sources respond, and says which those were:

- **`sources` names what was actually read**, not the four it tried. That field's doc has
  always said *"the datasets this answer was assembled from"*; listing all four
  unconditionally made it false the moment one failed.
- **`sources_unavailable` names what did not answer, and why**, sanitised — a
  `ShapeChanged` carries the portal's own header cells.
- **`delegations_listed_total`, `delegations_counted_total` and `imadas_total` are now
  `Option`.** A sum over an absent source is a perfectly well-typed **zero**, and zero
  delegations is a claim. Absent is not zero.
- **`disagreements` empty now means *not compared*** when only one delegation dataset
  answered, and the caveat says so rather than implying the two agree.
- **The spine falls back** — `nombre-de-delegations-par-gouvernorat`, then the listing
  dataset, then imadas, then capitals — so 24 governorates come back even from one source
  alone. Only *no* source at all is fatal, and that refusal names all four.
- **Provenance cites a page that was read.** It named the delegation-count dataset
  unconditionally, which would have cited, as the source of an answer, the one dataset that
  failed to produce it.

`assemble` now takes a `Sources` struct rather than four positional pages: four arguments
of one type means a swap type-checks, and once they are optional a swap stops producing a
missing-column error and starts producing a wrong answer.

The seam is covered offline, because no live test can reach it — nothing can make exactly
one of four published datasets fail on demand. `division_sources` is a function for that
reason, and dropping each source in turn is a unit test. Proved by restoring the
all-or-nothing behaviour and watching three named guards fail.

Also fixed here: the failure message this tool emits carried runs of 25 spaces from a
botched edit.

### Fixed — an adversarial review of the day's work, and what it found

Five reviewers over the four commits landed today, each finding attacked by two independent
skeptics. **22 findings survived verification, 13 were refuted.** The ones that mattered:

**A hierarchy that could silently collapse to one governorate, twenty-four times over.**
`divisions::key_of` keeps only ASCII alphanumerics and `fold` leaves Arabic alone by design,
so an Arabic governorate name — or a bare `-` — keys to the **empty string**. Every such row
then shared one key: `BTreeMap::insert` overwrote while the order vector kept the duplicate,
and the rebuild handed back N copies of the last row. Demonstrated by running it: rewriting
the 24 name cells of the recorded fixture to Arabic returns `Ok` with 24 identical
governorates and a delegation total of 168 instead of 274 — no error, no caveat. One edited
cell is enough to lose a governorate and double another, and this portal really does serve
Arabic table content on `/fr/` pages. `enough()` could not see it because it counts source
rows rather than distinct keys. Both cases are now `ShapeChanged`, with guards.

**`El Kef` found nothing.** The tool's schema promises a governorate is *"matched without
accents or the definite article"*, and the filter was `fold(name).contains(fold(query))` —
which folds accents and case but not the article. `kef` worked because `elkef` contains
`kef`; `El Kef`, the spelling on the portal's own coordinates dataset and a likely first
query, did not. Matching now goes through the same normalisation as the join.

**Two hand-typed lists of dead hosts with nothing binding them.** `ORPHANED_HOSTS` in
`catalog.rs` warns callers; `RECORDED` in the live guard checked them. Deleting a host from
the shipped list would have left the guard still checking it and still passing while callers
stopped being warned. The guard now derives its dead set from the shipped list.

**A truncated crawl returned as a complete one.** `resource_urls_by_host` returned whatever
it had collected when the portal stopped answering mid-enumeration, and the guard then
classified hosts from a prefix and printed a total as though it were the catalogue. A
partial enumeration is now a skip.

**Three assertions that could not fail.** `regions.len() <= 13` where the window caps the set
at 10; and per-table `rows > 0` / `!measure_columns.is_empty()` restating the precondition
that already gates every push. Removed, with the reasoning kept — a test that cannot fail is
worse than no test, because it reads as coverage.

**Overclaims, corrected.** `MCP-08 § 0.1` said `decisions_live.rs` "asserts every one of"
its figures; the energy and mining rows are guarded only for *convergence*, and the resource
counts are not asserted at all — now stated row by row. `find_agricultural_cooperatives`'
description implied a total covers 13 governorates when the returned tables covered 6.
README's own arithmetic read 6 + 20 + 8 = 34 against a stated thirty-five. The `#59`
denominator was written 5,131 in three places and 5,137 in three others. The ASCII-hyphen
comment said five of 24 rows use it; one does.

`Verdict::Serves` documented itself as "every sampled URL returned a body" while the code
takes one — the code is right for a dead-or-not-dead classification, and the doc now says so
rather than promising a stricter check than it makes.

### Fixed — the most-repeated number in the project was wrong by a factor of two (#62)

**DataStore coverage on the national catalog is 3.72%, not 7.5%.** Every resource
enumerated on 2026-08-17 — 26 requests at `rows=200`, not a sample: **192 of 5,157**.

**It was in twenty-two places, not fourteen.** The first pass corrected fourteen, found by
`grep`; the guard written afterwards found eight more, in documents the `grep` output had
truncated away. Which is the whole argument in one line: a person checking a repeated fact
by eye stops at the bottom of the screen.

The 7.5% came from `73 / 971`, a sample that over-represented the queryable slice by a
factor of two, and it had reached **fourteen** places before anything re-ran it — including
`tn-opendata-mcp`'s server instructions and `query_tabular_dataset`'s tool description,
which is to say it was being told to models on every connection. It made the catalogue look
twice as queryable as it is.

The sweep recorded the correction in `REVERIFY-2026-08-17.md` a day earlier and **the
correction never propagated**, which is the failure mode of a fact living in fourteen places:
finding it wrong once is not the same as fixing it. Corrected in all of them, along with the
92.5% complement (now 96.3%), the portal profile constant, and its unit test.

**The guard was a sample too, and worse.** `decisions_live.rs` took 200 datasets off the
front of the catalogue, got **1.61%**, and printed that figure while criticising 7.5% — wrong
in the other direction, by more. It now enumerates every resource. Twenty-six requests once a
run is the price of a number that means what it says.

The assertion stays one-sided on purpose: the argument for a shared file-ingestion crate
needs coverage to be *small*, and does not care whether it is 1.6 or 3.7. What would break it
is coverage climbing, which is a design decision rather than a statistic.

**Two new guards make the tree the source of truth for this figure**, which is #56's argument
applied to a number rather than to a tool count:

- `the_coverage_figure_a_model_is_told_matches_the_tree` — the server instructions every
  client receives on connect must state what `PortalProfile` holds. That copy is the one that
  reached users, and it was wrong.
- `the_superseded_coverage_figure_appears_only_where_its_correction_is_recorded` — a narrow
  ban on the exact superseded strings outside the documents that record the correction. It is
  deliberately not a general percentage checker: too many percentages here measure something
  else, and a guard that cannot tell them apart gets exempted into uselessness.

`DatastoreCoverage::describe` also rounded to whole percent, rendering 3.72% as `4%`, and now
gives one decimal.

### Changed — the road-safety refusal now carries its query and a re-check trigger (#62)

The last live refusal resting on a count nobody could reproduce. It read *"39 datasets whose
coverage ends in 2013 for thirteen of them"* and named no way to find them — the same shape
as the cooperatives figure that cost two wrong decisions.

Re-measured 2026-08-17 across all 210 interior catalogue titles, matching
`{accident, securite routiere, police/garde de la circulation, infractions routieres,
accidents routiers}` accent-folded: **41 datasets, 29 naming 2013 or earlier, and 2015 is
the newest year any title names.** The refusal holds, and on a slightly stronger footing
than recorded.

`decisions_live.rs` now guards it, and guards **the direction that would reopen it**: if the
newest year ever moves past 2016, the ministry has resumed publishing and
`get_road_safety_statistics` becomes worth building. A refusal whose evidence is a set of
dates should fail loudly when the dates move.

The term list is deliberately narrower than the obvious one: a bare `route` also matches
*"Transactions cadre pour l'équipement des communes … entretien des routes"*, which is
municipal procurement.

Two register rows in `COMPATIBILITY.md` gained the URL that produces their figures, with the
note that the host answers about one time in five so a single failed probe is not evidence.

### Fixed — five datasets were reported as empty because their data is in Arabic (#63)

`get_interior_dataset` now reads the portal's Arabic page when the French one says the
French version does not exist yet, and says so in a caveat.

Measured across all 210 interior detail pages, 2026-08-17: **25 carry the sentence** *"La
version française n'est pas encore disponible. Veuillez consulter la version arabe."* Twenty
of those still offer a downloadable file, so a caller was served. The other **five offer
neither a table nor a file in French while their Arabic page carries a real table** — **6,
1, 1, 1 and 274 data rows**. For those, the server said *"the portal holds only its
metadata"*, which was false.

> **Corrected.** Those five figures were first published as *19, 15, 15, 15 and 287*, which
> were `<tr>` counts over the whole page rather than row counts: each of these pages opens
> with a 12-row metadata strip, every table spends a row on its column names, and three of
> the five carry a stray one-row table besides. Three of the five hold a **single** wide
> month-total row — 12, 7 and 8 columns — which "15, 15, 15" hid entirely. Every figure is
> now re-derived from the portal by
> `the_documented_interior_census_and_its_arabic_row_counts_still_hold`, which also re-counts
> the 25 and the 20.

The largest is `secteurs-territoriaux-par-gouvernorat-et-delegation`: **274 delegation rows
naming 2,085 imadas** — the level `get_administrative_divisions` (#60) explicitly cannot
return, sitting one locale away and being reported as absent. That 274 matters twice: it is
the deepest level the portal publishes, and it is a **third source saying 274 rather than
264**, which is the disagreement `get_administrative_divisions` reports and declines to
resolve. Stated as 287 it was no use as a tie-breaker at all.

The imada table is also internally consistent, which the two delegation datasets are not:
every row's stated count equals the number of names it lists, with one exception —
سيدي مخلوف in مدنين leaves its count cell empty while naming 11. 2,074 stated plus those 11
is the 2,085.

**The fallback is detected, not hardcoded.** It fires on the placeholder sentence plus an
empty French page, so a dataset the ministry translates stops costing a second request the
day it does, and one that starts publishing Arabic-only is picked up without anyone editing
a list. A dataset whose Arabic page is *also* empty keeps the French reading, so the
"nothing on either side" caveat stays accurate. An Arabic page that will not load is not
fatal: the French metadata is real and the caveat still names where the data lives.

**What a caller receives changes, so the result says so.** Column names and values come back
in Arabic, exactly as published — nothing is translated, per this crate's standing rule that
the portal's own spelling is the answer. The caveat states the locale switch, and
`source.url` and `source_page` name the page actually read (`/ar/catalog/…`) rather than the
one asked for. The other 205 datasets are untouched: no second request, no locale caveat,
asserted by a live test.

`Locale` is now a type, and the page cache is keyed by it — without that the Arabic page
would overwrite the French one for the same slug and the next caller would get Arabic
columns with no caveat at all.

### Fixed — 32% of the national catalog's resource URLs lead nowhere, and now say so (#59)

Issue #59 recorded 1,194 dead resources on the openbaladiati host family and asked whether
the orphaning was general. **It is.** Every resource URL on `catalog.data.gov.tn` was
enumerated — 5,137 across 47 hosts, not a sample — and 20 sampled per host:

| Host | Resources | Live | Answers |
|---|---|---|---|
| `catalog.agridata.tn` | 1,627 | 18/20 | one 403, one timeout — weather |
| `catalog.data.gov.tn` | 1,073 | 20/20 | |
| `www.openculture.gov.tn` | 710 | 20/20 | |
| **`openbaladiati.tn`** | 900 | **0/20** | 404 |
| **`app.openbaladiati.tn`** | 294 | **0/20** | NXDOMAIN |
| **`data.transport.tn`** | 276 | **0/20** | 404, though its root answers 200 |
| **`41.231.38.254`** | 61 | **0/20** | 503 |
| **`agridata.tn`** | 53 | **0/20** | the host does not answer |
| **`www.marchespublics.gov.tn`** | 43 | **0/20** | 404 |
| **`catalog.industrie.gov.tn`** | 20 | **0/20** | 301 to the identical URL |
| **`c-jemmel.tn`** | 20 | **0/20** | 404 |

**1,667 of 5,137 — eight hosts, not one family.** `data.transport.tn` at 276 is the largest
newly-found one, and it is allowlisted. The distribution recorded in `allowlist.rs` was
taken from a sample and undercounts by three to six times: openbaladiati 143 against 900,
`app.openbaladiati.tn` 61 against 294, `data.transport.tn` 65 against 276.

**Three kinds of dead, kept apart.** The host is gone (openbaladiati, `agridata.tn`,
`41.231.38.254`); the host is up and the paths are not (`data.transport.tn`,
`catalog.industrie.gov.tn`); or they were never files at all — `www.marchespublics.gov.tn`'s
43 are `.php?…` query-string pages and `c-jemmel.tn`'s 20 are CMS pages, so counting those
63 as orphaned data would be counting web pages as datasets.

**What changed for a caller.** `get_dataset_metadata`'s per-resource `access` sentence is
the thing that decides a model's next call, and for these it said *"use
`read_tabular_resource` to download and parse it"* — a perfectly ordinary CSV whose host
answers 404. It now leads with **"This file is not retrievable"**, names the host, says what
that host answers and when that was measured.

**The allowlist entries stay, and that is a decision.** Removing `openbaladiati.tn`,
`app.openbaladiati.tn`, `data.transport.tn` and `www.marchespublics.gov.tn` would turn a 404
into `HostNotAllowed` — which reads as *this server refuses to fetch that* when the truth is
*the ministry's host no longer has it*. Only the second is true. They are annotated with the
measurement instead. A second reason none is reachable: every URL on all four is `http://`,
and plaintext is permitted only for openculture and INS, so those entries protect access to
nothing twice over.

**One slice is partly recoverable and is deliberately not recovered.** 24 of all 53 `agridata.tn`
URLs answer under `catalog.agridata.tn` — same path, same UUIDs, only the hostname wrong in
the catalogue's metadata. Substituting a host the publisher did not write would be inventing
provenance, so the URL is served as published and the alternative is named in the sentence.

`crates/tn-ckan-server/tests/resource_liveness_live.rs` re-runs all of it and fails if any
classification flips **in either direction** — a host coming back is better news and equally
needs the caveats withdrawn. (As first written it could not keep that promise in three
ways — a serving host had only to serve one URL in twelve, a host below 20 resources was
skipped, and a host that left the catalogue was never iterated. See *four guards that could
not fail on what they named*, above.)

**Its first version measured the wrong thing.** It probed through `PortalClient` and
reported eight dead hosts, when four of those results were `plaintext HTTP is not permitted`
and three were `not in the portal allowlist`: the client had refused before sending a
request. That is the same error as the `curl` sweep that once declared four live portals
unreachable for want of the vendored roots. The suite now asks both questions separately —
does the host serve this, and would this family fetch it — because the gap between them is
itself the finding.

### Added — `find_agricultural_cooperatives`, over the word the portal actually uses (#61)

The agriculture portal's tables on agricultural cooperatives — SMSA, *Sociétés Mutuelles de
Services Agricoles* — beside the existing crop and water tools, sharing their design.

**It was refused twice on a one-word search.** `q=cooperative` returns **one** dataset.
The subject has sixteen; they are titled *mutuelle*. That single number closed the same
decision twice, and the query behind it was never written down, so nobody could check it.

Measured 2026-08-17:

| Query | Datasets |
|---|---|
| `cooperative` | 1 |
| `coopérative` | 3 |
| `SMSA` | 5 |
| `text:mutuelle` | 14 |
| the tool's union | **16** |

A caller asking about Tunisian agricultural cooperatives types *cooperative*. That gap is
the tool's whole justification, and `cooperatives_live.rs` asserts it in the direction that
matters: **if the obvious query ever becomes adequate, the test fails** and says the tool
should be reconsidered rather than kept.

Like the crop and water tools it returns tables rather than records: **7 distinct schemas
across the 8 queryable resources of the `text:mutuelle` core**. The tool searches the wider
four-term union, whose 16 datasets carry **14** queryable resources, and offers only those
keyed by a period and an area — **9 of those 14** on the day. Two different subsets, stated
apart because an earlier version of this paragraph put 8 and 14 in one sentence as though
they measured the same thing.

**Coverage is regional and the result says so.** 13 of Tunisia's 24 governorates publish a
cooperative dataset, each through its own CRDA; the rest publish none. A total summed across
these tables is a total for those governorates. `Subject` gained an optional caveat for
this, because the tool's description promised a coverage statement the result did not carry
— and only the returned tables' six producing organisations were visible, which is fewer
still.

`GDA` — *Groupements de Développement Agricole* — is deliberately outside the subject:
adding `text:gda` takes it from 16 datasets to 37, a different question wearing this one's
name.

Also: the term-shape guard enumerated the two subjects by hand, so a third would have
escaped it silently. It now iterates `SUBJECTS`. Three stale per-crate tool counts in
`dependency-matrix.md` were corrected at the same time — `tn-ins-client` written as 4 when
it serves 6, `tn-html-crawl` as 4 when it hosts two servers serving 4 and 5.

`tn-opendata-mcp` now serves twenty tools.

### Added — `get_administrative_divisions`, and two defects it uncovered (#60)

Tunisia's administrative hierarchy from the interior ministry's own datasets: all 24
governorates with their delegation counts, imada counts, delegation names, and capital
coordinates, joined from four datasets by `crates/tn-html-crawl/src/divisions.rs`.

**It was refused, and the refusal's stated reason was a count nobody could check** — "the
subset is two datasets, and neither was sampled". Crawling all 21 listing pages found six
on a strict reading and eight counting the municipality directory and the capital
coordinates.

Sampling then produced the constraint the tool is shaped by. **The portal's two delegation
datasets disagree**: `delegations-par-gouvernorats-de-la-republique` sums to 264 and names
264, `nombre-de-delegations-par-gouvernorat` sums to 274. The difference is eight
governorates, always in the same direction. A third dataset agrees with 274 but only on its
Arabic page.

So the tool returns **both** figures with the dataset that states each, and never picks
one. Answering "264 delegations" would be 4% wrong against the portal's own other dataset,
silently — which is the failure the original "no sample" worry was gesturing at, reached
from the opposite direction. Guarded offline against four recorded pages and live against
the portal, including an assertion that **fails if the disagreement is ever fixed**, since
the two-figure shape would then be carrying weight it no longer needs.

Two defects surfaced while building it, both the same family as #58 — the server telling a
caller that published data does not exist:

- **Column names in a `<thead>` were dropped.** The parser selected only `td`, so a page
  whose header row uses `<th>` published its *first row of data* as the column names and
  lost that row. `delegations-par-gouvernorats-de-la-republique` was reporting its columns
  as `["Carthage – La Médina – …", "21", "Tunis"]`, with Tunis missing from the rows.
  `header_is_uncertain` could not catch it — that flag fires when no rows are left, and 23
  remained. Measured across all 210 pages: **2 affected**, and both are the
  administrative-division datasets this tool needs. **0 pages** put a `<th>` inside
  `<tbody>`, so nothing that parsed correctly gains a cell.
- **"The portal holds only its metadata" was false for five datasets.** 25 of the 210
  French pages say *"La version française n'est pas encore disponible. Veuillez consulter
  la version arabe."* 20 still offer a file, so a caller is served; the other five offer
  neither table nor file in French while their Arabic page carries a real table — **6, 1, 1,
  1 and 274 data rows** (this entry first said *19, 15, 15, 15 and 287*; those were `<tr>`
  counts including each page's 12-row metadata strip and header — corrected under
  *Unreleased*, and now re-derived from the portal by a live guard).
  `get_interior_dataset` now distinguishes the two cases and gives the
  Arabic URL. Fetching it is deliberately not done here: that would change the language of
  every column name this server returns, which is a decision about the whole surface.

`tn-interieur-mcp` now serves five tools.

### Added — the counts that closed decisions are re-run instead of quoted (#62)

`tests/conformance/tests/decisions_live.rs` re-measures six figures that justified *not*
building a tool — the agricultural-cooperative subset, petroleum contracts and the wider
petroleum subject, the energy/mining group artifact, useful addresses, and the DataStore
coverage the whole tabular pipeline rests on — and fails with the `curl` that reproduces
each. Live-gated and `#[ignore]`d, like every other live test here.

The tool surface has a golden file, a count guard and a derived-inventory generator. Its
*absences* had nothing: a number that closed a decision was written once, in prose, and
never re-run.

**Its first run failed twice, and both failures were in the records, not the portals.**

- The cooperatives figure — 14 datasets, which reopened `list_agricultural_cooperatives` —
  is produced by `q=text:mutuelle`, and that was never written down. The sweep's prose named
  the queries that *failed*. Reconstructed from it a day later, the guard guessed `SMSA`,
  which returns 5.
- The petroleum refusal cited "64 datasets, 0 DataStore-active" from a query recorded as
  `text:petrole OR text:hydrocarbure OR …`. The elision is unrecoverable — three terms
  return 32, adding `gaz` gives 50, adding `concession` gives 88 — so the figure could not
  be checked by anyone, including its author two weeks later.

Both refusals still stand, now on stated queries: the contracts themselves
(`text:concession AND text:hydrocarbures`) are 12 datasets and 15 resources, 14 of them PDF,
with **zero** queryable. The wider petroleum subject has **two** queryable resources, a
barrel-price series and a filling-station list — not the zero previously recorded, which
overstated a case that did not need overstating.

Every query is now a full literal in the test rather than prose in a document, because an
abbreviated query is not evidence any more than a missing one is. `MCP-08 § 0.1`,
`COMPATIBILITY.md`, and `REVERIFY-2026-08-17.md § 8` are corrected accordingly.

### Fixed — tn-interieur-mcp reported four datasets as empty when their tables were present (#58)

`parse_detail` selected `table[id^='datatable']`. Four of the portal's 210 detail pages
publish a real data table in a `<table>` that carries **no `id` at all**, so the parser saw
none and `get_interior_dataset` told callers *"this dataset's page publishes neither a table
nor a file; the portal holds only its metadata"* — for the **262-row directory of every
Tunisian municipality** and the 140-row list of municipal arrondissements.

Telling a model, with confidence, that published data does not exist is the failure this
crate is written to avoid.

**The fix is a fallback, not a wider selector, and the measurement is why.** Selecting every
`<table>` under `div.datas` also picks up the separate one-row totals table
(`Total | 8924 | 1208 | 12495`) that about **a third** of these pages carry — 8 of 26 sampled
— adding it as a second table whose header is the totals row. That would change what 206
working pages return in order to fix 4. So `.datas` is consulted only when the marked
selector finds nothing, and a page that works today returns exactly what it returned before.

Two fixtures recorded from the live portal, and two guards. The second one had to be
re-anchored: written against the existing detail fixture it passed the wrong fix cleanly,
because that page happens to carry no totals table. It now runs against a page that exhibits
the hazard, and fails with the offending output printed.

### Fixed — 13 recorded facts about the portals were no longer true

Every claim in this repository about a portal being dead, unreachable, empty or without an
API was re-tested on 2026-08-17 — the claims that *closed decisions*, which are the ones
nobody re-opens to check. **50 tested: 18 confirmed, 13 refuted, 18 partly wrong.**

Almost every decision held. Almost two thirds of the reasons did not.
[`docs/07-reference/REVERIFY-2026-08-17.md`](docs/07-reference/REVERIFY-2026-08-17.md) is
the full sweep; the corrections are made in place, with the superseded text kept as dated
history where the portal has since changed.

The largest: **`openbaladiati.tn` is no longer a municipal open-data portal.** The domain
now serves a sixteen-post affiliate blog on cosmetics and footwear — zero pages, zero
municipal content, and `app.openbaladiati.tn` is NXDOMAIN from its own authoritative
nameservers. Its recorded reason for being parked, "no API of any kind", was also false:
it serves 129 stock WordPress routes. The verdict survives on better evidence than the one
originally given — not "there is no API" but **"there is no data"**. And 1,194 harvested
resources in the national catalog point at it, all dead (#59).

Also corrected: `catalog.industrie.gov.tn` "does not resolve" (it does, and carries 20
resource URLs rather than 2 — the tree already contradicted itself); `data.industrie.gov.tn`'s
Drupal diagnosis, which is now unobservable behind a generic 503; `41.231.38.254` "answers
HTTP 503" (it does not answer); `datastore_search_sql` "returns HTTP 500" (it returns 200
with `"success": true` — the refusal to use it stands on security grounds alone); the
national DataStore coverage figure, understated at 7.5% when it is 3.72%; and three drifted
constants in `interieur.rs`.

**Two refusals are withdrawn.** `listagriculturalcooperatives` was refused over "one
cooperative dataset" — that figure reproduces only under an unaccented `q=cooperative`; the
real count is 14 across 13 of 24 governorates (#61). The administrative-division tool was
refused over "two datasets, neither sampled" — it is six to eight, and reading them found
the most complete reference data on the interior portal (#60).

### Fixed — the SBOM described one binary and was attested against eight (#52)

`cargo cyclonedx` emits one document per workspace member. `release.yml` attested
`sbom/tn-opendata-mcp.cdx.json` against every archive, and every archive holds all eight
server binaries.

Measured at v0.4.0's dependency set: that document lists **258** components, the union across
the eight shipped binaries is **289**, and the **31** in between are the HTML-scraping stack —
`scraper`, `html5ever`, `cssparser`, `ego-tree` and their dependencies — that
`tn-environnement-mcp` and `tn-interieur-mcp` bring with them. A scanner reading this
project's own attested SBOM would have reported the archive clean of a CVE in `cssparser`
whose affected code was inside it.

`scripts/merge-sbom.sh` unions the per-member documents into `workspace.cdx.json`, and that
is what is attested. Deduplication is by `bom-ref`, then `purl`, then `name@version` — three
keys because CycloneDX requires none of them individually, and a merge keyed on `name` alone
would collapse two versions of one crate, which is exactly the distinction a vulnerability
report turns on. `metadata.component` names the workspace rather than a member, so the
confusion is not reintroduced one level down.

Verified locally against the pinned `cargo-cyclonedx 0.5.9` over this workspace: 20 documents
in, 289 components out, and every shipped binary's dependency set is a subset. The nine tests
in `tests/conformance/tests/sbom.rs` run the real script against synthetic documents, because
with no runners `cargo test --workspace` is the only place any of this executes.

### Added — `search` and `fetch` are now exercised, offline and live

They shipped with their whole runtime path unexercised: in the golden surface, in the
sanitisation registry, checked for schema shape and argument arity, and never once called.
The property the pair exists for is a runtime one — an id `search` hands out is one `fetch`
takes back — and nothing checked it.

Offline, in `client_simulation.rs`: `search` answers `{"results": …}` and never this
project's envelope; `fetch` refuses an id from another server rather than resolving it, on
all four; and the portal tokens the servers emit are the ones `id.rs`'s grammar documents,
with neither side retyped — CKAN's come from `PortalId::as_str`, the other three are read out
of each server's own refusal message, and the documented set is parsed from `id.rs` on disk.

Live, in `deep_research_live.rs`: search, copy the first hit's id **verbatim**, fetch it,
read the document. All five servers round trip — `agridata:dataset:ab1ba48…`,
`data-gov-tn:dataset:bb95f2ac…`, `environnement:sheet:ANGED`, `ins:cube:OBJ6959869`, and an
interior slug. Breaking `search` so it emits a CKAN slug instead of a UUID — the exact defect
`id.rs` was written to prevent — now fails with the portal's own refusal quoted back.

### Fixed — two mistakes made while writing those tests, kept because they generalise

**A conformance test was firing at live portals.** The first version asserted `search`'s
shape on all four servers; three of them have no offline state, so it sent nine real requests
to three ministry websites on every `cargo test --workspace` and took 44 seconds. That is the
defect §6a of #56 fixed, arriving from a direction `live_gating.rs` cannot see — it checks
that tests *inside* a `live-tests` gate carry `#[ignore]`, and a test with no gate at all is
outside its reach. Closing it by name-matching was rejected (the same server types are built
by tests that are entirely offline, so the rule would fire on correct code); the limitation is
written into `live_gating.rs` instead. The suite now runs in 0.34s and sends nothing.

**A `curl` probe nearly scoped the live file to three portals instead of five.** Four hosts
failed `curl` from the machine these were written on — two with *certificate not OK*, two at
TLS connect — and the obvious reading was that they were unreachable. Every one of them
passes. `tn_http` does not use the system trust store: it carries a vendored Sectigo
intermediate and a TunTrust anchor and builds a `TlsProfile` per host, and `curl` on the same
network has neither. The probe measured `curl`'s configuration. Nothing from it was written
into `RECON-2026-08.md`, which is the evidence base for what the *portals* do.

### Added — a public mode, for clients that cannot carry a token

`ConfigError::NoToken` said *"There is no way to disable authentication."* That was protecting
against a server which came up unauthenticated **by accident**, and it still does. But it also
made this family unreachable from hosted clients whose documented choices are OAuth 2.1 or
nothing — for those, "no way" meant "no route at all".

`TN_MCP_AUTH=public` is that route. Every safeguard is aimed at the accident rather than the
decision:

- **Two variables that must agree.** `TN_MCP_PUBLIC_ACK` must be exactly
  `yes-serve-unauthenticated` — a phrase rather than a boolean, because `1`, `true` and `yes`
  all appear in real environments for other reasons. Either variable alone refuses to start,
  in both directions: the mode without the acknowledgement is a deployment that thinks it is
  open and is not; the acknowledgement without the mode is one that thinks the acknowledgement
  is the switch.
- **A token alongside it is refused**, not ignored and not preferred. Either choice leaves a
  deployment believing the other one.
- **An unrecognised `TN_MCP_AUTH` is fatal.** `TN_MCP_TRANSPORT` falls back on a typo because
  it has a safe direction to fall back *to*; this has none.
- **`Authenticator::new(&[])` is unchanged** and still rejects every request. An empty token
  list means "nothing matches", never "everything passes" — making it mean the latter would
  turn the safest possible mistake into the worst outcome.
- **It is loud.** A `warn!` at every startup, not only the first, and `/readyz` now reports
  `"auth"` so a monitor can alert on it without scraping logs. A server that authenticates
  nothing behaves perfectly for everybody, which is exactly why it needs to be legible from
  outside.

The edge rate limiter is untouched and still runs after the auth check. It was always what
protected the portals; in public mode it is the only thing doing so, which an end-to-end test
pins by flooding an open server and insisting on a `429`.

### Added — how to point a hosted client at one of these

`examples/` had a config file for two desktop clients and nothing at all for a
server behind a proxy, which is the shape every remote client needs.
`examples/hosted/` is that: the environment to copy, the two `curl`s that prove it
before you hand over the URL, and the trap named where someone will hit it.

The trap is `TN_MCP_ALLOWED_HOSTS`. It defaults to loopback — correct, because a
default accepting any `Host` would be a DNS-rebinding hole in every local install
— but a hosted deployment that does not set it refuses every request, and the
refusal never mentions hostnames. `/readyz` answers, the process looks healthy,
the log is quiet. It reads exactly like a routing problem. The variable was in
the settings table and nowhere was it said that omitting it breaks a hosted
deployment; `DEPLOYMENT.md` now has a **Connecting a hosted client** section with
a failure mode named for each thing that can be left out.

`COMPATIBILITY.md` gains a **Clients** matrix — transport, auth and evidence per
client family — and states the two boundaries rather than leaving them to be
discovered: no OAuth 2.1, and no HTTP+SSE.

### Fixed — the compatibility policy discouraged clients that work

`COMPATIBILITY.md` said every server *"pins MCP `2026-07-28` and advertises no
other"*. Half true and wrong in the discouraging direction: `2026-07-28` is what
these servers *prefer*, rmcp's `supported_protocol_versions` covers every
revision it knows, and `client_simulation.rs` proves a `2024-11-05` client
negotiates successfully against each server type. A reader on a 2025 client would
have concluded from the policy not to bother.

### Fixed — two settings documented as something they are not

`README.md` described `TN_MCP_RPS` as "per client" while `DEPLOYMENT.md` and the code have
always made it global — behind a proxy every request appears to come from the proxy, so a
per-client limit there would be a limit on nothing. And `serve.rs` logged *"every request is
authenticated"* beside a publicly-bound server, a sentence that public mode would have made
false at exactly the moment somebody quoted it back while looking elsewhere for the problem.

### Added — the tree regenerates its own inventories

`Claude.md` has always carried the rule: *"Any document repeating them is derived and must be
regenerated from the tree, never edited by hand."* Nothing regenerated anything.
`check-docs.sh` validated the *structure* of the doc tree and never its content, so the rule
was intent with no enforcement — and every repair was made by hand, which is the practice the
rule forbids, so each repair reproduced the cause.

`scripts/regenerate-inventories.sh` is the missing half, and
`tests/conformance/tests/derived_docs.rs` makes it binding: with no CI runners,
`cargo test --workspace` is the only verification that runs. `check-docs.sh` gains a section 7
calling `--check`, so the one documented doc command still covers everything.

Generated content lives in HTML-comment-delimited regions *inside* documents that already
exist — `Claude.md` also says "Nothing is generated into the doc tree", so there are no new
files and no `docs/08-generated/`. A document missing its markers is **refused**, never passed
through unchanged: a substitution that quietly stops matching restores the original defect
with nothing to notice it.

Eight regions across two documents — `repo-architecture.md` and
`RUST-SHARED-CRATES.md` — and every one was stale when it was first generated:

| Section | Said | Was |
|---|---|---|
| §4.1 Crates | one internal dependency for `tn-mcp-common` | **two** |
| §4.2 Binaries | — | the portal column had no source in the tree at all |
| §6 Tools | "Twenty-five tools" as prose | derived from the golden surface |
| §8 Tests | 2 conformance files | **7** at the time, 12 now |
| §9 Fixtures | 7 directories | **9** |
| §10 Scripts | 3, and *"Three, not four."* | **6** |
| §12 Actions | 4, and *"Four, not five."* | **7** |
| `RUST-SHARED-CRATES.md` | `tn-html-crawl` holds "the **two** environment tools" | it crawls two portals and holds **four** |

§12 was not merely miscounted. It asserted that live portal checks run "rather than on a
schedule" while `portal-drift.yml` carried a weekly cron. The triggers column is now read from
each workflow's `on:` block, so the distinction is derived rather than described — no count
guard could have caught that one.

The emphatic sentences went first. *"Three, not four."* and *"Four, not five."* are sentences
whose entire content is a count wearing emphasis, which makes a reader trust them over `ls`;
both were wrong. `no_count_of_a_generated_inventory_is_restated_in_prose` fails on that shape
now, narrowly — it matches `N, not M` rather than every numeral, because
`dependency-matrix.md` legitimately says "anything two binaries need moves down into a crate"
and a guard that fires on true sentences is one people delete.

Every guard verified by breaking it: a hand-edited region, a deleted `:end` marker, both
markers removed, the emphatic sentence reinserted, a `derived-*` marker the script does not
know, and a script added with no purpose line. Idempotence proven at the shell as well as in
a test.

**The generator shipped two defects of the exact kind it exists to prevent, and both were
caught by testing its refusals rather than its successes.** A `die` inside `$(…)` or
`< <(…)` killed only the subshell: the ambiguous-tool-count and dependency-cycle refusals
each printed a perfectly good message and then **exited 0**, so `--check` would have
reported "Derived inventories are current" about a render that had already failed. And every
refusal leaked `<doc>.rendering.$$` beside the document, because the cleanup was the last
line and `die` skipped it — thirteen accumulated during one afternoon of testing refusals,
and **two were committed and pushed**. `die` now signals the top-level shell, the
intermediates live outside the repository under a trap, and
`no_generator_scratch_file_is_left_in_the_doc_tree` walks the doc tree for the rest.

A third, smaller: a manifest with no `name` was *skipped* rather than refused, so a crate
would have left the table silently. Found when a probe truncated one to nothing.

### Changed — the count guards walk the doc tree instead of naming six files

Both `DOCUMENTS` lists in `protocol.rs` were inclusion lists — the shape that fails in
silence, since a document not on the list is not checked and nothing says it is missing.
They existed *because* a guard scoped to `README.md` had certified `README.md` while five
other files drifted, and then froze at the six files that happened to exist that day. So
`SECURITY-MODEL.md`, `COMPATIBILITY.md`, `PORTAL-MATRIX.md` and everything written since
were unguarded for the same reason, one level up.

They now walk `README.md`, `docs/**` and `examples/**`, with an explicit
`<!-- historical-count: … -->` opt-out that must carry a reason — modelled on
`check-docs.sh`'s `refuted-endpoint-documented`. Measured before the change: exactly two
documents need it. `crates` joined `binaries`/`programs` as a checked noun; it had never
been checked, and the count is stated in six places.

### Fixed — guards that could not run, and one that would have failed the build

`read_only.rs` was extracted from `ci.yml` because a guard living only in a workflow with no
runner allocated is not a guard. The lesson stopped at the one step it was extracted from:
**No TLS verification bypasses** and **No datastore_search_sql** stayed in YAML, in the same
file, under the same absent runner. Both now run in `cargo test`. The TLS one matters most —
two portals are reached over a deliberately non-default trust path, and the tempting repair
for any failure there is the one line that turns verification off.

**The write-operation guard would have failed the build the first time a runner ran it.** Its
`ajax_rating` grep had no comment exemption and matched ten lines of this repository's own
documentation, including the module doc explaining why that endpoint must never be requested.
The repair under a red build is to delete the explanation, which is the only thing stopping
the next person re-adding the call.

The ban list was published by hand in **three** documents and every copy was incomplete —
`ENDPOINT-REFERENCE.md` gave seven of ten while claiming to state the family-wide exclusions,
omitting the one entry that makes the list stop being CKAN-shaped. All three now point at
`FORBIDDEN`, and a fourth partial copy fails.

### Fixed — sixteen live tests fired at government portals under `--all-features`

Three files were `#![cfg(feature = "live-tests")]` with no `#[ignore]`, so
`cargo test --all-features` dialled `catalog.data.gov.tn`, `opendata.interieur.gov.tn` and
four more with no `--ignored` and no sign to whoever ran it. The two gates are not redundant:
the feature says a test *can* reach the network, `#[ignore]` says do not run it unless you
meant to, and only the second survives someone turning every feature on. `live_gating.rs`
makes it structural, and understands both gating shapes so `portal_characterisation.rs` keeps
running its offline arithmetic.

### Fixed — three primitives written more than once, all three disagreeing

Duplication matters when the copies diverge. These had.

- **Accent folding, three implementations.** `Òasis` folded to `òasis` on the CKAN portals
  and `oasis` on the other two; a station name a spreadsheet had mangled into CP850 was
  reachable through one crate and not the others. Each copy had its own passing test, because
  a copy's test only ever checks the copy. Now `tn_mcp_common::fold`, taking the **union** of
  the three rule sets rather than a compromise.
- **A rejected cache key, converted seven times, three ways.** Five said `Internal`, one said
  `Internal` with a different sentence, and one said `InvalidArguments` — which tells a model
  to fix arguments it did not supply, since that key is built from a catalogue id.
- **The sanitisation caveat, nine sites, one rewrite.** `Sanitiser::REMOVED` exists so the
  modules do not each invent a sentence for the same event; `taxi.rs` had invented one, so two
  tools reported the same sanitisation as two different findings.

Also consolidated: three private `fn envelope<T>` helpers into `PortalId::envelope`, and
`tn-html-crawl`'s two `CrawlError` mappings into the `mcp.rs` its sibling crates already had —
those agreed on every classification and disagreed on every sentence.

### Fixed — I overrode a written-down decision and said none existed

`rate.rs` recorded, with four reasons, that the concurrency ladder **must not be pointed at**
`opendata.interieur.gov.tn`. A commit in this same series added that host to the ladder's
targets and asserted in its message that the omission "was not a decision". It was.

Nothing caught it because the table lived inside `#[cfg(test)] mod tests`, and the
characterisation harness is a separate compilation unit that could not see it — two lists,
opposite intents, no way for either to read the other. The table is
`tn_http::why_unmeasured` now, and `a_host_excused_from_rate_evidence_is_never_a_ladder_target`
runs in both directions. The reverted claim is corrected here, in the commit, and on #56.

### Fixed — a pair of shipped tools dropped tables and said nothing

`find_crop_production_data` and `find_water_resource_data` truncate to the requested window
and emitted no `Caveat::Truncated`, while every sibling tool announces it. It fires on the
**default** path — `INSPECT_LIMIT` is 25 and the window defaults to 10 — and the caller could
not recover it: `returned` is computed after the truncation, `inspected` counts resources
rather than tables, and `is_queryable` filters between the two.

### Fixed — the crate's headline promise named a function nothing calls

`tn-ckan-server`'s module doc attributes "Degrading rather than failing" to
`PortalRegistry::connect_all`, which has exactly one caller in the workspace: its own doc
example. Every real path calls `connect`, which is where the degradation lives. The promise
was true and the attribution was not — the worse of the two, since a reader who went looking
for the guarantee would have found a delegating one-liner.

### Added — two guard gaps closed

`every_script_this_repository_names_exists` covers `scripts/*.sh` because a shipped error once
named a script that had never been written. Nothing did the same for **module paths**, and
`check-docs.sh` never looks at a `.rs` path. In code a stale path is already a compile error —
the conformance guards carry each module path twice, once for display and once inside
`include_str!` — so documents were the half that failed quietly.

And `root()` existed in **three shapes across six files**, plus three copies inlined in
`protocol.rs`. Two shapes differed by `canonicalize()`, which is invisible until something
calls `strip_prefix` against the result and the strip silently fails. `tn-conformance` gains a
small lib so there is one.

### Fixed — a crate's published description named a control it does not own

`tn-mcp-security` claimed "Host allowlists, payload caps and log redaction". Its `src/` holds
`budget`, `redact`, `sanitise` and `validate`, and no allowlist — that is
`crates/tn-http/src/allowlist.rs`, whose own description did not mention it. Both are
published to crates.io, a more public wrong place than a document, and both are about to
become the source of the architecture map's crate table.


### Fixed — `tn-interieur-mcp` shipped without instrumentation, tracing or an output budget

`InterieurMcpServer`'s `ServerHandler` impl had only `get_info` and **no `call_tool`
override**, so `#[tool_handler]` generated the default and no call from that server ever
reached `tn_mcp_common::dispatch`. No metrics, no `call_id` span, and no
`Budget::max_response_bytes` on the response. It still held an `Arc<Metrics>`, and
`tn-interieur-mcp`'s `main` still logged a snapshot of counters that were always empty.
Shipped that way in v0.4.0.

The cause was mechanical: the file was written by copying the environnement server and the
copy stopped one method short. Nothing caught it because the instrumentation suite drove one
server of four and `protocol.rs` checked tool *surfaces* rather than dispatch — and a server
with no override still lists its tools, still answers them, and still passes every assertion
about its catalogue.

`every_server_routes_its_calls_through_dispatch` now covers all four, by calling an unknown
tool name and asserting the metrics registry recorded something: `dispatch` files an
unrecognised name under `UNKNOWN_TOOL` rather than dropping it, so the registry is non-empty
exactly when dispatch was reached. No network, no per-server argument knowledge. Verified by
removing the override again and watching it fail.

### Fixed — five more places where a fact was stated instead of derived

- **The archive README hard-coded its own counts.** `readme-for-archive.sh` printed "Eight
  server programs, **twenty-five tools**, seven portals" as literal text — added in the same
  change that removed a hard-coded server list from `package-release.sh`. It now counts
  `servers/` and the golden tool surface. The portal count is gone rather than guarded:
  nothing in the tree states it, so any number there was a literal wearing a guard's clothes.
- **A shipped error named a script that does not exist.** `climate.rs` returned *"Re-run
  `scripts/survey-agridata.sh`"* as drift remediation, in the binary, to a model. The script
  is `survey-portal.sh agridata`. `every_script_this_repository_names_exists` now walks Rust
  and markdown for `scripts/*.sh` paths and fails on any that is not in the tree.
- **The README said six portals and seven portals**, eleven lines apart, because §8's table
  had six rows with the interior ministry bolted on as prose underneath. It is a row now, and
  the dataset figure moved from ~4,500 to ~4,700 to include its 210.
- **`MCP-01` recorded `listorganizations` as *not built*** while it ships as
  `list_organizations`. Every other "not built" row was cross-checked against the golden
  surface and is accurate.
- **The provenance ledger was checked one way only.** `interieur_server.rs` was in
  `sanitisation.rs`'s list and absent from `provenance.rs`'s, so the interior server's results
  were audited for sanitisation and never for provenance — from the day it shipped. A subset
  check between two ledgers cannot see a module that is only in the other one, and the missing
  half is always the one that catches the new thing. Both directions now.


### Changed — eight binaries had four copies of one startup sequence

`tn-mcp-remote::run` is now the only place a server is put on a transport. It reads
`TN_MCP_TRANSPORT`, serves over stdio or Streamable HTTP, waits, logs the counters on the way
out and says why it stopped.

Measured before the change, with `diff`: the stdio tail is **character-identical across
`tn-environnement-mcp`, `tn-interieur-mcp` and `tn-ins-mcp` but for one string** — eleven
lines each — and the `serve_http` block is character-identical between environnement and
interieur but for the name. `tn-ckan-server`'s runtime held a fourth copy, split across
`serve_stdio` and `serve_remote`, which agreed on everything up to their last four lines.
Exactly three things genuinely differed: the constructor, the server's name, and `rustfmt`'s
call layout.

**Two divergences had already appeared, and neither was a bug either copy could see:**

- The three non-CKAN binaries logged `"tn-ins-mcp stopped"` as a *message*; the CKAN five logged
  `"stopped"` with the name as a *field*. No query over the logs could count both. The field
  form wins — it is the one a log aggregator can group by.
- With `TN_MCP_TRANSPORT=http` and no token, the CKAN pair refused **before** announcing
  itself and the other three announced and then died. All eight now refuse first: a server
  that will not start should not first log that it is starting.

`tn_mcp_remote::preflight` exists for the one caller that spends something expensive before
it reaches `run`: `tn-ckan-server` opens four portal handshakes building its registry, and a
missing token is knowable at line one. Verified at 158 ms against ~1.8 s for the handshakes.

`tn-ckan-server`'s `serve_stdio` and `serve_remote` are replaced by one `serve`, so the five
CKAN `main`s no longer branch on the transport themselves. This is an API change to a
publishable crate, and it is the one case where the workspace's *keep unused `pub` items*
policy does not apply: these are not unused leaves being tidied away, they are two startup
sequences being replaced by one, and keeping them would preserve exactly the duplication the
change removes.

Deliberately **not** shared: `check_pinned_certificate`. It stays in `tn-ckan-server`, which
looks like the missing-dispatch defect this repository has fixed twice — a check running in
five binaries and not the other three. `TLS_DECISION` gives `TlsProfile::Pinned` to exactly
one host, `catalog.data.gov.tn`, and the three non-CKAN servers contact
`opendata.interieur.gov.tn`, `www.environnement.gov.tn` and `dataportal.ins.tn`. Hoisting it
would make three servers warn about a certificate they never receive.

`no_binary_starts_its_own_transport` is what stops a fifth copy: no file under `servers/` may
name `transport::stdio`, `serve_http(` or `Transport::from_env`. Verified by breaking it —
the failure names the file and the primitive. All eight binaries were then driven end to end:
each answers `initialize` and `tools/list` over stdio with exactly one `starting`, one
metrics snapshot and one `stopped`, and both families serve `/healthz`, `/readyz` and an
authenticated `/mcp` over HTTP while refusing an unauthenticated one with `401`.


### Fixed — a caveat assembled far from the truncation it describes

`tn_mcp_common::truncate` caps a `Vec` and **returns the caveat**, so the two halves cannot
drift apart. Five call sites previously wrote the arithmetic — measure, compare, truncate — and
then built `Caveat::Truncated` tens of lines later from a boolean named `truncated`,
`over_limit` or nothing at all.

That gap is where the last defect lived: both agridata tools dropped tables and emitted no
caveat, on the default path, from the day they shipped. `#[must_use]` closes it — verified by
deleting a caveat and watching the build refuse, naming the file and line.

Two corrections came out of the conversion:

- **`returned` was assumed rather than read.** Three sites wrote
  `Caveat::Truncated { returned: limit, limit }`. True by construction, which is why it
  survived unexamined in three places; it is now read back off the vector.
- **`tn_tabular::mcp::caveats` guessed which cap produced the table.** `TabularTable` records
  *that* it was truncated, not *what to*, so the function read `IngestLimits::default()
  .max_rows` — right for both in-tree callers and wrong for anyone following this crate's own
  documented example, which parses with `IngestLimits::preview()`. It reported *"capped at
  100000"* for a parse capped at 100. The limits are now a parameter, both call sites bind
  them once and use the same value to parse and to report, and
  `the_truncation_caveat_names_the_cap_that_was_applied` fails on the old behaviour.

`AttributedSeries::truncate_to` returns the caveat instead of a `bool` for the same reason —
its caller was rebuilding one thirty-four lines away, retyping the limit by hand.

### Changed — `next_offset`, and the two pagers that deliberately differ

Of the five pagers in this workspace, three computed the next offset the same way and two of
those wrote `(offset + returned) as u32`, which wraps. `tn-html-crawl`'s interior server had already worked that out and written the
saturating form; `tn_mcp_common::next_offset` is now that one, used by all three. Nothing in
this family holds four billion rows, so neither version is reachable today — which is exactly
why the wrong one survived in two places.

The other two pagers stay hand-written and now say why. `discovery.rs` advances by the
*pre-filter* page length, because CKAN's `count` is of the unfiltered search and locally
dropped rows still consumed offsets; it also refuses to advance on an empty page, so a portal
claiming more results while returning none cannot produce an infinite pager. `rows.rs`'s
DataStore path has an `Option<u64>` total, where absent must mean "no next page offered"
rather than being folded into a zero that reads as "you have seen everything".

### Removed — seven wrappers whose whole body was `.map(Json)`

`list_stations_json`, `observations_json`, `crop_production_json`, `water_resources_json`,
`find_json`, `find_transport_json` and `find_lines_json` were `pub(crate)` free functions
that called the real one and wrapped the result. `Json<T>` is required by rmcp's macro on the
**annotated method** only, syntactically, so the wrap belongs at the tool method — which the
repository already did inline elsewhere. The eight tool bodies now do it directly.

The measurable result: `agri.rs`, `climate.rs`, `culture.rs` and `taxi.rs` no longer import
`rmcp::handler::server::wrapper::Json` at all. The wrappers were the only reason those
domain modules knew about the MCP return shape.

### Kept, with the reasons written down

- **`Budget::limit_rows`** has no caller and stays. Routing the truncation sites through it
  was measured and rejected — six of seven cap at a window the caller supplied rather than at
  `self.max_rows`, and all seven hold a `Vec` rather than a count — but this crate is
  published, and on a published crate an unconsumed `pub` item is offered API rather than
  dead code. Its doc now says which question it answers and which one `truncate` answers.
- **`tool_router_surface`**, four identical one-line bodies. `tool_router` is a private field
  on all four structs, so a shared free function cannot reach it, and a trait would replace
  four one-line bodies with four one-line accessors plus a trait definition.


### Changed — three module names that described something other than their contents

Mechanical renames, deliberately in their own commit so no behaviour change hides inside one.
Each was confirmed by counting rather than by reading:

- **`tn-ckan-server`'s `culture.rs` → `places.rs`.** It has always also held
  `find_transport_stops`, along with `FindArgs`, `Place` and `Places`, which `taxi.rs` — the
  transport portal's *other* module — does not use. Transport was split across two modules,
  one of them named for a different portal.
- **`tn-ckan-server`'s `discovery.rs` → `catalog.rs`.** Of 28 references from other modules,
  20 are to five shared utilities (`portal_or_default` ×8, `action_url` ×5,
  `checked_resource_id` ×4, `summarise_resource` ×2, `checked_dataset_id`) and one is to
  `search`, its namesake. Both halves are about addressing a catalogue — finding something in
  one, and naming it once you have — so it stays one module under a name that covers both.
- **`tn-html-crawl`'s `server.rs` → `environnement_server.rs`.** Its sibling was already
  `interieur_server.rs`, so the file that did not need to say which ministry it served was
  the one that did.

The module docs were rewritten with them, because two were wrong in the same way the names
were: `culture.rs` opened *"Cultural sites and events"* and claimed a pair of tools for a
module serving three across two portals.

Nothing could have missed silently. `provenance.rs` and `sanitisation.rs` carry each module
path **twice** — once as a display string and once inside `include_str!` — so a stale path is
a compile error, and `every_module_path_a_document_names_exists` covers the documents;
verified by pointing one at the old path and watching it name the file, the line and the
path.

### Changed — `protocol.rs` split at the seam it had already drawn

994 lines with `// ---- documented counts` at line 378 is a file saying where to cut it. Above:
what the servers advertise, read out of the binaries. Below, now `documented_counts.rs`: what
the *prose* claims about them, read off disk and compared with the tree. The first fails when
code changes; the second fails when code changes and prose does not.

Only `surfaces()` crossed the line — twelve uses above, two below — and it has moved to the
suite's own lib beside `root()`, which is where the previous cleanup put the other thing six
of these files each had a copy of.

### Changed — one client factory for the five live suites

`climate_live.rs`, `culture_live.rs`, `transport_live.rs`, `agridata_survey.rs` and
`openculture_survey.rs` each opened a portal client and skipped when it did not answer.
`transport_live.rs` had already written the general version — it takes a `PortalId` — and the
other four were that function with the argument frozen and the portal name typed into the
message by hand; `TUNIS` was byte-identical, doc comment included, in two of them.

They now share `tests/common/mod.rs`, which names the portal from `PortalId::as_str()` rather
than from a literal. Its module doc states the uncomfortable part plainly: a skip returns
green and looks exactly like a pass, so **a skip is not evidence the tools work**.


### Fixed — a tool served day-old rows and told the model the portal had been asked

`read_tabular` — behind `read_tabular_resource` — was the one cache read in this workspace
that did not call `Cache::get_or_refresh`. It called `get` and used whatever came back. The
other six already called it. Three consequences, and the first is the one that matters:

- **It said something untrue to a model.** `Caveat::Stale` renders as *"This is cached data
  from {n} seconds ago; **the portal did not answer a refresh**."* On this path no refresh
  was ever attempted, so the sentence described an event that had not happened. Same class
  as the enum name in a caveat and the truncation nothing announced: a model-facing sentence
  asserting something that did not occur.
- **A stale entry was never refreshed.** `presets::parsed_files()` is 24 hours of TTL and 24
  hours of grace. `Cache::get` returns `Freshness::Stale` for anything inside that grace and
  the old `match` served it, so between hours 24 and 48 the tool returned yesterday's
  spreadsheet without asking the portal — **with the portal healthy**. `get_or_refresh` tries
  the refresh first and falls back to stale only when it fails, which is what the caveat has
  been claiming all along.
- **No single-flight.** Concurrent callers for one resource now produce one download.
  `get_or_refresh`'s own doc names the risk — *"a thundering herd is how a flaky portal
  becomes a down one"* — and this is the site that fetches whole spreadsheets, so it was the
  worst place in the family to be missing it.

Two guards, because the defect had two halves and neither existed:

- `a_stale_hit_is_refreshed_rather_than_served_when_the_portal_answers` states the rule from
  the cache's own side. Its counterpart —
  `a_stale_but_complete_value_is_served_when_a_refresh_fails` — had been there since M2, and
  a reader with only that one could reasonably conclude that anything inside the grace window
  is served as-is. That is exactly the conclusion `read_tabular` had drawn.
- `no_tool_reads_a_cache_without_offering_to_refresh_it` stops a second tool drawing it.
  `crates/tn-cache` is exempt, since `get` is its own primitive.

Both verified by reproducing the defect: restoring the hand-rolled read names the file and
line, and making `get_or_refresh` serve stale unconditionally fails the cache test on the
refresher never being called.


### Fixed — the release page never showed the changelog a guard forced someone to write (#53)

`check-release-tag.sh` refuses a tag whose version has no `## vX.Y.Z` section, on the
reasoning that *"a version with no changelog section is a release whose page says nothing"*.
The page then said nothing anyway: `gh release create` built it from
`.github/release-notes-preamble.md` — identical for every release — plus `--generate-notes`,
which is a list of commit subjects. Neither is the changelog.

**And the guard was weaker than it read.** It grepped for the *heading* alone, so
`## v0.5.0` followed immediately by the next heading satisfied it. The check whose entire
purpose is "a release page must say something" was satisfied by a release page that says
nothing — confirmed against the real script before the fix. The same bare-prefix grep also
let `v1.4.2` match a `## v1.4.20` heading and take another release's notes.

One extraction now answers both, so the guard and the page cannot disagree about where a
section ends: `--notes` prints the body from `## vX.Y.Z` to the next `## `, and the tag check
requires that body to be non-empty. `release.yml` puts the changelog first and the preamble
after it — what changed is the reason someone opened the page.

### Fixed — a release candidate would have published as the current release (#54)

`check-release-tag.sh` accepts a pre-release suffix and `a_pre_release_version_is_allowed`
pins that. Nothing downstream treated one as a pre-release: `gh release create` carried no
`--prerelease`, so `v0.5.0-rc.1` would become what the Releases page presents as current —
the page the README's install table points at — and the `image` job pushed `:latest`
unconditionally, so it would move to the candidate with no way back except another push.

Cutting a release candidate is the ordinary way to rehearse a release path that has never
run (#55). It was the action with the widest blast radius.

Both now come from `--is-stable`, phrased positively on purpose: publishing as current and
moving `:latest` are the irreversible half, so they are gated on an explicit success. Any
failure of the script declines to do them. The inverse spelling would have made every
failure mode publish a candidate as stable.

Neither of these needed a runner to fix or to test. `release_tag.rs` drives the script
against throwaway `git init` repositories, and reads `release.yml` to pin the YAML side —
verified by restoring the unconditional `:latest`, restoring the preamble-only page, and
removing the empty-section check, each of which fails a named test.


### Fixed — three workflows installed a tool whose version was whatever crates.io served (#52, partly)

`cargo install <tool> --locked` reads as pinned and is not: `--locked` pins that tool's own
dependencies from its lockfile, while the tool itself is whatever the registry serves that
minute. All three installs in this repository were written that way.

Two costs, and the second is the one that bites during a release. Nothing recorded which
generator produced a given bill of materials — and `release.yml` and `security-scan.yml`
*both* generate one, so the same tree could yield two that disagree. And an unpinned install
is a network call that can fail: it sits in `publish`, which runs after `verify` and `build`
have already succeeded, on a tag that is by then permanent.

`cargo-cyclonedx` is pinned to 0.5.9 and `cargo-audit` to 0.22.2, both read from the sparse
index on 2026-08-16 rather than guessed. `no_workflow_installs_an_unpinned_tool` walks every
workflow and requires a `--version`, and requires that a tool installed in two workflows is
installed at the same version. Verified from both sides.

**The other half of #52 stays open, deliberately.** The SBOM attestation still binds one
crate's dependency graph to archives holding eight binaries. Merging CycloneDX documents
needs component union, `purl` de-duplication and a coherent `metadata.component`, and putting
a never-executed merge script into the one job that runs on a permanent tag would trade a
narrow provenance inaccuracy for a broad release failure. That reasoning has not changed;
only the pin is done, and the issue says so.


### Fixed — the `portal` argument advertised a shape some clients cannot read

Measured across `tn-opendata-mcp`'s tool surface as it stood before this change: **8 `$defs`, 8 `$ref`, 8 `anyOf`, 8
`oneOf` and 32 `const`** — every one of them the same optional `PortalId` argument, on the
eight of its tools that take it. `schemars` renders a Rust enum as a named definition, a pointer to
it, and a union:

```json
"$defs": { "PortalId": { "oneOf": [ {"const": "data-gov-tn", "type": "string"}, … ] } },
"properties": { "portal": { "anyOf": [ {"$ref": "#/$defs/PortalId"}, {"type": "null"} ] } }
```

What that *means* is "one of four strings, or absent". What it *is* is four JSON Schema
features, three of which a client must implement before it can find that out. Clients that
translate an MCP schema into their own function-calling format commonly do not resolve
`$ref` and often reject `oneOf`, so the argument was dropped — or the tool was.

`tn_mcp_common::portable` now flattens it to `{"type":["string","null"],"enum":[…]}`, and
each variant's documentation is folded into the property description rather than left in a
definition most clients never resolve. Zero `$ref`, `$defs`, `anyOf` or `oneOf` remain in any
input schema.

Deliberately a pass over the advertised surface, not `#[schemars(inline)]` on each field:
the attribute removes the `$ref` and leaves the `oneOf`, and it has to be remembered on the
next field. Applied through `tool_router_surface`, which both the wire and the conformance
suite now read — flattening in only one of them would have left the guard certifying a
surface nobody is served.

`client_portability.rs` refuses `$ref`, `$defs`, `oneOf`, `anyOf`, `allOf` and `not` in any
input schema, and requires plain snake_case names under 64 characters, a non-empty
description, and an object root.

**`outputSchema` is held to a weaker rule, and the difference is the point.** It is advisory
— a client may ignore it, and the answer arrives as text either way — so it bans only the
unresolvable pointers. Nineteen `oneOf`s survive there and all nineteen are `Caveat`, a
tagged union whose variants carry different fields: `Stale` has an age, `Truncated` has two
counts. Flattening that would either drop the fields or claim every variant has all of them,
which is worse than the union.

Verified by breaking both: dropping the flatten on one server fails for that server's tools
only, naming each `$ref` and its path, and a tool renamed to `List.Environment-Inventories`
is named by the identifier rule.


### Added — the interface a deep-research client requires, and the identifier that makes it safe

Deep-research clients do not call an arbitrary tool surface. They call `search` for a list of
documents and `fetch` to read one, and a server without that pair is not reachable from that
path at all — every tool this family measured is, from there, invisible. This lands
the parts that do not depend on any one server; the four implementations follow.

**`tn_mcp_common::id::DocumentId`** is the identifier, and the reason it exists is measured
rather than imagined. The slug
`station-climatique-station-mahdia-gda-bir-ben-kemla-sous-serre-dggree-2024-mahdia-fieldclimate`
appears on **`data-gov-tn` and on `agridata`, with different UUIDs and different
`datastore_active`** — confirmed in this repository's own recorded fixtures, because the
national catalog harvests the sector portals. Two real documents, one name, differing in what
can be read from them. So on the bundled binary a bare name is not an identifier, and a
`fetch` that guessed would return a real document that is the wrong document.

`portal:kind:key`, exactly three segments, key colon-free. Two consequences worth stating:

- **CKAN keys are UUIDs and never slugs**, though `checked_dataset_id` accepts either. A slug
  plus a wrong portal resolves to a real wrong document; a UUID plus a wrong portal resolves
  to nothing. The readable form is exactly the form that resolves wrongly, and that cost —
  `data-gov-tn:dataset:377ed8c5-…` tells a reader nothing — is real and taken deliberately.
- **`row` and `element` kinds were designed and then dropped.** Every kind now takes a
  one-part key, which removes arity ambiguity entirely, and it removes two corpora that are
  expensive to build: a spreadsheet-row id needs all seven environment workbooks parsed, an
  INS element id needs a 2.3 MB dimension downloaded.

**A defect caught while writing the refusals.** The obvious way to tell a caller what to do
is `ToolFailure::suggesting`. `InvalidArguments` is a *protocol* error, so
`into_tool_response` returns `ErrorData::invalid_params(message, None)` and the suggestion is
**dropped** — guidance written there reads, in the source, exactly like guidance that was
given, and reaches nobody. The remedy is in the message, and
`the_remedy_reaches_the_caller_and_not_just_the_struct` asserts against
`into_tool_response` rather than against the struct, so it fails if that is ever undone.

**The shapes are the contract's, not this project's.** Everything else here returns a
`ResultEnvelope`; these cannot, because the contract fixes `{"results": […]}` and a client
reading by name finds `data` where it expected `results`. Provenance is not dropped — every
hit carries its redacted `url`, and every fetched document carries portal, retrieval time and
caveats in `metadata`, which the contract leaves open for it.

### Added — every server driven as an old client would drive it

`client_simulation.rs` drives a real client through a real handshake and a real `tools/call`
over an in-memory pipe, at `2024-11-05`, `2025-06-18` and `2026-07-28`.

The `2026-07-28` pin in `ServerIdentity` is a *preference*, and its own documentation says
older clients still negotiate — but nothing checked that. Narrowing
`supported_protocol_versions` to the pinned revision is a one-line, entirely plausible change
that would disconnect every client older than 2026, with the only symptom in the field.
Verified by making exactly that change and watching the guard name the server and both
versions.

The tool-call assertion deliberately never reads `structuredContent`, because that is
precisely what a 2024-11-05 client cannot see: a tool returning structured output alone would
hand such a client a successful, entirely blank answer. It also asserts the text and the
structured content **agree**, so the two halves of the client population cannot be told
different things.


### Added — `search` and `fetch` on every server

The two-tool interface deep-research clients require, implemented on all four server types.
Counts move 17 → 19, 4 → 6, 2 → 4 and 2 → 4; the family total is 33.

Each is an **adapter, not a replacement**. `search_tunisian_open_data` knows about DataStore
coverage, format filters and portal fallback; `search` knows a query string. All sixteen
named tools are untouched, and each new description says which to prefer.

**`fetch` never re-implements a read.** It calls the tool that already does it and renders
the result, which is what keeps two portal-specific traps handled by tested code:

- The interior ministry answers an address it does not know with **HTTP 200 and its home
  page**. `fetch` goes through `get_interior_dataset`, which runs `parse_detail`, which runs
  `is_soft_404`. Rendering from the cached raw HTML would have skipped exactly that check and
  returned the ministry's home page as a document.
- INS does not reject an unrecognised dimension — it **drops the constraint** and returns the
  whole cube with `State=Success`. Scoping ids to whole cubes means no dimension is ever
  interpolated into a request from a caller-supplied string, so that trap is closed by
  construction rather than by a check.

`fetch`'s `text` is rendered prose or a rendered table, never a serialised envelope: a
deep-research client reads it as the document, and a JSON dump there is a wall of punctuation
presented as a source.

**Three existing guards refused this and were amended rather than widened**, each with the
argument written where the exemption is:

- `every_result_is_wrapped_in_the_family_envelope` — the contract fixes `{"results": […]}`,
  so wrapping would put hits under `data` where a client reading `results` finds nothing. Two
  names are exempt; the next tool that finds the envelope inconvenient still fails.
- `the_envelope_schema_documents_the_caveat_vocabulary` — read the *first* tool's schema, and
  `fetch` now sorts first. It reads an enveloped tool's schema now, or the check would have
  failed for the right reason and reported the wrong one.
- `tool_names_are_unique_within_and_across_servers` — its stated worry is that composing the
  routers would let one name shadow another. **That worry is not resolved, only
  recorded:** four `search` tools cannot be renamed apart, because the names are not this
  project's to choose. Composing would mean merging them into one that fans out — a design
  decision, not a rename — and the exemption says so.

`every_published_tool_has_an_entry` caught that the new tools return portal text with nothing
checking they clean it; both are in the sanitisation ledger now, listing all four modules
that assemble them.

`every_server_offers_search_and_fetch_with_one_string_argument` is the new guard: both names
on all four servers, exactly one required string argument each. Verified from both sides —
renaming `fetch` on one server, and adding a `limit` to one `search`.

The count guards then found nine stale numbers across the README, two architecture documents,
two server specs, two example READMEs and this changelog. Two of those were my own prose from
earlier in this release, caught for the third time this session.


## v0.4.0 — 2026-08-16, the shippable release

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

### Fixed — the README inside every archive said the release did not exist

`package-release.sh` copied the repository README into every archive, and the repository
README opens by saying **no release has been published**. True where it is written, false
everywhere it is read. A reader who downloaded the archive, unpacked it and opened the
README was told the version was still awaiting its tag, that the Releases page was empty,
and that building from source was the way in — a document arguing against installing the
thing it was inside.

The first fix for this added one sentence to the status block: *"if you are reading this
inside a downloaded archive, the tag was pushed from elsewhere and this paragraph is out of
date."* It hedged its own paragraph and nothing else. The status line, the "Releases page
is empty" sentence and the Option A heading were all still unqualified. A partial fix that
reads like a complete one is worse than none, because nothing goes looking again.

`scripts/readme-for-archive.sh` now generates the archive copy, substituting two regions
delimited by HTML comments — delimited rather than pattern-matched, so rewording the prose
cannot silently disable the substitution. A README missing the markers fails the script
rather than passing through unchanged. Five tests hold it, including that the packaging
script has not gone back to `cp`.


The version that made a release correct rather than merely possible. Everything below
v0.4.0's heading was written while `v0.3.0` sat untagged; cutting it separately keeps
v0.3.0's section describing what v0.3.0 actually was.

### Fixed — the release shipped seven of eight servers, and nothing said so

`tn-interieur-mcp` was built, documented and merged in M5. It was absent from
`scripts/package-release.sh` and from the `Dockerfile`, so **every archive and every
container image would have been one server short**, and no step would have failed: a
binary nobody names is a binary nobody misses.

Both files now derive the list from `servers/` instead of repeating it — the script reads
the package names out of `servers/*/Cargo.toml`, and the image's unpack step selects by the
executable bit so the `Dockerfile` can copy a directory rather than name eight servers. The
unpack step also asserts the count against `servers/`, so a lost binary fails the build
instead of shrinking the image.

Ten documents and one code comment said "seven" as well, including the README's own
sentence directly above a table with eight rows in it. All corrected, and
`every_document_that_states_a_program_count_states_a_real_one` now holds them there. It
deliberately does not flag a bare "N binaries" — `dependency-matrix.md` says "anything two
binaries need moves down into a crate", which is true — so it checks counts that exceed the
real one, plus phrasings that can only mean all of them.

### Fixed — the documented way to verify a download did not work

`RELEASE.md` lists per-archive `.sha256` files as release assets and `examples/README.md`
tells a reader to run `sha256sum -c <archive>.sha256`. Only the combined `SHA256SUMS` was
ever uploaded, so that command failed on a file that was never published. The per-archive
files are now attached alongside it.

### Added — the release workflow checks the tag against the workspace

`scripts/check-release-tag.sh` has always been able to refuse a tag that names a version the
workspace does not build, or one with no changelog section. `release.yml` never called it,
so a mistyped tag would have produced a release labelled with a version nothing in the
artifact claimed. The verify job runs it now.


### Fixed — a filename published as a URL was reported as our policy refusing a host

Eleven resources on the national catalog carry URLs like `http://guide.pdf`,
`http://plaintes.csv` and `http://-01.pdf` — a bare filename with a scheme glued on.
`Url::parse` accepts those and reports a host, so the allowlist rejected them and the caller
was told **`HostNotAllowed`: guide.pdf**.

That sentence is true and it blames the wrong party. The portal published a filename where a
URL belongs; there is no host, and no allowlist change could ever make the resource readable.
Someone reading that error would reasonably ask an operator to allowlist `guide.pdf`.

`read_tabular_resource` and `read_pdf_resource` now detect it before the allowlist and return
`UnsupportedResource` — the kind that already means "exists, cannot be read in a useful form",
and is already correctly non-retryable — with a message that says the record is malformed
upstream and that the dataset's other resources are unaffected.

The check is narrow on purpose: it matches a host whose last label is a file extension that
is definitely not a TLD, and `zip` and `mov` are excluded because those really are gTLDs. A
test asserts every allowlisted host, plus `downloads.zip` and `clips.mov`, is never mistaken
for a filename — this must not cost a single working download.

### Added — the allowlist's own sampling, re-run for the first time

`tn_http::allowlist` opens with a host distribution and the words *"which is where the list
below comes from"*. That sampling was real and had never been repeated, so nothing noticed
when the catalog began serving files from hosts the allowlist has never heard of.

`crates/tn-ckan-server/tests/resource_host_survey_live.rs` re-runs it: 4,495 datasets across
the four CKAN portals, tallying the host of every resource URL. It found **35 hosts outside
the allowlist carrying 221 resources**, every one of which fails before a request is made.

None was worth adding, which is a conclusion rather than an assumption — the two that looked
like real data were probed:

- `41.231.38.254` (122 resources, all CKAN download URLs behind a bare IP) answers **503**.
  It is also an IP, which cannot be verified by hostname at all; the TunTrust anchor excludes
  every IP address on purpose.
- `catalog.industrie.gov.tn` (20 resources) answers **301 to the identical URL** — an
  infinite redirect loop from nginx/1.4.6. Reported on #39, which had recorded the industry
  portal as simply down.

The other 33 are upstream URL corruption (a bare filename with a scheme glued on, giving
`http://guide.pdf`) or links that were never data: web pages, 3D-tour embeds, a Facebook
page, a My Maps link, a `bit.ly` shortener, a OneDrive share and a free-webhosting domain.

All 35 are classified with reasons, and the survey fails on any **new** host, so this stays a
decision instead of drifting. Verified by deleting an entry and watching the run name it.

### Fixed — `www.marchespublics.gov.tn` was unreachable and nobody knew

The TLS decision table added below recorded six hosts as "ordinary chain, **not yet
exercised**". That phrase was doing real work, so a live test now exercises them:
`crates/tn-http/tests/live_resource_host_tls.rs` points a fully verifying client at each
allowlisted download host and asserts exactly one thing — that none fails with
`CertificateRejected`, the failure that is ours rather than the portal's.

It found one on its first run. `www.marchespublics.gov.tn`, a host the national catalog
serves dataset files from, had its certificate rejected. Following this crate's own rule,
the issuer was confirmed against the peer's certificate before anything was changed: leaf
`CN = www.marchespublics.gov.tn`, `O = PRESIDENCE DU GOUVERNEMENT`, issued by
`TunTrust Services CA` — the same chain, the same unevaluable `directoryName` constraint,
and the same fix as agridata and transport. It now verifies and returns 91,155 bytes.

It hid nine days longer than the two portals did for a dull reason: it is a resource-download
host rather than a portal API, so no live test had ever fetched from it. A user asking for
one of those datasets would have seen a download failure with no hint that the cause was
local.

The set of TunTrust-chained hosts is therefore not a fixed pair — TunTrust is Tunisia's
national CA, and the affected set is "whichever hosts get exercised". Documentation that
said "two hostnames and no others", including the security rationale on
`TUNTRUST_NAME_CONSTRAINTS`, has been corrected rather than incremented to three.

The other eight hosts came back clean: `openbaladiati.tn`, `www.cmam.tn` and
`data.transport.tn` verified, `s3-data.transport.tn` answered 403 and `registre.data.gov.tn`
502 (both TLS-verified, both the host's business), and three commune sites were down without
offering a certificate at all — which the test reports and passes over, because a guard that
fails when a commune's website is offline is a guard everyone learns to ignore.

### Added — every allowlisted host now has a TLS decision on record

`TlsProfile::for_host` ends in an `else` returning `Standard`, and twice a host landing
there by accident has made this project write down a false statement about a government
portal: `catalog.agridata.tn` and `catalogue-data.transport.tn` spent nine days recorded as
*refusing the connection* while answering fine, and `opendata.interieur.gov.tn` was recorded
as needing "a crawler nobody could reach" when only its mapping to the already-vendored
Sectigo intermediate was missing.

The existing tests covered the security direction well — a lookalike host cannot inherit a
pinned anchor. Nothing covered completeness, so a host could reach the default in silence.
All seventeen allowlisted hosts are now listed with the profile they get and how that is
known, and two tests hold it: one fails when an allowlisted host has no entry, the other
deletes entries for hosts that are no longer contacted. `Standard` remains a perfectly good
answer; it just has to be an answer somebody gave.

The table records the *decision*, not that each was exercised live — four are covered
against the real portals by `tests/live_tls.rs`, and the rest are marked as inherited from a
shared suffix or as an ordinary chain not yet exercised.

Verified by reproducing both incidents: deleting the interior mapping and demoting the
TunTrust hosts to `Standard` each fail the new guard, which is what nine days of a false
record would have cost instead.

### Fixed — the rate guard was checking six hosts out of nine

Caught the same day it was written. The guard that enforces "no host runs faster than the
conservative default without evidence" iterated a hand-written list of six portals, copied
from the allowlist and never updated. The allowlist holds **nine** API hosts plus eight
resource-download hosts. `opendata.interieur.gov.tn` shipped an entire server against it
in M5 and never appeared in the guard; neither did any host `find_taxi_lines` downloads
from. The list's own comment claimed it existed "so the rule below is checked against all
of them rather than the ones someone remembered".

Both guards now derive from `tn_http::allowlist` itself, so the rule covers every host the
process may contact. Verified by raising a resource host's rate to 99 rps and watching two
tests fail that previously would not have noticed.

The completeness check changed shape rather than contents, which is the more durable fix.
A list of *members* goes stale silently — nobody sees a guard shrink. It is now a list of
*exceptions* checked against the real registry: adding a portal fails the build until you
either measure it or record why it should not be measured, and a second test deletes
excuses that have stopped applying. Two hosts are currently excused, both with reasons:
`opendata.interieur.gov.tn` (a CakePHP site that resets connections, where a GET path
records state — pointing a 24-way concurrency ladder at a ministry website for a number
that would not move the rate is not worth taking) and `registre.data.gov.tn` (observed
502ing on ~10 consecutive attempts, so a ladder would measure our retry behaviour rather
than its capacity).

Writing that first reason tripped the read-only conformance guard, correctly: the endpoint
name went into a string literal rather than a comment, and a needle in a literal is
reachable code. The reason now points at the single place that names the endpoint instead
of repeating it.

### Changed — every portal now carries evidence, and no rate moved

`catalog.agridata.tn` and `catalogue-data.transport.tn` were the last two hosts running on
a guessed 5 rps. They are measured now —
`fixtures/portals/characterisation-2026-08-15.json` — and both climbed the whole ladder to
**24 concurrent requests without refusing anything**:

| Portal | Baseline p50/p95 | c=1 p50 | c=24 p50 |
|---|---|---|---|
| agridata | 178 / 336ms | 174ms | 172ms |
| transport | 173 / 180ms | 175ms | 204ms |

**Neither rate rose**, which is the point rather than a shortfall. The bar for raising a
limit in this project is what `catalog.data.gov.tn` cleared to reach 10 rps: two independent
runs from a GitHub runner. This is one run from a sandbox behind an HTTPS proxy. What
changed is not the number but what stands behind it — 5 rps was a shrug and is now a floor
chosen far below a demonstrated 24, which is what `find_taxi_lines` (21 requests) and
`find_crop_production_data` (26) have been waiting on all along.

Three smaller things came out of the same run:

- **A partial re-run is now a supported thing to do.** `TN_CHARACTERISE_PORTALS` narrows the
  harness to named portals, so evidence that arrives unevenly can be collected without
  spending traffic on public services to re-derive numbers that already exist with better
  provenance. An unknown name fails the run rather than silently measuring nothing.
- **`rate_evidence.rs` reads every recorded run, not just the newest.** It previously took
  the latest fixture as *the* measurement, which was correct while exactly one existed and
  wrong the moment a second did: a partial re-run would have made three already-cited hosts
  look like they cited a document nobody could find. A profile's `surveyed` date is now
  resolved as a citation, the ceiling rule applies across every run that measured the host,
  and a new test catches a profile quoting a concurrency its own fixture does not record.
- **`catalog.data.gov.tn` stalled at concurrency 24** — p50 15,189ms, every request still
  answered — where two runner runs had seen nothing. Not the network: the other two climbed
  to 24 flat through the same proxy minutes later. Recorded in `KNOWN-LIMITATIONS.md` as an
  observation to re-check, not a diagnosis. Its rate is unaffected.

One near-miss is written down in `KNOWN-LIMITATIONS.md` because it nearly reached a fixture:
a first pass at this measurement used `PortalClient::for_host`, which **overwrites** the
rate it is handed with the host's configured one, and so measured this project's own limiter
at 5 rps. It produced a beautifully linear latency curve and a completely false conclusion
about a serialising backend.

### Added — `tn-interieur-mcp`, and the end of M5

The Ministry of the Interior's catalogue, 210 datasets, two tools:
`search_interior_datasets` over a cached index and `get_interior_dataset` reading one
dataset's metadata and tables.

It was recorded as blocked. It was not: `opendata.interieur.gov.tn` presents a certificate
from the same Sectigo CA as the `data.gov.tn` hosts, with the same missing intermediate,
and that intermediate has been vendored since M1 — only the profile mapping was absent.
Nothing had ever asked this host for anything, so nothing had contradicted the table.

**What the reconnaissance settled** — 101 recorded pages, two rounds, plus a harvest probe:

| Question | Answer |
|---|---|
| How many datasets? | **210**, as issue #33 said. The 352 links are 210 slugs + 142 `/infographie:1` variants returning the same page |
| Is there an API or export? | **No.** `/data.json` 404s; the XML export the listing advertises answers 200 with the home page |
| Does the national catalogue already have this? | **No.** Both interior organisations on `catalog.data.gov.tn` publish zero datasets; none of the 210 slugs resolves there |
| Is there a shared schema? | **No.** 31 sampled datasets, **30 distinct header tuples** — so tables return the portal's own column names, normalised by nothing |

**The portal answers HTTP 200 with its home page** for any route it does not recognise, and
the body is a complete Arabic listing with ten real dataset links — every size, language and
link-count heuristic passes on it. Detection keys on the route CakePHP echoes into its own
navigation: 79 `/pages/` occurrences on every soft-404 in the corpus, zero on every real
page. A wrong slug is refused rather than returned as an empty dataset.

**Not built:** the domain tools MCP-06 § 5 prescribes. Road safety is 39 datasets whose
coverage ends in 2013 for thirteen of them; administrative divisions is two datasets nobody
has read. Both are recorded in `COMPATIBILITY.md` with the measurement that rules them out.
The server's own instructions say what this is: 187 of 210 published 2013–2015, nothing at
all since 2022.

### Changed — the register is refused on content, not on reachability

`registre.data.gov.tn`'s four prescribed tools were recorded as **blocked**, which implies
they would exist if the host answered. They would not. The register holds **6 entries, 3 of
them test records**, `?status=open` returns **zero**, and every detail page reads *Donnée non
ouverte* — it is an inventory of data that has not been opened, with a request workflow,
rather than a data catalogue. Reachability is real and now second: HTTP 502 after five
retries, twice, on 2026-08-15.

Revisit when `?status=open` returns anything, or the inventory passes ~50 non-test entries.

### Added — a read-only guard that runs without a runner

README § 1 promises, in a table, that this family has *"no write operations anywhere in the
code — not disabled by a setting, simply absent."* That was enforced by two `grep` steps in
`ci.yml` and nowhere else, and with no runners allocated it was enforced nowhere. It now runs
in `cargo test --workspace`; the workflow keeps its copy as a second line.

The ban also stopped being CKAN-shaped. Reconnaissance of `opendata.interieur.gov.tn` found,
on **41 of 101 recorded pages**, `$.get('…/fr/datas/ajax_rating', { id: N, note: … })` — a
GET that records a rating. It is a write, any crawler that follows links can reach it, and it
names no CKAN verb, so the existing pattern would not have seen it.

Comments are exempt, which is not a loophole but the difference between doing the thing and
explaining why it is not done: the interior crawler's own documentation names the endpoint so
the next reader knows why it must never be requested, and that documentation failed the guard
the first time it ran.

### Added — `TlsProfile::TunTrust`, and two portals that now work

`catalog.agridata.tn` and `catalogue-data.transport.tn` are reachable. They always were;
this client refused their certificates. See the entry below for how that came to be recorded
as the portals' failure — this entry is the fix.

Their chains carry a critical Name Constraints extension with a `directoryName` permitted
subtree, and `rustls-webpki` rejects any chain that constrains a directoryName. That is not
a bug to route around: RFC 5280 §4.2.1.10 requires a verifier to process a critical
constraint or reject the certificate, and webpki has not implemented that name form. Its own
source says so — *"Reject any uses of directory name constraints; we don't implement this …
TODO: rustls/webpki#19"*.

**Vendoring the CA as an extra root does not fix it.** That is what makes
`catalog.data.gov.tn` work, and it fails here, because webpki applies a trust anchor's own
constraints exactly as it applies an intermediate's. Measured four ways — root as anchor
with the intermediate supplied, intermediate as anchor, intermediate as anchor with itself
supplied, leaf as anchor — before anything was written.

So `TlsProfile::TunTrust` builds the anchor from the vendored certificate's subject and
public key and supplies the constraint set itself: the certificate's own extension with
exactly one `GeneralSubtree` removed.

| Subtree | Kept? |
|---|---|
| `DNS:tn` (permitted) | **kept and enforced** — the anchor cannot vouch for any name outside `.tn` |
| `IP:0.0.0.0/0`, `IP:::/0` (excluded) | **kept** |
| `DirName:C = TN` (permitted) | **dropped** — the one webpki will not evaluate |

What that gives up is exact: a certificate from this CA whose *subject DN* said `C = FR`
would now be accepted. Against that, the anchor is used for two hostnames and no others,
and for those two it is the **only** anchor trusted — narrower than the default store, not
wider — the DNS subtree still confines it to `.tn`, and ordinary hostname verification is
untouched. No `dangerous()`, no custom verifier, no bypass: this is rustls' ordinary
verifier against a root store holding one anchor.

Every claim above is a test. `crates/tn-http/tests/tuntrust_chain.rs` runs the portal's own
recorded chain against the default constraint set (rejected), the vendored one (verifies), a
`.xx`-only set (rejected — the DNS subtree is real), and a wrong hostname (rejected); and
compares the supplied bytes against the extension in the vendored certificate so they cannot
drift into something more permissive. All with no network.

**Now passing, having never run before:** `agridata_works_without_reporting_a_version` and
`bulk_export_is_gated_on_the_detected_capability` — ignored since the day they were written
— plus the five agridata `climate_live` tests and the five `transport_live` tests.

Still open: both portals keep the guessed 5 rps until a characterisation run includes them.

### Fixed — two portals were recorded as down, and were not

v0.3.0 shipped this table:

| Portal | Measured | Why |
|---|---|---|
| `catalog.agridata.tn` | **unreachable** | Refused the connection at concurrency 1, twice |
| `catalogue-data.transport.tn` | **unreachable** | Same |

Neither refused anything. Both answer, and answered throughout — `status_show` returns CKAN
JSON from them today. What happened is that **this client refuses their certificates**, and
the harness had no way to say so.

Their chains run through `TunTrust Services CA`, whose name-constraints extension is marked
critical and names a `directoryName` permitted subtree. `rustls-webpki` will not evaluate
that subtree, so it fails closed — correctly: a verifier that skipped a constraint marked
critical would be ignoring the field that says it must not be. OpenSSL evaluates the same
extension and accepts, which is why `curl` completes the request that the client cannot.

The reason it was recorded as a portal failure is that `HttpError` had one variant for
everything before a response, and the harness collapsed it further:

```rust
Err(_) => Outcome::Transport      // "connection failed at concurrency 1"
```

So a trust decision made in this process, before a byte of HTTP, was written down as a
public service refusing us — and, because `Transport` is classed transient, was **retried
five times with backoff** against that service on every call.

- `HttpError::CertificateRejected` is now its own variant, is not transient, and names the
  verifier's verdict verbatim. Detected by downcasting to `rustls::Error` through the error
  chain rather than by matching on formatted text.
- `Outcome::CertificateRejected` and `Halt::CertificateRejected` keep it out of the portal's
  column in the fixture, and `is_credible` refuses to call it a reachability finding.
- `crates/tn-http/tests/tuntrust_chain.rs` settles the diagnosis **without a network**:
  agridata's own recorded chain, in `fixtures/tls/`, fed to the same verifier, rejected the
  same way. The environment is not a variable in it.
- `fixtures/portals/characterisation-2026-08-06.json` keeps its measurements and gains a
  `corrections` entry. What that run can support is *"this client rejects both
  certificates"*; whether the portals were also unreachable from the runner is **unknown
  and was not measured**, because the harness could not tell the two apart.

**Still open, deliberately:** whether to pin the TunTrust chain the way
`catalog.data.gov.tn`'s Sectigo intermediate is pinned, or to leave both portals unreachable
and document it. That is a trust decision, and it is not one to make as a side effect of
fixing the reporting. `agridata_needs_no_pin` stays ignored, with its reason corrected, until
it is made.

### Fixed — "the client reaches no portal from a sandbox" was also wrong

The same nine days rested on a second unchecked claim, in the characterisation harness's own
documentation: that behind a TLS-intercepting proxy *"the client reaches no portal at all,
and every chain is re-issued by the egress gateway"*. Re-measured 2026-08-15 from the sandbox
this project is developed in: `live_tls.rs` passes in full, including the pinned
`catalog.data.gov.tn` chain, and the certificates received are the portals' own. Re-issued
chains appear only on connections that bypass the proxy.

The reason to run characterisation on a GitHub runner is that the latency measured through a
proxy is the proxy's. That reason stands. The stronger one did not.

### Fixed — the characterisation baseline measured a cold cache

v0.3.0 shipped this as a known limitation: `environnement`'s sequential baseline came out
at **472ms p50 against a 204ms first rung**, because its listing page is heavy and warms a
server-side cache, so the baseline averaged the cold and warm states. The knee is three
times the baseline p95, so an inflated baseline **under-reports degradation** — the wrong
direction for a number a rate limiter is set from, and part of why run 2 saw no knee where
run 1 saw one at concurrency 16.

The harness now discards three warm-up requests before the baseline. They are still counted
against the request budget, because they were still issued at the portal. The discard lives
in `climb` rather than in the live caller, so it is covered by the offline tests along with
everything else in that file — including a test that runs the same simulated portal with
and without the cache fill in its baseline and shows the two verdicts disagreeing.

**No re-run.** The committed fixture stands as the measurement it was, the configuration
derived from it does not change, and the fix applies to the next run.

### Changed — one row window instead of ten hand-rolled clamps

`args.limit.unwrap_or(d).clamp(1, m)` was written ten times across seven files, six distinct
literal pairs. The literals should differ per tool and stay visible; the arithmetic should
not be retyped. `tn_mcp_common::Window` is `const` and rejects a default outside its own
range at compile time.

`limit: 0` still clamps to 1 rather than falling back to the default — what all ten sites
already did. It is arguably wrong, and changing ten tools' behaviour inside a refactor would
have hidden the change; it is now stated once and pinned by a test.

The numbers are still typed twice, once in the constant and once in the doc comment schemars
turns into what the model reads. Eight guards now hold those together, each naming its own
tool when they drift.

## v0.3.0 — 2026-08-06, the measurement release

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

**Six portals were throttled at one guessed number. Four have now been measured, and one
of them changed.**

That summary is smaller than the work behind it, and it is the honest one. The value of
this release is not that anything got faster — it is that every rate limit now carries
either evidence or an explicit, checkable absence of evidence, and that the three decisions
*not* to act on evidence are recorded next to the numbers they did not change.

### What the measurement found

Two runs on 2026-08-06 from a GitHub runner
(`fixtures/portals/characterisation-2026-08-06.json`). Four of six portals answered; all
four climbed the whole ladder to 24 concurrent requests without refusing or bending.

| Portal | Measured | Rate | Why |
|---|---|---|---|
| `catalog.data.gov.tn` | 24 concurrent, both runs | **5 → 10 rps** | The one raise. Steady ~150ms p50 throughout |
| `www.openculture.gov.tn` | 24 concurrent, both runs | stays 5 | Has 503ed in earlier work; CKAN 2.5.3; no HTTPS |
| `dataportal.ins.tn` | 24 concurrent | stays 2 | Measured on a **no-work GET** — see below |
| `www.environnement.gov.tn` | 24 concurrent, runs disagree | stays 5 | The one host that visibly bends |
| `catalog.agridata.tn` | **unreachable** | stays 5 | Refused the connection at concurrency 1, twice |
| `catalogue-data.transport.tn` | **unreachable** | stays 5 | Same |

Ten, not twenty-four: a tolerated concurrency is a **floor**, not a ceiling — the ladder
ran out before the portal did — and the rungs were 20-request bursts, so sustained load was
never measured. A limiter belongs below a floor you are comfortable with.

**INS is the instructive one.** It tolerated 24 on a GET chosen deliberately to cost the
portal nothing: a GET on a POST-only operation, which returns `Method not allowed` with
HTTP 200 and touches no data. That was the right probe for measuring capacity and is the
wrong basis for a limit here, because INS's real workload is `GetData` POSTs that take
minutes and return up to 29 MB. Measuring the free endpoint says nothing about the
expensive one, so the number did not move — and the evidence is recorded anyway, so a
future reader can see it was measured *and* why.

**The two portals where the limiter costs most could not be measured at all.**
`find_taxi_lines` issues 21 requests to transport and `find_crop_production_data` up to 26
to agridata. Both refused the connection at concurrency 1 on both runs from a GitHub
runner, while answering `curl` from another network the same day. That is a reachability
finding about the runner's path, not a capacity finding.

### Added — the release-tag guards can be run without a runner

`scripts/package-release.sh` states the rule this applies: *logic that only ever
executes inside a CI run is logic whose first execution is also its first test.*
Packaging followed it. The release tag did not — its guards were inline steps in
`.github/workflows/tag.yml`, unrunnable the moment Actions stopped allocating runners.

They now live in `scripts/check-release-tag.sh`, and `tests/conformance/tests/release_tag.rs`
drives them through eight cases against throwaway git repositories. Writing the tests added
two guards the YAML version would have allowed — a leading `v` (the tag is `v0.3.0`, the
version is `0.3.0`, and passing the tag name produced `vv0.3.0`) and anything that is not
semver — and tightened one: a version with no changelog section is refused rather than
warned about, because that is a release page with nothing on it and the fix is impossible
after the tag exists.

### Verified — the release artifact, by building and running it

With no CI, the packaging path was exercised locally end to end at `0.3.0`:

- `scripts/package-release.sh x86_64-unknown-linux-musl` builds and archives.
- The `.sha256` verifies against the archive.
- Extracted, the binaries are **statically linked** — `ldd` reports `statically linked`,
  which is the property that lets a Linux archive run on a distribution it was not built on.
- **All seven servers answer `initialize` and `tools/list` from the archive**: 17 tools on
  each of the four CKAN binaries, 4 on INS, 2 on environnement.

Two binaries appeared to fail on the first pass and did not: `tn-opendata-mcp` and
`tn-datagovtn-mcp` spend their startup retrying `catalog.data.gov.tn`, which this
environment cannot reach, and exceeded a 45-second timeout that was mine rather than
theirs. At 180 seconds they answer in 12 and 34.

### Fixed — `dist/` was never gitignored

`dependency-matrix.md` rule 3 has said release tooling writes to `dist/`, "which is not
committed", since M1. Nothing enforced it. One archive is 39 MB, and the local packaging
rehearsal above put it one `git add -A` from the history.

### Added — CORS, answered for the first time

`KNOWN-LIMITATIONS.md` has carried "CORS policy on all portals — not probed" since the
project began. `dataportal.ins.tn` declares `access-control-allow-origin: *`; the other
three measured portals declare nothing. No portal in this family declares a
`RateLimit-*` header, which is worth writing down once so nobody looks again.

### Added — a harness that measures what each portal can take

`PortalClientConfig::default()` throttled every CKAN portal and the environment file host
at **5 requests per second**, and its doc comment recorded where that came from: *"the
default the per-MCP specs settled on"* — written before a single portal had been probed.
`connect_timeout` and `request_timeout` shared that provenance. Only two numbers in the
client configuration were ever measured, and both carry their reasoning: the retry policy
("registre needed roughly ten attempts") and INS's 2 rps / 180s.

It is not free: `find_taxi_lines` issues 21 requests, `list_climate_stations` one per
station, `find_crop_production_data` up to 26.

`crates/tn-http/tests/portal_characterisation.rs` climbs a concurrency ladder per portal
against a sequential baseline. **It halts at the first 429, 5xx or connection reset rather
than pushing through.** These are public services, two of which have fallen over
unprompted; and a limiter belongs below the latency knee — which arrives before refusal —
never at a ceiling. A portal that climbs the whole ladder is recorded as tolerating *the
ladder*, which is a statement about the evidence rather than about the portal.

The driver takes a closure that runs one rung, so the halting, the budget and the
percentile arithmetic are tested with no network and run in ordinary CI. Two of those
tests caught real bugs as they were written: the credibility check reported an all-4xx run
as "the portal did not answer", sending a reader after a healthy portal that was answering
every request with a 404; and the 429 arm matched `UpstreamClientError { status: 429 }`,
which can never fire, because the client lifts 429 into its own variant to read
`Retry-After`. Every 429 would have been filed as a network failure.

Percentiles are nearest-rank, so every number in the fixture is a latency some request
really had. Rungs are 20 requests rather than 15 because at 15 the 95th percentile *is* the
maximum, and reporting that as p95 would dress up a number in the one file whose purpose is
to stop dressing up numbers.

### Added — evidence as a type, and a rule that needs it

`tn_http::RateProfile::for_host` mirrors `TlsProfile::for_host`, which already encodes
per-host measured facts in that crate. Every host carries a `RateEvidence`, and one rule
follows: **an unmeasured host may not be given a rate above the conservative default.**

The interesting property was never the number. A bare `requests_per_second: 12` is
indistinguishable from a bare `5`, and a year later nobody can tell which was evidence and
which was a guess that got rounded up.

The rule earned itself immediately. Four hosts gained evidence and **one** rate rose; the
guard is what makes "measured" mean something other than "raised", and three separate pins
now record which hosts carry evidence, that the two unreachable ones gained none, and that
exactly one number moved — because a reader skimming for what changed should not have to
diff four comment blocks.

`PortalClient::for_host` now derives the rate from the host as it already derived TLS,
which closes a gap nobody had looked at: `rows.rs` builds a client for whatever host a
resource URL points to — the national catalog harvests the sector portals — and all of
those got the blanket default. INS's 2 rps / 180s now has one home instead of two.

`tests/rate_evidence.rs` holds configuration and measurement together: no configured rate
may exceed what a portal was observed to tolerate, and a host claiming `Measured` must
appear in a recorded measurement. Verified by dropping in a synthetic measurement showing
agridata comfortable at concurrency 3 and watching the guard name the portal and the file.

### Added — the workflow, deliberately not scheduled

`.github/workflows/portal-characterisation.yml`, `workflow_dispatch` only. `portal-drift`
runs weekly because "does this resource still exist" is one cheap request; a weekly ramp
against ministry websites is what a well-behaved client does not do.

It runs on a GitHub runner because this project's development sandbox cannot measure
anything: verified 2026-08-06, the client reaches no portal from there and `openssl
s_client` shows every chain re-issued by the egress gateway. The fixture records where it
ran, and carries two caveats rather than pretending to more than it has — a runner sits in
a datacentre, so its milliseconds are a floor a real deployment will not see, and the
ladder stops at the first refusal, so no ceiling in it is a portal's true ceiling.

### Fixed — the drift workflow could not go red

Its first real run reported success and verified almost nothing. **18 tests passed; 7
contacted a portal that answered, and all 7 hit the same host.** agridata and transport
failed after five retry attempts each, so `climate_live` skipped all five of its tests,
`transport_live` four of five, and `resource_map_live` could not revalidate transport's
five pinned resource ids at all. The green tick meant "openculture's nine pins are intact"
and was indistinguishable from "everything was checked".

The skipping is right and stays — a ministry website being briefly down should not turn CI
red. What was missing is that a skip left no trace anywhere a human would look.

Worse, the alert could not fire for this case even in principle. `resource_map_live`
returns early and *passes* when a portal is unreachable, and the issue-opening step is
gated on that test failing — so while transport stays down its pins can neither be
validated nor raise the alarm, and if it never comes back those five ids are never checked
again while the workflow stays green forever.

Unreachability is now counted and reported on its own terms, with its own issue and label,
separate from drift. They are different facts with different fixes: a pinned id that
changed needs the map updated; a portal that will not answer needs someone to find out why.

### Fixed — two defects found by reviewing the workflow before running it

Both would have wasted live requests to government portals.

- **The harness printed nothing until all six portals were done.** With a 45-minute job
  timeout and `environnement` last in the list, anything that hung meant the five portals
  that had already answered produced no output at all. Verdicts are now emitted per portal
  as each resolves.
- **Nothing bounded a portal that answered slowly without failing.** Every failure mode
  halts the climb; latency does not. Twenty sequential requests at 25 seconds each sits
  inside the 30-second request timeout, so nothing objected. Each portal now runs under a
  five-minute deadline. The arithmetic test written alongside caught the first value —
  six minutes overran the job by one — and caught itself duplicating the constants it was
  checking, so it had been passing against a value it was not reading.

### Fixed — one stray 4xx voided 160 good measurements

The first live run found this, which is what a first live run is for. `environnement`
climbed seven rungs, answered **160 of 161** requests, and produced exactly the signal the
harness exists to find: a latency knee at concurrency 16, p95 2,603ms against a 656ms
baseline. It was discarded, and the reason printed was *"the latency numbers describe error
pages"* — false for 160 of them.

`is_credible` rejected on a **single** client error. The check is meant to catch a wrong
probe URL, and a wrong URL does not return one 4xx; it returns them for everything. The
test is now prevalence rather than presence, at a 5% tolerance, with the count still
recorded in the rung outcomes so nothing is hidden.

### Known — the baseline this harness measures worst

`environnement`'s sequential baseline came out at 472ms p50 against a 204ms first rung,
because its listing page is heavy and warms a server-side cache. The other three measured
portals show no such gap. Since the knee threshold is three times the baseline, an inflated
baseline makes the verdict lenient — so run 2's "no knee" for environnement is a soft
result rather than a clean one, and is part of why its rate did not move.

### Fixed — three open unknowns, one of which was not accumulating

- **Transport's Keycloak.** The recorded question could not be settled without credentials,
  so it was replaced with the one that matters: does it withhold anything from the tools
  this project ships? No. All 136 datasets are visible anonymously, every endpoint the
  tools use answers 200, and `user_list` returns 403 — as it does on agridata, which has no
  Keycloak, so this is CKAN's own authorisation rather than the extension's.
- **`resource_id` stability** said "now being measured", which reads like data is
  accumulating. The series holds **zero** runs: the workflow was created 2026-08-04 and
  fires Mondays, so its first firing was still ahead, and no runner has been assigned
  since. A stability claim from zero runs would be worse than the open question.
- **Rate limits and CORS** downgraded from "not probed" to what is true: the harness
  exists, nothing is measured, the conservative rate still applies everywhere.

### Fixed — a portal-side finding, recorded without retrieving it

`www.openculture.gov.tn` answers `user_list` anonymously with HTTP 200, where transport and
agridata return 403. No tool calls that endpoint and none should. The contents were
deliberately not retrieved, so nothing is recorded about what it holds — the status code is
the whole finding, and it belongs upstream alongside the TLS-chain report.

### Fixed — two documents that described something that was not there

- **The changelog never announced remote mode**, which is described below under v0.2.0
  where it belongs. It has been fully built since M6 — bearer auth, health probes, edge
  rate limiting, wired into all seven binaries, published as an attested container image —
  and a user reading the release notes could not discover it existed.
- `COMPATIBILITY.md` named the prescribed-tool guard as
  `every_prescribed_tool_has_an_outcome`; the function is
  `every_prescribed_tool_has_a_recorded_outcome`.

## v0.2.0 — 2026-08-06

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

**Twenty-three tools across six Tunisian government portals**, up from fifteen, plus five
security fixes each of which was a control this project already claimed to have.

**This is the first release the public will see.** `v0.1.0` was prepared and tagged on
2026-08-03 and its tag push was refused by the environment's git proxy; no tag and no
release exist upstream, so nothing has ever shipped under that number. Its changelog
section below is kept as the record of what was built by then rather than rewritten,
because a dated account of what happened is worth more than a tidy version sequence. The
absence of a `v0.1.0` release on GitHub is expected and is not a missing artefact.

Everything under this heading was previously listed as *Unreleased*.

### Remote mode, announced for the first time

Not new code — it has been built since M6 and shipped in the container image — but **new to
anyone reading release notes**, because no earlier entry mentioned it. A feature that
exists, is tested, is published, and is undiscoverable is a feature nobody has.

Every one of the seven binaries speaks **Streamable HTTP** as well as stdio. Set
`TN_MCP_TRANSPORT=http` and the same server that answers a desktop client over a pipe
answers a team over a socket. Stdio remains the default and the primary install story; a
local user never has to know this exists.

- **`/mcp`** — the MCP endpoint. **`/healthz`** and **`/readyz`** — probes, unauthenticated
  because a load balancer cannot hold a token. Readiness is deliberately *not* gated on
  portal availability: a process that refuses to serve because a ministry website is down
  is a process that will be down as often as the ministry is.
- **Bearer authentication, and it fails closed.** No token means the server refuses to
  start, not that it starts open. Tokens under 32 characters are rejected. Comparison is
  constant-time with no early exit across the token list, so a rotation window cannot be
  walked one byte at a time. The default bind is loopback and the default Host allowlist is
  loopback-only, so the unconfigured outcome is the safe one.
- **Edge rate limiting**, tuned to what the portals can absorb rather than to what this
  process could serve — and applied *after* authentication, so an unauthenticated flood
  cannot consume a legitimate caller's quota.
- **Graceful drain** on SIGTERM and SIGINT, so a rolling deploy does not sever calls in
  flight.

Deliberately out of scope, and documented as such rather than left to be discovered: TLS
termination (a reverse proxy already does it), per-client rate limiting (behind a proxy
every request appears to come from the proxy, and trusting `X-Forwarded-For` blind is a
spoofing vector), multi-tenancy (the single-owner cache design forbids it), HTTP+SSE
(deprecated in the specification), and OAuth.

`DEPLOYMENT.md` § Remote mode carries the environment variables and the operational
detail. `crates/tn-mcp-remote/tests/edge.rs` drives a real listener over a real socket:
wrong token byte-identical to missing token, rotation, probes without credentials,
readiness with every portal down, 404-not-401 on unknown paths, and auth-before-limiter
proven by flooding and then succeeding.

### Added — eight tools, each preceded by a measurement

Surface goes from 15 to 23. Twenty of the 33 tools the original specs named now
have a shipped counterpart; the other thirteen have a recorded outcome in
`COMPATIBILITY.md` § Every tool the original specs named.


- **`list_climate_stations`** and **`get_climate_observations`** (agridata). Automatic
  weather stations publishing hourly readings. No pinned resource map: a survey of 183
  queryable resources found **151 distinct schemas**, but the `station-climatique-*`
  datasets all share one, so stations resolve at call time. Values are text upstream, so
  anything that is not a finite number is excluded **and counted**. Each station's
  measurement list is read from its own rows — see *Fixed*, below, for why that is not a
  detail.
- **`find_crop_production_data`** and **`find_water_resource_data`** (agridata). MCP-02 § 5
  asks for normalised crop and water records; a survey of every DataStore resource matching
  those subjects found **309 distinct schemas across 360 resources**, so these return *which
  tables are queryable* — with their real columns and row counts — rather than a normalised
  record that would need 309 mappings and would drop what it failed to map. The filter is
  the value: DataStore-active, non-empty, and keyed by a period and an area, **178 of 360**.
- **`find_transport_stops`** (transport). 10,902 stops across five pinned resources. The
  survey excluded `cartographie-des-stations-sntri`, which has 319 rows, columns named
  `stop-lat`/`stop-lon`, and every coordinate null — it would have added rows that vanish
  silently at the bounds check.
- **`find_taxi_lines`** (transport). 1,251 collective-taxi lines across 19 governorates,
  searchable by text or governorate. MCP-04 § 5 asks for origin/destination lookup; that
  **cannot** be answered — all 21 resources, one per governorate, consumed their header row
  into their single column name, so there are no origin, destination or line-id fields.
  Splitting the free text would manufacture structure nobody can check against the source.
  Two consequences the survey turned up: six resources hold zero rows, and because the
  header became a column name, one real line per governorate lives there — those are
  returned too, flagged `from_consumed_header`.
- **`list_organizations`** (all CKAN portals). Previously refused on the grounds that
  search covered it; it does not — search matches dataset text, not publisher, and there
  was no way to learn a slug. Measured: **220** publishing bodies on the national catalog,
  **55** on agriculture. Slugs only: `organization_show` per body would be 220 requests to
  answer a question asked in one.
- **`read_pdf_resource`** (all CKAN portals). Built only after measuring that **28 of 29
  sampled national-catalog PDFs carry a text layer**. A scanned PDF is refused with its
  page count and the reason, never returned as an empty success.

### Added — dependency, and an advisory accepted with it

- `pdf-extract` 0.12 (MIT, pure Rust) and its tree. Added *after* the 96% measurement, not
  before it; all 45 packages checked against `deny.toml`'s licence allowlist.
- **[RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192) accepted** —
  `ttf-parser` 0.25.1 is unmaintained. `informational = "unmaintained"`, `patched = []`:
  no vulnerability, and the crate is `#![forbid(unsafe_code)]`. Reached only as
  `ttf-parser ← lopdf ← pdf-extract`, and not removable — `pdf-extract` 0.12 is the newest
  release and pins `lopdf ^0.42`, while `lopdf` 0.44 still depends on `ttf-parser ^0.25.1`.
  Recorded in `.cargo/audit.toml`, `deny.toml` and `SECURITY-MODEL.md` § Accepted
  advisories, with a revisit condition rather than a permanent exemption.

  **It also went unnoticed for a week.** The advisory was published five weeks before the
  dependency was added; `Security scan` went red on that commit and stayed red for seven
  more, each reported green on the strength of a local run. `cargo audit` and `cargo deny`
  are CI-only by design — they need the advisory database — so local gates could not have
  caught it. `CLAUDE-CODE-CHECKLIST.md` gained the step that was missing.

### Added — tooling

- `scripts/survey-portal.sh <portal>` records a CKAN portal's DataStore schemas over curl,
  for the case the Rust client cannot reach a portal that OpenSSL can — a TLS-intercepting
  proxy with name constraints. The fixtures it writes state that provenance themselves.
- `pdf_survey.rs` and `agridata_survey.rs`, both asserting their own sample size so a
  verdict cannot be reported from too little evidence. `pdf_survey` did exactly that on its
  first run, classifying 1 of 30 and failing.

### Fixed — a measurement vocabulary guessed from one station, applied to all of them

`get_climate_observations` refused fifteen measurements the portal actually records, and
returned a **successful empty result** for a sixteenth.

`MEASUREMENTS` was a twelve-entry constant derived from one station's first 500 rows and
then used as a gate. Re-measured against every station that answers: **27 distinct
measurements, 2 to 13 per station, one station out of seventeen matching the constant.**
The stations are two firmware families sharing no measurement name — eight report
`Température`, five report `HC Air temperature`, none report both — so the accent-folding
fallback mapped the French name onto the English one and filtered on a string those
stations never emit. On `station-climatique-sidi-bouzid-crra-dgacta`, whose entire output
is temperature: **0 rows before, 90 after.**

The test that should have caught it asserted `units.len() == 12`, agreeing with the
constant because both came from the same sample. **It certified the defect.**

- Vocabularies are now read **per station, at call time**, via
  `datastore_search?fields=nom_fr,unite&distinct=true` — 12 rows out of 30,768, so there
  was never an efficiency argument for guessing. `Station` carries its own `measurements`;
  `Stations.measurements_available` is gone.
- An unrecognised name is **passed to the portal rather than rejected**, and an empty answer
  comes back labelled, naming what the station does record.
- An exact fold-match wins; a substring matching two of a station's measurements is an
  **error listing them**, not a silent choice.
- Every unit a name is reported in is returned. Three disagree with themselves upstream,
  including `Pression atmosphérique` as both `hPa` and `mm/j`.
- New `DatastoreQuery::distinct`, dropped unless a field projection is present.

Tracked as #40. This is the fourth time in this project that a threshold or vocabulary set
from a single sample turned out to certify a bug rather than catch one — and the first time
the sample was mine.

### Fixed — the prompt-injection control covered two tools of twenty-two

`SECURITY-MODEL.md` stated, as *the* control against prompt injection, that portal free
text "is capped and stripped of control characters **and** labelled `portal_sourced_text`".
Measured on 2026-08-04, of the twenty-two tools that return portal-authored text:

- **fifteen** did neither half;
- **three** attached the label and skipped the treatment. `read_pdf_resource` returned
  `lopdf`'s raw output under a caveat saying it had been cleaned;
- **two** cleaned some fields and attached the label only *when* something had been
  stripped — which inverts the label's meaning, since untrusted is the resting state of a
  government portal's title rather than an event. `get_dataset_metadata` cleaned three of
  its sixteen string fields, leaving `title_ar` and `notes_ar` raw; a right-to-left
  override hides best in text that is already right-to-left.

Nothing was wrong with `Budget::sanitize_text`. What was wrong is that calling it was a
decision each tool made separately, which is the same shape as the three copies of the
accent fold above — one of which carried a bug the other two shared.

`tn_mcp_security::Sanitiser` makes it a value you hold: every portal-authored string goes
through it, and it remembers whether it had to change anything, so the caveat is derived
rather than remembered. It carries `json`/`row` for CKAN's DataStore records — which
fields of a row are strings is a property of the resource, not of this code — and `absorb`
for the tools that read several resources concurrently.

Applied at every boundary where portal text enters a result: DataStore records and column
names, spreadsheet cells, PDF pages, dataset titles and notes in both languages, theme and
organisation slugs, resource names, cultural site names and venues, climate measurement
names and units, agricultural column names, taxi route descriptions, scraped agency names,
and INS cube names, indicator paths, attribution lines, period labels and raw values.
Identifiers — UUIDs, dataset slugs, URLs — are deliberately left alone and say so at each
site: a mangled one is a broken call, not safer text.

`portal_sourced_text` is now unconditional on every one of these; a second caveat says the
rarer thing, that text actually had to be altered.

`tests/conformance/tests/sanitisation.rs` makes it structural, in the shape of the
tool-count guard: every published tool, the module that assembles its result, and whether
it returns portal text — failing by naming the tool. It caught a real bookkeeping error on
its first run. Exactly one tool claims exemption (`list_portals`) and that claim is pinned.

### Fixed — the response-byte budget had never been enforced

`Budget::max_response_bytes` is one megabyte and has existed since the security crate
landed. `check_response_bytes` had **never been called** — by any server, on any path.
Twenty-three tools each decided their own row caps and none of them decided the total, so
nothing bounded what a single call could return: `find_taxi_lines` at `limit: 200` across
twenty resources was bounded only by the portal's own generosity.

It is enforced now in `tn_mcp_common::dispatch`, which is the one place that sees every
tool's serialized result. A budget applied per tool is a budget the twenty-fourth tool will
not have — the same failure this project has now watched three times, in the accent fold,
the sanitiser and the tool-count guard.

An over-budget result becomes a readable `budget_exceeded` **tool** error naming the tool
and the size, so the model can narrow and retry, and it is counted as the tool error it
became rather than the success it was. Truncation is deliberately not attempted: half a
JSON document is not a smaller answer, which is why `check_response_bytes` is a hard error
while `limit_rows` is a flag.

Measuring uses a counting sink rather than serializing to a buffer, so refusing a runaway
result never allocates a second copy of it, and stops walking a many-row result once the
ceiling is passed. A single oversize string is still measured in full — `serde_json` emits
an unescaped string in one write — and the tests say so rather than claiming otherwise.

This required `tn-mcp-common` to depend on `tn-mcp-security`. Both of its dependencies are
now leaves that know nothing about a portal — counters, and limits — so the SDK-boundary
rule in `dependency-matrix.md` still holds, and the doc says which two edges are permitted
and why.

Proven end to end: `tests/conformance/tests/instrumentation.rs` serves a tool that returns
two megabytes on purpose and asserts a real MCP client receives the refusal. Unit tests can
show `within_budget` works; only that can show `dispatch` still calls it.

### Fixed — eight tools could not name the document they read

`ResultEnvelope` has carried a `source` since the first week, and every tool filled it in
— with a portal id. The URL is a builder step, `Provenance::from_url`, and builder steps
are optional. Measured on 2026-08-04, **eight of twenty-three tools** returned `source`
with no `url` at all: `get_dataset_metadata`, `get_resource_schema`, `list_themes`,
`list_organizations` and all three row-reading tools. A figure whose source cannot be named
cannot be checked, which is most of what provenance is for.

Underneath were **five** separate `fn envelope<T>` helpers, one per server module, each
re-deriving the same three lines; three remembered the URL and two did not. Nothing
compared them, because each crate's tests only ever looked at that crate.

`ResultEnvelope::for_portal(data, portal, url, at)` takes the URL as a positional argument,
so it cannot be left out — the same move as `rows::finish` taking the fetched URL rather
than reading it off the portal profile. All five helpers now call it, and
`discovery::action_url` gives the CKAN tools the endpoint they actually read.

`ResultEnvelope::for_server` is the named exception, used by `list_portals` alone: it
reports which portals answered, from measurements this process took, so there is no
upstream document to cite and inventing one would be worse than omitting it.

`tests/conformance/tests/provenance.rs` keeps the constructor being the door rather than a
suggestion: no module outside `tn-mcp-common` may build a `Provenance` or call
`ResultEnvelope::new`, the `for_server` exemption is pinned to one file, and the module
list is checked against the sanitisation ledger so the two suites cannot drift apart —
which is how the original defect survived in the first place.

### Fixed — 34 resources resolved their name column to Arabic instead of French

Found by the new property suite, on its first run. `columns.rs` documents that a Latin name
column is preferred when a resource carries several, and a unit test named
`a_latin_name_is_preferred_over_an_arabic_one_when_both_exist` appeared to prove it. It
proved it only for a column written in Arabic **script**, which the explicit-candidate list
catches. A Latin-transliterated `_ar` suffix went straight past into the prefix fallback,
which took whichever column CKAN happened to list first.

Measured across the 807 recorded schemas: **61 resources carry more than one column
matching the name prefix**, and on 38 of them the pair is exactly `nom_ar` / `nom_fr`. The
climate corpus lists `nom_ar` first, so 34 resolved to Arabic and 4 to French — the same
two columns, opposite answers, decided by upload order.

The prefix fallback now *chooses* among the matches with a total order: French-marked
suffix, then unmarked, then Arabic-marked, with the normalised spelling as a final
tiebreak so two names of the same language still resolve identically on every call. Only a
trailing token counts as a language marker, so `Nom de l'agent` is not read as Arabic for
ending in a `t` and the portal's `Nom de la nappa` typo is not read as Arabic for ending in
an `a`.

### Added — property tests over the column resolvers, across all four surveys

`columns.rs` decides which column is a name, a latitude, a year, a place. Its unit tests
checked one corpus — openculture's 87 resources — and checked specific answers. These check
invariants, exhaustively, over all **807** recorded resources from four portals:

- a resolver never names a column the resource does not have;
- fields whose answers would contradict each other never share a column, and the overlaps
  that *are* legitimate are enumerated rather than tolerated;
- resolution does not depend on the order the portal lists columns in;
- nothing panics, on any input, including bidi overrides, CP850 mojibake, combining
  accents, emoji and a 10,000-character column name — and the properties above still hold
  for those.

No `proptest`. The inputs that matter here are not generated strings but
`lmsHt lmbdhwr@ mn lqmH lSlb` and `Non_ de _ festivals`; the recorded corpus **is** the
input distribution, and the hostile cases are a written list that costs no dependency.

Two of the properties were wrong when first written, and saying so is the point. Forbidding
*all* overlap between fields would have meant refusing to admit that `Nom de la nappe` is
both the name of an aquifer and the key its rows are grouped by — seven resources where
the overlap is the true answer, now pinned. And the corpus-size check caught a bug in the
test file itself: the loader read only one of the two `fields` shapes the surveys use, so
360 of the 807 resources were silently absent from every property.

### Fixed — the accent fold could not fold an uppercase accent

Found while fixing the above. All three copies lowercased with `to_ascii_lowercase`, which
leaves `É` untouched, so `Évapotranspiration Horaire` — a real measurement at two stations
— could not be reached by typing `evapotranspiration`. The copies in `climate`, `culture`
and `agri` are now one function in `columns.rs` that lowercases *before* mapping accents.

### Fixed — the tool-count guard read only the README

Five other documents drifted in the same turn it was passing. The rule is now negative,
which is what makes it general: no listed document may state an `N tools` count that no
combination of servers actually serves. Two false positives from earlier drafts are fixed
and recorded — `3 tools` matching inside `13 tools`, and `one tools` matching inside
`twenty-one tools`. Tracked as #41.

### Changed

- `Field::Year` and `Field::Place` join the column resolver, with the spellings measured
  across 360 agridata resources. `Ressources` is deliberately **not** accepted as a place:
  it names a kind of water resource, and taking it would gain two tables while telling the
  caller a category column held the governorate.
- `culture::find` generalised to `find_in`, taking a map and a portal, so the geo
  implementation — DMS parsing, Tunisia bounds, haversine ordering, drift reporting — is
  shared rather than duplicated. `CulturalPlace`/`CulturalPlaces` are now `Place`/`Places`.
- The plaintext-transport caveat is keyed on the portal profile rather than hardcoded.
- `PdfText::char_count` removed: public API, called by nothing.
- `SECURITY-MODEL.md`'s threat list became a table naming, per threat, the code that
  implements the control **and what it does not cover**.

### Removed

- The six empty `tests/{contract,integration,load,security,smoke,unit}/` directories. They
  held only `.gitkeep`, and directories named after test categories imply coverage that
  does not exist.
- `PdfText::char_count` — public API, called by nothing.

### CI

- **A push to `main` is no longer cancelled by the next one.** `cancel-in-progress` applied
  to every trigger, so three commits landed with their CI killed mid-run — and a *cancelled*
  result reads as "not failed" at a glance while proving nothing. Now conditional on
  `pull_request`, where cancelling superseded runs is correct.
- **`portal-drift.yml`**, weekly. Runs `resource_map_live` against the 14 pinned resource
  ids and the four live suites, opening an issue on drift rather than failing required CI —
  three portals here are measurably flaky, and a suite that cries wolf gets ignored. It
  makes the `resource_id` stability question in `KNOWN-LIMITATIONS.md` something that is
  being measured rather than merely noted.

## v0.1.0 — 2026-08-03

_No tag and no release page exist for this version: it was prepared and never published (checked 2026-12-19)._

First release. Fifteen tools across six Tunisian government portals, from three server
programs, distributed as static binaries for five targets with SLSA provenance and a
CycloneDX SBOM.

### Fixed — a plain-HTTP download reported as if it were secure
- `read_tabular_resource` attached the `plaintext_transport` caveat based on the
  **portal's** scheme, not the host it actually downloaded from. The national catalog is
  HTTPS and harvests the sector portals, so reading a harvested file routinely fetched it
  from `http://www.openculture.gov.tn/…` and returned `"caveats": []`.
- Found by calling the live tool while writing the README's worked example. No test
  covered it, because no fixture had that shape — the situation only arises from real
  harvested metadata.
- `rows::finish` now takes the fetched URL as a **required** argument, so a path that
  moves bytes cannot omit the question by accident. Same-host caveats are deduplicated.
- Guarded twice, because one guard was not enough: a unit test through `finish` (verified
  by reverting the fix and watching it fail) and `transport_caveat_live`, which exercises
  the whole path against the live catalog and asserts its own premise so it cannot pass
  vacuously.

### Changed — documentation brought back in line with the tree
- **README rewritten for someone who has never used an MCP server**: what MCP is with a
  request-flow diagram, a question → tool table, which of the seven binaries to install,
  per-OS config paths and pasteable JSON, all fifteen tools with arguments and defaults,
  every environment variable, and a symptom → cause → fix table. The worked example is a
  **real session** run on 2026-08-03, pasted verbatim.
- **Tool counts are now guarded.** The README said "twelve tools" against fifteen and the
  examples said "seven" against nine — numbers a reader disproves with the first command
  they run. `the_readme_states_the_real_tool_counts` derives every count from the live
  tool routers.
- **The documented result envelope was wrong** and is corrected: `source: {portal, url,
  retrieved_at}` with RFC 3339, snake_case caveat tags, and the `warnings` array of
  sentences, which had been omitted entirely.
- **`GetData` is no longer described as unmapped.** Four derived documents still said the
  INS payload could not be read, while two shipped tools read it. The INS whole-cube
  hazard — an unrecognised dimension id drops the filter and returns 29 MB with
  `State="Success"` — is now recorded where it was not.
- **One `COMPATIBILITY.md`, not two.** The real policy moved to `01-program/`, where five
  structural documents already pointed; the ops path is a pointer.
- **The architecture documents are regenerated from the tree.** They described a
  repository named `tunisia-gov-data-mcp` with nine differently-named crates, three
  binaries that were never built, and four scripts that do not exist.
- **Every server spec now records what shipped, under what name** — including MCP-05's
  `findculturalinstitutions` → `find_cultural_sites` rename, which was recorded nowhere.
- `scripts/check-docs.sh` checks index → disk **and** disk → index. Six documents,
  including the 530-line engineering handbook, were unreachable from the index.

### Added — `find_cultural_sites` and `find_cultural_events`
- Two tools over the pinned culture resources: search by name or within a radius of a
  point, returning coordinates, venue and category where the portal records them. **1,210
  sites and 67 events**, verified live.
- Every row names the dataset it came from. These merge resources of different years and
  regions — a 2019 festival list and a 2024 one — and a row without its source cannot be
  checked or cited.
- A resource that vanishes or drifts is reported per resource, as a field *and* a caveat;
  the others still answer. Silently returning what works would show 190 archaeological
  sites with no hint that 929 monuments are missing from the same answer.
- Rows with no name, no coordinates, or coordinates outside Tunisia are dropped rather than
  returned with placeholders — an unnamed point at (0, 0) is in the Gulf of Guinea.

### Fixed — two bugs only a live end-to-end count could find
- **Degrees-minutes-seconds coordinates were being dropped.** The largest pinned resource
  stores all 929 of its coordinates as `36°55'3.90"N`; a decimal-only parser discarded every
  one, and the tool still returned a plausible-looking 281 results from the other resources.
  Now parsed, recovering 929 rows.
- **239 of 302 national museums had no name.** The French column is populated for 63 rows
  and the Arabic one for the rest, so a single name column lost four fifths of them. The map
  now declares an explicit `name_fallback`.
- The diagnostic that found these was itself wrong first: it counted rows with its own copy
  of the mapping logic, so it agreed with itself and reported nothing. It now goes through
  the real tool.

### Added — `tn-ckan-server` resource map
- `resources/openculture.toml` pins nine of the culture portal's eighty-seven queryable
  resources — the ones that answer "where is it and what is it called", 1,519 rows — with
  raw and normalised column names side by side, per `RESOURCE-MAP-WORKFLOW.md`.
- The file records the portal's spelling rather than a corrected one: `Non_ de _ festivals`,
  `musse_name_f`, `Categoris`, `Lattitude`. "Fixing" any of them would silently return
  nothing, so a test asserts each verbatim.
- **A vanished resource reports *missing*, never an empty list** — the failure the workflow
  doc singles out, because an empty list reads as "Tunisia has no classified monuments".
- **A renamed column reports what it probably became.** The resolver inspects the live
  schema on drift, so `Lattitude` being corrected upstream to `Latitude` is a one-line fix
  rather than an investigation.
- Live revalidation in `tests/resource_map_live.rs` (workflow step 7). Last run: 9 of 9
  intact, row counts unchanged. An unreachable portal is reported and skipped, not treated
  as drift — this portal 503s for minutes at a time and a check that cries wolf gets
  ignored.

### Added — `tn-ckan-server` column resolver
- `columns` maps the culture portal's real, unnormalised column names onto normalised
  fields. Grounded entirely in a live survey of **87 queryable resources**, recorded in
  `fixtures/ckan/openculture_datastore_schemas.json` and tested against all 87 rather than
  a hand-picked few.
- The survey is the finding: **87 resources, 87 different schemas.** Latitude is spelled
  `Latitude` (8), `Lattitude` (6), `lattitude` (5) and `Y` (2). Names include the portal's
  own typos — `Non` for `Nom`, `musse` for `musee`, `Categoris` for `Categorie` — irregular
  spacing, Arabic-only headers, and CP850 mojibake (`Biblioth\x8aques publiques`).
- **The trap it mostly exists for**: `Nombre_de_lecteurs`, `Nombre abonnés` and a dozen
  others begin with `Nom`, so a prefix match returns a numeric count as a name. Excluded
  explicitly, with a test over every measured header asserting no count ever resolves as a
  name.
- Also excluded: `gov_name_f`, which names the *region a row is about* rather than the
  thing the row is — resolving it would relabel 24 rows of counts as 24 named institutions.

### Fixed — the attribution invariant was not actually enforced
- **`get_ins_observations` shipped emitting values with no attribution.** `MCP-03` §3 makes
  it a hard rule and the commit that added the tool claimed to honour it; it did not. Now
  enforced in the type system: `AttributedSeries` has no constructor that skips
  attribution, so an unattributed value is not something a caller can forget to avoid — it
  is something they cannot express.
- **The test guarding it was also wrong.** It searched the serialised schema for the string
  "attribution" and passed even with the type swapped back to a bare `Series`: it was
  matching the word in a doc comment. Replaced with a structural check — no schema
  definition may carry a `value` property without a required `attribution` — and verified
  by reverting the type and watching it fail.

### Added — `tn-ins-mcp` observations
- **`GetData` is mapped**, and `get_ins_observations` returns actual figures. The schema
  came from the portal's own API page at `/en/Api`, which the 79-page user guide points
  to on page 79 — not from a thirteenth round of guessing. Twelve guessed schemas
  preceded it and none was closer than the first, because the portal answers `Success`
  with an identical 63-byte document for anything it does not understand: there was no
  gradient to climb.
- **An empty result is never ambiguous.** `GetData` returns the same document for a wrong
  period, a nonexistent element, a grouping node and a nonexistent cube. `GetDataBorders`
  is what separates them — `0..0` means the selection has no data at any period, a real
  range means the window was wrong. The tool calls it whenever the result is empty and
  reports which case it is, satisfying the spec requirement that the two be distinguishable.
- **Guard against a 29 MB response.** An unrecognised `<Dimension Id>` is not rejected by
  the portal; the constraint is silently dropped. One mistyped id on `C_NSO` returns
  251,141 observations and 29,314,628 bytes with `State="Success"`. Dimension ids are
  resolved from the cube rather than accepted as arguments, and validated before sending.
- Attribution is **not** in the observation response — probed for `SOURCES`,
  `METHODOLOGY`, `TIMESTAMP` and `COMMENT`, none present. The spec's invariant is met from
  the indicator element's metadata instead, which is known before any value is fetched.
- Fixtures recorded from the live portal, each with the request that produced it, so the
  parser is tested against what the portal sent rather than what someone believed it sends.
- **Declared coverage is now parsed and kept separate from actual coverage**, as the spec
  asks. All 78 cubes carry `<Period><StartYear>/<FinishYear>`, and the distinction is real:
  `C_NSO` declares 1970–2050 while the data behind one of its indicators runs 2000–2014. A
  window that cannot overlap the declaration is refused before a request is sent.
- **Opt-in disk cache** for the catalogue, `TN_INS_CACHE_DIR`. Opt-in because the cache
  takes a single-owner lock, so a default path would make a second copy of the server fail
  to start; when the lock is held the server degrades to memory rather than refusing to
  run. No refresh *tool*: that would hand a model an operational lever over a portal
  already taken down once by unthrottled requests.

### Added — release pipeline and distribution
- `release.yml`: multi-platform builds (Linux and macOS on x86_64 and aarch64, Windows on
  x86_64), CycloneDX SBOM, keyless SLSA provenance via the workflow's OIDC identity, and a
  published GitHub release. A `workflow_dispatch` path builds without publishing, so the
  workflow can be exercised before a tag makes it permanent.
- Linux targets are **musl, not glibc**. A static binary runs on whatever Linux the user
  has, whereas a glibc build made on the runner refuses to start on anything older than the
  runner — which defeats the point of shipping a binary. It is also what lets the container
  image be `FROM scratch`.
- `scripts/package-release.sh` — packaging as a script that can be run locally, because
  packaging that only ever executes inside a tagged release is packaging whose first
  execution is also its first test, on the artifact users download. Verified end to end
  locally: archive contents, checksum, and the container unpack step.
- `Dockerfile` for remote mode: `FROM scratch`, non-root, HTTP transport preset, consuming
  the already-attested binaries rather than rebuilding them. Building twice would let the
  image and the archive differ, with only one carrying provenance.
- `examples/` — working Claude Desktop and Cursor configuration, a hand-driven CLI recipe,
  and a prompt set for the flagship path. The CLI recipe was run against a real binary
  before being documented.
- `docs/04-ops-reference/COMPATIBILITY.md` — protocol version pinned at `2026-07-28`, and
  the tool surface treated as the public API: a rename or a newly required input is a major
  bump, because a model chooses a tool by name and fills arguments from a schema, and
  neither produces a compile error when it changes.

### Fixed
- **`LICENSE` contained a four-line pointer to Apache-2.0, not the licence.** Apache-2.0
  §4(a) requires shipping a copy of the licence with the work, and the release archives
  were about to distribute the stub. Replaced with the verbatim canonical text.
- **The README claimed no portal was wired up.** Three servers with twelve tools have been
  merged since that sentence was written, and the README ships inside every release
  archive.

### Added — `tn-tabular`
- XLSX, XLS, CSV and TSV ingestion — the crate that lifts catalog coverage from the 7.5%
  of resources CKAN's DataStore can answer to nearly all of them.
- **Decompression-bomb protection**: XLSX is a zip container, so the central directory is
  inspected *before* anything is expanded. A synthesised bomb is refused; a genuine
  ministry workbook is not.
- Format allowlist, input size caps, per-row/column/cell caps, and no formula or macro
  evaluation. Truncated results are flagged rather than passed off as complete.
- Heuristic header detection reporting `HeaderConfidence`, so the `taxis-collectifs`
  shape — a header row consumed upstream into a column name — is surfaced as low
  confidence instead of presented as tidy data.
- UTF-8 BOM stripping and a Windows-1252 fallback. Both are real: the agridata CSV fixture
  begins with a BOM, which a naive parser turns into a column named `\u{feff}Date`.
- Fixtures are genuine downloads — a real environment-ministry workbook and the head of a
  real agridata climate resource.

### Fixed
- **A failing doctest reached `main`.** The `tn-ckan-client` doc example still called
  `dcat_bulk_export()` after it was renamed to `dcat_page()`. The verification command used
  before that merge piped `cargo test` through `head -8`, which truncated the output above
  the failure — the check hid the very thing it existed to catch. Workspace verification now
  asserts on the exit code instead of reading truncated output.

### Added — `tn-ckan-client`
- CKAN Action API client spanning the four live portals, with **runtime capability
  detection** rather than version detection — two of the four omit `ckan_version` from
  `status_show` entirely, so there is no version to branch on.
- Models that deserialise across CKAN 2.5.3, 2.9.7 and 2.10.4, preserving unmodelled fields
  in an `extra` map. Includes the `spatial_*` and `temporal_*` scheming fields the original
  specs ignored, and the flat Arabic siblings (`title_ar`, `notes_ar`).
- Recorded fixtures from all four live portals under `fixtures/ckan/`, so version tolerance
  is tested without network.
- `datastore_search` gated on the detected capability. No `datastore_search_sql` — that
  endpoint returns HTTP 500 with an HTML body.

### Fixed — a wrong claim this project had been repeating
- **`/dcat.json` is paginated at 100 datasets per page, not a whole-catalog dump.** The
  reconnaissance notes, `ENDPOINT-REFERENCE.md`, the MCP-01 spec and this crate's own first
  draft all claimed it collapsed a catalog sync into one request. Measured while writing
  the live test: `?page=1` and `?page=2` each return 100 distinct datasets and `?page=30`
  returns an empty array, so 2,897 datasets still take ~29 requests. DCAT buys a
  standards-compliant representation, not fewer requests. Corrected everywhere, and
  `dcat_bulk_export()` is now `dcat_page(page)`.
- A live test asserted an unquoted nonsense string would match zero datasets. CKAN tokenises
  on hyphens, so `zzzzz-no-such-dataset-zzzzz` actually matches **1,449** datasets. The test
  now quotes an underscore-joined token.

### Notes
- Two live tests are `#[ignore]`d for the same reason as `tn-http`'s: reaching agridata and
  transport requires a trust decision, which any TLS-intercepting proxy answers about
  itself. Run with `--include-ignored` on an unintercepted network.

### Added — `tn-http`
- The pinned Sectigo intermediate that makes `catalog.data.gov.tn` reachable at all.
  Vendored with its provenance, expiry and reason recorded in the asset header, scoped to
  `*.data.gov.tn` via a `TlsProfile` enum so it is not trusted for unrelated hosts.
  **Proven by a live test**: the portal verifies with the pin and fails to verify without
  it, both against the real chain and with verification fully enabled.
- Typed `TlsProfile` covering the three measured realities — pinned, standard, and the two
  portals that serve no TLS at all. Plain HTTP is a distinct variant that must be chosen,
  never a fallback from a failed handshake.
- Exponential backoff with full jitter, `Retry-After` handling, and a per-portal rate
  limiter. Tuned to observed behaviour: registre needed ~10 attempts to recover.
- Host allowlist spanning the harvested family, since resource URLs come from portal
  metadata and legitimately point at sibling portals. `www.agridata.tn` is permanently
  denied — it answers every path with HTTP 200 and HTML, so it cannot be told apart from a
  working API by status code.
- Size-capped streaming reads, and an error taxonomy separating transport, upstream 5xx,
  upstream 4xx and policy failures with an `is_transient()` predicate.

### Fixed
- The approach recorded in issue #18 was stale. reqwest 0.13 deprecated
  `add_root_certificate`, and `tls_certs_merge` *errors* when the verifier cannot merge
  roots — which is the default for reqwest's `rustls` feature. The pinned profile therefore
  forces the plain rustls backend explicitly.

### Notes
- `agridata_needs_no_pin` is `#[ignore]`d by default. It failed with
  `InvalidCertificate(NameConstraintViolation)` behind a TLS-intercepting proxy and passed
  on the same machine with proxy variables unset: the assertion is about trust anchors, so
  any middlebox answers it about itself rather than the portal. Recorded in
  `docs/06-runbooks/troubleshooting.md` so the next person does not mistake it for a portal
  defect.

### Added — workspace foundation
- Real cargo workspace (resolver 3, edition 2024) replacing the empty
  `members = []` stub and the placeholder `Cargo.lock`. `cargo check --workspace` now
  succeeds where it previously failed with "the workspace has no members".
- Nine shared crates and the bundled `tn-opendata-mcp` server, scaffolded with their design
  constraints documented in module docs. The full dependency graph — `rmcp` 3.1,
  `reqwest` 0.13 on rustls, `calamine`, `scraper`, `quick-xml` — resolves and compiles.
- `rust-toolchain.toml` (1.94; workspace MSRV 1.88), `.gitignore`, `.editorconfig`,
  `CODE_OF_CONDUCT.md`, issue templates including one for portal drift, and a PR template.
- Expanded `README.md`, `CONTRIBUTING.md` and `SECURITY.md` to cover transports, trust
  assumptions, the plaintext-HTTP portals and the broken certificate chain.
- `docs/01-program/README.md`, which the indexes referenced but which did not exist.
- CI (`ci.yml`), security scanning with SBOM generation (`security-scan.yml`) and doc-tree
  validation (`docs-check.yml`), plus `deny.toml`.
- `scripts/check-docs.sh` — validates that indexes name only files that exist, that no
  committed doc is an empty stub, that internal links resolve, and that endpoints live
  probing refuted cannot silently reappear.

### Changed
- Workspace lints deny `unwrap`, `expect`, `panic` and `indexing_slicing`, and forbid
  `unsafe`. Portal responses are untrusted input, so panicking on malformed upstream data
  is a denial-of-service vector rather than a style question.
- `cargo-deny` bans `openssl`, `openssl-sys` and `native-tls`: the family's TLS decision is
  rustls plus a pinned intermediate, and a second backend would fragment it.
- CI enforces three invariants by grep — no TLS verification bypasses, no portal write
  operations, and no `datastore_search_sql`. Patterns match call sites rather than bare
  words so that documentation explaining *why* these are banned does not fail the build.
- `RUST-SHARED-CRATES.md` updated: `tn-file-ingest` became `tn-tabular` and was promoted to
  a core dependency; `tn-http` was added to own TLS, retry and rate limiting in one place.

### Added
- `docs/07-reference/RECON-2026-08.md` — measured ground truth for all portals, with
  reproducible evidence and a re-verification script. This is now the source of truth for
  endpoint facts.
- `docs/02-server-specs/MCP-10-openbaladiati-10.md` — documents a municipal portal that
  supplies ~204 resources to the national catalog but appeared nowhere in the docs.
- Content for the nine previously empty runbook and reference stub files.
- An evidence rule in `Claude.md`: an endpoint may be labelled "Confirmed" or "Verified"
  only if backed by a live probe recorded in the reconnaissance document.

### Fixed — spec claims corrected against live probing
- **MCP-01** — platform is CKAN **2.9.7**, not "CKAN v3"; canonical base is
  `/api/3/action/` (the `/en/` locale 404s). Removed `datastore_search_sql` and the
  `sqlguard` crate: the endpoint returns HTTP 500 with an HTML body. Documented the broken
  TLS chain and the pinned-intermediate workaround, and the `ckanext-scheming` fields the
  data model was ignoring.
- **MCP-02** — removed `www.agridata.tn`, which is a CMS returning HTTP 200 HTML for every
  path rather than an API. Canonical base is `catalog.agridata.tn`; CKAN 2.10.4.
- **MCP-04** — the documented base returned 404; the API is on
  `catalogue-data.transport.tn`.
- **MCP-05** — `/apiaction/` does not exist (a typo for `/api/3/action/`). CKAN **2.5.3**,
  and the portal serves **no HTTPS at all**.
- **MCP-06** — backend confirmed: a custom CakePHP application with no API. 210 datasets.
- **MCP-07** — the documented file path 403s and is unused; the real path is
  `/fileadmin/Contenu/inventaire_donnees/`, holding exactly 7 xlsx files.
- **MCP-08** — **parked.** Drupal 7 with a failed database, HTTP 500 on every path; it was
  never CKAN. Its 280 datasets are served through the national catalog.
- **MCP-09** — backend is Django, not a CKAN-mirrored register. It holds 6 entries, 3 of
  them test records, and `?status=open` returns zero.
- `ENDPOINT-REFERENCE.md`, `PORTAL-MATRIX.md`, `KNOWN-LIMITATIONS.md` and
  `DATA-MODEL-REFERENCE.md` rewritten against measurements.
- Corrected the engineering handbook's claim that the Rust SDK is beta — `rmcp` 3.0.0
  shipped 2026-07-28 and 3.1.0 on 2026-07-31; both are stable.

### Notes
- Measured coverage: only **7.5%** of national-catalog resources are DataStore-queryable
  (agridata: 62%). The catalog is dominated by XLSX/CSV files, so tabular file reading is
  promoted from a Tier-3 concern to a core shared crate.
- The national catalog **harvests** the sector portals, which is what makes the dead and
  API-less portals parkable without losing their content.

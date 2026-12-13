# Technical debt register: whole repository

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Assessment of 2026-12-11 at commit `ce34489`. Each item is scored for impact, risk and effort from 1 to 5; priority is (impact + risk) × (6 − effort), so high-impact, low-effort work comes first. Items were re-checked by a second, adversarial reviewer and refuted items are not listed. Index: [README](README.md).

## Summary

The register lists 123 technical-debt items after three duplicates were merged. They split into code (47), architecture (26), documentation (21), test (18), infrastructure (6) and dependency (5). 83 items are confirmed against the code and 40 are plausible, meaning the reasoning is sound but the verifier could not confirm every claim, for example because it depends on portal behaviour that could not be reached.

**Scoring.** Each item has an impact (1 to 5), a risk (1 to 5) and an effort (1 to 5, where 5 is the most work). Priority is (impact + risk) x (6 - effort), so a high-impact, high-risk, cheap item ranks first and a costly redesign ranks lower even when it matters. The scores are proposals for the Technical Lead to adjust.

**Headline items.**

- [TD-001](tech-debt-register.md#td-001) (priority 45): GitHub Actions starts no job because of an account billing block, so there has been no CI verdict since September. Without CI, failing scans cannot warn anyone.
- [TD-002](tech-debt-register.md#td-002) and [TD-003](tech-debt-register.md#td-003): no data-licence inventory or commercial-use position, and no privacy position. These need decisions from Legal Counsel and the Data Steward; the register records only that the documents are missing.
- [TD-004](tech-debt-register.md#td-004): no end-to-end test that cached answers carry their true age, which is why [CR-016](code-review.md#cr-016) went unnoticed.
- [TD-005](tech-debt-register.md#td-005): the first release has never been executed, so the publish and image jobs are untested.
- [TD-008](tech-debt-register.md#td-008): the parsed-file cache key has no portal, URL or format component.
- [TD-024](tech-debt-register.md#td-024): parser dependencies are on stale pre-1.0 lines, one in two major versions.
- [TD-022](tech-debt-register.md#td-022): server handler boilerplate is copied across four server families, so every protocol change must be made four times.

**Supply-chain fact.** `cargo deny check` fails at the audit commit on three yanked serde releases (`serde`, `serde_core`, `serde_derive` 1.0.229); bans, licences and sources pass ([CR-054](code-review.md#cr-054)).

Items kept: 123 (47 code, 26 architecture, 18 test, 5 dependency, 21 documentation, 6 infrastructure). Refuted on verification and dropped: 0. Merged as duplicates: 3.

## Prioritised list

| # | Item | Type | Impact | Risk | Effort | Priority | Issue |
|---|---|---|---:|---:|---:|---:|---|
| [TD-001](#td-001) | GitHub Actions starts no job: the project has no CI verdict since 5e9ca31 | infrastructure | 5 | 4 | 1 | 45 | (issue pending: GitHub Actions starts jobs again so every guard, scan and drift check yields a verdict) |
| [TD-002](#td-002) | No data licence inventory, terms-of-use or commercial-use position | documentation | 4 | 4 | 2 | 32 | (issue pending: A machine-readable reuse-conditions register covers every served source and allowlisted resource host) |
| [TD-003](#td-003) | No privacy or data-protection position | documentation | 3 | 4 | 2 | 28 | (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide) |
| [TD-004](#td-004) | No end-to-end test that cached answers carry their true age | test | 3 | 4 | 2 | 28 | (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time) |
| [TD-005](#td-005) | First release has never been executed: publish and image jobs untested, no tag, no GitHub Release | infrastructure | 5 | 4 | 3 | 27 | (issue pending: First release: the publish and image jobs have never executed (prerequisites: tag route, visibility for attestations, green CI and security scan)) |
| [TD-006](#td-006) | TabularTable::needs_caveat ignores dropped_columns and is documented as the one flag callers must check | code | 2 | 3 | 1 | 25 | (issue pending: TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader) |
| [TD-007](#td-007) | Release and tag documentation contradicts workflow behaviour and carries stale status text | documentation | 2 | 3 | 1 | 25 | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |
| [TD-008](#td-008) | Parsed-file cache key tabular-{resource_id} has no portal, URL or format component and the cache is shared across portals | code | 3 | 2 | 1 | 25 | (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version) |
| [TD-009](#td-009) | No success-path sanitisation backstop: only per-tool opt-in, although dispatch already sees every result | architecture | 4 | 4 | 3 | 24 | (issue pending: Every successful tool result passes through one dispatch-level sanitisation backstop, not per-tool opt-in) |
| [TD-010](#td-010) | Number and date parsing are re-implemented ad hoc in five crates with different semantics | code | 4 | 4 | 3 | 24 | (issue pending: Numbers and dates parse through one shared function across tabular, climate, INS and place code) |
| [TD-011](#td-011) | Hand-maintained statistics repeated in tool descriptions, instructions, profile and README | documentation | 3 | 3 | 2 | 24 | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |
| [TD-012](#td-012) | Failure paths of the deep search/fetch door and get_resource_schema are untested; source-text tests stand in for behaviour | test | 3 | 3 | 2 | 24 | (issue pending: Failure paths of the search and fetch door and schema tool are tested by behaviour, not by reading source text) |
| [TD-013](#td-013) | Format-to-tool routing duplicated in three places | code | 3 | 3 | 2 | 24 | (issue pending: Format-to-tool routing guidance comes from one place instead of three diverging copies) |
| [TD-014](#td-014) | Plaintext access to openculture.gov.tn and dataportal.ins.tn is the default | infrastructure | 3 | 3 | 2 | 24 | (issue pending: Decide whether plaintext access to the two HTTP-only portals stays the default or is refused unless opted in) |
| [TD-015](#td-015) | No end-to-end test with a real portal PDF or Arabic PDF in visual order; fixtures hold one XLSX, one CSV and one XLS | test | 3 | 3 | 2 | 24 | (issue pending: Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use) |
| [TD-016](#td-016) | Unit/scale semantics are unspecified: indicator UNIT strings carry scale words and a separate UNITS dimension exists | documentation | 3 | 3 | 2 | 24 | (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |
| [TD-017](#td-017) | Eight Dependabot PRs open since 2026-12-07 with no CI; one is harmful | dependency | 3 | 3 | 2 | 24 | (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin) |
| [TD-018](#td-018) | No enforced review or required checks: CODEOWNERS names a single owner and rulesets are unavailable | infrastructure | 3 | 3 | 2 | 24 | (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors) |
| [TD-019](#td-019) | No performance objectives or SLOs | documentation | 3 | 3 | 2 | 24 | (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows) |
| [TD-020](#td-020) | No benchmarks, load tests or latency budgets anywhere in the workspace | test | 3 | 3 | 2 | 24 | (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures) |
| [TD-021](#td-021) | tn-tabular has no fixtures for the layouts Tunisian workbooks actually use | test | 3 | 3 | 2 | 24 | (issue pending: Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use) |
| [TD-022](#td-022) | ServerHandler, dispatch, deep search/fetch args, to_failure, note_cleaning and envelope helpers are copied in all four server families (extends [TD-022](tech-debt-register.md#td-022)) | architecture | 3 | 3 | 2 | 24 | (issue pending: Server handler, dispatch, deep search and fetch arguments and error mapping are implemented once) |
| [TD-023](#td-023) | Frozen contract covers tool names and schemas for four servers only: single-portal binaries by name, no payload or caveat text, no envelope version | test | 3 | 3 | 2 | 24 | (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries) |
| [TD-024](#td-024) | Parser crates are on stale pre-1.0 lines, one parser appears in two majors, and security_floors.rs has no floor for any of them | dependency | 3 | 3 | 2 | 24 | (issue pending: Parser crates lopdf, quick-xml, scraper and weezl are current and covered by the advisory scan) |
| [TD-025](#td-025) | Climate date ranges cannot reach beyond the newest 2,000 rows | architecture | 4 | 3 | 3 | 21 | (issue pending: Climate date windows older than the latest 2,000 rows return rows or state the oldest date read) |
| [TD-026](#td-026) | No ADR set; decisions scattered in prose and changelog | documentation | 4 | 3 | 3 | 21 | (issue pending: Accepted decisions are recorded in one decision-record directory with status, date and owner) |
| [TD-027](#td-027) | Governorate matching exists in three non-agreeing implementations plus hardcoded lists | architecture | 3 | 4 | 3 | 21 | (issue pending: Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places) |
| [TD-028](#td-028) | server.rs mixes tool handlers, deep-search/fetch adapter, report types and 1,000 lines of tests in one 2,797-line file | code | 3 | 2 | 2 | 20 | (issue pending: CKAN server and CKAN client modules split along their concerns without behaviour change) |
| [TD-029](#td-029) | Survey numbers and dates are baked into per-call caveats and tool descriptions | code | 2 | 3 | 2 | 20 | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |
| [TD-030](#td-030) | SearchQuery strings (fq, q, sort, facet.field) are unvalidated; safety depends on every caller | code | 2 | 3 | 2 | 20 | (issue pending: DataStore sort and field arguments are checked against a grammar and known columns before reaching CKAN) |
| [TD-031](#td-031) | Column typing and header heuristics misread common French/Tunisian table shapes | code | 3 | 2 | 2 | 20 | (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats) |
| [TD-032](#td-032) | Provenance URL redaction is a caller convention, not enforced | code | 2 | 3 | 2 | 20 | (issue pending: Provenance and hit URLs and authentication modes are enforced by types, not caller convention) |
| [TD-033](#td-033) | Duplicated test harness helpers | code | 3 | 2 | 2 | 20 | (issue pending: Shared test helpers replace copies and oversized multi-purpose test files are split by property) |
| [TD-034](#td-034) | security_floors.rs duplicates cargo-audit/cargo-deny with hand-maintained version floors | dependency | 2 | 3 | 2 | 20 | (issue pending: Parser crates lopdf, quick-xml, scraper and weezl are current and covered by the advisory scan) |
| [TD-035](#td-035) | Duplicate, pointer-stub and overlapping reference documents | documentation | 3 | 2 | 2 | 20 | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |
| [TD-036](#td-036) | Client compatibility 'Tested' without recorded evidence | documentation | 2 | 3 | 2 | 20 | (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard) |
| [TD-037](#td-037) | Dead field, misnamed field and misplaced doc comment in the domain modules | code | 2 | 2 | 1 | 20 | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |
| [TD-038](#td-038) | Tunisia bounding box is loose and inconsistent with the live test | code | 2 | 2 | 1 | 20 | (issue pending: Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced) |
| [TD-039](#td-039) | Client does not clamp rows, start, limit or offset | code | 2 | 2 | 1 | 20 | (issue pending: Every free-text and list tool argument has an enforced size limit, and clients clamp page arguments) |
| [TD-040](#td-040) | Crate-level and error documentation still describe the crate as 'XLSX/XLS/CSV only, not PDF' | documentation | 2 | 2 | 1 | 20 | (issue pending: TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader) |
| [TD-041](#td-041) | Slug contract is enforced by callers, not by the client or the listing parser | code | 2 | 2 | 1 | 20 | (issue pending: Identifiers are validated inside each client, so malformed ids fail before any portal request) |
| [TD-042](#td-042) | Soft-404 fixture and live behaviour have drifted apart; the 302-to-home behaviour has no fixture | test | 2 | 2 | 1 | 20 | (issue pending: Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour) |
| [TD-043](#td-043) | Dead public API and duplicated guards | code | 2 | 2 | 1 | 20 | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |
| [TD-044](#td-044) | Measured constants are hard-coded and aging | documentation | 3 | 3 | 3 | 18 | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |
| [TD-045](#td-045) | Repeated sanitise-then-check, fold-contains and caveat-assembly patterns across four modules | code | 3 | 3 | 3 | 18 | (issue pending: Domain modules share one sanitise, fold-match and caveat-assembly path) |
| [TD-046](#td-046) | Concurrency is unbounded join_all with discarded errors in three tools | code | 3 | 3 | 3 | 18 | (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped) |
| [TD-047](#td-047) | tn-ckan-client has no HTTP-level test harness of its own | test | 3 | 3 | 3 | 18 | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |
| [TD-048](#td-048) | Live and rate-limit evidence is manual, with two committed runs from different networks | test | 3 | 3 | 3 | 18 | (issue pending: Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour) |
| [TD-049](#td-049) | Two parallel code paths for sheet reading (XLS dense via worksheet_range, XLSX sparse stream) with different cap semantics | code | 3 | 3 | 3 | 18 | (issue pending: XLS, XLSX and CSV readers apply the same column, row and text caps) |
| [TD-050](#td-050) | PDF path caches nothing and re-downloads and re-parses on every call, reading all pages for any window | architecture | 3 | 3 | 3 | 18 | (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window) |
| [TD-051](#td-051) | get_ins_observations is a 370-line function mixing validation, I/O, analysis and caveat assembly | architecture | 3 | 3 | 3 | 18 | (issue pending: INS observations handler separates validation, upstream calls, analysis and caveat assembly) |
| [TD-052](#td-052) | portable.rs rewrites JSON Schema by string keys tied to schemars output shape | code | 3 | 3 | 3 | 18 | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |
| [TD-053](#td-053) | Dispatch policy is inferred from schema shape and an rmcp message string | architecture | 3 | 3 | 3 | 18 | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |
| [TD-054](#td-054) | Test timing and platform sensitivity | test | 3 | 3 | 3 | 18 | (issue pending: Tests use a paused clock and no host-specific shims so results do not depend on timing or platform) |
| [TD-055](#td-055) | No data dictionary and no quota/billing/tenant documentation | documentation | 3 | 3 | 3 | 18 | (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |
| [TD-056](#td-056) | README is 1,344 lines and the 2,600-line Unreleased changelog is unreadable | documentation | 3 | 3 | 3 | 18 | (issue pending: README and the Unreleased changelog section are split into readable, release-labelled documents) |
| [TD-057](#td-057) | Hand-written counts and cache/rate numbers lack guards | test | 3 | 3 | 3 | 18 | (issue pending: Documentation guard tests derive counts from code, cover rate and cache figures, and expire revisit triggers) |
| [TD-058](#td-058) | Bearer tokens are shared and anonymous: no per-client identity, revocation or attribution anywhere on the edge | architecture | 3 | 3 | 3 | 18 | (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply) |
| [TD-059](#td-059) | No per-portal concurrency cap or queue-depth bound; one slow portal can occupy shared capacity | architecture | 3 | 3 | 3 | 18 | (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot) |
| [TD-060](#td-060) | Source-text ledgers (sanitisation, provenance, cache freshness) should be replaced by behavioural checks | test | 4 | 4 | 4 | 16 | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |
| [TD-061](#td-061) | PortalProfile keeps host, base_url and TLS profile as separate sources of truth | architecture | 2 | 2 | 2 | 16 | (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place) |
| [TD-062](#td-062) | Column resolver heuristics are tuned to four surveys | code | 2 | 2 | 2 | 16 | (issue pending: Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced) |
| [TD-063](#td-063) | Live suites that duplicate or belong to other units sit in this crate's tests/ | test | 2 | 2 | 2 | 16 | (issue pending: Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate) |
| [TD-064](#td-064) | POST requests are retried like idempotent GETs | code | 2 | 2 | 2 | 16 | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |
| [TD-065](#td-065) | Double decompression and several full copies per workbook | code | 2 | 2 | 2 | 16 | (issue pending: Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once) |
| [TD-066](#td-066) | Delegation names are split on ASCII hyphens and never cross-checked against the stated count at runtime | code | 2 | 2 | 2 | 16 | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |
| [TD-067](#td-067) | Counts and dates are hard-coded in tool descriptions, instructions and caveats | documentation | 2 | 2 | 2 | 16 | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |
| [TD-068](#td-068) | instrument.rs mixes five concerns in 1180 lines | code | 2 | 2 | 2 | 16 | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |
| [TD-069](#td-069) | No property-based tests for fold, next_offset, Window | test | 2 | 2 | 2 | 16 | (issue pending: Property tests cover fold, next_offset and the result window) |
| [TD-070](#td-070) | CATALOGUE_SPELLINGS is a dated snapshot with no refresh procedure | documentation | 2 | 2 | 2 | 16 | (issue pending: Catalogue spelling snapshot has a scripted, documented refresh procedure) |
| [TD-071](#td-071) | Latency histogram is non-cumulative with String keys that serialise out of numeric order | code | 2 | 2 | 2 | 16 | (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles) |
| [TD-072](#td-072) | Token handling limits: restart needed to rotate, length counted in bytes, token file has no comment support | code | 2 | 2 | 2 | 16 | (issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once) |
| [TD-073](#td-073) | Handbook has unresolved [cite:N] markers and is generic | documentation | 2 | 2 | 2 | 16 | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |
| [TD-074](#td-074) | Disk cache and token file are trusted without permission, ownership or size checks | infrastructure | 2 | 2 | 2 | 16 | (issue pending: Disk cache directory and token file are checked for ownership, permissions and size before use) |
| [TD-075](#td-075) | Cache disk persistence serialises on the async worker and sits on the refresh path | code | 2 | 2 | 2 | 16 | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |
| [TD-076](#td-076) | Portal-specific knowledge lives in the shared tn-http, tn-mcp-common and tn-ckan-client crates, including config for parked portals no code contacts | architecture | 2 | 2 | 2 | 16 | (issue pending: Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle) |
| [TD-077](#td-077) | Configuration is read ad hoc in seven files with no single registry; only INS has a disk cache setting | architecture | 2 | 2 | 2 | 16 | (issue pending: All TN_* settings are read through one validated configuration registry and an invalid log filter is reported) |
| [TD-078](#td-078) | Parked portals (industrie, registre, openbaladiati) persist as code, config, tests and docs without a lifecycle | architecture | 2 | 2 | 2 | 16 | (issue pending: Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle) |
| [TD-079](#td-079) | Fixtures are schema-only and recorded through an intercepting proxy | test | 3 | 2 | 3 | 15 | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |
| [TD-080](#td-080) | Per-host tables keyed by exact string with inconsistent normalisation | code | 3 | 2 | 3 | 15 | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |
| [TD-081](#td-081) | pdf_guard.rs is the workspace's largest file (2,866 lines) holding six separable concerns | code | 3 | 2 | 3 | 15 | (issue pending: The PDF guard is split into separately testable modules without changing its limits) |
| [TD-082](#td-082) | INS crate has no offline integration tests of its own; its tests/ directory is live-only and one recorder writes into the repo | test | 3 | 2 | 3 | 15 | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |
| [TD-083](#td-083) | No metrics export path for long-running remote mode beyond /readyz and a shutdown snapshot | architecture | 3 | 2 | 3 | 15 | (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles) |
| [TD-084](#td-084) | Oversized test files | architecture | 3 | 2 | 3 | 15 | (issue pending: Shared test helpers replace copies and oversized multi-purpose test files are split by property) |
| [TD-085](#td-085) | Documentation, CI and release policing is 7,900 of the 17,700 conformance-test lines, coupling cargo test to prose (quantifies [TD-085](tech-debt-register.md#td-085)) | test | 3 | 2 | 3 | 15 | (issue pending: Documentation, workflow and release policing is separated from the core conformance tests) |
| [TD-086](#td-086) | Misplaced rustdoc and four copies of 'can fall back' prose across binaries | documentation | 2 | 1 | 1 | 15 | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |
| [TD-087](#td-087) | Case-insensitive filesystems can collide cache keys that memory treats as distinct | code | 1 | 2 | 1 | 15 | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |
| [TD-088](#td-088) | Catalogue declared period silently becomes 0 when one bound is missing or unparsed | code | 1 | 2 | 1 | 15 | (issue pending: Catalogue declared period reports an unknown bound as absent, not as year 0) |
| [TD-089](#td-089) | Invalid RUST_LOG silently falls back to info | code | 2 | 1 | 1 | 15 | (issue pending: All TN_* settings are read through one validated configuration registry and an invalid log filter is reported) |
| [TD-090](#td-090) | Probe and error paths build work for unauthenticated callers | code | 1 | 2 | 1 | 15 | (issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer) |
| [TD-091](#td-091) | Policy for the Public enum variant and unused Budget::limit_rows is carried in comments, not types | documentation | 1 | 2 | 1 | 15 | (issue pending: Provenance and hit URLs and authentication modes are enforced by types, not caller convention) |
| [TD-092](#td-092) | Unused-dependency guard checks only [workspace.dependencies]; three per-crate dependencies are dead | dependency | 2 | 1 | 1 | 15 | (issue pending: Unused per-crate dependencies removed and file-parser crates compiled only into servers that read files) |
| [TD-093](#td-093) | No load, performance, concurrency or multi-tenant tests | test | 4 | 3 | 4 | 14 | (issue pending: Offline concurrency, soak and multi-token tests exercise the servers under parallel callers) |
| [TD-094](#td-094) | Hostile third-party bytes are parsed in the same process that serves every remote caller; an allocation failure or long parse takes all sessions down | architecture | 4 | 3 | 4 | 14 | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process) |
| [TD-095](#td-095) | No source-adapter trait or source registry: each family is wired by hand and a new portal touches 15+ places | architecture | 4 | 3 | 4 | 14 | (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place) |
| [TD-096](#td-096) | Governorates have no stable code; names are joined by an ad-hoc key and published as free text | architecture | 3 | 3 | 4 | 12 | (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results) |
| [TD-097](#td-097) | Observations are never cached, so every page and every empty-result diagnosis re-fetches from a slow, fragile portal | architecture | 3 | 3 | 4 | 12 | (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window) |
| [TD-098](#td-098) | catalog.rs and rows.rs are oversized multi-purpose modules | code | 2 | 2 | 3 | 12 | (issue pending: CKAN server and CKAN client modules split along their concerns without behaviour change) |
| [TD-099](#td-099) | Cache refresh continues after the request is cancelled | architecture | 2 | 2 | 3 | 12 | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |
| [TD-100](#td-100) | Search recall for Arabic spelling variants is not extended | code | 2 | 2 | 3 | 12 | (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms) |
| [TD-101](#td-101) | Capabilities are detected once at connect and never refreshed on a live client | architecture | 2 | 2 | 3 | 12 | (issue pending: Long-running CKAN clients refresh detected portal capabilities instead of keeping the connect-time list) |
| [TD-102](#td-102) | Disk entries have no schema version, integrity check or size limit | code | 2 | 2 | 3 | 12 | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |
| [TD-103](#td-103) | client.rs and tls.rs oversized with duplicated sanitisation/limiter logic | code | 2 | 2 | 3 | 12 | (issue pending: HTTP client and TLS modules are split by concern with one shared sanitisation and limiter path) |
| [TD-104](#td-104) | get_interior_dataset has no row window and the 1 MiB refusal tells callers to use a `limit` it does not have | code | 2 | 2 | 3 | 12 | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |
| [TD-105](#td-105) | Division tool degrades on fetch failure but fails entirely on a shape change in one source | code | 2 | 2 | 3 | 12 | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |
| [TD-106](#td-106) | Evidence documents too long to reconcile (AUDIT 424 KB, RECON, REVERIFY) | documentation | 2 | 2 | 3 | 12 | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |
| [TD-107](#td-107) | File-parser crates (calamine, zip, pdf-extract, lopdf) still compile into servers that never parse a PDF or workbook | dependency | 2 | 2 | 3 | 12 | (issue pending: Unused per-crate dependencies removed and file-parser crates compiled only into servers that read files) |
| [TD-108](#td-108) | Synchronous file I/O and a blocking std Mutex inside the async portal check callback | code | 1 | 2 | 2 | 12 | (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed) |
| [TD-109](#td-109) | Selectors are compiled inside per-row loops and detail pages are re-parsed on every call | code | 2 | 1 | 2 | 12 | (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page) |
| [TD-110](#td-110) | Sanitiser truncation can split a grapheme and does not mark the cut | code | 1 | 2 | 2 | 12 | (issue pending: Sanitiser truncation respects grapheme boundaries, marks the cut and removes line and paragraph separators) |
| [TD-111](#td-111) | Toolchain installs are redundant and uncached across workflows | infrastructure | 2 | 1 | 2 | 12 | (issue pending: CI installs the Rust toolchain and fuzz tooling once per run, with caches) |
| [TD-112](#td-112) | CI tooling is thousands of lines of bash/awk that parse YAML and Markdown | code | 3 | 2 | 4 | 10 | (issue pending: Evaluate replacing the awk and bash CI parsers of YAML and Markdown with typed tooling) |
| [TD-113](#td-113) | Pinned maps are re-parsed on every call and described by stale strings | code | 1 | 1 | 1 | 10 | (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page) |
| [TD-114](#td-114) | Duplicated and misplaced doc comments and a dead-by-measurement NOT_FOUND branch with a very long comment | documentation | 1 | 1 | 1 | 10 | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |
| [TD-115](#td-115) | Retry jitter seeded from wall-clock nanoseconds | code | 1 | 1 | 1 | 10 | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |
| [TD-116](#td-116) | Misplaced and stale doc comments in the XML helper and server module | documentation | 1 | 1 | 1 | 10 | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |
| [TD-117](#td-117) | Small dead and misplaced items | code | 1 | 1 | 1 | 10 | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |
| [TD-118](#td-118) | Insert/evict ordering between disk and memory can leave disk disagreeing with memory | code | 1 | 2 | 3 | 9 | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |
| [TD-119](#td-119) | pdf_guard is a hand-maintained model of two third-party libraries' memory behaviour | architecture | 4 | 4 | 5 | 8 | (issue pending: Version-pin test ties the PDF guard's memory model to the lopdf and pdf-extract versions it was measured on) |
| [TD-120](#td-120) | Crate names and layering do not match responsibilities: protocol adapters inside 'client' and 'crawl' crates, MCP error mapping in low layers | architecture | 2 | 2 | 4 | 8 | (issue pending: Server handler, dispatch, deep search and fetch arguments and error mapping are implemented once) |
| [TD-121](#td-121) | Abandoned parses hold parse slots forever; two hostile files starve all parsing | architecture | 3 | 4 | 5 | 7 | (issue pending: A parse that outlives its caller no longer silently holds a parse slot) |
| [TD-122](#td-122) | Design-level observation (confirmed absent): no query engine, no cross-source join, no tenancy/identity/entitlement/metering | architecture | 2 | 3 | 5 | 5 | (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine) |
| [TD-123](#td-123) | Design-level observation (confirmed absent): no canonical cross-source data model and no entity resolution | architecture | 2 | 2 | 5 | 4 | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first) |

## Phased remediation plan

This is a proposed plan for the Technical Lead to approve or change. It is ordered by dependency and payoff, uses effort scores (1 low, 5 high), and gives no dates. Placement of an item in a phase is a judgement; an item can move if an owner decides otherwise.

## Phase 1: quick wins that fit alongside feature work

Items scored effort 1 or 2 whose payoff is immediate.

- [TD-001](tech-debt-register.md#td-001) (effort 1): restore a CI verdict. The owner must resolve the billing block, or the Commercial Owner decides how to fund runners, then dispatch the CI and security-scan workflows. This is the precondition for trusting everything else in this plan.
- [TD-017](tech-debt-register.md#td-017) (effort 2): triage the eight open dependency update pull requests once CI runs; one proposes a harmful toolchain bump ([CR-064](code-review.md#cr-064)).
- [TD-007](tech-debt-register.md#td-007) (effort 1): correct the release and tag documentation to match the workflows, and settle the tag-trigger path ([CR-003](code-review.md#cr-003)). Justification: the first release should follow a document that is true.
- [TD-008](tech-debt-register.md#td-008) (effort 1): add portal, URL and format to the parsed-file cache key. Justification: prevents one portal's file being served as another's.
- [TD-006](tech-debt-register.md#td-006) (effort 1): make the caveat flag account for dropped columns. Justification: a documented safety flag currently under-reports loss.
- [TD-016](tech-debt-register.md#td-016) and [TD-004](tech-debt-register.md#td-004) (effort 2): specify unit and scale semantics for INS indicators, and add an end-to-end test that cached answers carry their true age. Justification: figures a model quotes must have a stated unit and age.
- [TD-002](tech-debt-register.md#td-002), [TD-003](tech-debt-register.md#td-003) and [TD-019](tech-debt-register.md#td-019) (effort 2): the documents themselves (data-licence inventory, privacy position, performance objectives) are written by the named owners, with Legal Counsel review for the first two. Engineering can supply the factual inventory of what is collected and which sources are used.
- Small, cheap items such as [TD-113](tech-debt-register.md#td-113), [TD-037](tech-debt-register.md#td-037), [TD-038](tech-debt-register.md#td-038), [TD-041](tech-debt-register.md#td-041), [TD-043](tech-debt-register.md#td-043) and [TD-039](tech-debt-register.md#td-039) (all effort 1) can be taken as opportunistic clean-ups.

Phase 1 unblocks: a trustworthy CI signal, a first release that can actually be tagged, and honest cache and unit reporting.

## Phase 2: structural work

Items of effort 2 to 3 that change structure and need design agreement.

- [TD-005](tech-debt-register.md#td-005) (effort 3): execute the first release as a rehearsal, fixing the publish and image jobs. Depends on Phase 1 CI.
- [TD-022](tech-debt-register.md#td-022) (effort 2, but touches four crates): move the shared handler, dispatch and failure-mapping code into `tn-mcp-common`. Justification: removes the four-way copy that already produced one divergence.
- [TD-107](tech-debt-register.md#td-107) and [TD-024](tech-debt-register.md#td-024) (efforts 3 and 2): feature-gate the file parsers so servers that never parse a workbook or PDF do not link them, and move the stale parser dependencies forward. Justification: smaller advisory surface and fewer false alarms.
- [TD-010](tech-debt-register.md#td-010) and [TD-027](tech-debt-register.md#td-027) (effort 3): consolidate number and date parsing and governorate matching, each currently implemented several times with different rules. Justification: the same figure should parse the same way in every server.
- [TD-013](tech-debt-register.md#td-013) (effort 2) and [TD-012](tech-debt-register.md#td-012) (effort 2): single routing from file format to tool, and tests for the failure paths of deep search and fetch.
- [TD-021](tech-debt-register.md#td-021) and [TD-015](tech-debt-register.md#td-015) (effort 2): fixtures for the workbook and PDF layouts Tunisian portals actually publish.
- [TD-020](tech-debt-register.md#td-020) (effort 2) and [TD-023](tech-debt-register.md#td-023) (effort 2): benchmarks and latency budgets, and frozen contracts for the single-portal binaries.
- [TD-018](tech-debt-register.md#td-018) (effort 2): enforced review and required checks, subject to what the hosting plan allows.
- [TD-026](tech-debt-register.md#td-026) (effort 3): start an architecture decision record set so decisions stop living in changelog prose.
- [TD-085](tech-debt-register.md#td-085) (effort 3) and [TD-084](tech-debt-register.md#td-084) (effort 3): reduce the share of the conformance suite that polices prose, and split oversized test files.

Phase 2 unblocks: safe feature work on new sources, parser upgrades, and a measurable performance claim.

## Phase 3: longer investments

Effort 4 or 5 items, or items that need an owner decision first.

- [TD-119](tech-debt-register.md#td-119) (effort 5) and [TD-121](tech-debt-register.md#td-121) (effort 5): the hand-maintained PDF memory model, and parse slots held by abandoned parses. [TD-094](tech-debt-register.md#td-094) (effort 4) asks whether hostile bytes should be parsed in the same process that serves remote callers. These are the debt behind [CR-010](code-review.md#cr-010), [CR-007](code-review.md#cr-007) and [CR-006](code-review.md#cr-006); the findings themselves belong in Phase 1 work as targeted fixes. Whether to isolate parsing is a decision for the Technical Lead and Security Owner.
- [TD-095](tech-debt-register.md#td-095) (effort 4): a source-adapter trait and registry so a new portal does not touch about fifteen places.
- [TD-009](tech-debt-register.md#td-009) (effort 3, placed here because it depends on the untrusted-content decision) and [TD-060](tech-debt-register.md#td-060) (effort 4): a central sanitisation backstop at dispatch, replacing source-text ledgers with behavioural checks.
- [TD-058](tech-debt-register.md#td-058) (effort 3) and [TD-093](tech-debt-register.md#td-093) (effort 4): per-client identity and revocation for tokens, and load and multi-tenant tests. Only relevant if remote mode is to be shared; the Product Owner decides that.
- [TD-123](tech-debt-register.md#td-123) and [TD-122](tech-debt-register.md#td-122) (effort 5): a canonical cross-source data model and a query layer. These are product-scope questions, not defects.

Phase 3 unblocks: running many untrusted callers on one process, adding sources cheaply, and cross-source answers.

## Items in detail

<a id="td-001"></a>

### TD-001 — GitHub Actions starts no job: the project has no CI verdict since 5e9ca31

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 5, 4, 1 |
| Priority score | 45 |
| Locations | `.github/workflows/ci.yml:3-11`, `.github/workflows/security-scan.yml:3-10` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #93, #68 item 2, CI-17 |
| GitHub issue | (issue pending: GitHub Actions starts jobs again so every guard, scan and drift check yields a verdict) |

**What it is.** Every run is refused with a payments/spending-limit annotation (issue #93). Every guard, the scheduled security scan, drift checks and Dependabot validation depend on runners, so only ci-local.sh gives a verdict and macOS/Windows legs are unverified.

**Why it matters.** Without CI every change since September is unverified on two of three OSes and failing scans cannot notify anyone.

**Remediation.** Owner: fix billing or spending limit, or make the repository public; then dispatch ci.yml and security-scan.yml and record the run ids.

---

<a id="td-002"></a>

### TD-002 — No data licence inventory, terms-of-use or commercial-use position

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 4, 4, 2 |
| Priority score | 32 |
| Locations | `README.md:1341`, `docs/04-ops-reference/PORTAL-MATRIX.md` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: A machine-readable reuse-conditions register covers every served source and allowlisted resource host) |

**What it is.** Docs give the code licence (Apache-2.0) but only a vague data statement; no per-portal licence, attribution duty, or commercial reuse position. Grep for licence, commercial, terms found nothing else.

**Why it matters.** A service built on this data needs to know redistribution and commercial terms before launch.

**Remediation.** Add a per-portal licence table (observed licence strings, terms URL, attribution wording, reuse position, date checked).

---

<a id="td-003"></a>

### TD-003 — No privacy or data-protection position

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 4, 2 |
| Priority score | 28 |
| Locations | `README.md:1185` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide) |

**What it is.** Only 'no telemetry' is stated. No statement on what query text is sent to portals, log retention, or remote-mode access logs and tokens.

**Why it matters.** Remote deployments handle user queries; operators need a stated position.

**Remediation.** Write a short privacy statement covering outbound query disclosure, logs, metrics, caches.

---

<a id="td-004"></a>

### TD-004 — No end-to-end test that cached answers carry their true age

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 4, 2 |
| Priority score | 28 |
| Locations | `crates/tn-cache/src/entry.rs:120`, `crates/tn-mcp-common/src/envelope.rs:395`, `tests/conformance/tests` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | [CR-016](code-review.md#cr-016) |
| GitHub issue | (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time) |

**What it is.** Provenance tests cover Stale caveats but not a Fresh hit older than a few seconds, so the retrieved_at fabrication in [CR-016](code-review.md#cr-016) passes every test. No conformance test seeds a cache entry with an old cached_at and checks the envelope.

**Why it matters.** Provenance is a product promise (attribution, retrieval time) made in the README and tool descriptions.

**Remediation.** Add a conformance test with MockClock: insert entry, advance 20 h, call each cached tool, assert retrieved_at is 20 h old.

---

<a id="td-005"></a>

### TD-005 — First release has never been executed: publish and image jobs untested, no tag, no GitHub Release

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 5, 4, 3 |
| Priority score | 27 |
| Locations | `.github/workflows/release.yml:249-455`, `.github/workflows/tag.yml:81` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #55, #77, DOC-07 |
| GitHub issue | (issue pending: First release: the publish and image jobs have never executed (prerequisites: tag route, visibility for attestations, green CI and security scan)) |

**What it is.** gh api shows 0 releases and 0 tags. The publish, attest and image paths, the Windows msvc leg and the tag route have never run with the current dependency set. v0.6.0's CHANGELOG notes are 121,383 bytes, near GitHub's release-body limit.

**Why it matters.** The product is distributed as signed binaries and an image; the first real attempt would be permanent.

**Remediation.** Rehearse v0.7.0-rc.1 through tag -> dispatch -> verify -> build -> sbom -> publish -> image; shorten release notes; close #55.

---

<a id="td-006"></a>

### TD-006 — TabularTable::needs_caveat ignores dropped_columns and is documented as the one flag callers must check

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 3, 1 |
| Priority score | 25 |
| Locations | `crates/tn-tabular/src/table.rs:206-213`, `crates/tn-tabular/src/lib.rs:31-32`, `crates/tn-tabular/src/mcp.rs:124-132` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader) |

**What it is.** needs_caveat returns truncated || header != High; a table that lost columns reports false. The production callers use mcp::caveats (which handles dropped_columns), and no caller outside tests uses needs_caveat, but the crate-level documentation and example (lib.rs:31-32, 47-49) present it as the check.

**Why it matters.** A future caller following the documented example would drop the column-loss warning that this crate added specifically because it vanished once before.

**Remediation.** Include dropped_columns in needs_caveat, and add a test next to a_truncated_or_uncertain_table_demands_a_caveat.

---

<a id="td-007"></a>

### TD-007 — Release and tag documentation contradicts workflow behaviour and carries stale status text

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 3, 1 |
| Priority score | 25 |
| Locations | `docs/04-ops-reference/RELEASE.md:113`, `examples/README.md:13-16`, `examples/hosted/README.md:25` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-06, DOC-29 |
| GitHub issue | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |

**What it is.** RELEASE.md says release.yml takes over from tag.yml's push; examples say no release exists and tell the reader to run with '.env loaded', which no code reads. Several documents record workflow history in prose rather than state.

**Why it matters.** First-time release operators follow these documents under pressure.

**Remediation.** Correct after CI-06 is resolved; generate status sentences from the repository or remove them.

---

<a id="td-008"></a>

### TD-008 — Parsed-file cache key tabular-{resource_id} has no portal, URL or format component and the cache is shared across portals

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 1 |
| Priority score | 25 |
| Locations | `crates/tn-ckan-server/src/rows.rs:425-431`, `crates/tn-ckan-server/src/server.rs:208`, `crates/tn-ckan-server/src/rows.rs:1101-1107` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | Related: [CR-016](code-review.md#cr-016) (stale parse reported as fresh) |
| GitHub issue | (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version) |

**What it is.** One Cache<TabularTable> per server holds entries for every portal, keyed only by resource id (and a sheet hash). A second portal exposing the same id within the 24 h freshness window is answered with the first portal's parsed rows beneath the second portal's provenance; an edited resource URL or format is likewise not reflected. No cross-caller leak of private data is possible (all content is public and the cache is not per-caller), but the data can be wrong and mislabelled.

**Why it matters.** Wrong rows presented with another source's citation are the failure this server's provenance model exists to prevent.

**Remediation.** Prefix the key with profile.id and a short hash of the download URL and declared format; same for the pdf and ministry keys; add a test that two portals with one id do not share an entry.

---

<a id="td-009"></a>

### TD-009 — No success-path sanitisation backstop: only per-tool opt-in, although dispatch already sees every result

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 4, 4, 3 |
| Priority score | 24 |
| Locations | `crates/tn-mcp-common/src/instrument.rs:281`, `crates/tn-mcp-common/src/instrument.rs:692-740`, `crates/tn-mcp-security/src/sanitise.rs:56-110`, `tests/conformance/tests/sanitisation_behaviour.rs` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | SEC-10 / CODE-25 (errors and URLs done; success path still per-tool; behavioural test covers hidden characters only per [CR-062](code-review.md#cr-062)) |
| GitHub issue | (issue pending: Every successful tool result passes through one dispatch-level sanitisation backstop, not per-tool opt-in) |

**What it is.** Errors are scrubbed once in ToolFailure::into_tool_response, but successful results rely on every tool assembling its output through a Sanitiser. dispatch_paced runs within_budget on every completed CallToolResponse, so a final walk over the serialised content for hidden-format and control characters is feasible there and would cover a twenty-fourth tool and the known leaks ([CR-105](code-review.md#cr-105), [CR-129](code-review.md#cr-129), and link() returning the whole parsed URL). The sanitiser also removes only invisible characters and caps length; visible instruction text in titles, descriptions and cells passes through, mitigated only by the portal_sourced_text caveat.

**Why it matters.** Prompt injection through portal text is the primary threat to a model-facing government data server, and today its control is a convention that each of 29 tools must honour; two leaks have already slipped through review.

**Remediation.** Add a defence-in-depth pass in within_budget that strips is_hidden_format and control characters from every string (keys included) in structured and text content, logging a counter when it changes anything; extend the behavioural suite ([CR-062](code-review.md#cr-062)) to all string fields; consider delimiting portal text structurally.

---

<a id="td-010"></a>

### TD-010 — Number and date parsing are re-implemented ad hoc in five crates with different semantics

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 4, 4, 3 |
| Priority score | 24 |
| Locations | `crates/tn-tabular/src/table.rs:47`, `crates/tn-ckan-server/src/climate.rs:351`, `crates/tn-ckan-server/src/places.rs:257`, `crates/tn-html-crawl/src/divisions.rs:702`, `crates/tn-ins-client/src/observations.rs:316` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Numbers and dates parse through one shared function across tabular, climate, INS and place code) |

**What it is.** Each site does its own replace(',', '.') then parse::<f64>. climate and INS filter non-finite values; tabular and divisions.rs:702 (capital latitude/longitude) do not, so 'NaN'/'inf' becomes a non-finite float that serde writes as null. None handles NBSP/narrow NBSP/space grouping, Arabic-Indic digits (fold() maps them, the parsers do not), '%' or thousands separators. Dates are compared as text in climate.rs:371-389 on the assumption that the portal 'Date' column is 'YYYY-MM-DD HH:MM:SS' in an unstated time zone; no fixture of a real Date value exists in the repository, and a 'T' separator would exclude the whole last day of an inclusive 'to' bound ('T' sorts after ' ').

**Why it matters.** Confidently wrong numbers and silently dropped rows are the project's worst failure mode and the logic is untested across formats.

**Remediation.** Add one tn-mcp-common numeric/date module (grammar above, finite-only, Arabic-Indic digits, grouping, explicit reject reasons) and one corpus test of real fixture strings; validate the climate Date shape on ingest and count rows that do not match.

---

<a id="td-011"></a>

### TD-011 — Hand-maintained statistics repeated in tool descriptions, instructions, profile and README

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-ckan-server/src/server.rs:29-34`, `crates/tn-ckan-server/src/server.rs:416-418`, `crates/tn-ckan-server/src/server.rs:808-809`, `crates/tn-ckan-server/src/profile.rs:222-226` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | issue #62 (stale coverage figure); pattern still present |
| GitHub issue | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |

**What it is.** '3.7%', '62%', '1,452 rows', '10,902 stops', '23 of 35 PDFs', '220/55 organisations' are typed into strings that a model reads as facts, beside a PortalProfile that holds the dated measurement. The profile comment records that a stale figure was repeated across fourteen documents (issue #62).

**Why it matters.** A stale number in a tool description reaches every client on every list call and reads as current.

**Remediation.** Format description strings from PortalProfile constants at build time or keep numbers only in list_portals; add a test that every number in descriptions is derived from a profile constant.

---

<a id="td-012"></a>

### TD-012 — Failure paths of the deep search/fetch door and get_resource_schema are untested; source-text tests stand in for behaviour

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-ckan-server/src/server.rs:2113-2138`, `crates/tn-ckan-server/src/server.rs:1356-1411` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Failure paths of the search and fetch door and schema tool are tested by behaviour, not by reading source text) |

**What it is.** See [CR-029](code-review.md#cr-029). Additionally, `every_fixed_portal_is_asked_for_through_pinned` greps the file's own source with include_str! and a hard-coded count of nine, which breaks on any rename and passes on any behaviour change that keeps the strings.

**Why it matters.** The defects found in this unit (empty-success search, mislabelled schema failure) pass the 1,289 tests.

**Remediation.** Add table tests with a scripted registry for all-down, one-down, rate-limited and DataStore-500 cases; replace the string-counting test with a check of router_for output per portal.

---

<a id="td-013"></a>

### TD-013 — Format-to-tool routing duplicated in three places

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-ckan-server/src/catalog.rs:862`, `crates/tn-ckan-server/src/rows.rs:336`, `crates/tn-tabular/src/mcp.rs:63` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-03 |
| GitHub issue | (issue pending: Format-to-tool routing guidance comes from one place instead of three diverging copies) |

**What it is.** Each place decides what to tell the model about CSV/XLSX/PDF/other and they have already diverged ([CR-022](code-review.md#cr-022), [CR-091](code-review.md#cr-091)).

**Why it matters.** These sentences steer the model's next call; divergence returns wrong or dead-end advice.

**Remediation.** One shared function returning the next-step sentence from (resource, format, host).

---

<a id="td-014"></a>

### TD-014 — Plaintext access to openculture.gov.tn and dataportal.ins.tn is the default

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-http/src/tls.rs:183`, `crates/tn-http/src/client.rs:68` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | docs/07-reference/AUDIT-2026-11-27.md:164 (plaintext refusal switch, DOC-21); still present as an opt-in |
| GitHub issue | (issue pending: Decide whether plaintext access to the two HTTP-only portals stays the default or is refused unless opted in) |

**What it is.** Two portals serve no HTTPS; the client reaches them in clear text unless TN_REFUSE_PLAINTEXT=1. Data integrity depends on the network path. Documented in SECURITY-MODEL and the audit.

**Why it matters.** Tampered statistics would be indistinguishable from real ones.

**Remediation.** Keep the opt-out visible in every result caveat; consider default-refuse for remote mode.

---

<a id="td-015"></a>

### TD-015 — No end-to-end test with a real portal PDF or Arabic PDF in visual order; fixtures hold one XLSX, one CSV and one XLS

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `fixtures/xlsx/inventaire_ANGED.xlsx`, `fixtures/csv/agridata_sample.csv`, `crates/tn-tabular/tests/pdf.rs:20-44`, `crates/tn-tabular/tests/common/mod.rs:1-12` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use) |

**What it is.** All PDFs are synthesised with lopdf (tests/common/mod.rs:1-6 says so on purpose), so the Arabic assertion at pdf.rs:36-43 compares letters with whitespace stripped against a ToUnicode map the test itself wrote. Real Arabic PDFs frequently store text in visual order and the pdf-extract output order is untested. There is no Windows-1256, semicolon-delimited, TSV or multi-sheet portal fixture, and the one CSV fixture holds no Arabic (its nom_ar column is English).

**Why it matters.** Tunisian data is half Arabic; the failures in [CR-009](code-review.md#cr-009)/F05 would have been caught by two small recorded fixtures.

**Remediation.** Record one real Arabic text PDF, one CP1256 CSV, one semicolon CSV and one multi-sheet XLSX (with redistribution rights checked) and assert on their content; fuzz-seed them.

---

<a id="td-016"></a>

### TD-016 — Unit/scale semantics are unspecified: indicator UNIT strings carry scale words and a separate UNITS dimension exists

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-ins-client/src/server.rs:930` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |

**What it is.** Indicator units include 'Millions de dinars' (190 elements) and 'Millier'/'Mille' while the cube also has an UNITS dimension (Unité, Milliers, Millions, Milliards, fixtures/ins/dimension_units.xml) returned as an unexplained coordinate (UNITS="1"). Nothing says whether the value is already scaled, nor combines the two into one stated unit. Not shown to be wrong, but not shown right.

**Why it matters.** Statistics reported with the wrong magnitude (millions vs units) is the failure this project cares about most.

**Remediation.** Probe the portal for UNITS behaviour (live, once), record fixtures, then state the combined unit in the series or refuse unconstrained UNITS; document it in MCP-03.

---

<a id="td-017"></a>

### TD-017 — Eight Dependabot PRs open since 2026-12-07 with no CI; one is harmful

| Field | Value |
|---|---|
| Type | dependency |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `.github/dependabot.yml:20-37` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #84-#91, SEC-14/CI-20 |
| GitHub issue | (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin) |

**What it is.** PRs #84-#91 (attest actions v4, buildx/login v4, rust-toolchain 1.120, quick-xml 0.42, scraper 0.29, zip 9.9.0 group) are unreviewed because nothing validates them. 12 crates have duplicate versions (cargo-deny warnings).

**Why it matters.** Unreviewed update PRs are how 28 advisories accumulated before.

**Remediation.** Triage after CI returns; close #87; add commit-message and ignore config.

---

<a id="td-018"></a>

### TD-018 — No enforced review or required checks: CODEOWNERS names a single owner and rulesets are unavailable

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `CODEOWNERS:6`, `.github/workflows/ci.yml:45-134` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | #68 item 5, SEC-23 |
| GitHub issue | (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors) |

**What it is.** The guards exist as CI steps and tests but nothing makes them mandatory, and CODEOWNERS cannot require review without a ruleset or branch protection.

**Why it matters.** The safety guards (read-only, TLS) only matter if a failing check blocks a merge.

**Remediation.** Owner decision on plan/visibility (#68 items 1, 2, 5), then require ci, security-scan and docs-check.

---

<a id="td-019"></a>

### TD-019 — No performance objectives or SLOs

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `docs/01-program/TESTING-STRATEGY.md:8` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows) |

**What it is.** Load testing is deliberately omitted and no latency or availability targets exist; only first-answer-under-5s and timeouts appear.

**Why it matters.** Capacity and acceptance decisions cannot be made without targets.

**Remediation.** Define target latencies per tool class and tie to metrics buckets in OBSERVABILITY.md.

---

<a id="td-020"></a>

### TD-020 — No benchmarks, load tests or latency budgets anywhere in the workspace

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `docs/01-program/TESTING-STRATEGY.md:17-21`, `crates/tn-tabular/src/parse.rs`, `crates/tn-mcp-security/src/sanitise.rs` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-28 (benchmarks part; still absent) |
| GitHub issue | (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures) |

**What it is.** grep for criterion, divan and #[bench] across all .rs and Cargo.toml files finds only prose uses of the word 'criterion'; there is no benches/ directory in the root or any crate; the strategy document records load testing as a deliberate absence. Every performance number in the code (3.04 s sparse workbook, 3.49 s PDF, 28 s 8,000-page PDF) comes from one-off audit runs, so regressions in parse, sanitise or envelope cost, and in cache weigh time, are invisible until a portal file trips the 30 s parse deadline. The slowest existing test takes 63 s (every_document_that_states_a_program_count_states_a_real_one, test_all.log:625), which shows time is not tracked there either. There is also no stated per-tool latency target against which [CR-036](code-review.md#cr-036) could be judged.

**Why it matters.** Parse cost is the main thing that can stall a server shared by remote sessions; a few benches on the fixtures make a regression visible in review instead of in production.

**Remediation.** Add a small benches/ crate (divan or criterion) over tn_tabular::parse on fixtures/, Sanitiser::text on a 1 MB mixed Arabic/French string, ResultEnvelope serialisation, and Cache::insert_complete weigh; record a latency budget per tool in docs.

---

<a id="td-021"></a>

### TD-021 — tn-tabular has no fixtures for the layouts Tunisian workbooks actually use

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-tabular/src/parse.rs`, `crates/tn-tabular/tests` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Recorded real-portal fixtures cover Arabic encodings and the workbook layouts Tunisian publishers use) |

**What it is.** No fixture exercises merged cells, multi-row headers, year-labelled columns, grouped thousands, percent cells, text-typed numbers or CP850 CSV, so [CR-008](code-review.md#cr-008)..F05 were undetected by 1,289 passing tests.

**Why it matters.** These are the common shapes of ministry and INS exports.

**Remediation.** Build a small fixture set from real portal files (anonymised) and golden-test header detection, types and merged-cell expansion.

---

<a id="td-022"></a>

### TD-022 — ServerHandler, dispatch, deep search/fetch args, to_failure, note_cleaning and envelope helpers are copied in all four server families (extends [TD-022](tech-debt-register.md#td-022))

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `crates/tn-ckan-server/src/server.rs:1690-1757`, `crates/tn-ins-client/src/server.rs:1359-1423`, `crates/tn-html-crawl/src/interieur_server.rs:1375-1380`, `crates/tn-html-crawl/src/environnement_server.rs:677-685` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 2 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Server handler, dispatch, deep search and fetch arguments and error mapping are implemented once) |

**What it is.** [TD-022](tech-debt-register.md#td-022) recorded the copy in two servers; it is in four. list_tools/get_tool/discover/call_tool/tool_router_surface are identical bodies in the CKAN, INS, interior and environment servers (the doc comment on tool_router_surface says 'four servers carry this method with identical bodies ... left that way on purpose'). Each crate also defines its own DeepSearchArgs/DeepFetchArgs, to_failure (INS maps InsError inline in server.rs:1320-1357; the two crawl servers delegate to crate::mcp::to_failure with a different suggestion string; CKAN uses From<CkanError>), note_cleaning/note_portal_text, and a private envelope() that adds caveats (INS adds PlaintextTransport and PortalSourcedText by hand). The stated reason (private tool_router field) is solvable with a macro_rules! or a trait with a provided method.

**Why it matters.** Every contract fix to discovery, cache hints or dispatch (MCP-20 was one) must be made four times; the repo's own one_implementation.rs guard exists because copies diverged before.

**Remediation.** Introduce a trait or macro in tn-mcp-common that owns list_tools/get_tool/discover/call_tool and tool_router_surface, and one shared DeepSearchArgs/DeepFetchArgs and note_cleaning.

**Also noted.** A merged report also noted that the interior server reaches the shared `text_caveats` helper through another server's module (`crate::environnement_server::text_caveats` at `crates/tn-html-crawl/src/interieur_server.rs:877`, `:1132` and `:1347`; the name is re-exported at `crates/tn-html-crawl/src/environnement_server.rs:671`), which couples two unrelated servers through one file.

---

<a id="td-023"></a>

### TD-023 — Frozen contract covers tool names and schemas for four servers only: single-portal binaries by name, no payload or caveat text, no envelope version

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `tests/conformance/golden/tool-schemas`, `tests/conformance/golden/single-portal-surface.txt`, `tests/conformance/tests/protocol.rs:405-470`, `tests/conformance/tests/single_portal.rs:147-167`, `crates/tn-mcp-common/src/envelope.rs:302-317` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries) |

**What it is.** Golden files: tool-surface.txt (names), tool-schemas/{tn-opendata-mcp,tn-ins-mcp,tn-interieur-mcp,tn-environnement-mcp}.json (title, description, input/output schema, annotations, compared as JSON), single-portal-surface.txt (names only for the four single-portal binaries). Not covered: the schemas and descriptions as served by tn-datagovtn/agridata/transport/openculture (derived from the same router but with routes removed; instructions() text rewritten per portal, server.rs:251-278), recorded example responses (values, caveat wording, warnings text), the instructions string, and any version marker: ResultEnvelope has no schema/version field, so a client cannot detect an additive or breaking change at runtime. COMPATIBILITY.md defines a breaking-change procedure, but only the schema half is machine-checked.

**Why it matters.** A reworded caveat, renamed warning, or changed per-portal description changes what models read without a failing test.

**Remediation.** Extend the golden set to the single-portal binaries' full tool JSON and to one recorded envelope per tool (fixture-based), and consider a contract version in ServerIdentity/instructions.

---

<a id="td-024"></a>

### TD-024 — Parser crates are on stale pre-1.0 lines, one parser appears in two majors, and security_floors.rs has no floor for any of them

| Field | Value |
|---|---|
| Type | dependency |
| Impact, risk, effort | 3, 3, 2 |
| Priority score | 24 |
| Locations | `Cargo.toml:47`, `Cargo.toml:97-103`, `Cargo.toml:110`, `tests/conformance/tests/security_floors.rs:30-55`, `crates/tn-ins-client/Cargo.toml:12` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-27 (partly: duplicates, see AUDIT-2026-11-27.md:1781); Dependabot PRs #84-#91 for the bumps |
| GitHub issue | (issue pending: Parser crates lopdf, quick-xml, scraper and weezl are current and covered by the advisory scan) |

**What it is.** `cargo update --dry-run --verbose` (Cargo.lock untouched) lists 'Unchanged lopdf v0.42.0 (available: v0.48.0)', 'quick-xml v0.41.0 (available: v0.42.0)', 'scraper v0.27.0 (available: v0.29.0)', 'weezl v0.1.12 (available: v0.2.1)'. lopdf is held by pdf-extract 0.12.1 (the latest; `cargo info pdf-extract` shows no newer), so the PDF parser sits six minor versions behind an actively changing pre-1.0 crate with no upstream route. quick-xml is declared 0.41 for tn-ins-client (untrusted INS XML) while calamine 0.40 brings 0.42, so `cargo tree -d` shows two quick-xml parsers in the tree (cargo-deny duplicate warning); Dependabot PRs for quick-xml 0.42, scraper 0.29 and the zip group are open and unvalidated ([TD-017](tech-debt-register.md#td-017)). security_floors.rs has floors only for calamine, zip, rmcp, rustls, tokio, url, serde_json and the quinn/webpki crates: none for quick-xml, lopdf, pdf-extract, scraper, flate2 or weezl, the very crates that parse portal bytes, so a lock regression there is caught only by the weekly external scan.

**Why it matters.** These are the components that parse attacker-influenced bytes; future advisories land on them first and the project would be unable to take the fix quickly (lopdf cannot move without pdf-extract).

**Remediation.** Take the quick-xml 0.42 bump so one XML parser remains (and re-run the INS XML fuzz target); add floors for quick-xml, lopdf, scraper, flate2 and weezl to security_floors.rs when the next advisory lands; record in COMPATIBILITY.md that lopdf is capped by pdf-extract and track an upstream replacement (e.g. a fork or alternative extractor) as a decision.

---

<a id="td-025"></a>

### TD-025 — Climate date ranges cannot reach beyond the newest 2,000 rows

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 4, 3, 3 |
| Priority score | 21 |
| Locations | `crates/tn-ckan-server/src/climate.rs:104`, `crates/tn-ckan-server/src/climate.rs:709`, `crates/tn-ckan-server/src/climate.rs:874-901` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Climate date windows older than the latest 2,000 rows return rows or state the oldest date read) |

**What it is.** from/to are applied after a single `Date desc` read of 2,000 rows, because the DataStore has no range filter. At 13 measurements and hourly readings that is roughly the last week for an unfiltered call, and about 83 days with a measurement filter. Older windows return empty, with a caveat that says so, but the tool cannot serve them at all although its description advertises a date range.

**Why it matters.** Historical climate series (a growing season, a drought year) are the main reason to ask for station data; today the tool can answer only recent windows.

**Remediation.** Page upstream with `offset` while results are newer than `from` (the order is Date desc so the stop condition is simple), with a request budget and a caveat when it is hit.

---

<a id="td-026"></a>

### TD-026 — No ADR set; decisions scattered in prose and changelog

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 4, 3, 3 |
| Priority score | 21 |
| Locations | `docs/01-program/COMPATIBILITY.md`, `docs/01-program/TRANSPORTS.md:75-78`, `docs/01-program/SECURITY-MODEL.md:82` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Accepted decisions are recorded in one decision-record directory with status, date and owner) |

**What it is.** Approved decisions (no OAuth, no SSE, no env knobs, accepted advisory, MSRV bump) live in several documents without status, date, or owner; precedence between documents is stated three different ways (Claude.md:131, Documentation-Tree-Summary.md:115-125, 00-MCP-FAMILY-MANIFEST.md:55-60).

**Why it matters.** New contributors cannot tell what is decided versus described.

**Remediation.** Create docs/adr with one file per decision and a single precedence rule; link from existing prose.

---

<a id="td-027"></a>

### TD-027 — Governorate matching exists in three non-agreeing implementations plus hardcoded lists

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 4, 3 |
| Priority score | 21 |
| Locations | `crates/tn-mcp-common/src/governorates.rs:90`, `crates/tn-html-crawl/src/divisions.rs:547`, `crates/tn-ckan-server/src/taxi.rs:209`, `crates/tn-ckan-server/src/catalog.rs:381` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places) |

**What it is.** The shared table (24 entries, hand-maintained 'published' spellings), divisions.rs key_of with its own MISSPELLINGS list and article stripping, and fold().contains() in places/climate/agri each decide what 'the same place' means. Only the table knows Arabic names; only key_of knows the interior ministry's spellings ([CR-133](code-review.md#cr-133) 'Tatouin'). A renamed or split unit, or a new misspelling, must be added in several places and the conformance tests do not enforce agreement. INS regions, delegations and imadas have no table at all, so cross-source joins (INS region id vs CKAN spatial_geoName vs interior row) are by free text.

**Why it matters.** Cross-source geographic questions are the main reason to have several portals in one family; a miss silently drops a governorate.

**Remediation.** Make the shared table the only matcher, load interior spellings into it, add a test that every spelling seen in fixtures from all portals resolves to exactly one governorate, and decide a policy for delegation/imada keys.

---

<a id="td-028"></a>

### TD-028 — server.rs mixes tool handlers, deep-search/fetch adapter, report types and 1,000 lines of tests in one 2,797-line file

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 2 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-server/src/server.rs:280-1460`, `crates/tn-ckan-server/src/server.rs:1785-2797` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN server and CKAN client modules split along their concerns without behaviour change) |

**What it is.** The tool router, the `search`/`fetch` adapter with its renderers, PortalReport, argument structs and test helpers (a loopback HTTP server, clients) all live in server.rs. The `search`/`fetch` adapter has different failure rules from the typed tools and deserves its own module; several findings in this review (F01, F03, F05, F07, F12) sit there.

**Why it matters.** The deep-research door is the only path for a whole client family, yet its logic is hardest to find and test in isolation.

**Remediation.** Move search/fetch and `each_within` into `deep.rs`, move loopback fixtures into `tests/common`, and keep server.rs as the router and report types.

---

<a id="td-029"></a>

### TD-029 — Survey numbers and dates are baked into per-call caveats and tool descriptions

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 3, 2 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-server/src/agri.rs:186-195`, `crates/tn-ckan-server/src/agri.rs:610-614`, `crates/tn-ckan-server/src/server.rs:363-368` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |

**What it is.** Every agri result carries '309 distinct schemas across 360 resources' and the cooperatives caveat quotes 2026-08-17 counts. Descriptions quote 1,452 rows and 10,902 stops. They are only updated by hand, and the figures are guarded by fixtures in some places and not in others.

**Why it matters.** Stale statistics presented as current erode trust in a project whose value is honest coverage claims.

**Remediation.** Derive the figures from the committed fixtures/maps at build or test time, or phrase them as dated 'at survey' values with a test that fails when the fixture changes.

---

<a id="td-030"></a>

### TD-030 — SearchQuery strings (fq, q, sort, facet.field) are unvalidated; safety depends on every caller

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 3, 2 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-client/src/client.rs:813-861`, `crates/tn-ckan-server/src/catalog.rs:283-327` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: DataStore sort and field arguments are checked against a grammar and known columns before reaching CKAN) |

**What it is.** fq filters are wrapped in parentheses and ANDed without checking that each is a balanced Solr clause; facet.field is built with format!("\"{f}\"") without JSON escaping; q and sort are passed raw. A caller passing a filter with an unbalanced parenthesis or quote can alter the whole query or produce malformed JSON. In-repo callers strip quotes and validate slugs, so nothing is exploitable now (not demonstrated against Solr).

**Why it matters.** The client is the last line before a portal Solr; a new tool added by a contributor who does not know the caller-side contract could widen or break queries silently.

**Remediation.** Add a SolrClause newtype with a validating constructor (balanced quotes/parentheses, no stray operators) and serialise facet fields with serde_json; keep raw q only behind a named method.

---

<a id="td-031"></a>

### TD-031 — Column typing and header heuristics misread common French/Tunisian table shapes

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 2 |
| Priority score | 20 |
| Locations | `crates/tn-tabular/src/table.rs:43-50`, `crates/tn-tabular/src/table.rs:249-255`, `crates/tn-tabular/src/parse.rs:880-885` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats) |

**What it is.** (a) A header of years (Gouvernorat,2018,2019,2020) is treated as data: header_confidence None, columns column_1.. and the real labels returned as a row (caveat is honest, usability poor). (b) '1,056' (English thousands) is typed Float and as_f64 returns 1.056; '1 056' with a space or NBSP is Text. (c) Rust's f64 parser accepts 'nan', 'inf', 'infinity' and '1e5' as numbers. Probed with generated files `years_header.csv` and `thousands.csv`.

**Why it matters.** INS-style year-column tables are the common case for statistics; they arrive with no usable column names.

**Remediation.** Treat an all-integer-year header of 4-digit values 1900-2100 beside a text first column as a header; reject non-finite and exponent forms in as_f64/infer; treat ',' as thousands when groups of three digits follow.

---

<a id="td-032"></a>

### TD-032 — Provenance URL redaction is a caller convention, not enforced

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 3, 2 |
| Priority score | 20 |
| Locations | `crates/tn-mcp-common/src/envelope.rs:267-270`, `crates/tn-mcp-common/src/envelope.rs:355-362`, `crates/tn-mcp-common/src/discovery.rs:67-70` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Provenance and hit URLs and authentication modes are enforced by types, not caller convention) |

**What it is.** for_portal/from_url/SearchHit.url take any string; redact_url is applied at 14 call sites versus 19 for_portal/from_cache callers, with no type that proves it.

**Why it matters.** A URL carrying a key or token in the query would be echoed to the model.

**Remediation.** Accept a redacted newtype (from tn_mcp_security::redact_url) instead of String.

---

<a id="td-033"></a>

### TD-033 — Duplicated test harness helpers

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 2 |
| Priority score | 20 |
| Locations | `tests/conformance/tests/sanitisation_behaviour.rs`, `tests/conformance/tests/sanitisation_behaviour_others.rs`, `tests/conformance/tests/documented_counts.rs`, `tests/conformance/tests/read_only.rs`, `tests/conformance/tests/derived_docs.rs`, `tests/conformance/tests/cache_freshness.rs` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared test helpers replace copies and oversized multi-purpose test files are split by property) |

**What it is.** `leaks`, `HOSTILE`, loopback upstream loops, `arguments_for`, and `walk`/`repo_path` are copied across files although tn_conformance::rust_sources exists (src/lib.rs:63-91).

**Why it matters.** Every fix to a helper must be applied in up to six places.

**Remediation.** Move shared helpers into tests/common or src/lib.rs.

---

<a id="td-034"></a>

### TD-034 — security_floors.rs duplicates cargo-audit/cargo-deny with hand-maintained version floors

| Field | Value |
|---|---|
| Type | dependency |
| Impact, risk, effort | 2, 3, 2 |
| Priority score | 20 |
| Locations | `tests/conformance/tests/security_floors.rs:24`, `tests/conformance/tests/security_floors.rs:86` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | rmcp-upgrade item (AUDIT-2026-11-27.md:285) mentions guards blocking upgrade |
| GitHub issue | (issue pending: Parser crates lopdf, quick-xml, scraper and weezl are current and covered by the advisory scan) |

**What it is.** Eleven hard-coded minimum versions and two forbidden crates; unparsable version parts compare as 0. They rot on every advisory and duplicate deny.toml.

**Why it matters.** False failures on upgrade (and drift from the real advisory DB).

**Remediation.** Keep only the audit.toml/deny.toml consistency check; let cargo-deny enforce versions.

---

<a id="td-035"></a>

### TD-035 — Duplicate, pointer-stub and overlapping reference documents

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 2, 2 |
| Priority score | 20 |
| Locations | `docs/07-reference/limitation-log.md`, `docs/07-reference/endpoint-catalog.md`, `docs/04-ops-reference/COMPATIBILITY.md` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-20 |
| GitHub issue | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |

**What it is.** Four 'moved' pointer stubs plus a COMPATIBILITY pointer, limitation-log duplicating KNOWN-LIMITATIONS, and DOCS-INDEX overstating endpoint-catalog as 'every endpoint probed'.

**Why it matters.** Duplicates drift and consume contributor attention.

**Remediation.** Delete stubs or archive them, fix DOCS-INDEX descriptions.

---

<a id="td-036"></a>

### TD-036 — Client compatibility 'Tested' without recorded evidence

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 3, 2 |
| Priority score | 20 |
| Locations | `docs/01-program/COMPATIBILITY.md:216` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-17 |
| GitHub issue | (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard) |

**What it is.** Claude Desktop and Cursor are marked Tested without transcript evidence.

**Why it matters.** Overstated support claims.

**Remediation.** Link evidence or mark untested.

---

<a id="td-037"></a>

### TD-037 — Dead field, misnamed field and misplaced doc comment in the domain modules

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-server/src/climate.rs:203-206`, `crates/tn-ckan-server/src/climate.rs:429`, `crates/tn-ckan-server/src/climate.rs:993-999`, `crates/tn-ckan-server/src/taxi.rs:327` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |

**What it is.** Station.observations is documented but always None; a doc comment for a test helper sits on the paging test; taxi `resources_read` means 'attempted'.

**Why it matters.** Schema fields that never carry data mislead callers and the generated JSON schema.

**Remediation.** Remove or populate Station.observations (the DataStore `total` is available), move the doc comment, rename or fix resources_read.

---

<a id="td-038"></a>

### TD-038 — Tunisia bounding box is loose and inconsistent with the live test

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-server/src/places.rs:355`, `crates/tn-ckan-server/tests/transport_live.rs:136-141` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced) |

**What it is.** Rows are accepted from lat 29.0-38.5 and lon 6.0-12.5, which includes parts of Algeria, Libya, Sicily and the open sea. The live test asserts lon 7.0-12.5. The box is a hand-picked constant with no source.

**Why it matters.** A transposed or mis-geocoded point in a neighbouring country would be returned as a Tunisian place.

**Remediation.** Use a documented tighter box (about lat 30.2-37.6, lon 7.5-11.7) with a margin, share the constant with the test, and report rejects ([CR-019](code-review.md#cr-019)).

---

<a id="td-039"></a>

### TD-039 — Client does not clamp rows, start, limit or offset

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-ckan-client/src/client.rs:321-344`, `crates/tn-ckan-client/src/client.rs:625-650`, `crates/tn-ckan-client/src/client.rs:819` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Every free-text and list tool argument has an enforced size limit, and clients clamp page arguments) |

**What it is.** All paging arguments are u32 pass-through. Bounds come from tn-ckan-server's resolvers and the 32 MiB response cap in tn-http, not from this crate, so any new consumer can request enormous pages.

**Why it matters.** Defence in depth for a shared client; one line per method.

**Remediation.** Clamp to a documented maximum (e.g. 1,000 rows for package_search, the DataStore limit) in SearchQuery::params and DatastoreQuery::params.

---

<a id="td-040"></a>

### TD-040 — Crate-level and error documentation still describe the crate as 'XLSX/XLS/CSV only, not PDF'

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-tabular/src/lib.rs:16`, `crates/tn-tabular/Cargo.toml:3`, `crates/tn-tabular/src/error.rs:11-12`, `crates/tn-tabular/src/format.rs:43-45` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: TabularTable::needs_caveat covers dropped columns and the tn-tabular docs describe the PDF reader) |

**What it is.** The crate also hosts the PDF reader and its 2,866-line guard, yet the description, the lib.rs module list and the module docs present a spreadsheet crate; the guard's existence is invisible from the crate root documentation.

**Why it matters.** A reviewer of docs.rs output would not find the PDF reader or its limits.

**Remediation.** Add a PDF section to the crate docs, link pdf_guard's limits, and reword the 'notably not PDF' sentences.

---

<a id="td-041"></a>

### TD-041 — Slug contract is enforced by callers, not by the client or the listing parser

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-html-crawl/src/interieur.rs:908-913`, `crates/tn-html-crawl/src/interieur.rs:396-404`, `crates/tn-html-crawl/src/interieur_server.rs:1178-1195` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Identifiers are validated inside each client, so malformed ids fail before any portal request) |

**What it is.** InterieurClient::dataset_page_in is pub and interpolates the slug unescaped into the path; safety (no '..', '?', '#') rests on the two callers checking [a-z0-9-]. parse_listing accepts any text after '/catalog/', so search_interior_datasets can return a slug that get_interior_dataset and fetch will refuse. Not exploitable today (the only callers validate).

**Why it matters.** Defence in depth: the portal has a state-changing GET (ajax_rating) that must never be reachable by a crafted slug.

**Remediation.** Validate the slug inside dataset_page_in and drop (with a warning) listing rows whose slug fails the same rule.

---

<a id="td-042"></a>

### TD-042 — Soft-404 fixture and live behaviour have drifted apart; the 302-to-home behaviour has no fixture

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-html-crawl/src/interieur.rs:36-40`, `crates/tn-html-crawl/fixtures/interieur-soft-404-2026-08-15.html` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour) |

**What it is.** The doc records that on 2026-08-17 an unknown slug answers 302 to a home page with 58 '/pages/' markers, but the only recorded soft-404 has 79 and was captured 2026-08-15. The test that proves the defence (the_home_page_returned_for_an_unknown_route_is_refused) therefore runs on a page the portal no longer returns.

**Why it matters.** The project's central defence is tested against stale evidence.

**Remediation.** Record the current home page and a redirect-following test through a loopback server; keep both fixtures.

---

<a id="td-043"></a>

### TD-043 — Dead public API and duplicated guards

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 1 |
| Priority score | 20 |
| Locations | `crates/tn-ins-client/src/client.rs:276-300`, `crates/tn-ins-client/src/elements.rs:315-330`, `crates/tn-ins-client/src/observations.rs:188-197`, `crates/tn-ins-client/src/server.rs:796-801` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |

**What it is.** InsClient::checked_data, DimensionElements::resolve and Series::dimensions are used only by tests while the server re-implements the dimension check inline. resolve returns the first exact-name hit even when names repeat (Nord x5, Farhat Hached x6 in the fixtures), so reviving it would reintroduce guessing.

**Why it matters.** Two copies of a safeguard whose failure mode is a 29 MB answer can drift; dead pub API invites misuse.

**Remediation.** Delete or make crate-private the unused functions, or route the server through checked_data; make resolve return NotFound on duplicate exact names.

---

<a id="td-044"></a>

### TD-044 — Measured constants are hard-coded and aging

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ckan-server/src/catalog.rs:84`, `crates/tn-ckan-server/src/catalog.rs:791`, `crates/tn-ckan-server/resources/transport.toml:34` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | #66 (transport unreachable) |
| GitHub issue | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |

**What it is.** SPARSE_COVERAGE (2026-08-01), ORPHANED_HOSTS (2026-08-17; 5,137 URLs vs 5,157 resources in COMPATIBILITY.md:563) and transport's validated date (2026-10-05, portal unreachable since 2026-10-12) are quoted to the model as facts with dates. They are refreshed by hand.

**Why it matters.** Stale measurements presented as current are this project's central failure mode.

**Remediation.** Add a staleness caveat past an age, or regenerate from a scripted survey; reconcile 5,137/5,157.

---

<a id="td-045"></a>

### TD-045 — Repeated sanitise-then-check, fold-contains and caveat-assembly patterns across four modules

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ckan-server/src/climate.rs:325-333`, `crates/tn-ckan-server/src/places.rs:338-347`, `crates/tn-ckan-server/src/taxi.rs:289-322`, `crates/tn-ckan-server/src/agri.rs:452-486` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Domain modules share one sanitise, fold-match and caveat-assembly path) |

**What it is.** Each module re-implements the same idioms (clean before emptiness check, `fold(x).contains(fold(needle))`, join_all plus swallowed errors, PartialCoverage text assembly, offset/limit paging). Small differences already exist: climate counts dropped rows, places does not ([CR-019](code-review.md#cr-019)); only some paths use `unsteady_listing`.

**Why it matters.** Consistency of caveats is the project's core guarantee; copies drift, as F02 and F12 show.

**Remediation.** Extract a small helper for 'rows read / dropped / unreadable' accounting that every module feeds, and generate the standard caveats from it.

---

<a id="td-046"></a>

### TD-046 — Concurrency is unbounded join_all with discarded errors in three tools

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ckan-server/src/climate.rs:537-555`, `crates/tn-ckan-server/src/agri.rs:426-432`, `crates/tn-ckan-server/src/taxi.rs:261-266` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-07 (still present) |
| GitHub issue | (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped) |

**What it is.** Station, schema and resource fetches run all at once and rely on the portal client's rate limiter for control; failures are mapped to a count with the error dropped (`Err(_)`). Cancellation and an end-to-end deadline are absent (prior CODE-07).

**Why it matters.** A slow portal multiplies per-request timeouts across 17-25 requests in one tool call, and operators cannot tell a rate-limit rejection from a missing resource.

**Remediation.** Use buffer_unordered with a small limit, carry the error kind into the caveat, and add a tool-level deadline.

---

<a id="td-047"></a>

### TD-047 — tn-ckan-client has no HTTP-level test harness of its own

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ckan-client/tests/live_ckan.rs:14`, `crates/tn-ckan-client/tests/solr_fields.rs:20` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |

**What it is.** Both integration test files are live-tests only and #[ignore]. All client behaviour beyond parameter assembly is verified in other crates or against live portals that the audit environment and CI cannot reach reliably.

**Why it matters.** The shared client underlies four portals; regressions are only seen by tn-ckan-server tests or in production.

**Remediation.** See [CR-017](code-review.md#cr-017); add a small canned-response server fixture reused by tests.

---

<a id="td-048"></a>

### TD-048 — Live and rate-limit evidence is manual, with two committed runs from different networks

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `fixtures/portals/characterisation-2026-08-06.json`, `fixtures/portals/characterisation-2026-08-15.json`, `crates/tn-http/tests/live_tls.rs:1` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Live and rate-limit evidence is refreshed on a schedule and soft-404 fixtures match current portal behaviour) |

**What it is.** Real-portal behaviour (TLS chains, rate tolerance, plaintext reachability) is proven only by ignored live tests and two dated fixtures (one from a proxied sandbox); no scheduled run refreshes them and the leaf in the chain fixture expires 2026-12-26.

**Why it matters.** Pinned intermediate and TunTrust anchor assumptions can rot unnoticed.

**Remediation.** Scheduled live job (outside required CI) that fails on chain change and re-records fixtures.

---

<a id="td-049"></a>

### TD-049 — Two parallel code paths for sheet reading (XLS dense via worksheet_range, XLSX sparse stream) with different cap semantics

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-tabular/src/parse.rs:337-383`, `crates/tn-tabular/src/parse.rs:421-553`, `crates/tn-tabular/src/parse.rs:365-369`, `crates/tn-tabular/src/parse.rs:466-469` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #68 (keeping XLS) relates; the semantic differences are not tracked. |
| GitHub issue | (issue pending: XLS, XLSX and CSV readers apply the same column, row and text caps) |

**What it is.** Column caps are absolute in XLSX (column index >= max_columns from column A) but relative to the range's first column in XLS and CSV; text budgets exist only for XLSX; row budget counts row positions (including blank interior rows) in XLSX but rows kept in XLS/CSV. A sheet whose data lies only past column 512 reads as empty in XLSX and the next sheet is returned.

**Why it matters.** The same workbook can yield different truncation and caveat behaviour by extension; each caveat is a place the 'never present a partial table as complete' rule can leak.

**Remediation.** Converge on one sparse intermediate for XLS and XLSX (or drop XLS per #68) and one definition of the row/column budget; add a property test comparing the two readers on equivalent workbooks.

---

<a id="td-050"></a>

### TD-050 — PDF path caches nothing and re-downloads and re-parses on every call, reading all pages for any window

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ckan-server/src/rows.rs:746-763`, `crates/tn-ckan-server/src/rows.rs:786`, `crates/tn-tabular/src/pdf.rs:208-233` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window) |

**What it is.** read_pdf downloads the file and runs the full guard plus all-page extraction on each request ('caches nothing', rows.rs:786); paging through a 60-page report with pages=10 repeats the whole cost six times and holds a parse slot each time. The tabular path caches parsed tables (rows.rs:416-470).

**Why it matters.** Parse slots are scarce (2 per server) and the 30 s deadline is shared; repeated full parses of large reports make paging slow and contend with other callers.

**Remediation.** Cache the extracted per-page text (bounded by the byte-weighted cache already used for tables) keyed by resource id, and serve windows from it.

---

<a id="td-051"></a>

### TD-051 — get_ins_observations is a 370-line function mixing validation, I/O, analysis and caveat assembly

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-ins-client/src/server.rs:712-1080` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS observations handler separates validation, upstream calls, analysis and caveat assembly) |

**What it is.** One handler validates arguments, builds the selection, completes the window, fetches, detects stratification, diagnoses empties, resolves attribution, fetches labels, builds series, pages and assembles caveats. server.rs is 1,934 lines (about 1,450 of them non-test). Several measured portal quirks live only in comments inside it.

**Why it matters.** The most accuracy-critical path is the hardest to test in pieces; F03/F04 style gaps hide in it.

**Remediation.** Split into validate -> plan -> fetch -> interpret -> render stages with unit tests per stage; move portal-quirk facts into one documented module.

---

<a id="td-052"></a>

### TD-052 — portable.rs rewrites JSON Schema by string keys tied to schemars output shape

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-mcp-common/src/portable.rs:72-449` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |

**What it is.** 692 lines of untyped Value surgery (flatten, nullable collapse, const-union collapse, caveat-union collapse) that assume schemars 1.x output; only conformance tests catch drift after an SDK or schemars upgrade, and recursive refs are unguarded.

**Why it matters.** Every client sees the result of this pass; silent drift mis-advertises arguments to all eight servers.

**Remediation.** Add a snapshot test of the portable schema for a sample type set inside this crate and a cycle guard.

---

<a id="td-053"></a>

### TD-053 — Dispatch policy is inferred from schema shape and an rmcp message string

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-mcp-common/src/instrument.rs:514`, `crates/tn-mcp-common/src/instrument.rs:606-637`, `crates/tn-mcp-common/src/instrument.rs:568-572` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |

**What it is.** Which arguments are clamped, how rmcp deserialisation errors are recognised, and what counts as an envelope are heuristics (integer+maximum+default; prefix 'failed to deserialize parameters:'; keys data+source). Each can change without a compile error.

**Why it matters.** A silent change turns clamping into refusal or loses the family error shape for all tools.

**Remediation.** Declare clamp explicitly (schema extension key), and pin the rmcp text with a test that builds a real call.

---

<a id="td-054"></a>

### TD-054 — Test timing and platform sensitivity

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `tests/conformance/tests/instrumentation.rs:361`, `tests/conformance/tests/instrumentation.rs:440`, `tests/conformance/tests/instrumentation.rs:480` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | AUD-02/03/04 |
| GitHub issue | (issue pending: Tests use a paused clock and no host-specific shims so results do not depend on timing or platform) |

**What it is.** Real sleeps, global tracing state, shell shims and writes to target/tmp make results depend on host and parallelism; Windows/macOS legs failed earlier (AUD-02/03/04).

**Why it matters.** Flaky or platform-specific red builds erode trust in the suite.

**Remediation.** Use paused time, unique temp dirs, and require all legs in CI.

---

<a id="td-055"></a>

### TD-055 — No data dictionary and no quota/billing/tenant documentation

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `docs/04-ops-reference/DATA-MODEL-REFERENCE.md`, `docs/01-program/TRANSPORTS.md:78` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |

**What it is.** DATA-MODEL-REFERENCE is partial (no field-level dictionary for envelopes, climate, taxi, INS records). Tenancy is described only as unsupported; quotas exist only as a global RPS; billing is absent.

**Why it matters.** Integrators and any commercial operator need explicit field semantics and a statement that per-client limits do not exist.

**Remediation.** Generate a field dictionary from golden schemas and fixtures; add a one-page 'not supported: tenants, quotas, billing' note.

---

<a id="td-056"></a>

### TD-056 — README is 1,344 lines and the 2,600-line Unreleased changelog is unreadable

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `README.md`, `CHANGELOG.md:3-2629` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-25 / DOC-07 |
| GitHub issue | (issue pending: README and the Unreleased changelog section are split into readable, release-labelled documents) |

**What it is.** README grew from 1,154 lines at the prior audit; the Unreleased section is ~2,600 lines and the changelog labels never-published versions as releases (v0.6.0 heading vs RELEASE.md:77-86).

**Why it matters.** Users cannot find facts; release notes cannot be used for the first real release.

**Remediation.** Split README into guide plus reference; cut a real release section and compress history.

---

<a id="td-057"></a>

### TD-057 — Hand-written counts and cache/rate numbers lack guards

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `docs/05-architecture/repo-architecture.md:116`, `docs/04-ops-reference/DEPLOYMENT.md:154`, `docs/04-ops-reference/OBSERVABILITY.md:139` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Documentation guard tests derive counts from code, cover rate and cache figures, and expire revisit triggers) |

**What it is.** documented_counts and derived_docs guard some numerals, but binary line counts, rate figures, drift kinds, spec section 6 cache statements and runbook steps are unguarded, producing the drift in findings F01, F04, F05, F06.

**Why it matters.** Documentation drift recurs after every audit cycle.

**Remediation.** Extend derived regions and add tests for drift kinds and rate table.

---

<a id="td-058"></a>

### TD-058 — Bearer tokens are shared and anonymous: no per-client identity, revocation or attribution anywhere on the edge

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-mcp-remote/src/auth.rs:187-206`, `crates/tn-mcp-remote/src/serve.rs:455-465`, `crates/tn-mcp-remote/src/auth.rs:20-28` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #57 (OAuth 2.1), SEC-24; [TD-072](tech-debt-register.md#td-072) |
| GitHub issue | (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply) |

**What it is.** Confirmed absence: authorisation and tenancy do not exist beyond 'one of N shared tokens matches'. A match does not record which token or peer, so logs, limiter and metrics cannot attribute load or abuse, and a leaked token can only be dropped by restarting with a new list. This is a documented design choice (auth.rs module comment, OAuth 2.1 #57), not a defect, but it is what makes [CR-042](code-review.md#cr-042) unattributable.

**Why it matters.** Needed before the server is offered to more than one trusted operator or via hosted connectors.

**Remediation.** Have check() return a token label, include it and the peer address in logs and the limiter key; support reloading the token file on SIGHUP.

---

<a id="td-059"></a>

### TD-059 — No per-portal concurrency cap or queue-depth bound; one slow portal can occupy shared capacity

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 3 |
| Priority score | 18 |
| Locations | `crates/tn-http/src/client.rs:150-160`, `crates/tn-http/src/client.rs:429-434`, `crates/tn-mcp-remote/src/config.rs:210` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot) |

**What it is.** Rate limiting is per host (good) but is a rate, not a concurrency bound: until_ready queues without limit or deadline, the reqwest pool has no per-host cap set in the client builder, and the only global bulkheads are 512 connections, 2 parse slots and a global request rate. Calls waiting on a slow portal hold connection slots for up to the 10 minute deadline, so a slow portal can consume the capacity that healthy portals need, softened only by the silence watcher marking a portal unavailable after 3 failed requests (registry.rs:99-110).

**Why it matters.** The bundled server serves four portals from one process; isolating them keeps one flaky ministry from degrading the others in remote mode.

**Remediation.** Add a per-host in-flight semaphore (for example 4-8) acquired with a short timeout so excess calls fail fast with portal_unavailable, and an edge cap on concurrent tool calls.

---

<a id="td-060"></a>

### TD-060 — Source-text ledgers (sanitisation, provenance, cache freshness) should be replaced by behavioural checks

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 4, 4, 4 |
| Priority score | 16 |
| Locations | `tests/conformance/tests/sanitisation.rs:101-410`, `tests/conformance/tests/provenance.rs:46-206`, `tests/conformance/tests/cache_freshness.rs:67-170` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | SEC-10 / CODE-25 |
| GitHub issue | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |

**What it is.** Three guards prove properties by substring over include_str! source. Each needs a hand-maintained module-to-tool ledger, and each is satisfiable by comments or unrelated uses.

**Why it matters.** Sanitisation and provenance are the project's trust claims; a guard that cannot fail gives false assurance.

**Remediation.** Convert to behavioural sweeps (see [CR-062](code-review.md#cr-062)) and delete the ledgers once coverage is equal.

---

<a id="td-061"></a>

### TD-061 — PortalProfile keeps host, base_url and TLS profile as separate sources of truth

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-ckan-server/src/profile.rs:205-297` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place) |

**What it is.** `host()` is a second set of literals beside `base_url`, and `tls()` looks the host up in tn-http. A new portal or a changed host has to be edited in three places; one test (base_urls_match_their_hosts_and_schemes) guards two of them.

**Why it matters.** Portal hosts have changed before; a mismatch silently applies the wrong TLS profile or allowlist.

**Remediation.** Derive host from base_url with a const-validated parse at construction, or store a single struct with a const constructor tested for all variants.

---

<a id="td-062"></a>

### TD-062 — Column resolver heuristics are tuned to four surveys

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-ckan-server/src/columns.rs:160`, `crates/tn-ckan-server/src/columns.rs:252` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Coordinate column heuristics and the Tunisia bounding box are checked against real data and sourced) |

**What it is.** Bare `x`/`y`/`lat`/`lon` are accepted as coordinates (transport level-crossing resources use X/Y, units unverified), `non*` is accepted as a name prefix, and Place omits `gouvernorate`. The pinned maps limit blast radius today.

**Why it matters.** New portals or republished resources can resolve silently to wrong columns for library callers.

**Remediation.** Require a bounds check at the consumer for x/y and document units; extend the properties to every count spelling.

---

<a id="td-063"></a>

### TD-063 — Live suites that duplicate or belong to other units sit in this crate's tests/

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-ckan-server/tests/format_case_live.rs:1-30`, `crates/tn-ckan-server/tests/pdf_survey.rs:1-30`, `crates/tn-ckan-server/tests/resource_liveness_live.rs:1-60` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate) |

**What it is.** format_case_live exercises search_datasets and governorate spatial filters, pdf_survey measures PDFs, and resource_*_live test allowlist and host liveness. They are not tests of climate, places, agri or taxi. Survey scripts write fixtures from #[test] functions (agridata_survey.rs:241-243). pdf_survey slices `&dataset[..dataset.len().min(46)]` by bytes, which would panic on a non-ASCII slug (pdf_survey.rs:95-105).

**Why it matters.** Ownership confusion makes drift reports hard to triage and lets tests rot (see the file headers that record such rot).

**Remediation.** Move cross-cutting live suites to a dedicated crate or tests/live/ directory, make survey writers explicit binaries, and truncate by chars.

---

<a id="td-064"></a>

### TD-064 — POST requests are retried like idempotent GETs

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-http/src/client.rs:339`, `crates/tn-http/src/client.rs:445` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |

**What it is.** post_bytes retries on transport errors and 5xx; INS queries are read-only POSTs so this is safe today, but the contract is implicit.

**Why it matters.** A future write-like POST would be silently duplicated.

**Remediation.** Add an idempotent flag to post_bytes or document and test the read-only contract.

---

<a id="td-065"></a>

### TD-065 — Double decompression and several full copies per workbook

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-tabular/src/parse.rs:107-171`, `crates/tn-tabular/src/parse.rs:261`, `crates/tn-tabular/src/parse.rs:789-790`, `crates/tn-tabular/src/parse.rs:845-846` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once) |

**What it is.** An XLSX is inflated once by check_archive_safety and again by calamine (acknowledged, parse.rs:100-106); the input is copied (data.to_vec()), the header row cloned, and infer_column_type clones every cell of every column. Bounded by the caps, but a 64 MiB input at the limits costs several times its size in transient memory and CPU.

**Why it matters.** Parse slots and the 30 s deadline are the scarce resources; wasted copies lower the size of file that fits.

**Remediation.** Pass a borrowed cursor to calamine, infer types by borrowing cells, and have the archive check feed calamine from the same decompressed sink if the zip API allows.

---

<a id="td-066"></a>

### TD-066 — Delegation names are split on ASCII hyphens and never cross-checked against the stated count at runtime

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-html-crawl/src/divisions.rs:679-685`, `crates/tn-html-crawl/src/divisions.rs:649-670` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |

**What it is.** split_delegations splits on en dash, em dash and '-'. A delegation name containing a hyphen would be cut in two, and the equality of names to stated counts (264 = 264) is asserted only in a unit test on the recorded page, not in the tool output. The recorded page happens to contain no hyphenated names.

**Why it matters.** The listed dataset's value is that it is internally consistent; that property is not monitored in production.

**Remediation.** Compare names.len() with the stated count per governorate in assemble and report a caveat on mismatch.

---

<a id="td-067"></a>

### TD-067 — Counts and dates are hard-coded in tool descriptions, instructions and caveats

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-html-crawl/src/interieur_server.rs:55-74`, `crates/tn-html-crawl/src/interieur_server.rs:767-771`, `crates/tn-html-crawl/src/interieur_server.rs:1407-1437`, `crates/tn-html-crawl/src/divisions.rs:250-271` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |

**What it is.** 210, 264, 274, 2,085, 262, 140 and 'newest dataset dates from 2022' appear in strings a model reads; only '210' is bound to a constant by a test. They become false silently when the portal moves, and the 'disagree' caveat does not run if the datasets start to agree beyond its own agree-branch.

**Why it matters.** Stale numbers in tool text are read as current facts by clients.

**Remediation.** Bind each figure to a constant or generate it from the last crawl; extend the binding test to the others.

---

<a id="td-068"></a>

### TD-068 — instrument.rs mixes five concerns in 1180 lines

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-mcp-common/src/instrument.rs:1-1180` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |

**What it is.** Dispatch, argument policing, numeric clamping, budget measuring, log formatting and 25 tests share one file; one stray doc comment is attached to the wrong function (lines 380-381).

**Why it matters.** Slows review of the one function every tool call passes through.

**Remediation.** Split into dispatch.rs, arguments.rs, budget.rs.

---

<a id="td-069"></a>

### TD-069 — No property-based tests for fold, next_offset, Window

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-mcp-common/src/text.rs:138-176`, `crates/tn-mcp-common/src/window.rs:183-186` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-31 (AUDIT-2026-11-27.md:1763; still present for this crate) |
| GitHub issue | (issue pending: Property tests cover fold, next_offset and the result window) |

**What it is.** Only example tests exist; idempotence is checked on 8 strings. The NFD hole ([CR-041](code-review.md#cr-041)) and limit 0 case ([CR-130](code-review.md#cr-130)) are what properties would have found.

**Why it matters.** fold decides whether data is found at all.

**Remediation.** Add proptest to dev-dependencies and the properties listed in CODE-31.

---

<a id="td-070"></a>

### TD-070 — CATALOGUE_SPELLINGS is a dated snapshot with no refresh procedure

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-mcp-common/src/text.rs:366-527` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Catalogue spelling snapshot has a scripted, documented refresh procedure) |

**What it is.** ~145 words measured on 2026-12-11 from 4,438 datasets, including portal misspellings; there is no script or doc saying how to regenerate it.

**Why it matters.** The lexicon silently ages as catalogues change.

**Remediation.** Check in the generating query/script next to the list or in docs/04-ops-reference.

---

<a id="td-071"></a>

### TD-071 — Latency histogram is non-cumulative with String keys that serialise out of numeric order

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-observability/src/metrics.rs:31`, `crates/tn-observability/src/metrics.rs:83-137` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles) |

**What it is.** Buckets are stored in BTreeMap<String,u64> keyed le_10..., so JSON output order is lexicographic (+Inf, le_10, le_1000, le_250, ...), and counts are per-bucket rather than cumulative, so they are not Prometheus-compatible when the planned exporter arrives (#35).

**Why it matters.** Dashboards built on the snapshot will misread the distribution and need rework when a real exporter is added.

**Remediation.** Use a fixed array indexed by bucket, serialise as ordered list of {le,count} (cumulative).

---

<a id="td-072"></a>

### TD-072 — Token handling limits: restart needed to rotate, length counted in bytes, token file has no comment support

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-mcp-remote/src/config.rs:314-358`, `crates/tn-mcp-remote/src/auth.rs:118-122` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | SEC-24 (bearer rotation needs a restart) - still present |
| GitHub issue | (issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once) |

**What it is.** Tokens are read once at startup (rotation = restart), length uses byte length, and a token file line such as a '#' comment or a UTF-8 BOM would be treated as a token and then rejected or accepted as a credential.

**Why it matters.** Rotation without downtime is the stated reason for a token list; today it needs a restart.

**Remediation.** Support SIGHUP/file re-read, count chars or require ASCII, skip comment lines and strip BOM.

---

<a id="td-073"></a>

### TD-073 — Handbook has unresolved [cite:N] markers and is generic

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `docs/MCP-Server-Engineering-Handbook.md` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-26 |
| GitHub issue | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |

**What it is.** About 122 citation markers with no reference list; Parts on resources and prompts describe features this repo does not implement.

**Why it matters.** Misleading to contributors about repo capabilities.

**Remediation.** Remove markers or add references; label non-applicable parts.

---

<a id="td-074"></a>

### TD-074 — Disk cache and token file are trusted without permission, ownership or size checks

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-cache/src/disk.rs:67-72`, `crates/tn-cache/src/disk.rs:195-209`, `crates/tn-mcp-remote/src/config.rs:314-324` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache directory and token file are checked for ownership, permissions and size before use) |

**What it is.** DiskStore creates its directory with the process umask and load_all reads every entry file unbounded and deserialises it, trusting the stored freshness timestamp; the INS server uses it via TN_INS_CACHE_DIR. A local user or shared volume with write access can plant a catalogue entry that is served as fresh authoritative portal data. TN_MCP_TOKEN_FILE is read without checking that it is not group or world readable. Both need local access, so risk is low.

**Why it matters.** Cheap hardening that removes a local-poisoning and credential-exposure class for operators who mount shared volumes.

**Remediation.** Create the cache directory 0700 and refuse a directory or token file owned by another user or group/world-accessible; cap entry file size at load; verify the stored key equals the file name.

---

<a id="td-075"></a>

### TD-075 — Cache disk persistence serialises on the async worker and sits on the refresh path

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-cache/src/disk.rs:108-141`, `crates/tn-cache/src/cache.rs:366-372` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |

**What it is.** insert_complete awaits DiskStore::write before publishing to memory when a disk store exists; write does serde_json::to_vec(entry) inline on the worker and then fsyncs the file and the directory. Waiting callers receive the value only after the refresh task returns, so serialisation and two fsyncs are on their latency path. Today only the INS catalogue cache is opened with a directory (tn-ins-client/src/server.rs:407), so the size is bounded, but the generic type invites reuse for parsed tables. Startup load_all also deserialises every file on the runtime.

**Why it matters.** Keeps a future persisted table cache from stalling workers and answers.

**Remediation.** Serialise inside the existing spawn_blocking stage call, and publish to memory before persisting (persist in the background).

---

<a id="td-076"></a>

### TD-076 — Portal-specific knowledge lives in the shared tn-http, tn-mcp-common and tn-ckan-client crates, including config for parked portals no code contacts

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-http/src/retry.rs:60-76`, `crates/tn-http/src/allowlist.rs:67-90`, `crates/tn-http/src/rate.rs:405-445`, `crates/tn-http/src/mcp.rs:305-312`, `crates/tn-ckan-client/src/mcp.rs:152-156`, `crates/tn-ckan-server/src/catalog.rs:822` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle) |

**What it is.** tn-http, the lowest shared layer, hard-codes hostnames and measured evidence of every portal (agridata, interieur, ins, environnement, registre, openbaladiati, marchespublics) in its allowlist, rate, retry and TLS tables. Parked portals still have live-code configuration: a RetryPolicy for registre.data.gov.tn that its own comment says is 'Unvalidated against the live host. Nothing in this workspace fetches registre', allowlist entries for registre, openbaladiati.tn and app.openbaladiati.tn (the latter documented as NXDOMAIN), catalog.industrie.gov.tn in catalog.rs. tn-http and tn-ckan-client unit tests use registre as their example failing host. Conversely, shared logic sits in portal crates: the INS cache-dir policy and disk-cache wiring are in tn-ins-client/server.rs:396-410, the CKAN-only drift baseline in tn-ckan-server/runtime.rs.

**Why it matters.** A host list is a security boundary (see [CR-113](code-review.md#cr-113) for orphaned domains on it); keeping it free of dead entries and owned by the family that needs it makes review of it tractable.

**Remediation.** Delete config for hosts nothing fetches or move it behind the owning family's registration (D01); keep tn-http's tables as data supplied by each family rather than compiled-in knowledge of all of them.

---

<a id="td-077"></a>

### TD-077 — Configuration is read ad hoc in seven files with no single registry; only INS has a disk cache setting

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-mcp-remote/src/config.rs:1-100`, `crates/tn-http/src/client.rs:76`, `crates/tn-ins-client/src/server.rs:397`, `crates/tn-observability/src/logging.rs:69`, `crates/tn-observability/src/drift.rs:221` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: All TN_* settings are read through one validated configuration registry and an invalid log filter is reported) |

**What it is.** 21 TN_*/RUST_LOG variable names are read across tn-mcp-remote (13: TRANSPORT, BIND, AUTH, TOKEN, TOKEN_FILE, PUBLIC_ACK, RPS, BURST, MAX_BODY_BYTES, DRAIN_SECONDS, READYZ_DETAIL, ALLOWED_HOSTS, ALLOWED_ORIGINS), tn-http (TN_REFUSE_PLAINTEXT, a process-wide LazyLock), tn-ins-client (TN_INS_CACHE_DIR), tn-observability (TN_LOG_FORMAT, TN_LOG_UNTRUSTED, TN_DRIFT_BASELINE, RUST_LOG) and test-only variables. Each crate parses its own, with its own empty-string and invalid-value policy ([TD-089](tech-debt-register.md#td-089) records one). Only INS persists a cache across restarts; the CKAN parsed-file cache and the crawl caches have no equivalent setting, so persistence is a per-family accident rather than a property. Feature flags are limited to live-tests (five crates), tn-http/tn-ckan-client/tn-tabular 'mcp'; no runtime feature switches.

**Why it matters.** An operator cannot list the configuration surface from one place, and a typo'd variable is silently ignored.

**Remediation.** Document the full variable list in one table (a guard could derive it by grep) and, if a config struct is introduced, warn on unknown TN_* variables at startup.

---

<a id="td-078"></a>

### TD-078 — Parked portals (industrie, registre, openbaladiati) persist as code, config, tests and docs without a lifecycle

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 2 |
| Priority score | 16 |
| Locations | `crates/tn-http/src/allowlist.rs:84-85`, `crates/tn-http/src/retry.rs:60-76`, `crates/tn-ckan-server/src/catalog.rs:822`, `tests/conformance/tests/parked_live.rs:1-30`, `tests/conformance/tests/revisit_triggers.rs:1-40` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Per-portal hosts, rates and retries come from one registration; parked portals get a stated lifecycle) |

**What it is.** No crate or binary exists for the three parked portals, but 25 .rs and .toml files mention industrie/registre/openbaladiati: allowlist hosts, a retry budget, unmeasured-rate entries, a catalog.rs harvest-origin host, live parked probes (parked_live.rs, 313 lines) and a revisit-trigger guard (revisit_triggers.rs). Revisit triggers are policed by tests, which is a strength (a parked decision cannot rot silently), but the compiled configuration is dead weight in the security-sensitive tn-http tables.

**Why it matters.** See [TD-076](tech-debt-register.md#td-076); each dead allowlist host is attack surface ([CR-113](code-review.md#cr-113)) and review noise.

**Remediation.** Keep decisions in docs/revisit tests, remove runtime configuration for parked hosts until revival.

---

<a id="td-079"></a>

### TD-079 — Fixtures are schema-only and recorded through an intercepting proxy

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `fixtures/ckan/agridata_datastore_schemas.json`, `fixtures/ckan/transport_datastore_schemas.json`, `crates/tn-ckan-server/tests/column_properties.rs:71` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |

**What it is.** The 807-resource corpus holds field names and types but no row values, so date/number formats, DMS vs decimal coordinates and X/Y units cannot be tested offline; two surveys carry a provenance_caveat that the TLS chain was not authenticated.

**Why it matters.** Resolver and map decisions rest on evidence that cannot show values.

**Remediation.** Record a few row samples per pinned resource and keep provenance in the test.

---

<a id="td-080"></a>

### TD-080 — Per-host tables keyed by exact string with inconsistent normalisation

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `crates/tn-http/src/retry.rs:90`, `crates/tn-http/src/rate.rs:450`, `crates/tn-http/src/rate.rs:160` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |

**What it is.** rate::for_host normalises case and trailing dot, retry::for_host and why_unmeasured match exactly; allowlist, tls, rate tables each restate the host list with coverage tests as the only glue.

**Why it matters.** Adding a portal means editing five tables; a miss falls to defaults silently.

**Remediation.** Single host registry struct with all per-host attributes.

---

<a id="td-081"></a>

### TD-081 — pdf_guard.rs is the workspace's largest file (2,866 lines) holding six separable concerns

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `crates/tn-tabular/src/pdf_guard.rs:179-576`, `crates/tn-tabular/src/pdf_guard.rs:578-1040`, `crates/tn-tabular/src/pdf_guard.rs:1041-1653`, `crates/tn-tabular/src/pdf_guard.rs:1655-2606` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: The PDF guard is split into separately testable modules without changing its limits) |

**What it is.** Budget meters, stream decoders, a PDF tokenizer, the raw cross-reference scan, the loaded-document page walk and font-program checks live in one module with shared private types. Unit tests (pdf_guard.rs:2608-2866) cover only the tokenizer, decoders and font checks; scan_raw and check_pages are tested only through tests/pdf_hostile.rs.

**Why it matters.** Reviewing or changing a limit means loading all of it; the finding in [CR-052](code-review.md#cr-052) sat unnoticed in the middle of the file.

**Remediation.** Split into pdf_guard/{meter,decode,tokenizer,rawscan,pages,fonts}.rs with no behaviour change; give scan_raw and check_pages unit tests next to their code.

---

<a id="td-082"></a>

### TD-082 — INS crate has no offline integration tests of its own; its tests/ directory is live-only and one recorder writes into the repo

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `crates/tn-ins-client/tests/record_fixtures.rs:42-119` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |

**What it is.** All six files in crates/tn-ins-client/tests/ are #![cfg(feature = "live-tests")] and #[ignore]; offline end-to-end coverage lives in tests/conformance. Fixtures hold one annual C_NSO series, one region (0) and a 797-element sample of 7,361 indicators; there is no fixture for a stratified cube (OBJ6943049), a monthly series, a calculated node or Arabic text. record_fixtures overwrites fixtures/ins from the live portal.

**Why it matters.** The statistical semantics (units, strata, empties) rest on one recorded series.

**Remediation.** Record and commit fixtures for a stratified cube, a monthly series and a multi-indicator case, and add loopback tests next to the crate.

---

<a id="td-083"></a>

### TD-083 — No metrics export path for long-running remote mode beyond /readyz and a shutdown snapshot

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `crates/tn-observability/src/metrics.rs:3-15`, `crates/tn-mcp-remote/src/serve.rs:400`, `crates/tn-mcp-remote/src/health.rs:179-215` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #35 (remote mode metrics surface) - check status in existing_issues_index.md |
| GitHub issue | (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles) |

**What it is.** Per-tool counts and latency buckets appear only in the shutdown log line; /readyz aggregates calls across tools and omits latency and per-tool data, and sits behind the token. A weeks-long remote process has no latency visibility until it exits.

**Why it matters.** Latency and per-tool error rates are the signals needed to see a degrading ministry portal in remote deployments.

**Remediation.** Add an authenticated /metrics (or add per-tool stats to the detailed /readyz) and periodic log_snapshot; resolve #35.

---

<a id="td-084"></a>

### TD-084 — Oversized test files

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `tests/conformance/tests/documented_counts.rs:1`, `tests/conformance/tests/instrumentation.rs:1`, `tests/conformance/tests/read_only.rs:1`, `tests/conformance/tests/sanitisation_behaviour_others.rs:1` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared test helpers replace copies and oversized multi-purpose test files are split by property) |

**What it is.** Four files hold unrelated guards (read_only.rs also runs ci.yml shell blocks, checks docs paths and cargo install pins). Test names do not map to a single property.

**Why it matters.** Hard to find, review and own; failures in one concern block unrelated ones in the same binary under cargo's first-failure behaviour.

**Remediation.** Split by property; keep one file per guard family.

---

<a id="td-085"></a>

### TD-085 — Documentation, CI and release policing is 7,900 of the 17,700 conformance-test lines, coupling cargo test to prose (quantifies [TD-085](tech-debt-register.md#td-085))

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 3, 2, 3 |
| Priority score | 15 |
| Locations | `tests/conformance/tests/documented_counts.rs:1-60`, `tests/conformance/tests/ci_parity.rs:1-30`, `tests/conformance/tests/workflow_hygiene.rs:1-30`, `tests/conformance/tests/release_tag.rs:1-30`, `tests/conformance/src/lib.rs:155-188` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 2 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Documentation, workflow and release policing is separated from the core conformance tests) |

**What it is.** tests/conformance/tests holds 17,669 lines. The 14 files that read README.md, docs/, CHANGELOG, workflows or scripts (archive_readme, ci_parity, documented_counts 1,885, documented_tree, drift_report, pinned_intermediate, read_only, revisit_triggers, sbom, workflow_hygiene, derived_docs, derived_docs_refusal, release_tag, dated_figures) total 7,875 lines, about 45%. A wording or table change in any listed document can fail the Rust suite, and the guards are written in Rust but check behaviour of bash scripts (scripts/ is 2,100+ lines). surfaces() is a hand-written list of four servers, so a ninth binary is not exercised by the cross-server suites unless someone edits it (only counts and tree tests enumerate servers/).

**Why it matters.** Maintenance cost of keeping prose and tests in step is paid on every doc edit and slows contributors; [TD-085](tech-debt-register.md#td-085) and [TD-112](tech-debt-register.md#td-112) note the same from other angles.

**Remediation.** Keep guards that bind code to docs for facts a user acts on (tool counts); move CI, release and script checks into the scripts and workflows themselves; make surfaces() derive from servers/.

---

<a id="td-086"></a>

### TD-086 — Misplaced rustdoc and four copies of 'can fall back' prose across binaries

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 1, 1 |
| Priority score | 15 |
| Locations | `crates/tn-ckan-server/src/runtime.rs:143-166`, `servers/tn-datagovtn-mcp/src/main.rs:7-9`, `servers/tn-agridata-mcp/src/main.rs:6-9`, `servers/tn-openculture-mcp/src/main.rs:6-9`, `servers/tn-transport-mcp/src/main.rs:6-9` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |

**What it is.** The doc block for capability_drift is concatenated onto watchers_for (runtime.rs:143-157) and capability_drift has no docs. The four single-portal binaries repeat the same unimplemented 'fall back between them' paragraph (see [CR-068](code-review.md#cr-068)).

**Why it matters.** Wrong docs on the entry points mislead operators and reviewers about behaviour.

**Remediation.** Split the doc blocks, and correct the binary docs to say the bundle suggests another portal in its error text.

---

<a id="td-087"></a>

### TD-087 — Case-insensitive filesystems can collide cache keys that memory treats as distinct

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 1 |
| Priority score | 15 |
| Locations | `crates/tn-cache/src/disk.rs:98-100`, `crates/tn-mcp-security/src/validate.rs:81-125` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |

**What it is.** cache_key accepts upper and lower case, so keys 'Foo' and 'foo' are two memory entries but one file on macOS/Windows default filesystems. The validator handles Unicode normalisation and Windows device names but not case.

**Why it matters.** Cheap to rule out; INS keys are cube-dimension strings whose case is portal-controlled.

**Remediation.** Lower-case the file name (or reject case-colliding keys at insert) and document it.

---

<a id="td-088"></a>

### TD-088 — Catalogue declared period silently becomes 0 when one bound is missing or unparsed

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 1 |
| Priority score | 15 |
| Locations | `crates/tn-ins-client/src/catalogue.rs:254-270` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Catalogue declared period reports an unknown bound as absent, not as year 0) |

**What it is.** Start/Finish are written into a DeclaredPeriod initialised to 0/0, so a cube with only one parsed bound reports e.g. start_year 0 (reproduced: DeclaredPeriod { start_year: 0, finish_year: 2020 }). window() treats 0 as 'none' (server.rs:1485-1487) but ObservationResult.declared_period (server.rs:1020) exposes the 0 as a claim.

**Why it matters.** A wrong-looking declared coverage in tool output.

**Remediation.** Use Option<i64> for each bound and omit declared_period unless both parse.

---

<a id="td-089"></a>

### TD-089 — Invalid RUST_LOG silently falls back to info

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 1, 1 |
| Priority score | 15 |
| Locations | `crates/tn-observability/src/logging.rs:110` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: All TN_* settings are read through one validated configuration registry and an invalid log filter is reported) |

**What it is.** EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")) discards the parse error without a message.

**Why it matters.** An operator diagnosing a portal problem with a typo'd directive gets no extra logs and no hint why.

**Remediation.** Log a WARN (after init) naming the rejected RUST_LOG value.

---

<a id="td-090"></a>

### TD-090 — Probe and error paths build work for unauthenticated callers

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 1 |
| Priority score | 15 |
| Locations | `crates/tn-mcp-remote/src/serve.rs:425-444` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer) |

**What it is.** /readyz builds the full report (metrics snapshot clone plus portal reader callback) before checking whether the caller may see it; probes are intentionally unthrottled.

**Why it matters.** Cheap but unthrottled work reachable by anyone who can connect; bounded only by the 512 connection cap.

**Remediation.** Compute the report only when it will be returned.

---

<a id="td-091"></a>

### TD-091 — Policy for the Public enum variant and unused Budget::limit_rows is carried in comments, not types

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 1, 2, 1 |
| Priority score | 15 |
| Locations | `crates/tn-mcp-remote/src/auth.rs:42-54`, `crates/tn-mcp-security/src/budget.rs:55-76` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Provenance and hit URLs and authentication modes are enforced by types, not caller convention) |

**What it is.** Authenticator::Public is a pub variant despite documentation saying it is only reachable via public(); Budget::limit_rows is a pub API unused by any tool by declared policy.

**Why it matters.** Invariants enforced only by prose erode as more binaries are added.

**Remediation.** Make the enum opaque (private variants behind constructors) and decide whether to keep or delete limit_rows.

---

<a id="td-092"></a>

### TD-092 — Unused-dependency guard checks only [workspace.dependencies]; three per-crate dependencies are dead

| Field | Value |
|---|---|
| Type | dependency |
| Impact, risk, effort | 2, 1, 1 |
| Priority score | 15 |
| Locations | `tests/conformance/tests/documented_counts.rs:1660-1680`, `crates/tn-ckan-server/Cargo.toml:36`, `crates/tn-ins-client/Cargo.toml:26`, `crates/tn-tabular/Cargo.toml:38` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Unused per-crate dependencies removed and file-parser crates compiled only into servers that read files) |

**What it is.** The guard (documented_counts.rs) fails only when a workspace.dependencies entry is used by no member. It cannot see a member that declares a dependency it never uses. A scripted scan (declared dep name vs word match in the crate's .rs files, src and tests) finds: tracing-subscriber in tn-ckan-server and tn-ins-client (normal [dependencies], zero `tracing_subscriber` uses; tracing_subscriber is used only by tn-observability and tn-cache), and tracing in tn-tabular (zero `tracing` uses in crates/tn-tabular). Commands: python scan over crates/*/Cargo.toml + grep -rn tracing crates/tn-tabular -> no output. Library crates thus advertise subscriber/formatter dependence they do not have, and make dependency-matrix claims untrue by construction.

**Why it matters.** Dead dependencies widen the feature-unification surface and mislead anyone reasoning about which crate owns logging setup; the existing guard gives false assurance that unused deps are policed.

**Remediation.** Delete the three lines; extend the guard to every member manifest (or run cargo-machete/udeps in CI) so per-crate unused dependencies fail the suite.

---

<a id="td-093"></a>

### TD-093 — No load, performance, concurrency or multi-tenant tests

| Field | Value |
|---|---|
| Type | test |
| Impact, risk, effort | 4, 3, 4 |
| Priority score | 14 |
| Locations | `tests/conformance/tests/remote_lifecycle.rs:194` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | #43 (closed; says TESTING-STRATEGY implies load coverage that does not exist) — gap persists |
| GitHub issue | (issue pending: Offline concurrency, soak and multi-token tests exercise the servers under parallel callers) |

**What it is.** Only byte budgets and a few deadline tests exist. No concurrent-client test, no soak, no latency regression, no multi-token/tenant test for remote mode.

**Why it matters.** The remote server will see concurrent agent clients; regressions would first appear in production.

**Remediation.** Add a small concurrent-client test over remote_lifecycle's harness and a criterion/benchmark job.

---

<a id="td-094"></a>

### TD-094 — Hostile third-party bytes are parsed in the same process that serves every remote caller; an allocation failure or long parse takes all sessions down

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 4, 3, 4 |
| Priority score | 14 |
| Locations | `crates/tn-mcp-common/src/blocking.rs:21-33`, `crates/tn-tabular/src/parse.rs`, `crates/tn-tabular/src/pdf.rs`, `crates/tn-http/src/allowlist.rs:81-90` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #68 owner decision on process isolation; [CR-010](code-review.md#cr-010), [CR-007](code-review.md#cr-007), [CR-006](code-review.md#cr-006), [TD-121](tech-debt-register.md#td-121) |
| GitHub issue | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process) |

**What it is.** blocking.rs states that an abort (stack overflow, failed allocation) is not contained and that only a separate process would contain it. Combined with the allowlist reaching municipal and orphaned domains ([CR-113](code-review.md#cr-113)), the edge's single shared process ([CR-042](code-review.md#cr-042)) and the open [CR-010](code-review.md#cr-010)/[CR-007](code-review.md#cr-007)/[CR-006](code-review.md#cr-006) inputs, one crafted file or one XML document ends every session. The deny.toml ttf-parser exception adds an unmaintained parser to the same path.

**Why it matters.** A stateless remote server that is meant to be shared should not lose all clients to one 1-2 KB payload from a host the family does not control.

**Remediation.** Run the format parsers in a short-lived child process or with an enforced address-space limit (setrlimit) and a hard wall-clock kill; cap recursion depth in the INS XML walk; fix the three open memory findings.

---

<a id="td-095"></a>

### TD-095 — No source-adapter trait or source registry: each family is wired by hand and a new portal touches 15+ places

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 4, 3, 4 |
| Priority score | 14 |
| Locations | `crates/tn-ckan-server/src/profile.rs:21-43`, `crates/tn-http/src/allowlist.rs:67-85`, `crates/tn-http/src/rate.rs:241-330`, `crates/tn-http/src/tls.rs:183-223`, `crates/tn-http/src/retry.rs:60-76`, `tests/conformance/src/lib.rs:155-188`, `servers/tn-ins-mcp/src/main.rs:16-40` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place) |

**What it is.** Four families (CKAN, INS, Interior, Environment) share only the envelope, dispatch and transport entry point in tn-mcp-common and tn-mcp-remote; there is no trait for 'a source' (search, fetch, health, profile) and no registry. Counting a new CKAN portal by grepping an existing host (catalogue-data.transport.tn): it appears in 22 .rs, .toml and .yml files, including tn-http allowlist.rs, rate.rs, retry.rs, tls.rs, client.rs, mcp.rs, tn-ckan-client capabilities/client/mcp.rs, tn-ckan-server profile.rs, registry.rs, catalog.rs, resources/transport.toml, the drift workflow and tests/conformance/src/drift.rs. A new non-CKAN family needs a new server struct, its own envelope helper, to_failure and note_cleaning, a main.rs, a hand-added entry in tests/conformance/src/lib.rs surfaces(), and golden-file and documented-count updates. Table-driven parts are the HTTP per-host tables and PortalProfile; the tool list is 100% hand-written #[tool] methods (no dynamic registration, by design).

**Why it matters.** Time-to-add-a-portal and the risk of an incomplete wiring (a host allowed but not rate-profiled, a server missing from surfaces() so the cross-server conformance suite never sees it) bound how fast the family can grow.

**Remediation.** Define a small SourceAdapter-style contract (id, hosts, tls/rate/retry profile, health probe, search/fetch for deep research) that tn-http tables and the conformance surfaces() are generated from, and add a guard that every servers/* binary appears in surfaces(). Design-level; not urgent while there are four families.

---

<a id="td-096"></a>

### TD-096 — Governorates have no stable code; names are joined by an ad-hoc key and published as free text

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 4 |
| Priority score | 12 |
| Locations | `crates/tn-html-crawl/src/divisions.rs:87-118`, `crates/tn-html-crawl/src/divisions.rs:546-566` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-24 (still present) |
| GitHub issue | (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results) |

**What it is.** Governorate/GovernorateRow carry name and spellings but no code, so output cannot be joined to INS regions, CKAN spatial fields or taxi governorates except by string matching. The join key (fold, ASCII alphanumerics) is Latin-only; one misspelling is hard-coded.

**Why it matters.** Cross-portal answers about a governorate are only as good as string matching.

**Remediation.** Add a committed gazetteer with codes (the shared tn_mcp_common::governorate table is a start) and emit `code` per governorate.

---

<a id="td-097"></a>

### TD-097 — Observations are never cached, so every page and every empty-result diagnosis re-fetches from a slow, fragile portal

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 3, 4 |
| Priority score | 12 |
| Locations | `crates/tn-ins-client/src/server.rs:853-911` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window) |

**What it is.** By policy (policy.rs:185-187, MCP-03) GetData is not cached. Paging through a 9,774-value answer at 500 per page re-downloads and re-parses the whole response (up to 32 MiB) for each page, spending 2 rps budget and a parse slot, and offset paging has no snapshot token: if the portal revises data between pages, pages can repeat or skip values. One tool call can issue up to six sequential requests with a 180 s timeout and default five attempts, and no tool-level deadline was found in this unit.

**Why it matters.** Slow, rate-sensitive upstream; a model paging an answer multiplies load and latency and may stitch inconsistent pages.

**Remediation.** Add a short in-memory cache of parsed series keyed by the request (seconds to minutes, bounded by bytes) with the age reported, or return a continuation token; add an overall per-call deadline.

---

<a id="td-098"></a>

### TD-098 — catalog.rs and rows.rs are oversized multi-purpose modules

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-ckan-server/src/catalog.rs:1-1971`, `crates/tn-ckan-server/src/rows.rs:1-1721` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN server and CKAN client modules split along their concerns without behaviour change) |

**What it is.** catalog.rs holds search, URL builders, resource summarising, harvest provenance and a measured-hosts table; rows.rs holds DataStore queries, file reads, PDFs, download clients and cache construction. Roughly half of each file is tests/comments.

**Why it matters.** Slows review and makes cross-cutting fixes (like TOOL-03) miss a copy.

**Remediation.** Split harvest/ORPHANED_HOSTS and the download client into their own modules.

---

<a id="td-099"></a>

### TD-099 — Cache refresh continues after the request is cancelled

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-cache/src/cache.rs:595`, `crates/tn-ckan-server/src/rows.rs:461` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |

**What it is.** get_or_refresh spawns the download/parse, so cancelling an MCP call does not abort a 32 MiB fetch and parse; PDFs have no single-flight, so repeated calls fan out downloads.

**Why it matters.** Hostile or slow resources can keep workers busy after callers leave.

**Remediation.** Add cooperative cancellation or a bounded concurrency limit for downloads/parses.

---

<a id="td-100"></a>

### TD-100 — Search recall for Arabic spelling variants is not extended

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-ckan-server/src/catalog.rs:244`, `crates/tn-mcp-common/src/text.rs:72` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms) |

**What it is.** Accent variants are expanded only for a table of Latin catalogue words; fold() normalises Arabic variants (hamza, ta marbuta, digits) but the query sent to CKAN is not folded or expanded, so أريانة and اريانة find different datasets.

**Why it matters.** Arabic-language users get silent recall loss that looks like 'no data'.

**Remediation.** Expand Arabic variants in the same fq mechanism and report them in spellings_searched.

---

<a id="td-101"></a>

### TD-101 — Capabilities are detected once at connect and never refreshed on a live client

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-ckan-client/src/client.rs:112-117`, `crates/tn-ckan-client/src/capabilities.rs:59-63` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Long-running CKAN clients refresh detected portal capabilities instead of keeping the connect-time list) |

**What it is.** A CkanClient keeps the Capabilities from its connect-time status_show for its lifetime. openculture changed major version within four months, so a long-running server can keep gating datastore_search or dcat_page on an outdated extension list; only portals that failed to connect are re-probed (client doc, registry out of scope).

**Why it matters.** Portal upgrades are real in this family; stale gating produces confident but wrong 'unsupported' answers until restart.

**Remediation.** Re-run status_show on a long interval or on the first Unsupported/404, and swap the Capabilities atomically.

---

<a id="td-102"></a>

### TD-102 — Disk entries have no schema version, integrity check or size limit

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-cache/src/disk.rs:165-220`, `crates/tn-cache/src/entry.rs:100-115` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |

**What it is.** A persisted file is deserialised straight into StoredEntry<T>; a compatible-but-semantically-changed T (new serde default) decodes silently, and load_all reads each file whole with no cap. Entries that fail to decode are skipped, which is the only protection.

**Why it matters.** A release that changes the catalogue struct could serve defaulted fields from the old cache for up to 36 h.

**Remediation.** Add a format/type version field to the entry and a maximum file size at load; discard on mismatch.

---

<a id="td-103"></a>

### TD-103 — client.rs and tls.rs oversized with duplicated sanitisation/limiter logic

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-http/src/client.rs:1`, `crates/tn-http/src/tls.rs:468` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client and TLS modules are split by concern with one shared sanitisation and limiter path) |

**What it is.** client.rs is 1203 lines mixing client, retry loop, Retry-After date parsing, ISO date helper and excerpt sanitiser; comments narrate past bugs at length (client.rs:402-415, tls.rs:417-467), which makes the live rules harder to find.

**Why it matters.** Eases review of the one security-critical crate.

**Remediation.** Split date/Retry-After helpers and excerpt redaction into modules; move history into the changelog.

---

<a id="td-104"></a>

### TD-104 — get_interior_dataset has no row window and the 1 MiB refusal tells callers to use a `limit` it does not have

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-html-crawl/src/interieur_server.rs:1237-1270`, `crates/tn-mcp-common/src/instrument.rs:716-733` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |

**What it is.** Tables are returned whole (274 rows for one dataset). If any table serialises past 1 MiB, dispatch refuses it with 'Narrow the request - a smaller limit', but the tool has no limit/offset arguments. The size of the largest real table is not established.

**Why it matters.** A large dataset becomes unreadable with advice that cannot be followed.

**Remediation.** Add limit/offset (and table index) to get_interior_dataset or return a Truncated caveat before the budget trips.

---

<a id="td-105"></a>

### TD-105 — Division tool degrades on fetch failure but fails entirely on a shape change in one source

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-html-crawl/src/divisions.rs:289-298`, `crates/tn-html-crawl/src/interieur_server.rs:963-985` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior dataset and division tools keep hyphenated names, offer a row window and describe partial failure) |

**What it is.** The tool description says 'If one of the four source datasets does not answer, the rest are still returned'. A source that answers with a changed header makes assemble return ShapeChanged for the whole call, so the policy differs by failure type and is not described.

**Why it matters.** One redesigned dataset page takes down the other three sources' valid figures.

**Remediation.** Treat a per-source ShapeChanged as 'unavailable (shape changed)' and continue, or document that it is fatal.

---

<a id="td-106"></a>

### TD-106 — Evidence documents too long to reconcile (AUDIT 424 KB, RECON, REVERIFY)

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `docs/07-reference/AUDIT-2026-11-27.md`, `docs/07-reference/RECON-2026-08.md` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-23 |
| GitHub issue | (issue pending: Pointer stubs, duplicate limitation logs and overstated index claims removed from reference docs) |

**What it is.** Dated evidence files are large and partially superseded; no index maps their findings to current status.

**Why it matters.** Cost of onboarding and risk of acting on stale facts.

**Remediation.** Add a status index per finding and archive resolved ones.

---

<a id="td-107"></a>

### TD-107 — File-parser crates (calamine, zip, pdf-extract, lopdf) still compile into servers that never parse a PDF or workbook

| Field | Value |
|---|---|
| Type | dependency |
| Impact, risk, effort | 2, 2, 3 |
| Priority score | 12 |
| Locations | `crates/tn-html-crawl/Cargo.toml`, `crates/tn-tabular/Cargo.toml`, `Cargo.toml:97` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 2 |
| Already tracked before this review | CODE-27 (still present); [TD-107](tech-debt-register.md#td-107) |
| GitHub issue | (issue pending: Unused per-crate dependencies removed and file-parser crates compiled only into servers that read files) |

**What it is.** Re-measured on this commit: `cargo tree --locked -p tn-interieur-mcp -e normal --prefix none | sed 's/ (\*)//' | sort -u | wc -l` = 269 crates and `cargo tree -p tn-interieur-mcp -e normal | grep -E 'calamine|pdf-extract|zip '` lists calamine, zip and pdf-extract; tn-ins-mcp = 190 with calamine=0. tn-html-crawl depends on tn-tabular unconditionally (environnement XLSX), so the interieur binary inherits the parsers (and the accepted ttf-parser advisory). The ttf-parser acceptance in deny.toml and SECURITY-MODEL.md therefore applies to binaries that cannot reach it; the SBOM and advisory output include it. Also the Cargo.toml:96 comment 'pure Rust, no C toolchain' is true of pdf-extract only: the lock contains aws-lc-sys 0.47 (C build via rustls), as scripts/ci-local.sh:26 already admits.

**Why it matters.** Smaller per-binary advisory and build surface; advisories in file parsers stop appearing against servers that cannot trigger them.

**Remediation.** Feature-gate tn-tabular (workbook/pdf/delimited) and tn-html-crawl (environnement/interieur) as the prior audit proposed; qualify the 'no C toolchain' comment.

---

<a id="td-108"></a>

### TD-108 — Synchronous file I/O and a blocking std Mutex inside the async portal check callback

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 2 |
| Priority score | 12 |
| Locations | `crates/tn-ckan-server/src/runtime.rs:166-202`, `crates/tn-ckan-server/src/registry.rs:489-491` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed) |

**What it is.** `OnAvailable` is a sync `Fn`; the drift closure takes a std mutex and does Baseline::load/save (file reads and writes) on a tokio worker inside `check`. The file is small, so the cost is low, but a slow state directory (network home, full disk) blocks a worker thread for each portal on every recovery.

**Why it matters.** Keeps the async runtime free of blocking calls as portals are added.

**Remediation.** Run the callback through tokio::task::spawn_blocking, or make OnAvailable return a future.

---

<a id="td-109"></a>

### TD-109 — Selectors are compiled inside per-row loops and detail pages are re-parsed on every call

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 2, 1, 2 |
| Priority score | 12 |
| Locations | `crates/tn-html-crawl/src/interieur.rs:649-656`, `crates/tn-html-crawl/src/interieur.rs:715-717`, `crates/tn-html-crawl/src/interieur.rs:741-744`, `crates/tn-html-crawl/src/interieur_server.rs:746-750` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page) |

**What it is.** Selector::parse runs for every row (and td/th per row) of every table, and the cached raw HTML is re-parsed on each get_interior_dataset/get_administrative_divisions call (four pages per call). Work runs on the blocking pool so the async runtime is not blocked, but it competes for the two parse slots.

**Why it matters.** CPU and parse-slot contention for the division tool on a busy remote deployment.

**Remediation.** Compile selectors once per parse (or lazily static) and cache the parsed DatasetDetail alongside the HTML.

---

<a id="td-110"></a>

### TD-110 — Sanitiser truncation can split a grapheme and does not mark the cut

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 2 |
| Priority score | 12 |
| Locations | `crates/tn-mcp-security/src/budget.rs:144-163` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Sanitiser truncation respects grapheme boundaries, marks the cut and removes line and paragraph separators) |

**What it is.** Text is cut at max_text_chars Unicode scalar values; an Arabic base letter can be separated from its combining marks, and no ellipsis or marker is appended inside the string (only the changed flag). U+2028/2029 are not removed.

**Why it matters.** Truncated Arabic titles could render incorrectly or be read as complete.

**Remediation.** Cut on grapheme or at least avoid ending on a base followed by marks; append a visible marker; add a test with Arabic combining marks.

---

<a id="td-111"></a>

### TD-111 — Toolchain installs are redundant and uncached across workflows

| Field | Value |
|---|---|
| Type | infrastructure |
| Impact, risk, effort | 2, 1, 2 |
| Priority score | 12 |
| Locations | `.github/workflows/ci.yml:165-166`, `.github/workflows/fuzz.yml:45-46`, `rust-toolchain.toml:4` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-22 (partly) |
| GitHub issue | (issue pending: CI installs the Rust toolchain and fuzz tooling once per run, with caches) |

**What it is.** dtolnay/rust-toolchain@stable is installed 11 times although rust-toolchain.toml makes cargo use 1.94 (a second download), and cargo-fuzz is compiled from source in each of 6 matrix jobs; cargo-audit/cyclonedx rely on cache-on-failure tricks.

**Why it matters.** Slower, costlier runs on a plan where cost already blocked CI.

**Remediation.** Install the pinned toolchain explicitly (read channel from rust-toolchain.toml), cache or prebuild cargo-fuzz.

---

<a id="td-112"></a>

### TD-112 — CI tooling is thousands of lines of bash/awk that parse YAML and Markdown

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 3, 2, 4 |
| Priority score | 10 |
| Locations | `scripts/regenerate-inventories.sh:1-625`, `scripts/ci-local.sh:78-135`, `scripts/check-docs.sh:1-142` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Evaluate replacing the awk and bash CI parsers of YAML and Markdown with typed tooling) |

**What it is.** A 625-line generator, an awk YAML parser that knows only two workflow shapes, and 13 scripts rely on BSD-vs-GNU workarounds (BWK awk, wc padding, SIGPIPE under pipefail). Each is held by tests, but they are costly to change and macOS-specific failures recur.

**Why it matters.** Every new workflow shape or doc region risks silent mis-parse; failures already cost several CI rounds (2026-11-27).

**Remediation.** Move the generators to a small Rust xtask in the existing conformance crate, or restrict ci-local.sh to named jobs without YAML parsing.

---

<a id="td-113"></a>

### TD-113 — Pinned maps are re-parsed on every call and described by stale strings

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 1, 1 |
| Priority score | 10 |
| Locations | `crates/tn-ckan-server/src/places.rs:699`, `crates/tn-ckan-server/src/resource_map.rs:125` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page) |

**What it is.** The compiled-in TOML is parsed per request and the error text lists 5 of 8 field names; columns.rs still references resources.toml.

**Why it matters.** Minor, but the stale names mislead operators (see [CR-165](code-review.md#cr-165)).

**Remediation.** Use a OnceLock and derive the message from Field::ALL.

---

<a id="td-114"></a>

### TD-114 — Duplicated and misplaced doc comments and a dead-by-measurement NOT_FOUND branch with a very long comment

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 1, 1, 1 |
| Priority score | 10 |
| Locations | `crates/tn-ckan-client/src/models.rs:104-107`, `crates/tn-ckan-client/src/models.rs:209-210`, `crates/tn-ckan-client/src/mcp.rs:11-42`, `crates/tn-ckan-client/src/capabilities.rs:53-56` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |

**What it is.** Package::id and Resource::id carry doubled doc lines; NOT_FOUND_TYPES is documented as classifying nothing on any measurable portal yet keeps a 30-line history; StatusShow keeps error_emails_to though it is 'never surfaced' and derives Debug and Serialize.

**Why it matters.** Small readability cost in the crate every portal depends on.

**Remediation.** Remove the duplicate lines, trim the history to a pointer to live_ckan.rs, and drop or skip_serializing error_emails_to.

---

<a id="td-115"></a>

### TD-115 — Retry jitter seeded from wall-clock nanoseconds

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 1, 1 |
| Priority score | 10 |
| Locations | `crates/tn-http/src/retry.rs:228` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |

**What it is.** Jitter uses subsec nanos of the system clock rather than a PRNG; concurrent clients retrying in the same tick get correlated delays.

**Why it matters.** Minor thundering-herd risk against fragile portals.

**Remediation.** Use a thread-local PRNG.

---

<a id="td-116"></a>

### TD-116 — Misplaced and stale doc comments in the XML helper and server module

| Field | Value |
|---|---|
| Type | documentation |
| Impact, risk, effort | 1, 1, 1 |
| Priority score | 10 |
| Locations | `crates/tn-ins-client/src/xml.rs:119-121` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dead public API, misplaced rustdoc and stale doc comments removed or corrected) |

**What it is.** The doc line 'Whether a parsed document's status attribute means success.' sits above require_root instead of check_status; elements.rs:100-103 says a measurable node is 'a leaf with a unit' but the code only checks for no children; servers/tn-ins-mcp/src/main.rs:8-9 has a split inner-doc block. Small, but these docs are used as the spec of invariants.

**Why it matters.** Readers trust the comments in this crate as the specification of portal quirks.

**Remediation.** Fix the comments; keep one statement of each invariant.

---

<a id="td-117"></a>

### TD-117 — Small dead and misplaced items

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 1, 1 |
| Priority score | 10 |
| Locations | `crates/tn-mcp-common/src/error.rs:317-319`, `crates/tn-mcp-common/src/instrument.rs:380-381`, `crates/tn-mcp-common/src/text.rs:183-301`, `crates/tn-mcp-common/src/text.rs:550-554`, `crates/tn-mcp-common/src/governorates.rs:128-136` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dispatch policy and portable-schema rewriting are typed and split into focused modules) |

**What it is.** failure_content is public and unused; text.rs tests precede later items; catalogue_spellings and governorate() re-fold every entry on each call.

**Why it matters.** Noise and avoidable work on every search.

**Remediation.** Delete failure_content, precompute folded tables with OnceLock, move tests to the end.

---

<a id="td-118"></a>

### TD-118 — Insert/evict ordering between disk and memory can leave disk disagreeing with memory

| Field | Value |
|---|---|
| Type | code |
| Impact, risk, effort | 1, 2, 3 |
| Priority score | 9 |
| Locations | `crates/tn-cache/src/cache.rs:372-387`, `crates/tn-cache/src/cache.rs:499-508` |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache entries carry a schema version and size limit, and keys and writes are safe and ordered) |

**What it is.** insert_complete writes the file before taking the memory lock, and evicted files are deleted after releasing it. Two concurrent inserts of one key can leave the older value on disk, and a concurrent re-insert of a just-evicted key can have its fresh file deleted. Consequence is one extra fetch after a restart, not wrong data in memory. get_or_refresh serialises per key, so only direct insert_complete callers are exposed.

**Why it matters.** Low today; becomes visible if more caches persist or insert_complete is called outside get_or_refresh.

**Remediation.** Take the per-key gate for direct inserts, or write to disk under the memory lock's ordering counter and skip deletion when the key was re-inserted.

---

<a id="td-119"></a>

### TD-119 — pdf_guard is a hand-maintained model of two third-party libraries' memory behaviour

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 4, 4, 5 |
| Priority score | 8 |
| Locations | `crates/tn-tabular/src/pdf_guard.rs:1-95`, `crates/tn-tabular/src/pdf_guard.rs:653-677`, `Cargo.toml:97-103` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #68 (owner decision, child process) and #70 are the tracked parts; the version-pinning test is not tracked. |
| GitHub issue | (issue pending: Version-pin test ties the PDF guard's memory model to the lopdf and pdf-extract versions it was measured on) |

**What it is.** 2,866 lines mirror lopdf 0.42 and pdf-extract 0.12.1 internals (tokenizer rules, per-value byte costs, filter fallbacks, ASCII85 overflow behaviour). Correctness depends on constants measured on one date and on library versions staying fixed; it already missed pdf-extract's output size ([CR-010](code-review.md#cr-010)) and time. A lopdf/pdf-extract bump silently invalidates it, and no test pins the library versions against the model.

**Why it matters.** This is the only barrier between a hostile 1 MB portal file and an aborted server process; its maintenance cost grows with every dependency update, and the owner decision (#68) on running the parser in a child process would retire it.

**Remediation.** Decide #68: run PDF parsing in a child process under an address-space and CPU limit and shrink the guard to a cheap pre-filter; until then add a test that fails when lopdf or pdf-extract versions change so the constants are re-measured.

---

<a id="td-120"></a>

### TD-120 — Crate names and layering do not match responsibilities: protocol adapters inside 'client' and 'crawl' crates, MCP error mapping in low layers

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 4 |
| Priority score | 8 |
| Locations | `crates/tn-ins-client/src/server.rs:351-366`, `crates/tn-html-crawl/src/environnement_server.rs:176-192`, `crates/tn-http/src/mcp.rs:42-60`, `crates/tn-ckan-server/src/runtime.rs:57-124`, `crates/tn-ckan-server/Cargo.toml:11-36` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Server handler, dispatch, deep search and fetch arguments and error mapping are implemented once) |

**What it is.** Claude.md asks for protocol adapter, tool registry, domain services and infrastructure adapters as separate concerns. Actual: tn-ins-client holds the INS client plus a 1,934-line server.rs (rmcp tools, handler, error mapping); tn-html-crawl holds two unrelated MCP servers (interior and environment, the latter pulling in tn-tabular) plus the crawler; tn-ckan-server holds the registry, the 20-tool server, domain modules and the process composition root (runtime.rs: run_binary, init_tracing, drift hook), while the other three composition roots are in servers/*/main.rs. tn-http and tn-ckan-client carry a feature-gated 'mcp' module mapping errors to ToolFailure, and tn-ckan-server depends on tn-mcp-remote. ARCHITECTURE.md acknowledges the asymmetry as deliberate. No dependency cycle exists (cargo metadata: tn-mcp-security, tn-observability are leaves; clients depend only on tn-http/common/security; server crates sit above; servers/* depend on one server crate), so this is cohesion debt, not a layering violation. Production code in the largest modules is smaller than file size suggests (server.rs prod ~1,785 of 2,797 lines; the rest is inline tests).

**Why it matters.** Splitting protocol and domain would let the INS and crawl logic be reused (for example by a library consumer) without the rmcp stack, and makes the 'domain does not depend on rmcp' invariant checkable for all four families, not only CKAN.

**Remediation.** Within each server crate, separate a tools module (rmcp) from domain modules; consider renaming tn-html-crawl to reflect two ministry servers. Low priority.

---

<a id="td-121"></a>

### TD-121 — Abandoned parses hold parse slots forever; two hostile files starve all parsing

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 3, 4, 5 |
| Priority score | 7 |
| Locations | `crates/tn-mcp-common/src/blocking.rs:47-155` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | KNOWN-LIMITATIONS.md:243-247; #68 |
| GitHub issue | (issue pending: A parse that outlives its caller no longer silently holds a parse slot) |

**What it is.** A thread cannot be cancelled; an abandoned parse keeps its permit until it ends. Two non-terminating parses (pdf-extract can run minutes) make every later parse fail after 30 s until restart; there is no metric for held slots.

**Why it matters.** Parsing spreadsheets/PDFs is the feature that reaches most of the catalogue; a single hostile file can disable it for a server.

**Remediation.** Isolate parsing in a child process (owner decision #68) or expose held-slot count as a metric and alert.

---

<a id="td-122"></a>

### TD-122 — Design-level observation (confirmed absent): no query engine, no cross-source join, no tenancy/identity/entitlement/metering

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 3, 5 |
| Priority score | 5 |
| Locations | `crates/tn-ckan-server/src/rows.rs:1-60`, `crates/tn-mcp-remote/src/auth.rs:1-40`, `docs/01-program/TRANSPORTS.md:78`, `crates/tn-observability/src/metrics.rs:1-40` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine) |

**What it is.** Query engine: row access is per-resource filtering and paging in rows.rs and per-cube windows in tn-ins-client observations.rs; grep -rniE 'QueryPlan|query engine' crates servers returns 0 files and no code joins two sources. Identity/tenancy: one shared bearer token (TN_MCP_TOKEN / TN_MCP_TOKEN_FILE) or an explicitly acknowledged public mode; grep for tenant matches one file (docs only, TRANSPORTS.md:78: 'Multi-tenant isolation: Not attempted', the cache design forbids it); grep for api_key/ApiKey/client_id: 0 code files. Entitlements, metering, quota and billing: grep -rniE 'entitlement|metering|quota|billing' crates servers returns 0 files. Metrics (tn-observability) are per process and per tool, not per caller. See [TD-058](tech-debt-register.md#td-058) for the security view and [TD-055](tech-debt-register.md#td-055) for documentation.

**Why it matters.** Anyone planning a hosted or multi-customer offering needs to know none of identity, quotas or per-caller accounting exists below the transport.

**Remediation.** None recommended here; record the absence in docs/01-program so a hosting decision starts from the fact.

---

<a id="td-123"></a>

### TD-123 — Design-level observation (confirmed absent): no canonical cross-source data model and no entity resolution

| Field | Value |
|---|---|
| Type | architecture |
| Impact, risk, effort | 2, 2, 5 |
| Priority score | 4 |
| Locations | `crates/tn-mcp-common/src/id.rs:81-90`, `crates/tn-mcp-common/src/governorates.rs:1-30`, `crates/tn-ckan-server/src/catalog.rs:168`, `crates/tn-ins-client/src/server.rs:60-130`, `crates/tn-html-crawl/src/interieur_server.rs:218-245` |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first) |

**What it is.** Each family returns its own typed shapes (DatasetSummary, CubeSummary/IndicatorMatch, InteriorDataset, WorkbookSummary) wrapped in the shared ResultEnvelope; there is no shared Dataset/Indicator/Place/Organisation type or trait. The only cross-source identifier is DocumentId (portal-qualified id for search/fetch, DocumentKind = Dataset|Resource|Sheet|Cube). Evidence of absence: grep -rniE 'entity.resolution|canonical' crates servers --include=*.rs finds only path canonicalisation and an ASCII85 comment; the nearest thing is governorates.rs (207 lines) whose names are joined by a hand-written key (see [TD-096](tech-debt-register.md#td-096)). The domain modules reuse the wire types (JsonSchema derives on domain structs: 50 derives across tn-ckan-server), so internal model and public contract are the same types. Not a recommendation to build one; a fact for the architecture record.

**Why it matters.** Establishes that any cross-source question (the same governorate, organisation or indicator across INS, interior and CKAN) is answered by the model, not by the server.

**Remediation.** None recommended; record in the architecture doc as an explicit non-goal or future decision.

---

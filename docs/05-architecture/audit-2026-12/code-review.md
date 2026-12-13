# Code review: whole repository

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Review of 2026-12-11 at commit `ce34489`, covering every crate, binary, test suite, script, workflow and document. Each finding was written by a reviewer who read the code and then re-checked by a second, adversarial reviewer; findings the second reviewer refuted are not listed. Index: [README](README.md).

## Code Review: tn-gov-data-mcp at `ce34489`

### Summary

This review covers the whole Rust workspace at the audit commit: the library crates under `crates/`, the server binaries under `servers/`, the conformance suite in `tests/conformance/`, the fuzz targets, the release and CI scripts and workflows, and the documentation set. The workspace was split into thirteen subsystems plus five cross-cutting topics. One analyst reviewed each part and an independent verifier then re-opened the cited code and either confirmed each finding, marked it plausible, or refuted it.

**Verdicts.** CONFIRMED means the verifier reproduced the defect from the code, a test or a command. PLAUSIBLE means the reasoning holds and the code agrees, but the verifier could not reproduce the failure end to end, often because the Tunisian portals are unreachable from the audit environment. UNVERIFIED would mean no verdict was recorded; none remain. Three refuted findings were removed and three duplicates merged.

**Counts.** 177 findings remain: 0 critical, 10 high, 53 medium and 114 low. 152 are confirmed and 25 are plausible. By kind: 71 correctness, 36 documentation drift, 22 test gaps, 20 security, 14 maintainability and 14 performance.

**Overall picture.** Security is strong at the boundaries (allowlisted outbound HTTP, constant-time token checks, sanitised portal text) but two hostile-input paths remain: file parsers can be driven to very large memory use by small files, and one XML walk can abort the process. Correctness problems are mostly silent partial results, where a tool returns a plausible answer without saying something was dropped or old. Performance findings concern uncached repeat work and unbounded fan-out, not hot loops. Maintainability findings are mainly oversized modules, copied server boilerplate, and documents that have drifted from the code. Four of the ten high-severity findings are in release engineering, which has never been run end to end, four are in the spreadsheet, CSV and PDF readers of `tn-tabular`, one is in the statistics XML reader and one is in deep search.

Findings kept: 177 (0 critical, 10 high, 53 medium, 114 low). Refuted on verification and dropped: 3. Merged as duplicates: 3. Every finding listed was checked by a second reviewer.

| Verdict of the second reviewer | Meaning |
|---|---|
| CONFIRMED | Reproduced or traced to the cited lines. |
| PLAUSIBLE | Consistent with the code, not fully demonstrated. |

### Critical Issues

Severity critical and high.

| # | File | Line | Issue | Severity |
|---|---|---|---|---|
| [CR-001](#cr-001) | `.github/workflows/release.yml` | 135–138 | Release verification has no cargo-audit/cargo-deny gate and runs cargo without --locked | high |
| [CR-002](#cr-002) | `.github/workflows/release.yml` | 218–221 | On a publishing dispatch the sbom job checks out the default branch, so the attested SBOM can describe main, not the tag | high |
| [CR-003](#cr-003) | `.github/workflows/tag.yml` | 81–83 | tag.yml pushes with GITHUB_TOKEN, which does not start release.yml; RELEASE.md says it does | high |
| [CR-004](#cr-004) | `Dockerfile` | 9–27 | Release image is FROM scratch with no CA bundle; TLS clients cannot be built inside it | high |
| [CR-005](#cr-005) | `crates/tn-ckan-server/src/server.rs` | 1161–1202 | Deep-research `search` returns an empty, successful result when every portal failed | high |
| [CR-006](#cr-006) | `crates/tn-ins-client/src/elements.rs` | 110–123 | Unbounded element nesting in GetDimensionElements aborts the whole process (recursive walk/drop, no depth cap) | high |
| [CR-007](#cr-007) | `crates/tn-tabular/src/parse.rs` | 264–285 | A 1.2 MB XLS takes 7.7 GB: shared strings are copied per cell by calamine at open, again by worksheet_range, and again by read_first_sheet with no text budget | high |
| [CR-008](#cr-008) | `crates/tn-tabular/src/parse.rs` | 421–600 | XLSX merged cells are not expanded: rows under a merged label cell come back with a null label and cannot be attributed | high |
| [CR-009](#cr-009) | `crates/tn-tabular/src/parse.rs` | 664–672 | A semicolon-delimited CSV with decimal commas is returned as a garbled table with header confidence High and no caveat | high |
| [CR-010](#cr-010) | `crates/tn-tabular/src/pdf.rs` | 278–297 | A 1 KB PDF passes pdf_guard and makes pdf-extract write gigabytes of text: ToUnicode destinations are not charged per glyph shown | high |

### Suggestions

Severity medium and low.

| # | File | Line | Suggestion | Category |
|---|---|---|---|---|
| [CR-011](#cr-011) | `.github/workflows/ci.yml` | 137–154 | ci.yml 'references' job rejects every Dependabot commit, so each dependency PR will be red | correctness (medium) |
| [CR-012](#cr-012) | `.github/workflows/fuzz.yml` | 42 | Every GitHub Action is referenced by mutable tag or branch, including in jobs with id-token/attestations/packages write | security (medium) |
| [CR-013](#cr-013) | `.github/workflows/release.yml` | 360–455 | publish and image are independent; image and :latest can ship while the Release fails (and attestations may be impossible on a private repo) | maintainability (medium) |
| [CR-014](#cr-014) | `crates/tn-cache/src/cache.rs` | 540–650 | A stale complete value is served only after the refresh has failed, so a degraded portal makes every post-TTL read wait out the whole retry window | performance (medium) |
| [CR-015](#cr-015) | `crates/tn-cache/src/cache.rs` | 566–600 | Expensive failures are never remembered: an oversize or too-slow file is re-downloaded and re-parsed on every call, and abandoned parses keep the only two slots | performance (medium) |
| [CR-016](#cr-016) | `crates/tn-cache/src/entry.rs` | 46–131 | A fresh cache hit up to 12-24 h old is stamped as retrieved now, in the interior, environment and INS servers (and CKAN file reads) | correctness (medium) |
| [CR-017](#cr-017) | `crates/tn-ckan-client/src/client.rs` | 203–516 | No offline test of the client call path, local projection, dcat_page or null handling | test-gap (medium) |
| [CR-018](#cr-018) | `crates/tn-ckan-server/src/climate.rs` | 530–539 | Fan-out tools issue N uncached requests per call with unbounded join_all and no single-flight, so identical concurrent calls multiply upstream load | performance (medium) |
| [CR-019](#cr-019) | `crates/tn-ckan-server/src/places.rs` | 338–363 | Places rows dropped by the mapper (no name, bad coordinates, outside the box) are not counted or reported | correctness (medium) |
| [CR-020](#cr-020) | `crates/tn-ckan-server/src/places.rs` | 480–590 | No offline test reaches the partial-failure and caveat branches of list_stations, find_in_on, find_tables or find_lines | test-gap (medium) |
| [CR-021](#cr-021) | `crates/tn-ckan-server/src/rows.rs` | 223–228 | Columns whose names contain C1 control characters cannot be addressed by name | correctness (medium) |
| [CR-022](#cr-022) | `crates/tn-ckan-server/src/rows.rs` | 341–343 | query_tabular_dataset still tells the model that nothing here can read a PDF | correctness (medium) |
| [CR-023](#cr-023) | `crates/tn-ckan-server/src/rows.rs` | 398–468 | Every page of a file read, and every read when a portal is degraded, starts with an uncached resource_show that sits in front of the cache | performance (medium) |
| [CR-024](#cr-024) | `crates/tn-ckan-server/src/rows.rs` | 462–470 | Downloaded file bytes are held in memory before a parse slot is granted, so the 2-slot semaphore does not bound memory | performance (medium) |
| [CR-025](#cr-025) | `crates/tn-ckan-server/src/server.rs` | 1000–1047 | `get_resource_schema` reports a failed `datastore_search` as 'this resource exposes no column schema' | correctness (medium) |
| [CR-026](#cr-026) | `crates/tn-ckan-server/src/server.rs` | 1147–1202 | Deep `search` truncates to the first 10 datasets per portal and concatenates portals, with no total, offset or truncation signal | correctness (medium) |
| [CR-027](#cr-027) | `crates/tn-ckan-server/src/server.rs` | 1161–1175 | A healthy portal is declared 'stopped answering' when `search` calls queue behind this process's own rate limiter | correctness (medium) |
| [CR-028](#cr-028) | `crates/tn-ckan-server/src/server.rs` | 1321–1376 | `fetch` advertises resource ids it then refuses: PDF and other non-tabular resources are listed as fetchable | correctness (medium) |
| [CR-029](#cr-029) | `crates/tn-ckan-server/src/server.rs` | 1881–1898 | No test covers the failure paths of `search`, `fetch` and `get_resource_schema`; one test's name claims coverage it does not have | test-gap (medium) |
| [CR-030](#cr-030) | `crates/tn-html-crawl/src/divisions.rs` | 625–646 | Division join has only a lower bound on rows: an extra row such as 'Total' becomes a 25th governorate and doubles the totals with no error | correctness (medium) |
| [CR-031](#cr-031) | `crates/tn-html-crawl/src/environnement_server.rs` | 546–583 | Environment `fetch` returns only the first 50 rows with no truncation or paging signal | correctness (medium) |
| [CR-032](#cr-032) | `crates/tn-html-crawl/src/interieur.rs` | 739–765 | Row-spanned governorate cell is not expanded: 250 of 274 rows of the imada/delegation table lose their governorate and shift left | correctness (medium) |
| [CR-033](#cr-033) | `crates/tn-html-crawl/src/interieur_server.rs` | 326–331 | Generic `search` on the interior server advertises Arabic but matches only French titles and silently returns nothing | correctness (medium) |
| [CR-034](#cr-034) | `crates/tn-html-crawl/src/interieur_server.rs` | 652–696 | Interior server emits no drift signal or incomplete-refresh record when its markup changes; only the environment server does | maintainability (medium) |
| [CR-035](#cr-035) | `crates/tn-html-crawl/src/interieur_server.rs` | 1210–1232 | Failed Arabic fallback is reported as 'Arabic page carries nothing either. Both were read.' | correctness (medium) |
| [CR-036](#cr-036) | `crates/tn-http/src/client.rs` | 417–470 | A tool call's worst-case latency is far above any client timeout and, for INS, above the tool deadline; there is no overall retry budget | performance (medium) |
| [CR-037](#cr-037) | `crates/tn-http/src/tls.rs` | 495–498 | Redirect hop cap and non-redirect 3xx responses are returned as successful bodies | correctness (medium) |
| [CR-038](#cr-038) | `crates/tn-ins-client/src/catalogue.rs` | 271–278 | Entity references in catalogue descriptions are silently dropped, gluing words together | correctness (medium) |
| [CR-039](#cr-039) | `crates/tn-ins-client/src/server.rs` | 898–934 | A requested indicator that returns nothing is silently absent when others return data | correctness (medium) |
| [CR-040](#cr-040) | `crates/tn-ins-client/src/server.rs` | 945–964 | Label lookup does an O(tree) allocating walk per observation per dimension, on the async worker | performance (medium) |
| [CR-041](#cr-041) | `crates/tn-mcp-common/src/text.rs` | 138–176 | fold() does not strip combining marks, so decomposed (NFD) accents never match | correctness (medium) |
| [CR-042](#cr-042) | `crates/tn-mcp-remote/src/serve.rs` | 467–474 | The edge rate limiter is one global bucket charged for every authenticated /mcp request, so one caller (anyone, in public mode) can starve all others without touching a portal | security (medium) |
| [CR-043](#cr-043) | `crates/tn-mcp-remote/src/slow.rs` | 60–76 | Request-body timeout limits idle gaps, not total time: a trickling client can hold a connection slot indefinitely | security (medium) |
| [CR-044](#cr-044) | `crates/tn-observability/src/drift.rs` | 297–313 | Drift baseline is shared by all CKAN binaries with only an in-process mutex and a fixed temp filename | correctness (medium) |
| [CR-045](#cr-045) | `crates/tn-observability/src/drift.rs` | 321–329 | Drift is reported once, then absorbed into the baseline, so a missed log line makes the degraded state permanent and silent | correctness (medium) |
| [CR-046](#cr-046) | `crates/tn-tabular/src/parse.rs` | 437–440 | A hidden or very-hidden sheet is returned as the workbook's default sheet with no caveat | correctness (medium) |
| [CR-047](#cr-047) | `crates/tn-tabular/src/parse.rs` | 618–646 | Impossible Excel date serials are rendered as plausible clamped dates (9999-12-31, 1899-12-31) | correctness (medium) |
| [CR-048](#cr-048) | `crates/tn-tabular/src/parse.rs` | 648–657 | Cell values are cut at 32 KiB with no flag, so a CSV with one unbalanced quote loses every later row and still reports truncated=false | correctness (medium) |
| [CR-049](#cr-049) | `crates/tn-tabular/src/parse.rs` | 748–773 | Any non-UTF-8 CSV is decoded as Windows-1252 with no signal: Windows-1256 Arabic comes back as Latin mojibake under header confidence High | correctness (medium) |
| [CR-050](#cr-050) | `crates/tn-tabular/src/parse.rs` | 874–890 | A header row made of year labels is classed as data: column names are lost and the header comes back as a data row | correctness (medium) |
| [CR-051](#cr-051) | `crates/tn-tabular/src/pdf.rs` | 278–297 | Page count makes PDF reading super-quadratic: a 1.2 MB, 8,000-page PDF takes 28 s, nearly the 30 s deadline, and ignores the requested window | performance (medium) |
| [CR-052](#cr-052) | `crates/tn-tabular/src/pdf_guard.rs` | 1551–1572 | pdf_guard's own /Length resolution is quadratic and outside its work allowance: a 4 MB PDF spends 42 s in scan_raw before any parser runs | performance (medium) |
| [CR-053](#cr-053) | `crates/tn-tabular/src/table.rs` | 47–262 | Inferred column types and Cell::as_f64 misjudge numbers: '1,234' is Float 1.234, '01' Integer, '1E3' codes Float, 'NaN'/'inf' Float | correctness (medium) |
| [CR-054](#cr-054) | `deny.toml` | 5 | Lockfile pins yanked serde 1.0.229; both cargo-deny and cargo-audit --deny warnings fail | security (medium) |
| [CR-055](#cr-055) | `docs/04-ops-reference/KNOWN-LIMITATIONS.md` | 157–169 | Docs say INS dimension ids are never tool arguments; get_ins_observations takes a filters map | doc-drift (medium) |
| [CR-056](#cr-056) | `docs/04-ops-reference/OBSERVABILITY.md` | 139–146 | Three of six documented drift signals are never emitted | doc-drift (medium) |
| [CR-057](#cr-057) | `examples/hosted/env.example` | 43 | examples/hosted/env.example ships a placeholder TN_MCP_TOKEN that the server accepts as strong | security (medium) |
| [CR-058](#cr-058) | `fuzz/Cargo.toml` | 24–26 | fuzz/Cargo.lock resolves independently: fuzzing runs different dependency versions than the shipped lock and is not scanned or updated | correctness (medium) |
| [CR-059](#cr-059) | `tests/conformance/tests/derived_docs_refusal.rs` | 46–72 | derived_docs_refusal creates a directory in the source tree with no cleanup guard | maintainability (medium) |
| [CR-060](#cr-060) | `tests/conformance/tests/read_only.rs` | 60–174 | `read_only.rs` write guard is a string-literal grep | test-gap (medium) |
| [CR-061](#cr-061) | `tests/conformance/tests/remote_lifecycle.rs` | 194–223 | Remote mode has no wrong-token, Origin/Host, rate-limit or concurrency test | test-gap (medium) |
| [CR-062](#cr-062) | `tests/conformance/tests/sanitisation_behaviour.rs` | 329–434 | Behavioural sanitisation sweep covers only hidden characters and required arguments | test-gap (medium) |
| [CR-063](#cr-063) | `tests/conformance/tests/single_portal.rs` | 65–167 | Single-portal binaries are tested for names only; protocol, schema, annotation and sanitisation suites cover four servers | test-gap (medium) |
| [CR-064](#cr-064) | `.github/dependabot.yml` | 31–37 | Dependabot proposes bumping the MSRV toolchain pin dtolnay/rust-toolchain@1.89 to @1.120 | maintainability (low) |
| [CR-065](#cr-065) | `.github/workflows/ci.yml` | 72–76 | The curl-without-verification guard misses combined short flags | security (low) |
| [CR-066](#cr-066) | `.github/workflows/release.yml` | 126 | Step outputs and tag names are spliced into run: scripts; the hygiene test checks only inputs.* | security (low) |
| [CR-067](#cr-067) | `README.md` | 88–89 | README claims every tool is exercised against live portals while transport is down | doc-drift (low) |
| [CR-068](#cr-068) | `README.md` | 235–237 | Docs promise 'portal fallback' and answering 'from a sibling'; the code only suggests another portal in an error message | doc-drift (low) |
| [CR-069](#cr-069) | `README.md` | 663–664 | README says every tool returns the envelope, but search and fetch deliberately do not | doc-drift (low) |
| [CR-070](#cr-070) | `README.md` | 915 | README omits the filters argument of get_ins_observations | doc-drift (low) |
| [CR-071](#cr-071) | `README.md` | 1341–1343 | Data licence statement is unsupported by fixtures | doc-drift (low) |
| [CR-072](#cr-072) | `SECURITY.md` | 40–48 | SECURITY.md describes only the Sectigo pin and promises fixes for a release that does not exist | doc-drift (low) |
| [CR-073](#cr-073) | `crates/tn-cache/src/cache.rs` | 316–337 | Expired entries are skipped at open but their files are never deleted | maintainability (low) |
| [CR-074](#cr-074) | `crates/tn-cache/src/cache.rs` | 565–613 | get_or_refresh has no deadline: a hung refresh blocks every caller of that key, including ones that could be served stale | performance (low) |
| [CR-075](#cr-075) | `crates/tn-cache/src/clock.rs` | 27–36 | A clock at or before the epoch makes cache entries never expire, contrary to the code comment and docs | correctness (low) |
| [CR-076](#cr-076) | `crates/tn-ckan-client/src/capabilities.rs` | 159–168 | Capability and model tests rely on a stale openculture 2.5.3 fixture; the 2.11.7 shape is untested | test-gap (low) |
| [CR-077](#cr-077) | `crates/tn-ckan-client/src/mcp.rs` | 83–88 | Unsupported errors always tell the model to fall back to package_search, and the distinct message is garbled | correctness (low) |
| [CR-078](#cr-078) | `crates/tn-ckan-client/src/models.rs` | 103–240 | One null in a non-Option field fails the whole package_search / package_show / resource_show response | correctness (low) |
| [CR-079](#cr-079) | `crates/tn-ckan-server/src/agri.rs` | 417–432 | Agri tools fetch 25 schemas per call whatever `limit` is, and re-pull up to 1,000 datasets on every page | performance (low) |
| [CR-080](#cr-080) | `crates/tn-ckan-server/src/catalog.rs` | 180–186 | title_ar/notes_ar are surfaced as 'Arabic' although portals fill them with French | correctness (low) |
| [CR-081](#cr-081) | `crates/tn-ckan-server/src/catalog.rs` | 323–338 | Coverage caveat depends on args.portal, not the profile passed to search() | maintainability (low) |
| [CR-082](#cr-082) | `crates/tn-ckan-server/src/climate.rs` | 399–415 | Climate station index reads at most 100 datasets and never says if it was cut | correctness (low) |
| [CR-083](#cr-083) | `crates/tn-ckan-server/src/climate.rs` | 581–597 | Trailing 'Z' on from/to is accepted and discarded, so a UTC bound is compared as portal-local time | correctness (low) |
| [CR-084](#cr-084) | `crates/tn-ckan-server/src/climate.rs` | 778–791 | unparseable_values counts rows outside the requested window and the caveat's denominator is the unfiltered page | correctness (low) |
| [CR-085](#cr-085) | `crates/tn-ckan-server/src/columns.rs` | 141–254 | Name resolver can pick a count column spelled `Nonbre_`, and a file-name column | correctness (low) |
| [CR-086](#cr-086) | `crates/tn-ckan-server/src/places.rs` | 274–308 | parse_dms silently shifts components when a degree/minute/second part is empty or unparseable | correctness (low) |
| [CR-087](#cr-087) | `crates/tn-ckan-server/src/places.rs` | 391–401 | near_latitude/near_longitude/within_km ranges exist only in the JSON schema; within_km without a point is silently ignored | correctness (low) |
| [CR-088](#cr-088) | `crates/tn-ckan-server/src/places.rs` | 480–590 | Places tools re-read every pinned resource, sequentially and uncached, on every call and every page | performance (low) |
| [CR-089](#cr-089) | `crates/tn-ckan-server/src/rows.rs` | 202–794 | No offline test for the row query, file read, PDF read or format resolution paths | test-gap (low) |
| [CR-090](#cr-090) | `crates/tn-ckan-server/src/rows.rs` | 254–264 | Offset past the end returns an empty page with no error or caveat | correctness (low) |
| [CR-091](#cr-091) | `crates/tn-ckan-server/src/rows.rs` | 336–342 | query_tabular_dataset points at read_tabular_resource for files on hosts known to be dead | correctness (low) |
| [CR-092](#cr-092) | `crates/tn-ckan-server/src/rows.rs` | 402–407 | An empty-string format hides a usable mimetype, so readable files are refused | correctness (low) |
| [CR-093](#cr-093) | `crates/tn-ckan-server/src/runtime.rs` | 58–70 | Pinned-intermediate expiry signal exists only on the CKAN binaries, though tn-interieur-mcp also depends on the pinned certificate | correctness (low) |
| [CR-094](#cr-094) | `crates/tn-ckan-server/src/server.rs` | 57–67 | A portal refused by TN_REFUSE_PLAINTEXT is reported with fields whose documented meaning is 'will be re-checked' and 'first check still running' | doc-drift (low) |
| [CR-095](#cr-095) | `crates/tn-ckan-server/src/server.rs` | 363–368 | Docs and tool descriptions give taxi and culture figures that the code does not deliver | doc-drift (low) |
| [CR-096](#cr-096) | `crates/tn-ckan-server/src/server.rs` | 893–896 | Arguments are validated after the portal lookup, so a malformed id waits ten seconds and is reported as a portal outage | correctness (low) |
| [CR-097](#cr-097) | `crates/tn-ckan-server/src/server.rs` | 1292–1353 | `fetch` presents a harvested copy as the dataset itself: the harvest caveat exists only on `get_dataset_metadata` | correctness (low) |
| [CR-098](#cr-098) | `crates/tn-ckan-server/src/server.rs` | 1543–1569 | On the single-portal binaries the advertised `portal` argument still says 'Defaults to `data-gov-tn`' and lists four portals | doc-drift (low) |
| [CR-099](#cr-099) | `crates/tn-ckan-server/src/server.rs` | 1636–1647 | `title_ar` is documented and described as the Arabic title, but real portal records carry the French title there | doc-drift (low) |
| [CR-100](#cr-100) | `crates/tn-ckan-server/src/taxi.rs` | 240–258 | find_taxi_lines governorate filter silently drops resources whose title names no governorate (Djerba, Ben Guerdane) | correctness (low) |
| [CR-101](#cr-101) | `crates/tn-ckan-server/src/taxi.rs` | 273–330 | taxi resources_read counts attempted resources and column-less resources are skipped without a trace | maintainability (low) |
| [CR-102](#cr-102) | `crates/tn-ckan-server/tests/common/mod.rs` | 16–47 | All twelve live suites are cfg-gated, #[ignore]d and return green when the portal is unreachable | test-gap (low) |
| [CR-103](#cr-103) | `crates/tn-ckan-server/tests/resource_liveness_live.rs` | 447–456 | resource_liveness_live probes arbitrary portal-listed URLs with a default-redirect reqwest client and no allowlist | security (low) |
| [CR-104](#cr-104) | `crates/tn-html-crawl/src/environnement.rs` | 136–141 | Discovery accepts .xls links but every workbook is parsed as XLSX | correctness (low) |
| [CR-105](#cr-105) | `crates/tn-html-crawl/src/environnement_server.rs` | 268–279 | Workbook URLs scraped from the page are returned to the model unsanitised under a comment claiming they are allowlist-validated; they are not | security (low) |
| [CR-106](#cr-106) | `crates/tn-html-crawl/src/interieur.rs` | 214–216 | is_soft_404 is a bare substring test for '/pages/' over the whole document | correctness (low) |
| [CR-107](#cr-107) | `crates/tn-html-crawl/src/interieur.rs` | 503–515 | DataTable::header_is_uncertain is documented as 'row zero looks like data' but only means 'no rows remain' | doc-drift (low) |
| [CR-108](#cr-108) | `crates/tn-html-crawl/src/interieur_server.rs` | 652–696 | Crawled index is neither de-duplicated nor reconciled with the stated total; a 60-page cap truncates unreported; total_in_catalogue is not 'as the portal states it' | correctness (low) |
| [CR-109](#cr-109) | `crates/tn-html-crawl/src/interieur_server.rs` | 723–752 | A soft-404 page is cached for 24 h although the error docs say it is never cached | correctness (low) |
| [CR-110](#cr-110) | `crates/tn-html-crawl/src/interieur_server.rs` | 819–851 | Offset beyond the end returns an empty page instead of being refused, unlike the shared paging convention | correctness (low) |
| [CR-111](#cr-111) | `crates/tn-html-crawl/tests/interieur_live.rs` | 12 | All of crates/tn-html-crawl/tests/ is live-gated and ignored, and the offline suite leaves the highest-risk branches untested | test-gap (low) |
| [CR-112](#cr-112) | `crates/tn-http/assets/tuntrust-services-ca.pem` | 57–68 | Vendored TunTrust asset header cites a nonexistent test and misstates scope | doc-drift (low) |
| [CR-113](#cr-113) | `crates/tn-http/src/allowlist.rs` | 81–90 | Third-party-controlled and dead domains stay on the HTTPS allowlist with the public-CA trust profile, so a portal-listed https URL to them is fetched and parsed | security (low) |
| [CR-114](#cr-114) | `crates/tn-http/src/client.rs` | 215–241 | Retry and request-timeout passed by callers are silently replaced by for_host | correctness (low) |
| [CR-115](#cr-115) | `crates/tn-http/src/client.rs` | 304–311 | JSON response bodies up to 32 MiB are deserialised on the async worker, outside the blocking helper | performance (low) |
| [CR-116](#cr-116) | `crates/tn-http/src/rate.rs` | 255–260 | Rate-profile comments cite a run-1 environnement measurement that is not in the repository | doc-drift (low) |
| [CR-117](#cr-117) | `crates/tn-http/src/tls.rs` | 540–549 | HTTP proxy environment variables bypass the DNS public-address guard | security (low) |
| [CR-118](#cr-118) | `crates/tn-http/tests/portal_characterisation.rs` | 851–867 | Characterisation 'concurrency 24' rung never has more than 20 requests in flight | correctness (low) |
| [CR-119](#cr-119) | `crates/tn-http/tests/rate_evidence.rs` | 181–207 | rate_evidence guard compares requests-per-second with a concurrency figure | test-gap (low) |
| [CR-120](#cr-120) | `crates/tn-http/tests/tuntrust_chain.rs` | 74–95 | tuntrust_chain 'holds no middlebox certificate' test checks only two strings | test-gap (low) |
| [CR-121](#cr-121) | `crates/tn-ins-client/src/elements.rs` | 74–76 | Attribution line prints the dictionary timestamp as 'updated dd/mm/yyyy' next to figures with no format or meaning | correctness (low) |
| [CR-122](#cr-122) | `crates/tn-ins-client/src/elements.rs` | 105–107 | `measurable` and 'Source: not stated by the portal' are indicator concepts applied to region search hits | correctness (low) |
| [CR-123](#cr-123) | `crates/tn-ins-client/src/lib.rs` | 68–69 | Crate docs claim the observation type is unconstructable without attribution and that there are four tools | doc-drift (low) |
| [CR-124](#cr-124) | `crates/tn-ins-client/src/observations.rs` | 375–433 | Monthly data path is unverified end to end: no fixture, borders parsed as integers, tool accepts year bounds only | test-gap (low) |
| [CR-125](#cr-125) | `crates/tn-ins-client/src/server.rs` | 474–486 | TN_INS_CACHE_DIR is documented as persisting the 2.3 MB indicator dictionary; only the catalogue is persisted | doc-drift (low) |
| [CR-126](#cr-126) | `crates/tn-ins-client/src/server.rs` | 621–642 | search_ins_indicators sends any dimension id upstream and an empty answer may be cached | maintainability (low) |
| [CR-127](#cr-127) | `crates/tn-ins-client/src/server.rs` | 872–896 | Response is never checked against the constraints sent, and stratification detection exempts exactly the constrained dimensions | correctness (low) |
| [CR-128](#cr-128) | `crates/tn-ins-client/src/xml.rs` | 33–42 | DTD refusal only inspects the first max(prolog, 256) bytes, so a DOCTYPE after a long comment is accepted | security (low) |
| [CR-129](#cr-129) | `crates/tn-mcp-common/src/discovery.rs` | 129–166 | Caveats rendered into fetch metadata bypass the hidden-character scrub | security (low) |
| [CR-130](#cr-130) | `crates/tn-mcp-common/src/envelope.rs` | 231–241 | page() returns a non-advancing next_offset when limit is 0 | maintainability (low) |
| [CR-131](#cr-131) | `crates/tn-mcp-common/src/error.rs` | 245–248 | Failure messages are silently truncated at 4000 characters with no marker | correctness (low) |
| [CR-132](#cr-132) | `crates/tn-mcp-common/src/governorates.rs` | 59–60 | governorates.rs comment about official codes does not match the table | doc-drift (low) |
| [CR-133](#cr-133) | `crates/tn-mcp-common/src/governorates.rs` | 64–89 | Shared governorate table does not know the interior ministry's published spelling 'Tatouine' | correctness (low) |
| [CR-134](#cr-134) | `crates/tn-mcp-common/src/id.rs` | 144–151 | DocumentId::new accepts any portal string, so a server can emit an id its own fetch cannot read; failures are swallowed | correctness (low) |
| [CR-135](#cr-135) | `crates/tn-mcp-common/src/instrument.rs` | 126–325 | Dispatch internals have no in-crate test for the heartbeat, deadline, panic and cancellation arms | test-gap (low) |
| [CR-136](#cr-136) | `crates/tn-mcp-common/src/instrument.rs` | 269–273 | Progress heartbeat write is awaited inside the select arm with no bound | performance (low) |
| [CR-137](#cr-137) | `crates/tn-mcp-common/src/instrument.rs` | 558–575 | Clamped-limit notes are lost for results that are not envelopes | maintainability (low) |
| [CR-138](#cr-138) | `crates/tn-mcp-common/src/instrument.rs` | 692–791 | Budget-exceeded message reports the counting stop point as the result size | correctness (low) |
| [CR-139](#cr-139) | `crates/tn-mcp-common/src/portable.rs` | 261–298 | portable::simplify has no cycle guard for recursive $ref | maintainability (low) |
| [CR-140](#cr-140) | `crates/tn-mcp-remote/src/config.rs` | 15–20 | Several messages and docs contradict the code (no way to disable auth; Public only constructible via public(); stdio-only metrics; README log default) | doc-drift (low) |
| [CR-141](#cr-141) | `crates/tn-mcp-remote/src/config.rs` | 506–522 | Zero or nonsensical numeric settings are silently coerced or accepted while the error text promises positive integers | correctness (low) |
| [CR-142](#cr-142) | `crates/tn-mcp-remote/src/config.rs` | 930–936 | TN_MCP_TRANSPORT is not trimmed, so a stray space silently selects stdio in a container | correctness (low) |
| [CR-143](#cr-143) | `crates/tn-mcp-remote/src/serve.rs` | 309–318 | Accept loop retries failed accepts immediately with no back-off | correctness (low) |
| [CR-144](#cr-144) | `crates/tn-mcp-remote/src/serve.rs` | 455–474 | Authentication failures are unthrottled and logged at WARN without the peer address | security (low) |
| [CR-145](#cr-145) | `crates/tn-mcp-remote/tests/edge.rs` | 1–30 | Graceful drain, accept errors, body trickling and config edge cases have no test | test-gap (low) |
| [CR-146](#cr-146) | `crates/tn-tabular/src/format.rs` | 55–62 | TSV, XLSM, a workbook with hidden/unreadable sheets and any non-UTF-8-non-1252 CSV have no test or fuzz coverage | test-gap (low) |
| [CR-147](#cr-147) | `crates/tn-tabular/src/mcp.rs` | 63–67 | Model-facing error and crate docs say PDFs cannot be read by this server, but read_pdf_resource reads them | doc-drift (low) |
| [CR-148](#cr-148) | `crates/tn-tabular/src/parse.rs` | 354–357 | A sheet that fails to open is skipped silently: the next sheet is presented as 'the first with rows', and a named sheet is reported as empty | correctness (low) |
| [CR-149](#cr-149) | `crates/tn-tabular/src/parse.rs` | 565–571 | Integer-valued XLSX numbers are returned as Float, so years and counts serialise as 2011.0 and the column is typed float | correctness (low) |
| [CR-150](#cr-150) | `crates/tn-tabular/src/parse.rs` | 748–776 | The CP850 repair in fold() is unreachable through the CSV decoder: a DOS-codepage export decodes to symbols, not to U+0082/U+008A | correctness (low) |
| [CR-151](#cr-151) | `deny.toml` | 56–67 | deny.toml says 'no copyleft' but allows MPL-2.0, which four dependencies use | doc-drift (low) |
| [CR-152](#cr-152) | `docs/01-program/ARCHITECTURE.md` | 78–92 | ARCHITECTURE.md states properties of the layering that the code no longer matches (rmcp reference count, 'never a branch copied into a server') | doc-drift (low) |
| [CR-153](#cr-153) | `docs/01-program/COMPATIBILITY.md` | 332 | COMPATIBILITY claims only tn-ins-mcp caches across calls | doc-drift (low) |
| [CR-154](#cr-154) | `docs/01-program/TESTING-STRATEGY.md` | 17–21 | TESTING-STRATEGY says remote mode has per-client rate caps; the edge limiter is a single global bucket that counts HTTP requests | doc-drift (low) |
| [CR-155](#cr-155) | `docs/02-server-specs/MCP-01-data-gov-tn.md` | 255 | Specs and setup guide say 'fourteen' env variables; code and README have 18 | doc-drift (low) |
| [CR-156](#cr-156) | `docs/02-server-specs/MCP-02-agridata-tn-2.md` | 244–245 | Server specs describe caches and guards that do not exist | doc-drift (low) |
| [CR-157](#cr-157) | `docs/04-ops-reference/DEPLOYMENT.md` | 154–157 | DEPLOYMENT states 2-4 rps per portal; rate profile is 5/10/2 | doc-drift (low) |
| [CR-158](#cr-158) | `docs/04-ops-reference/ENDPOINT-REFERENCE.md` | 77 | ENDPOINT-REFERENCE says search is one request; a format filter makes two | doc-drift (low) |
| [CR-159](#cr-159) | `docs/04-ops-reference/ENDPOINT-REFERENCE.md` | 108–126 | ENDPOINT-REFERENCE says agridata and transport rate limits are unmeasured | doc-drift (low) |
| [CR-160](#cr-160) | `docs/04-ops-reference/OPERATIONS.md` | 28 | OPERATIONS.md contradicts CONTRIBUTING on fix scope | doc-drift (low) |
| [CR-161](#cr-161) | `docs/04-ops-reference/RELEASE.md` | 236–240 | RELEASE runbook uses the weaker verification commands CONTRIBUTING says were fixed | doc-drift (low) |
| [CR-162](#cr-162) | `docs/05-architecture/dependency-matrix.md` | 97–98 | dependency-matrix still claims tn-mcp-common is the only crate that names rmcp | doc-drift (low) |
| [CR-163](#cr-163) | `docs/05-architecture/repo-architecture.md` | 116–120 | Binary line counts and image base are wrong in architecture docs | doc-drift (low) |
| [CR-164](#cr-164) | `docs/06-runbooks/smoke-tests.md` | 16–18 | Runbooks tell operators to fetch a CA intermediate over plain HTTP into /tmp with no hash check | security (low) |
| [CR-165](#cr-165) | `docs/06-runbooks/startup.md` | 24–26 | The startup runbook lists checks the CKAN servers do not perform: resource maps 'validated at startup' and a local smoke query | doc-drift (low) |
| [CR-166](#cr-166) | `docs/07-reference/RECON-2026-08.md` | 571 | Stale UNKNOWN and portal count in the declared source of truth | doc-drift (low) |
| [CR-167](#cr-167) | `examples/README.md` | 13–16 | Release archives ship examples/README.md saying no release has been published | doc-drift (low) |
| [CR-168](#cr-168) | `fuzz/fuzz_targets/ins_xml.rs` | 1–8 | Fuzz target covers two of the four INS parsers | test-gap (low) |
| [CR-169](#cr-169) | `scripts/survey-portal.sh` | 131 | survey-portal.sh hard-codes the survey date, so regenerated fixtures carry a false date | correctness (low) |
| [CR-170](#cr-170) | `tests/conformance/tests/documented_counts.rs` | 274–356 | Prose-policing tests make documentation edits fail the build | maintainability (low) |
| [CR-171](#cr-171) | `tests/conformance/tests/documented_counts.rs` | 1424–1544 | Superseded-figure bans apply to the whole tree by file basename | maintainability (low) |
| [CR-172](#cr-172) | `tests/conformance/tests/instrumentation.rs` | 361–480 | Time-based assertions in instrumentation.rs can flake under load | test-gap (low) |
| [CR-173](#cr-173) | `tests/conformance/tests/live_gating.rs` | 155–170 | live_gating guard matches only the bare `#[test]` and `#[tokio::test]` lines | test-gap (low) |
| [CR-174](#cr-174) | `tests/conformance/tests/paging.rs` | 85–95 | Hard-coded counts make every tool addition a multi-file edit and some assertions contradict their comments | maintainability (low) |
| [CR-175](#cr-175) | `tests/conformance/tests/revisit_triggers.rs` | 139–162 | revisit_triggers accepts any well-formed `manual, checked YYYY-MM-DD` date, however old | correctness (low) |
| [CR-176](#cr-176) | `tests/conformance/tests/sanitisation.rs` | 444–500 | Sanitisation ledger passes a tool if any listed module mentions `Sanitiser` | test-gap (low) |
| [CR-177](#cr-177) | `tests/conformance/tests/workflow_hygiene.rs` | 176–188 | No test guards several release-engineering contracts | test-gap (low) |

### What Looks Good

- Startup and portal-check state are robust: a server answers `initialize` and `tools/list` before any portal does, proven against the real binary behind a blackhole proxy in `servers/tn-opendata-mcp/tests/first_response.rs`, and portal check claims are atomic with a drop guard in `crates/tn-ckan-server/src/registry.rs`.
- Outbound HTTP is centrally guarded: redirect hops are checked against the allowlist, port and https-to-http downgrade before the next request is sent, proven on real sockets in `crates/tn-http/tests/redirect_allowlist.rs`; non-public resolved addresses are filtered in `crates/tn-http/src/resolve.rs`.
- Error handling is decided once: `crates/tn-mcp-common/src/error.rs` separates protocol errors from tool errors, sanitises every message and suggestion, and carries structured fields in metadata; a table-driven test sits beside it.
- Every tool call is wrapped with panic capture, a deadline, client cancellation and a progress heartbeat in `crates/tn-mcp-common/src/instrument.rs`, and the conformance test `tests/conformance/tests/instrumentation.rs` proves the budget, deadline, panic and cancel behaviour end to end.
- The cache is single-flight per key, shares refresh failures with waiting callers, runs refreshes detached so a cancelled caller does not restart a download, and evicts by expiry then age under a byte budget (`crates/tn-cache/src/cache.rs`, tested in `crates/tn-cache/tests/cache.rs`).
- Hostile-input handling in the file parsers is deliberate: zip entries are expanded into a counting sink under a running budget (`crates/tn-tabular/src/parse.rs`, pinned by the test `an_archive_that_lies_about_its_size_is_refused_like_one_that_does_not` (`crates/tn-tabular/tests/ingest.rs:309`)), and 36 tests in `crates/tn-tabular/tests/pdf_hostile.rs` (counted by their test attributes) build hostile PDFs in memory and exercise the guard.
- The PDF guard documents what it models and, explicitly, what it does not bound (`crates/tn-tabular/src/pdf_guard.rs`), and fuzz setup separates dependency panics from panics in repository code (`fuzz/src/lib.rs`).
- Loss of information is surfaced rather than hidden in several places: tabular results carry separate truncation, dropped-column, header-confidence and sheet-name signals that become caveats (`crates/tn-tabular/src/table.rs`), and the INS client fails a whole batch if any indicator lacks attribution (`crates/tn-ins-client/src/observations.rs`).
- The web scraping side fails loudly on markup change: `crates/tn-html-crawl/src/harvest.rs` returns a shape-changed error below the expected link count instead of a short list, with tests for the boundary cases.
- Remote-mode authentication is conservative: tokens are compared in constant time with no early exit, short or low-variety tokens are refused, public mode needs two agreeing settings, and an empty token list never means open (`crates/tn-mcp-remote/src/auth.rs`, `crates/tn-mcp-remote/src/config.rs`).
- The hostile-text defence is table-checked: `crates/tn-mcp-security/src/hidden.rs` tests the hidden-character predicate against the whole Unicode default-ignorable table, and the conformance sweeps in `tests/conformance/tests/sanitisation_behaviour.rs` drive poisoned upstream data through every tool with assertions that guard against passing vacuously.
- The conformance suite checks its own guards: `tests/conformance/tests/live_gating.rs` and `tests/conformance/tests/read_only.rs` include sanity assertions so a guard that scans nothing fails, and `tests/conformance/tests/protocol.rs` freezes tool names and full schemas against golden files.
- Supply-chain policy is explicit and mostly clean: `deny.toml` denies yanked and unsound crates, bans openssl, native-tls and chrono, and allows one registry; bans, licences and sources pass in the recorded `cargo deny check` run, and `tests/conformance/tests/security_floors.rs` pins lockfile floors.
- Release decisions are scripted and testable: `scripts/check-release-tag.sh` is exercised by `tests/conformance/tests/release_tag.rs`, and `scripts/check-pinned-intermediate.sh` verifies the pinned trust anchors against root fingerprints and revocation lists.
- The recorded test, formatting, lint and documentation-guard runs at the audit commit all exited successfully, and the crate dependency graph is acyclic with outbound HTTP confined to `tn-http`.

### Verdict

**Verdict: Request changes.**

This is a proposal for the Technical Lead and Security Owner, not a decision. The core server code is careful and well tested, and no critical finding exists. The verdict rests on three groups of problems that a maintainer should settle before the next release is cut.

**1. The release path cannot be trusted yet.** Nothing in the project has run a release end to end, and the code review found five release-engineering defects that would each bite on the first attempt:

- [CR-003](code-review.md#cr-003): the tag workflow pushes with a token that does not start the release workflow, so the documented path ends after the tag exists.
- [CR-002](code-review.md#cr-002): on a publishing dispatch the SBOM job checks out the default branch, so the attested SBOM can describe the wrong commit.
- [CR-001](code-review.md#cr-001): release verification has no advisory gate and does not build from the lockfile.
- [CR-054](code-review.md#cr-054): the lockfile pins three yanked serde releases (`serde`, `serde_core` and `serde_derive` 1.0.229), so `cargo deny check` fails today.
- [CR-004](code-review.md#cr-004): the release image contains no CA certificate bundle, while the HTTP client reads the operating-system trust store. The application-level requirement is that the shipped binary can verify TLS; how the image supplies a trust store is an infrastructure decision outside this review.

Also relevant: GitHub Actions is not running any job at present because of an account billing block (see [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) and [TD-001](tech-debt-register.md#td-001)). Every guard, the scheduled security scan and the drift checks therefore have no verdict since the block began, and only the local script `scripts/ci-local.sh` gives one. These release findings were found by reading workflows, not by running them.

**2. Hostile input can exhaust memory or abort the process.** [CR-010](code-review.md#cr-010) (a 1 KB PDF that makes text extraction write gigabytes), [CR-007](code-review.md#cr-007) (a 1.2 MB spreadsheet that takes several gigabytes) and [CR-006](code-review.md#cr-006) (deeply nested XML aborts the whole process through recursion). Because remote mode serves many callers from one process, these are availability risks for everyone.

**3. Silent wrong or partial answers.** [CR-005](code-review.md#cr-005) (deep search returns an empty success when every portal failed), [CR-009](code-review.md#cr-009) (a semicolon-delimited CSV with decimal commas comes back as a garbled table marked high header confidence) and [CR-008](code-review.md#cr-008) (merged spreadsheet cells leave null labels). A model reading these cannot tell the answer is wrong.

Fix these first, in this order: the release-path group, the two parser memory findings and the XML nesting finding, then the three silent-answer findings. The medium and low findings can follow in the normal backlog, and the cache-age finding [CR-016](code-review.md#cr-016) is the most widespread of them (a cache hit up to a day old is reported as retrieved now). Whether to cut a release before these are fixed is a decision for the Product Owner and Technical Lead.

Plausible findings are reported but were not reproduced end to end; a maintainer should check each against the code before acting on it.

## Findings in detail

<a id="cr-001"></a>

### CR-001 — Release verification has no cargo-audit/cargo-deny gate and runs cargo without --locked

| Field | Value |
|---|---|
| Location | `.github/workflows/release.yml:135-138` |
| Category | security |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-10 / SEC-13 (AUDIT-2026-11-27); still present |
| GitHub issue | (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish) |

**What is wrong.** verify runs fmt, clippy, test and doc-test only, on ubuntu, with no security scan and no --locked, no RUSTFLAGS and no --no-fail-fast. Nothing in release.yml consults the advisory databases, so a tag ships whatever the lock holds (today: yanked serde, F01). workflow_hygiene.rs::ci_builds_from_the_lockfile reads only ci.yml, so the missing --locked is not guarded.

**How it fails.** A tag is pushed while the Security scan is red: build and publish proceed, attest and upload binaries containing a yanked or vulnerable dependency. If Cargo.lock is out of date with a manifest, verify's cargo test silently re-resolves, while package-release.sh later fails with --locked.

**Evidence.** release.yml:135-138 '- run: cargo clippy --workspace --all-targets --all-features -- -D warnings / cargo test --workspace --all-targets / --doc' (no --locked); workflow_hygiene.rs:176-188 opens only .github/workflows/ci.yml.

**Suggested fix.** Make verify call the security scan (workflow_call or inline cargo audit + pinned cargo-deny) and add --locked; extend the lockfile test to every workflow that runs cargo.

**Second reviewer.** verify runs only fmt, clippy, test, doc-test without --locked and with no audit/deny step; no workflow_call to security-scan. The hygiene test reads only ci.yml.

---

<a id="cr-002"></a>

### CR-002 — On a publishing dispatch the sbom job checks out the default branch, so the attested SBOM can describe main, not the tag

| Field | Value |
|---|---|
| Location | `.github/workflows/release.yml:218-221` |
| Category | correctness |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-08 / SEC-12 (AUDIT-2026-11-27); still present |
| GitHub issue | (issue pending: Release SBOM is generated from the tag being released, not the default branch) |

**What is wrong.** verify, build, publish and image all check out needs.verify.outputs.ref, but the sbom job's actions/checkout has no ref. On the recovery path (workflow_dispatch with publish=true) the SBOM is generated from the branch head and then attested against archives built from the tag.

**How it fails.** Dispatch release.yml with version 0.7.0 publish=true after main has moved on (new or bumped dependency). Archives are built from v0.7.0; workspace.cdx.json lists main's dependency set; the attestation binds that wrong document to the archives, and a scanner reads a false component list.

**Evidence.** release.yml:218-221 '- uses: actions/checkout@v5 with: persist-credentials: false' (no ref:), versus :168-170, :269-271, :373-375 which pass ref: ${{ needs.verify.outputs.ref }}.

**Suggested fix.** Add ref: ${{ needs.verify.outputs.ref }} to the sbom checkout; add a test that every checkout in release.yml passes the resolved ref.

**Second reviewer.** sbom job checkout (about line 218-221) has no ref, while the other checkouts pass needs.verify.outputs.ref (lines 170, 271, 375).

---

<a id="cr-003"></a>

### CR-003 — tag.yml pushes with GITHUB_TOKEN, which does not start release.yml; RELEASE.md says it does

| Field | Value |
|---|---|
| Location | `.github/workflows/tag.yml:81-83` |
| Category | correctness |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-06 (AUDIT-2026-11-27, #77); still present |
| GitHub issue | (issue pending: Creating a release tag starts the release workflow, or the runbook states the manual step) |

**What is wrong.** tag.yml's own header admits a tag pushed with the job token does not start release.yml, but the workflow has no follow-up dispatch and docs/04-ops-reference/RELEASE.md:113 still says release.yml takes over from the push. The documented release path therefore ends after the tag exists.

**How it fails.** Maintainer dispatches Tag a release for 0.7.0; the tag appears, nothing builds, no GitHub Release or image appears, and the tag cannot be moved. Someone must discover that release.yml has to be dispatched by hand with publish=true.

**Evidence.** tag.yml:19-21 'Its push uses the job's token, which by GitHub's design does not start `release.yml`'; tag.yml:81 'git push origin "v${VERSION}"'; RELEASE.md:113 'release.yml takes over from the push, exactly as it would for a tag pushed by hand'.

**Suggested fix.** Add actions: write and a final 'gh workflow run release.yml --ref v${VERSION} -f version=... -f publish=true' step, or fold tag creation into release.yml; correct RELEASE.md.

**Second reviewer.** tag.yml header says its push does not start release.yml, it ends with git push and an echo, and RELEASE.md:113 says release.yml takes over. Documented path and behaviour contradict.

---

<a id="cr-004"></a>

### CR-004 — Release image is FROM scratch with no CA bundle; TLS clients cannot be built inside it

| Field | Value |
|---|---|
| Location | `Dockerfile:9-27` |
| Category | security |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-09 / SEC-11 (AUDIT-2026-11-27); still present; also #55/#77 |
| GitHub issue | (issue pending: Release container image contains a CA trust store so TLS clients can be built in it) |

**What is wrong.** The image copies only the static binaries and LICENSE onto scratch. tn-http builds its Standard and Pinned clients with the platform verifier (rustls-platform-verifier), which reads the OS trust store, and a scratch image has none. The Dockerfile has not changed in this respect since the prior audit.

**How it fails.** docker run ghcr.io/aymenbelarbi/tn-gov-data-mcp:vX with TN_MCP_TRANSPORT=http: the server starts but portal clients that use the platform store (data.gov.tn, ins, environnement, openculture) cannot verify any chain, so every tool call fails or the client cannot be constructed. The release image job has no smoke test, so nothing fails before the image is pushed.

**Evidence.** Dockerfile:9 'FROM scratch', :27 'COPY oci/${TARGETARCH}/ /', no certificate COPY; crates/tn-http/src/tls.rs:429 '- no extra roots -> rustls_platform_verifier::Verifier::new'. Not executed (no Docker, no runner): inference from code.

**Suggested fix.** Add a CA bundle (distroless/static or a pinned certs stage copying ca-certificates.crt), and a smoke job that builds a client for every family host inside the built image before push.

**Second reviewer.** Dockerfile is FROM scratch with only binaries and LICENSE copied; no CA bundle anywhere. tn-http uses the platform verifier (tls.rs doc, reqwest rustls without webpki-roots; only a comment mentions webpki-roots as a rejected option), so no trust anchors exist inside the image. Not executed (no Docker), so the runtime failure is inferred, but every code fact is verified.

---

<a id="cr-005"></a>

### CR-005 — Deep-research `search` returns an empty, successful result when every portal failed

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1161-1202` |
| Category | correctness |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-09 (AUDIT-2026-11-27.md:552-559) asked for a PartialCoverage caveat naming a portal that timed out; concurrency and the budget were delivered, the caveat was not, and the all-portals-failed case is not mentioned there. Still present. |
| GitHub issue | (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails) |

**What is wrong.** `search` fans out to every configured portal with `each_within`, logs each portal that failed or timed out (`tracing::info!(... "search went on without a portal")`, server.rs:1167-1175) and then builds `SearchHits` from whatever answered (server.rs:1177-1202). There is no branch for the case where nothing answered, and `SearchHits` has no field for a caveat (crates/tn-mcp-common/src/discovery.rs:76-80). So when all portals are down, still connecting, refused, or reject the query, the tool answers `{"results": []}` with `isError: false` - indistinguishable from 'no dataset matches'. Every per-portal error kind is swallowed the same way (`Missed::Failed(e.to_string())`, server.rs:1518), including `invalid_arguments` and a CKAN/Solr query-syntax error for a query that `catalog::split_accented` sends verbatim (crates/tn-ckan-server/src/catalog.rs:242-251). Partial misses (some portals answered) are also invisible to the model, which the prior audit's TOOL-09 'done when' asked to be said in a caveat.

**How it fails.** A search-and-fetch-only client calls `search {"query":"eau"}` on `tn-opendata-mcp` while no portal can be reached (network outage, or the first ten seconds to five minutes after launch behind a dropping network; on `tn-transport-mcp` this was the steady state for the nine weeks the transport portal was dark). The call returns `{"results": []}`, isError=false, and the model reports that Tunisia publishes no open data about water.

**Evidence.** Reproduced with the audit-commit binary behind a loopback blackhole proxy (the technique of servers/tn-opendata-mcp/tests/first_response.rs; driven by a script written for this audit): `{"tool": "search", "args": {"query": "eau"}, "seconds": 10.7, "isError": false, "structuredContent": {"results": []}}`. Code: server.rs:1161 `let (answered, missed) = each_within(jobs, self.search_budget).await;` ... server.rs:1202 `Ok(Json(tn_mcp_common::SearchHits { results }))` with no check of `answered.is_empty()`.

**Suggested fix.** When `answered` is empty and `missed` is not, return a `ToolFailure`: `PortalUnavailable` (retryable) naming each portal and its reason, or the first non-availability error (e.g. `InvalidArguments`) when every portal returned the same argument error. For partial misses, say so in the one place the contract leaves free: append a synthetic final hit or, better, add an optional `metadata`/`_meta` caveat list to `SearchHits` (tool results may carry `_meta`), and add a test for 'all portals down' and 'one portal down'.

**Second reviewer.** server.rs:1161-1202: after each_within, results are built from `answered` only; no branch for empty answered with non-empty missed; SearchHits has only results. Missed errors (incl. invalid_arguments) are only logged.

---

<a id="cr-006"></a>

### CR-006 — Unbounded element nesting in GetDimensionElements aborts the whole process (recursive walk/drop, no depth cap)

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/elements.rs:110-123` |
| Category | security |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS dimension-element trees of any nesting depth are walked and dropped without aborting the process) |

**What is wrong.** parse_dimension_elements builds the tree with an explicit stack (elements.rs:360-441) so parsing survives any depth, but every consumer of the tree is recursive: Element::walk_into (elements.rs:116-123) is used by search, len and by_key, and dropping a deeply nested Vec<Element> recurses too. Nothing limits depth or node count; the only bound is the 32 MiB response cap. A stack overflow is a process abort, not a catchable panic, so spawn_blocking/off_the_workers containment (blocking.rs:130-143) cannot help. The traffic is plaintext HTTP (BASE_URL is http://), so an on-path attacker or a compromised portal can send it. In remote mode this kills every session of the server.

**How it fails.** A MITM answers GetDimensionElements with <Dimension Status="Success" Id="D"><Elements> followed by 20,000 nested <Element KEY="1" NAME="a"> (about 720 KB) and the matching closers. The parse returns Ok, the dimension is cached, and the next search_ins_indicators call (or the drop of the cache entry) overflows the 2 MiB worker stack: 'fatal runtime error: stack overflow, aborting'. The server process ends.

**Evidence.** Scratch reproduction (parse then DimensionElements::search inside a 2 MiB thread): depth 5000 -> 'searched 5000 / done'; depth 20000 -> "thread '<unknown>' has overflowed its stack / fatal runtime error: stack overflow, aborting"; depth 100000 -> same.

**Suggested fix.** Reject nesting deeper than a small constant (the real tree is 7 deep; 64 is generous) and a maximum node count in parse_dimension_elements, returning InsError::Malformed. Make walk/search/by_key iterative (explicit stack) and give Element a non-recursive Drop, or flatten the tree into a Vec with parent indexes. Add a hostile-depth unit test and add parse_series/parse_borders to the fuzz target.

**Second reviewer.** Recursive Element::walk_into (elements.rs:116-123) and recursive Drop with no depth cap; BASE_URL is plaintext http (client.rs:18). Release build did not overflow at depth 20000 (the report's figure is for its build) but aborts at 50000 and 100000 (1.8 MB body, far below the 32 MiB cap). Real, though needs an on-path attacker or hostile portal.

---

<a id="cr-007"></a>

### CR-007 — A 1.2 MB XLS takes 7.7 GB: shared strings are copied per cell by calamine at open, again by worksheet_range, and again by read_first_sheet with no text budget

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:264-285` |
| Category | security |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Issue #70 'Still open' (XLS per-cell copying) and #68 item 14; docs/04-ops-reference/KNOWN-LIMITATIONS.md:281-284. Still present at the audit commit; measured here. |
| GitHub issue | (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing) |

**What is wrong.** For XLS only max_cells is passed to calamine (parse.rs:268-269). calamine 0.40 clones the shared string into every LabelSst cell while it reads the sheet (calamine xls.rs:796, 1287-1304) and checks the cell limit only afterwards, on the bounding box (xls.rs:887-897). worksheet_range then deep-clones the range (xls.rs:566) and read_first_sheet copies each cell again, cut to 32 KiB, with no running byte budget (parse.rs:358-376): TextTooLarge exists only on the XLSX path (parse.rs:448-488). The parse succeeds and the multi-gigabyte table is handed to the cache. Known and documented as open (KNOWN-LIMITATIONS.md:281-284, SECURITY-MODEL.md:30, issue #70 'Still open', owner decision #68 item 14), but the two copies this crate adds, and returning the result as a success, are local and fixable.

**How it fails.** A 1,182,208-byte .xls written by xlwt (one 32,767-character string referenced by 80,000 cells in an 800x100 grid, well under max_cells) is read with IngestLimits::default(): the call returns Ok with a table of approximate_bytes 2.6 GB after peaking at 7.7 GB resident. A 3 MB file exceeds 16 GB and the process is killed; the input cap allows 64 MiB.

**Evidence.** Generator script and probe program written for this audit: `u06-probe xls in/sst_large.xls` -> `OK rows=800 cols=100 ... approximate_bytes=2623303892 / elapsed=5.289s input_bytes=1182208 VmHWM: 7696984 kB`; `in/sst_medium.xls` (323,072 bytes, 20,000 cells) -> `VmHWM: 1927348 kB`; control with 3-character strings, same grid: `VmHWM: 20672 kB`.

**Suggested fix.** Until XLS is dropped or isolated (#68 items 13-14): (1) pre-scan the BIFF workbook stream before calamine opens it, as StyleScan does for styles.xml, and refuse when LabelSst records x longest SST string exceeds max_uncompressed_bytes; (2) charge text_len per kept cell in read_first_sheet and return TextTooLarge past the budget instead of a table; (3) use worksheet_range_ref or take the range out of the workbook to avoid the second clone.

**Second reviewer.** Reproduced: a 1.18 MB XLS gives OK with approximate_bytes 2.6 GB and 7.7 GB RSS. The open-ended cell/text budget is absent on the XLS path. It is documented as a known-open item, but the result is real.

---

<a id="cr-008"></a>

### CR-008 — XLSX merged cells are not expanded: rows under a merged label cell come back with a null label and cannot be attributed

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:421-600` |
| Category | correctness |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows) |

**What is wrong.** The workbook readers (calamine data / streaming reader) return a merged range's value only in its top-left cell; all other cells of the range are empty. grep for merge handling in crates/tn-tabular finds none, and header_confidence is still High. Merged row labels (governorate over several years/indicators) are the dominant layout of Tunisian ministry and INS workbooks, and the environment ministry inventories and CKAN XLSX resources all go through this parser. The interior HTML crawl has the identical class of bug ([CR-032](code-review.md#cr-032) rowspan), so this is a family-wide gap rather than one site.

**How it fails.** Run on a workbook generated for this audit (Gouvernorat/Annee/Valeur, 'Tunis' merged over 3 rows, 'Sfax' over 2) parsed with tn_tabular::parse: header_confidence=High, rows = [Tunis,2020,10] [Null,2021,11] [Null,2022,12] [Sfax,2020,5] [Null,2021,6]. A query_tabular_dataset filter Gouvernorat=Tunis returns 1 of 3 Tunis rows and reports a complete, high-confidence answer; the other rows are unattributed.

**Evidence.** Output of the scratch program: `[Text("Tunis"), Float(2020.0), Float(10.0)]` `[Null, Float(2021.0), Float(11.0)]` `[Null, Float(2022.0), Float(12.0)]` ... `conf=High`.

**Suggested fix.** Read merged_regions (calamine worksheet_merge_cells) and copy the top-left value into the covered cells (or at least add a caveat 'merged cells present, labels not propagated' and downgrade header_confidence). Add a fixture test with a merged range.

**Second reviewer.** No merge handling exists in tn-tabular (grep 'merge' empty). I regenerated nothing: ran the existing scratch workbook (xlsx contains mergeCell A2:A4 and A5:A6, verified by unzip) through tn_tabular::parse: header_confidence=High, rows [Tunis,2020,10],[Null,2021,11],[Null,2022,12],[Sfax,2020,5],[Null,2021,6]. Labels under merged ranges are lost silently. The claim that merged labels are the 'dominant' layout of Tunisian workbooks is not evidenced, but the defect itself is real.

---

<a id="cr-009"></a>

### CR-009 — A semicolon-delimited CSV with decimal commas is returned as a garbled table with header confidence High and no caveat

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:664-672` |
| Category | correctness |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit) |

**What is wrong.** parse_delimited always splits CSV on ',' (parse.rs:665; format.rs:76-82 returns b',' for Csv). There is no delimiter detection anywhere in the workspace. French-locale spreadsheet exports use ';' as the field separator and ',' as the decimal mark, so each line is split at its decimal commas instead of its separators. detect_header then sees a one-cell textual first row and numeric fragments below it and reports High (parse.rs:915-924), so mcp::caveats emits nothing (mcp.rs:138-150). Whether portal CSVs use ';' was not established (the portals are unreachable from the audit container); the only CSV fixture is comma-delimited.

**How it fails.** Input `Gouvernorat;Population;Taux de chômage\nTunis;1056247;12,5\nSfax;955421;8,25\n` parsed as TabularFormat::Csv returns columns [`Gouvernorat;Population;Taux de chômage` (text), `column_2` (integer)] and rows [`Tunis;1056247;12`, `5`], [`Sfax;955421;8`, `25`], with header_confidence High, truncated false, needs_caveat false. A model answering 'unemployment rate in Sfax' reads 25 or 8 instead of 8,25, with nothing flagging the table as suspect.

**Evidence.** Generator script and probe program written for this audit: `u06-probe csv in/semicolon.csv` -> `OK rows=3 cols=2 truncated=false dropped_columns=false header=High ... needs_caveat=false / col "Gouvernorat;Population;Taux de chômage" Text / col "column_2" Integer / row Text("Tunis;1056247;12") | Text("5")`. `grep -rn -i 'semicolon\|sniff\|delimiter' crates/tn-tabular` finds only format.rs:74-82 and parse.rs:665-668.

**Suggested fix.** Sniff the delimiter on the first lines outside quotes (',', ';', tab, '|'): choose the one giving a consistent field count greater than one; when ',' yields one column on most lines and ';' yields several, use ';'. Record the delimiter used on TabularTable and add a caveat when it was inferred. Add fixtures for a semicolon export with decimal commas.

**Second reviewer.** Delimiter is hard-coded to ',' for CSV (parse.rs:665) and the garbled table comes back with header High and needs_caveat false. Whether real portals use ';' is unproven, as the finding says, but the behaviour is real.

---

<a id="cr-010"></a>

### CR-010 — A 1 KB PDF passes pdf_guard and makes pdf-extract write gigabytes of text: ToUnicode destinations are not charged per glyph shown

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/pdf.rs:278-297` |
| Category | security |
| Severity | high |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing) |

**What is wrong.** read_pages collects every page's text into an unbounded String (pdf.rs:286-294) and the 32 KiB per-page cut is applied only afterwards (pdf.rs:228-233). pdf_guard charges a page for its decoded content, the operations lopdf builds and a fixed per-token cost for font programs (pdf_guard.rs:2170-2205, 2602-2605), but nothing for what pdf-extract writes out. pdf-extract 0.12.1 turns each ToUnicode bfchar destination into a String of any length (lib.rs:920-950) and show_text appends that whole String for every character code drawn (lib.rs:1287-1314). Output size is therefore (codes drawn) x (destination length), and both factors are a few bytes in a Flate-compressed file. The module documentation says memory stays within the budget (pdf_guard.rs:83-85) and lists what is not bounded (pdf_guard.rs:81-94); this is not on the list, nor in issue #70's 'Still open' section or KNOWN-LIMITATIONS.md.

**How it fails.** A portal (or an on-path attacker on one of the plaintext-HTTP portals) serves a 1,151-byte PDF: one Helvetica font whose /ToUnicode maps <41> to 20,000 UTF-16 'A's, and a content stream `(AAAA... x100,000) Tj`. read_pdf_resource -> extract_pdf_pages accepts it and the process peaks at 1.96 GB resident; the call returns Ok with one 32 KiB page. Scaling the two numbers (e.g. 60,000 x 1,000,000) keeps the file near 2 KB and asks for tens of GB, which ends in an allocation failure: an abort that neither catch_unwind (pdf.rs:201) nor off_the_workers can contain, taking every session of a remote server down.

**Evidence.** Scratch reproduction (release build against the audit commit, calamine 0.40.0/lopdf 0.42.0/pdf-extract 0.12.1 from the repo's Cargo.lock): a generator script and a probe program written for this audit. `u06-probe pdf in/tounicode_amp_medium.pdf` (1,160 bytes; 2,000-char destination x 200,000 glyphs) -> `OK total_pages=1 ... VmHWM: 396052 kB`; `in/tounicode_amp_large.pdf` (1,151 bytes; 20,000 x 100,000) -> `OK total_pages=1 pages=1 truncated=false skipped=[] ... elapsed=2.609s VmHWM: 1958308 kB`; control with a 1-char destination: `VmHWM: 4968 kB`. Code: pdf.rs:286-294 `let mut text = String::new(); ... pdf_extract::output_doc_page(&doc, &mut output, page_num)`.

**Suggested fix.** Bound the output, not only the input: give pdf_extract::PlainTextOutput a writer that returns fmt::Error once a per-page cap (max_cell_bytes) and a per-document cap are reached, and treat that as a truncated page; and in check_program charge each bfchar/array destination its decoded length and refuse a destination longer than a few hundred UTF-16 units (real maps use 1-4). Add a pdf_hostile.rs test asserting bounded VmHWM for this file, proved by removing the cap.

**Second reviewer.** pdf.rs:278-297 collects text into an unbounded String and the 32 KiB cut is applied later (pdf.rs:228-233). Reproduced: a 1,160-byte PDF returns OK with 396 MB peak RSS. The 1.96 GB figure for the 1,151-byte file is the author's own run. The abort at larger scale is extrapolated but follows from the unbounded growth. KNOWN-LIMITATIONS has no ToUnicode entry.

---

<a id="cr-011"></a>

### CR-011 — ci.yml 'references' job rejects every Dependabot commit, so each dependency PR will be red

| Field | Value |
|---|---|
| Location | `.github/workflows/ci.yml:137-154` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin) |

**What is wrong.** check-commit-refs.sh requires '#NN' or '[no-issue] reason' in every non-merge commit of the PR range. Dependabot's commit messages carry neither and dependabot.yml configures no commit-message prefix, so the job fails on every Dependabot PR regardless of content. All eight currently open Dependabot PRs (#84-#91) have such messages.

**How it fails.** Runners return; Dependabot's Monday PRs each get a failing 'Commit references' check; a maintainer must amend or ignore a red check every week, which trains people to ignore red.

**Evidence.** scripts/check-commit-refs.sh:49-52 (grep '#[0-9]+' / '[no-issue]'); `gh api repos/.../pulls/{84..91}/commits` messages: none contains '#N' or '[no-issue]' (e.g. #87: 'Bump dtolnay/rust-toolchain from 1.89 to 1.120 ... Signed-off-by: dependabot[bot]').

**Suggested fix.** Skip the job for github.actor == 'dependabot[bot]' or exempt that author in the script, or set a commit-message prefix that includes '[no-issue] dependency update'; add a test.

**Second reviewer.** check-commit-refs.sh requires '#N' or '[no-issue] reason' per commit; ci.yml's references job runs on pull_request; dependabot.yml has no commit-message config; all open Dependabot PRs #84-#91 lack both.

---

<a id="cr-012"></a>

### CR-012 — Every GitHub Action is referenced by mutable tag or branch, including in jobs with id-token/attestations/packages write

| Field | Value |
|---|---|
| Location | `.github/workflows/fuzz.yml:42` |
| Category | security |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-21 / SEC-15 (AUDIT-2026-11-27, #93); still present |
| GitHub issue | (issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test) |

**What is wrong.** uses: refs are @v5, @v2, @v3, @stable and even @master (dtolnay/rust-toolchain@master). EmbarkStudios/cargo-deny-action@v2 also lets the cargo-deny version float, which is how a new yanked-crate check can turn the scan red without any commit. No test or lint enforces SHA pinning and no actionlint/zizmor job exists.

**How it fails.** A compromised or retagged third-party action runs in release.yml publish (contents, id-token, attestations write) or image (packages write) and can alter or forge the artefacts and their provenance.

**Evidence.** fuzz.yml:42 'uses: dtolnay/rust-toolchain@master'; security-scan.yml:70 'EmbarkStudios/cargo-deny-action@v2'; release.yml:296,306,451 attest actions @v2; workflow_hygiene.rs has no pinning test.

**Suggested fix.** Pin each uses: to a 40-hex SHA with a version comment (Dependabot github-actions already bumps them), pin cargo-deny, add a conformance test and a pinned zizmor/actionlint job.

**Second reviewer.** All uses: refs are tags/branches; fuzz.yml pins dtolnay/rust-toolchain@master; no SHA pins and no pinning test among workflow_hygiene.rs tests.

---

<a id="cr-013"></a>

### CR-013 — publish and image are independent; image and :latest can ship while the Release fails (and attestations may be impossible on a private repo)

| Field | Value |
|---|---|
| Location | `.github/workflows/release.yml:360-455` |
| Category | maintainability |
| Severity | medium |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-07 (AUDIT-2026-11-27, #55, #68 item 1); still present |
| GitHub issue | (issue pending: Investigate whether image and latest tags can ship while the GitHub Release fails) |

**What is wrong.** image needs [verify, build], not publish, and pushes the image tags (including :latest for a stable version) at :442-449 before attest-build-provenance at :451. If publish or the attest steps fail (attestations are unavailable to a private repository on this plan), one half of the release exists and the other does not; tags and :latest are not recoverable.

**How it fails.** Stable tag on a private repository: publish fails at actions/attest-build-provenance, no GitHub Release exists, but the image job (no dependency on publish) pushes ghcr.io/...:v0.7.0 and :latest; users pulling :latest get an unattested, unannounced build.

**Evidence.** release.yml:362 'needs: [verify, build]'; :442-449 build-push-action push: true; :451-455 attest after push; :296,306 attest steps in publish.

**Suggested fix.** Make image need publish (or gate both on one 'attestable' check), push after a smoke test, move :latest only after attestation succeeds.

**Second reviewer.** Structural claim verified: image needs [verify, build] only, pushes tags then attests. The scenario (publish failing due to private-repo attestation limits, image still shipping) is conditional on platform facts not proven here.

---

<a id="cr-014"></a>

### CR-014 — A stale complete value is served only after the refresh has failed, so a degraded portal makes every post-TTL read wait out the whole retry window

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/cache.rs:540-650` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | [CR-074](code-review.md#cr-074) (extends) |
| GitHub issue | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |

**What is wrong.** get_or_refresh returns a hit only when it is Fresh; a Stale entry (inside the grace) falls through to a refresh, and the stale value is returned only from fall_back after the refresh task ends in error (cache.rs:576-624). The refresh has no deadline of its own, so the wait is the HTTP retry window of [CR-036](code-review.md#cr-036), and every other caller for the key queues on the gate lock behind it. Because the detached task keeps the gate after a caller is cancelled, later callers inherit the wait. This extends [CR-074](code-review.md#cr-074) (no deadline on the refresh) with the ordering that makes it hurt: the data to answer immediately is in memory.

**How it fails.** The 24 h parsed-file entry for a resource expires (grace is another 24 h) and the portal serving it starts timing out. Each of 30 callers over the next minutes waits for one shared refresh of up to 5 x 60 s plus parse deadline before getting the stale table it could have had at once, and is marked Stale only afterwards.

**Evidence.** cache.rs:565-612 (Fresh check, gate lock, spawn, then `self.fall_back(key, e)` only in the Err arm at :622); no timeout around `pending.await` at cache.rs:587-600.

**Suggested fix.** Add a refresh deadline (a few seconds) after which stale-but-complete is served while the refresh continues in the background (stale-while-revalidate with a bound), keeping the single-flight task.

**Second reviewer.** get_or_refresh returns only non-stale hits (cache.rs:550-551); stale is returned only from fall_back after the refresh task ends in Err (:622, :626-640); no timeout around the task await. Behaviour is a deliberate design (rows.rs comment says stale served only when refresh fails) so this is a latency trade-off, not a bug; wait length depends on F03.

---

<a id="cr-015"></a>

### CR-015 — Expensive failures are never remembered: an oversize or too-slow file is re-downloaded and re-parsed on every call, and abandoned parses keep the only two slots

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/cache.rs:566-600` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | extends [CR-007](code-review.md#cr-007)/[CR-051](code-review.md#cr-051) and blocking.rs design note (#68) |
| GitHub issue | (issue pending: Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call) |

**What is wrong.** The failure of a refresh is shared only with callers already queued on that flight (failed_since(seen), cache.rs:683-691); the next caller after it ends starts a fresh refresh. For read_tabular that means a resource that fails with ResponseTooLarge (read_capped streams the whole 32 MiB before refusing when there is no Content-Length, client.rs:620-643) or BudgetExceeded from the parse is fetched again each call. A parse that passes the 30 s deadline cannot be killed; it holds its slot until it ends (blocking.rs:23-26, 128-146). [CR-007](code-review.md#cr-007) and [CR-051](code-review.md#cr-051) show parses of 7.7 GB and 28 s on small hostile files. The two slots are process-wide and shared by every portal in the bundled server.

**How it fails.** A hostile or merely pathological XLS/PDF is published on a portal. Two calls for it start two parses; both pass the deadline and run on for tens of seconds ([CR-051](code-review.md#cr-051): 28 s; pdf_guard scan 42 s in [CR-052](code-review.md#cr-052)). During that time every parse for any portal in the process answers 'did not start within 30 s' (retryable), and each retry by the model downloads the file again and launches another zombie as soon as a slot frees.

**Evidence.** cache.rs:566-600 and :683-691 (failure shared only within one flight); blocking.rs:23-26 doc and :128-146 `let _permit = permit;` held for the real run; no negative cache in tn-cache (grep for negative/failed entries in crates/tn-cache/src finds none).

**Suggested fix.** Negative-cache terminal failures (UnsupportedResource, BudgetExceeded, ResponseTooLarge, panics) per key for a short TTL, and remember a resource id whose parse overran so it is refused without a download. Longer term the owner decision on a parser subprocess (#68) is the only real fix for uncancellable parses.

**Second reviewer.** Failure is shared only with callers queued on the flight (failed_since, cache.rs:575-581, 683-691); no negative cache in tn-cache (grep negative/Negative empty). Oversize with a Content-Length is refused before download (client.rs:608-615) but the no-Content-Length case streams up to the cap; BudgetExceeded from a parse is re-downloaded each call. Abandoned parse keeps its permit (blocking.rs:128-132). Hostile-file runtimes cited from other units not re-run.

---

<a id="cr-016"></a>

### CR-016 — A fresh cache hit up to 12-24 h old is stamped as retrieved now, in the interior, environment and INS servers (and CKAN file reads)

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/entry.rs:46-131` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 2 |
| Already tracked before this review | [CR-016](code-review.md#cr-016) (CKAN rows only) |
| GitHub issue | (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time) |

**What is wrong.** Freshness::Fresh carries no age (entry.rs:46-51 returns None for Fresh; entry.rs:120-128 returns Fresh for any age <= ttl). Every caller passes hit.freshness.stale_age() to ResultEnvelope::from_cache, which stamps retrieved_at = now whenever stale_age is None (envelope.rs:395-405). So a value cached 23 h ago inside a 24 h TTL is reported with source.retrieved_at = the current second and no Stale caveat. The same pattern is in interieur_server.rs:853-873, environnement_server.rs:560-580 and 640-655 (the fetch DocumentMetadata is built from Clock::now directly, with no age at all), and ins server.rs:1296. With TN_INS_CACHE_DIR the entry is also persisted: cached_at_unix is reloaded after a restart and the entry is again Fresh, so the retrieval time is re-stamped to the restart time. The saturating_sub in freshness() also makes a backwards clock look 'new'. [CR-016](code-review.md#cr-016) recorded this for the CKAN file path only; the defect is in the shared cache/envelope contract and affects every cached source.

**How it fails.** parsed_files and ins_catalogue presets have ttl 24 h (policy.rs). A model asks the INS catalogue at 09:00 (cached), asks again at 08:30 next day: age 23.5 h <= ttl, result is Fresh, envelope says retrieved_at = 08:30 today with no caveat, though the bytes were fetched yesterday. Same for the interior dataset list and the environment workbook inventory ('data inventory' fetch).

**Evidence.** entry.rs:46-51 `Self::Fresh => None`; entry.rs:123-128 `if age <= policy.ttl() { Some(Freshness::Fresh) }`; envelope.rs:395-405 `let Some(age) = stale_age else { return Self::for_portal(data, portal, url, unix_seconds); }`; environnement_server.rs:576-580 `tn_cache::Clock::now_unix(&tn_cache::SystemClock)` for the fetch metadata.

**Suggested fix.** Make Freshness::Fresh carry the age (Fresh{age}) and have from_cache always compute retrieved_at = now - age; add a Stale caveat only past ttl but always show the true retrieval time. Use the same in DocumentMetadata for fetch.

**Second reviewer.** Freshness::Fresh carries no age (entry.rs stale_age returns None for Fresh; freshness() returns Fresh for any age <= ttl). ResultEnvelope::from_cache falls back to for_portal(now) when stale_age is None, so a hit up to ttl old (24 h for parsed_files/ins_catalogue, 12 h crawl_index) is stamped retrieved_at=now with no caveat. Callers at interieur_server.rs:460/751/778, environnement_server.rs:396/643, ins server.rs:1246/1286, rows.rs:474 all pass stale_age(); the environment fetch DocumentMetadata uses Clock::now directly. The from_cache doc says None means 'fetched now', which is false for a cache hit. cache_freshness.rs conformance test only checks that source sites contain the read, not the value. Impact is bounded (metadata/inventory up to 24 h old, not observations; INS observations are never cached), so high is overstated.

---

<a id="cr-017"></a>

### CR-017 — No offline test of the client call path, local projection, dcat_page or null handling

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-client/src/client.rs:203-516` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |

**What is wrong.** The crate's non-live tests cover only query-parameter assembly, model fixtures and the error mapping. Envelope handling (success:false, missing result), capability gating of datastore_search/dcat_page, locally_projected (including the missing-column error and distinct refusal), and dcat_page's page clamp have no offline test in this crate; the only test of local projection is #[ignore]d and live-only. The feature that changes which data reaches the model (dropping columns client-side) is therefore unverified in CI.

**How it fails.** A refactor changes locally_projected to retain by the wrong key or to return columns for records but not page.fields; CI stays green because the only test needs live openculture over plain HTTP.

**Evidence.** live_ckan.rs:279-280 `#[ignore = ...] async fn a_column_name_containing_a_comma_is_still_projectable`; live_ckan.rs:14 `#![cfg(feature = "live-tests")]`; grep for locally_projected/'musees,sites' outside client.rs finds only the live test. CkanClient::over exists for local sockets (client.rs:157) but is used by other crates' tests, not here.

**Suggested fix.** Add a tests/ file serving canned envelopes from a local socket via CkanClient::over: success:false, success without result, comma-column projection (found and missing), distinct refusal, dcat gating, null fields (see [CR-078](code-review.md#cr-078)).

**Second reviewer.** client.rs has tests only at 653-708 and 864-934 (param assembly); mcp.rs, models.rs, capabilities.rs tests are as described. Integration tests are gated by #![cfg(feature="live-tests")] and #[ignore]. tn-ckan-server has loopback tests via CkanClient::over for success:true paths, but grep found none for success:false, dcat_page, or comma-column projection. The finding's scope is 'in this crate', which is accurate, though a little overstated as 'unverified in CI' for call() success paths covered by tn-ckan-server.

---

<a id="cr-018"></a>

### CR-018 — Fan-out tools issue N uncached requests per call with unbounded join_all and no single-flight, so identical concurrent calls multiply upstream load

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/climate.rs:530-539` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | extends [CR-088](code-review.md#cr-088) and [CR-027](code-review.md#cr-027) |
| GitHub issue | (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped) |

**What is wrong.** list_climate_stations (climate.rs:538: one package_search plus one datastore_search per station, 17 on agridata), the agridata schema inspection (agri.rs:427, up to 25), and the taxi lines tool (taxi.rs:261, up to 20) fan out with futures::join_all, all uncached, and outside the cache's single-flight (only the 7 get_or_refresh sites have it). The 'bounded by policy' comment relies on the per-host bucket, but the bucket only delays: 100 concurrent futures simply queue on until_ready with no queue limit or deadline other than the 600 s tool deadline. All these requests share one bucket with every other tool on that host.

**How it fails.** Ten concurrent list_climate_stations calls (one per client session) emit 10 x 18 = 180 requests against catalog.agridata.tn's 5 rps / burst 10 bucket, 34 s of queueing. A search that fans out to agridata in the same window waits behind them past its 20 s budget ([CR-027](code-review.md#cr-027)) and agridata is counted as silent; the identical station vocabularies are fetched 10 times.

**Evidence.** climate.rs:538 `futures::future::join_all(matches.iter().map(|(_, id)| vocabulary(client, id)))`; agri.rs:427; taxi.rs:261; client.rs:432-433 limiter wait with no bound; no Cache in climate.rs, agri.rs or taxi.rs (grep); rate.rs:307-310 agridata CONSERVATIVE_RPS. Arithmetic from those values; not run live.

**Suggested fix.** Cache these derived, slow-changing results with get_or_refresh (station vocabularies and agri schemas change at most daily), which also gives single-flight, and cap fan-out with buffer_unordered(4).

**Second reviewer.** climate.rs:538, agri.rs:427 and taxi.rs:261 use futures::future::join_all over datastore calls; none of those files uses a cache (grep). get_or_refresh is used at 7 sites elsewhere (interieur x2, environnement x2, ins x2, rows x1), none of these. Queueing arithmetic (180 requests at 5 rps) follows from rate.rs values; not run live.

---

<a id="cr-019"></a>

### CR-019 — Places rows dropped by the mapper (no name, bad coordinates, outside the box) are not counted or reported

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/places.rs:338-363` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs) |

**What is wrong.** place_from_row returns None for a missing name, an unparseable coordinate, or a point outside lat 29-38.5 / lon 6-12.5, logging only at debug. find_in_on adds nothing to the envelope for these rows, and `matched` counts only mapped rows. The module header says failure is 'reported, never absorbed' and climate.rs counts and reports its unparseable rows, but places does not. The live suite itself records that about 17% of culture rows disappear this way ('1,210 of the 1,452 pinned rows map').

**How it fails.** find_cultural_sites{} returns matched about 1,210 while the tool description (server.rs:367) and README (README.md:850) advertise 1,452 rows. A caller counting monuments in a governorate gets a number that is silently about 240 rows short, with no caveat naming how many rows were dropped or why. A portal change that breaks one coordinate column format would drop thousands of rows with the same silence.

**Evidence.** places.rs:338-363 `return None` paths; places.rs:543-547 `let Some(mut place) = place_from_row(...) else { continue; };`; tests/culture_live.rs:108-111 comment 'Measured: 1,210 of the 1,452 pinned rows map'.

**Suggested fix.** Count unmapped rows per resource (no name / no coordinates / out of bounds) in find_in_on and attach one PartialCoverage caveat with the counts, as climate.rs does for unparseable_values.

**Second reviewer.** places.rs:338-363 returns None for no name/bad coordinate/out-of-box; find_in_on (places.rs:543-547) just continues; matched counts mapped rows only; no caveat. culture_live.rs:108-111 itself records 1,210 of 1,452 map. Silent drop is real and contrasts with climate's counted unparseable rows.

---

<a id="cr-020"></a>

### CR-020 — No offline test reaches the partial-failure and caveat branches of list_stations, find_in_on, find_tables or find_lines

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/places.rs:480-590` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-11 (partly addressed: offline paging tests were added for four tools; caveat/failure paths still untested) |
| GitHub issue | (issue pending: Offline tests cover the partial-failure, caveat and row-reading branches of list, find and row tools) |

**What is wrong.** The strings for stopped-answering resources, the 20,000-row ceiling, the unusable-schema path, the climate vocabulary-failure caveat and schema-drift error, the agri 1,000-dataset ceiling and unreadable-schema caveats, and the taxi empty/unreadable/500-cap caveats occur only in source. list_climate_stations has no offline test at all. The live suites that would reach them are ignored and skip green when the portal is down.

**How it fails.** A refactor that drops the `short` caveat in places.rs, or swallows the error in climate list_stations, passes `cargo test --workspace`; the project's central failure mode (a partial answer presented as complete) would merge unnoticed.

**Evidence.** grep for 'stopped answering after', 'did not answer a vocabulary query', 'never retrieved', 'hold no rows at all', 'no longer has the climate schema' finds them only in places.rs, climate.rs, agri.rs and taxi.rs source; climate.rs tests (906-1419) never call list_stations.

**Suggested fix.** Extend the existing routing_portal helper (server.rs tests) to return an error for page 2, an oversized total, a drifted `fields` list and an erroring station; add one test per caveat, plus a taxi test for the Djerba title.

**Second reviewer.** list_climate_stations is called only from tests/climate_live.rs (grep); caveat strings such as 'stopped answering after', 'did not answer a vocabulary query', 'no longer has the climate schema', 'hold no rows at all' occur only in src (never retrieved is checked only in a live test). Slight overstatement: some caveat paths (agri dropping_tables_for_the_window_produces_a_caveat) have unit tests. Core claim holds.

---

<a id="cr-021"></a>

### CR-021 — Columns whose names contain C1 control characters cannot be addressed by name

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:223-228` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tabular row tools resolve column names and formats correctly: control characters, count columns) |

**What is wrong.** Some real DataStore column names carry CP850 bytes decoded as C1 controls (U+0082, U+008A). The sanitiser drops control characters, so the column name shown to the model no longer equals the DataStore field, and query_rows additionally refuses any filter key containing a control character. The model therefore cannot filter on, or reliably select, such a column by either spelling.

**How it fails.** On openculture resource 7fd76f03-7df9-4e4b-a645-52f8e203bfd4 the real columns are `Nombres d'activit\x82s 2023` and `Biblioth\x8aques publiques`. query_tabular_dataset returns the names as `Nombres d'activits 2023` and `Bibliothques publiques`; passing filters {"Nombres d'activits 2023": "x"} is sent upstream and fails/matches nothing, and passing the true name is rejected locally with 'is not a usable column name'.

**Evidence.** rows.rs:223 `column.chars().any(char::is_control)`; rows.rs:283 `name: clean.text(&f.id)`; tn-mcp-security/src/budget.rs `is_neutralised` = `is_hidden_format(c) || c.is_control()`; fixtures/ckan/openculture_datastore_schemas.json resource 7fd76f03... fields.

**Suggested fix.** Return the column name's escaped form (e.g. `Nombres d'activit\u0082s 2023`) and accept the same escape in filters/fields, or map cleaned names back to the originals server-side.

**Second reviewer.** Fixture openculture_datastore_schemas.json resource 7fd76f03 has field ids 'Biblioth\u008aques publiques' and 'Nombres d'activit\u0082s 2023'. rows.rs:283 passes ids through Sanitiser::text, which drops controls (budget.rs is_neutralised: c.is_control()); rows.rs:223 rejects filter keys with control chars. So the true name cannot be sent and the shown name is not the field.

---

<a id="cr-022"></a>

### CR-022 — query_tabular_dataset still tells the model that nothing here can read a PDF

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:341-343` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-03 (AUDIT-2026-11-27.md:946-949): fixed in catalog.rs only; still present in rows.rs |
| GitHub issue | (issue pending: Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals) |

**What is wrong.** The TOOL-03 fix updated catalog::access_hint to route PDFs to read_pdf_resource, but the sibling text in rows::not_queryable was left saying 'Nothing in this server can extract rows from it; check the dataset for another resource', and a unit test pins that sentence. The same stale claim is repeated in tn-tabular/src/mcp.rs:63-66 ('PDF ... cannot be parsed by this server').

**How it fails.** A model calls query_tabular_dataset on one of the national catalog's 419 PDF resources, gets outcome not_queryable with this next_step, and abandons the document instead of calling read_pdf_resource, which reads 23 of 35 sampled PDFs.

**Evidence.** rows.rs:341-343 `Some("PDF") => "This is a PDF. Nothing in this server can extract rows from it; check the dataset for another resource."`; test rows.rs:1368-1377 asserts `next_step.contains("another resource")`; contrast catalog.rs:898-901.

**Suggested fix.** Share one format-to-tool routing function between catalog::access_hint and rows::not_queryable and flip the pinning test to require read_pdf_resource.

**Second reviewer.** rows.rs:341-343 still says 'Nothing in this server can extract rows from it' and the test at rows.rs:1369-1377 pins 'another resource'. tn-tabular/src/mcp.rs:62-66 also says PDF 'cannot be parsed by this server' (though that one is an error on read_tabular_resource, so partly defensible). read_pdf exists at rows.rs:710.

---

<a id="cr-023"></a>

### CR-023 — Every page of a file read, and every read when a portal is degraded, starts with an uncached resource_show that sits in front of the cache

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:398-468` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version) |

**What is wrong.** read_tabular calls client.resource_show(resource_id) (rows.rs:398) before it consults the parsed-file cache (rows.rs:462). tn-ckan-client has no cache at all (grep of crates/tn-ckan-client/src for Cache/OnceCell finds nothing), so the cache's hit path still costs one rate-limited upstream request, and a hit is impossible while that metadata call fails. The cache key (rows.rs:424-431) is the resource id only, even though resource_show has just returned the url and last-modified data that say whether the cached bytes are still the right file. read_pdf (rows.rs:720) has the same first step and no cache behind it.

**How it fails.** A model pages through a 5,000-row CSV at 500 rows per call: 10 calls, all 10 hit the cache for the table but each makes a resource_show to the portal, spending 10 tokens from the 5 rps host bucket shared with search and downloads. When the portal's API is down (the documented flaky case) but the 24 h table is cached and inside its grace, resource_show fails with retries (up to 5 attempts) and the call errors out, so the cache's stale-grace guarantee is unreachable for exactly the outage it exists for. If the portal re-points the resource at a new file, the old parse is served as fresh for up to 24 h.

**Evidence.** rows.rs:398 `let resource = client.resource_show(resource_id).await?;` precedes rows.rs:462 `.get_or_refresh(&key, || async move {`; rows.rs:424-431 key = `tabular-{resource_id}` with no url or modified component; presets: crates/tn-cache/src/policy.rs:146 parsed_files.

**Suggested fix.** Look the cache up first by resource id and serve a fresh hit with no upstream call, resolving the resource only on a miss. If a freshness check is wanted, put url plus last_modified in the key and cache resource_show metadata briefly (minutes) in tn-ckan-client with the same get_or_refresh helper so stale metadata can serve through an outage.

**Second reviewer.** resource_show is awaited at rows.rs:398 before get_or_refresh at :462; key is tabular-{resource_id} only (:424-431); tn-ckan-client has no cache (grep empty). So every read costs an upstream call and a cache hit cannot survive a failing metadata call.

---

<a id="cr-024"></a>

### CR-024 — Downloaded file bytes are held in memory before a parse slot is granted, so the 2-slot semaphore does not bound memory

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:462-470` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-28 (the to_vec copy only; still present at parse.rs:261) |
| GitHub issue | (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot) |

**What is wrong.** The refresh closure downloads the whole file (up to DEFAULT_MAX_RESPONSE_BYTES 32 MiB, Vec grown chunk by chunk, client.rs:620-643) and only then calls off_the_workers, which waits up to 30 s for one of 2 permits (blocking.rs:116). The bytes are already resident while it waits. Inside the parse, parse.rs:261 `Cursor::new(data.to_vec())` copies them again. Nothing limits concurrent downloads: the per-host bucket limits requests per second, not bytes in flight, and the remote edge allows 512 connections and 10 rps. Each distinct resource id has its own cache gate, so single-flight does not collapse them.

**How it fails.** Ten clients each request a different 30 MiB spreadsheet within a few seconds. 10 x 30 MiB downloaded buffers are resident while 8 callers wait for the 2 parse slots, plus 2 x 30 MiB copies inside the running parses, about 360 MiB before any parsed table is built; raising the burst to the edge cap of 20 and 30 s waits gives roughly 0.6 GiB, on top of the 256 MiB cache budget. Tens of distinct large resources in one 30 s window grow RSS with no ceiling.

**Evidence.** rows.rs:462-470 download then off_the_workers; blocking.rs:116 `tokio::time::timeout(deadline, slots.acquire())`; client.rs:620-643 body accumulated in a Vec up to the cap; parse.rs:261 `Cursor::new(data.to_vec())`; serve.rs/config.rs MAX_CONNECTIONS 512 (config.rs:210) and DEFAULT_RPS 10 (config.rs:253). Extends CODE-28 (the to_vec copy) with the interaction.

**Suggested fix.** Acquire a download-plus-parse permit (or a byte-weighted semaphore) before starting the download, not after, and pass the Vec into Cursor without copying. Alternatively cap concurrent downloads per process.

**Second reviewer.** bytes from downloads.fetch (Vec up to 32 MiB, client.rs:620-643) are moved into the closure and held while off_the_workers waits up to 30 s for one of 2 permits (blocking.rs:116); parse_workbook copies via data.to_vec() (parse.rs:261). No byte or download concurrency cap; per-host limiter is a rate only. Magnitudes are arithmetic, not measured.

---

<a id="cr-025"></a>

### CR-025 — `get_resource_schema` reports a failed `datastore_search` as 'this resource exposes no column schema'

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1000-1047` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal) |

**What is wrong.** For a `datastore_active` resource the tool asks `datastore_search(resource_id, 1, 0)` for the field list. Any error from that call - a 5xx that outlasted its retries, a timeout, a rate-limit refusal - is logged with `tracing::warn!` and replaced by an empty field list (server.rs:1013-1018). The result is then a success with `has_schema: false` and the caveat 'this resource exposes no column schema, so its structure is unknown until the file itself is parsed' (server.rs:1041-1047), which states a property of the resource that was never established; the same payload still says `datastore_active: true` and 'Rows are queryable directly'. The answer is not retryable from the model's point of view, and nothing in it says the DataStore call failed.

**How it fails.** `get_resource_schema {portal:"openculture", resource_id:<a DataStore resource>}` while the portal answers `resource_show` but its DataStore answers HTTP 500 (or times out): the tool returns isError=false, `fields: []`, `has_schema: false` and the 'exposes no column schema' caveat. The model tells the user the table has no schema and falls back to downloading the file, or gives up, although the schema exists.

**Evidence.** Reproduced offline with a script written for this audit (fake portal answers datastore_search with 500 five times): `"data": {"fields": [], "has_schema": false, ... "resource": {"access": "Rows are queryable directly: use `query_tabular_dataset` with this resource_id.", "datastore_active": true ...` with caveat `"this resource exposes no column schema, so its structure is unknown until the file itself is parsed"`; the control run with a working datastore_search returns `fields: [_id:int, a:text]`, `has_schema: true`. Code: server.rs:1013-1018 `Err(e) => { tracing::warn!(resource = resource_id, error = %e, "datastore_search failed"); Vec::new() }`.

**Suggested fix.** Distinguish 'no DataStore table' from 'the DataStore call failed': on `Err`, either propagate retryable kinds (`PortalUnavailable`, `RateLimited`, upstream 5xx) as the tool error, or keep the partial answer but attach a distinct caveat naming the failure ('the DataStore did not answer; the schema is unknown, try again') and do not set the 'exposes no column schema' sentence. Add a test with a routing portal whose `datastore_search` fails.

**Second reviewer.** server.rs:1013-1018 swallows Err into Vec::new(), then has_schema false and the 'exposes no column schema' caveat at 1041-1047, while datastore_active stays true.

---

<a id="cr-026"></a>

### CR-026 — Deep `search` truncates to the first 10 datasets per portal and concatenates portals, with no total, offset or truncation signal

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1147-1202` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-23 (docs/07-reference/AUDIT-2026-11-27.md:1955-1961) covers 'unranked' and duplicates for the deep search; concurrency was fixed (TOOL-09) but ranking, dedup and the missing truncation signal are still present. |
| GitHub issue | (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails) |

**What is wrong.** `search` builds `SearchArgs` with only `query`, so `catalog::search` uses the default window of 10 (crates/tn-ckan-server/src/catalog.rs:60,564). The hits of each portal are appended in portal order (server.rs:1177-1200), national catalog first. `SearchHits` has a single `results` array documented as 'most relevant first' (crates/tn-mcp-common/src/discovery.rs:77-79) and nothing carries `total_matched`, an offset, or a flag that more exist. The typed tool reports these; the deep door drops them. Ranking across portals is simply portal order, so sector-portal hits can never outrank the first ten national-catalog hits.

**How it fails.** A deep-research client calls `search {"query":"eau"}` on tn-opendata-mcp. The national catalog has 128 matches (server.rs:38-39) but only ten come back, followed by up to ten per sector portal. The client has no offset argument and no signal of truncation, so it reports the ten as the matching datasets and never finds the other 118, and treats national-catalog hits as more relevant than agridata hits only because of portal order.

**Evidence.** server.rs:1131-1134 `catalog::SearchArgs { query: Some(query.to_owned()), ..Default::default() }`; catalog.rs:60 `const RESULTS: Window = Window::new(10, 50);`; server.rs:1202 `Ok(Json(tn_mcp_common::SearchHits { results }))`.

**Suggested fix.** Request a larger window (for example 20 per portal), interleave hits by portal rank rather than concatenating, and expose truncation in the only free-text place the contract leaves (a final synthetic hit or the id/title of a 'more results' document), or add an optional `page` argument. Document the ordering in the tool description.

**Second reviewer.** search passes only the query so catalog window defaults to 10 (catalog.rs:60); hits concatenated in portal order; SearchHits has no truncation field.

---

<a id="cr-027"></a>

### CR-027 — A healthy portal is declared 'stopped answering' when `search` calls queue behind this process's own rate limiter

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1161-1175` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal) |

**What is wrong.** `search` gives each portal job `SEARCH_BUDGET` = 20 s (server.rs:1477) and reports every job still running at the budget to `PortalRegistry::went_unanswered` (server.rs:1172-1174), which counts it exactly like a request the portal failed to answer (registry.rs:814-827 -> `Silence::unanswered`, :268-303). But the job's 20 s also covers time spent waiting in tn-http's process-wide per-host token bucket (`until_ready_with_jitter`, crates/tn-http/src/client.rs:432-433; 5 rps / burst 10 for agridata, transport and openculture, 10 rps / burst 20 for data.gov.tn, crates/tn-http/src/rate.rs:147-149 and :189-191). A job that never left this process is therefore blamed on the portal. Three such jobs expiring with no answer between them - which is what happens when a batch started together expires together - flip the portal to `Unavailable("stopped answering ...")`, drop its client (registry.rs:289-293), and every tool of every session is refused for at least `RECHECK_EVERY` = 5 minutes. The starved jobs themselves come back as empty successes (see [CR-005](code-review.md#cr-005)). `STOPPED_AFTER` 'in a row' gives no protection against concurrent expiry.

**How it fails.** More `search` calls arrive than a sector portal's 5 rps bucket passes in 20 s (about 110): e.g. 200 concurrent calls on stdio, or in remote mode a client simply using the default edge allowance (TN_MCP_RPS 10 / burst 20, crates/tn-mcp-remote/src/config.rs:253-254) for ~25 s, since each `search` costs one request per portal and three portals are limited to 5 rps. The portal answers every request it receives, yet 90 of 200 calls return `{"results": []}` and the portal is marked unavailable; the next `search_tunisian_open_data` on it fails with `portal_unavailable` for five minutes. Repeatable after every re-check.

**Evidence.** Reproduced offline with the audit-commit binary and a loopback fake portal that answers every request with HTTP 200 (a harness script written for this audit): `200 concurrent `search` calls finished in 20.0s: 110 with hits, 90 EMPTY successes, 0 errors` / `fake portal answered package_search 110 times (every request it received, HTTP 200)` / `after: {"id": "openculture", "reachability": "unavailable", "available": false, "unavailable_reason": "stopped answering: 3 requests in a row got no answer, the last was abandoned after 20 s without an answer"}` / next call: `portal_unavailable ... It is checked again every five minutes.`

**Suggested fix.** Only count a job as unanswered if a request was actually on the wire for the budget: have tn-http tell the observer when a request is sent (or expose 'time spent waiting for the limiter'), and call `went_unanswered` only when the job was past the limiter; alternatively start the budget after the permit is acquired. Also require the abandoned requests to be distinct in time (e.g. count at most one `went_unanswered` per budget window) so one expiring batch cannot be 'three in a row', and return a retryable `rate_limited`/`portal_unavailable` error instead of an empty result for jobs that were never sent.

**Second reviewer.** Mechanism is real: the 20 s timeout wraps the job including limiter wait, and went_unanswered feeds Silence::unanswered which flips the portal after STOPPED_AFTER. Reproduced. Severity high is generous: needs ~200 concurrent searches or sustained saturation; realistic trigger is narrower, so medium.

---

<a id="cr-028"></a>

### CR-028 — `fetch` advertises resource ids it then refuses: PDF and other non-tabular resources are listed as fetchable

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1321-1376` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Related to TOOL-03 (AUDIT-2026-11-27.md:942-949), which fixed the same stale 'PDFs cannot be read' claim in catalog.rs's access hint; this site (fetch routing and the tn-tabular suggestion) was not listed there and is still present. |
| GitHub issue | (issue pending: fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs) |

**What is wrong.** `fetch_dataset` renders every resource of a dataset as `- <name> (<FORMAT>) — fetch `<portal>:resource:<uuid>`` regardless of format (server.rs:1321-1343). `fetch_resource` sends every resource id to `rows::read_tabular` (server.rs:1362-1370), which refuses anything that is not XLSX/XLS/CSV/TSV before downloading (crates/tn-ckan-server/src/rows.rs:407 -> crates/tn-tabular/src/format.rs:55-65). The refusal's suggestion (crates/tn-tabular/src/mcp.rs:63-67) says 'PDF and GeoJSON resources cannot be parsed by this server', which is false for PDF - `read_pdf_resource` exists (server.rs:405-431) - and useless to a search-and-fetch-only client, the audience `fetch` exists for. The PDF reader is never reachable through `fetch`, so on that path the 419 PDF resources the profile itself counts on the national catalog (profile.rs:229) are dead ends that the document invited the model to follow.

**How it fails.** A deep-research client fetches a dataset; the returned text contains `- Rapport annuel (PDF) — fetch `openculture:resource:11111111-...``; it fetches that id and receives `unsupported_resource: format `PDF` is not supported; allowed: XLSX, XLS, CSV, TSV` with the suggestion that PDFs cannot be parsed by this server. The report's text is never read although the server can extract it.

**Evidence.** Reproduced offline with a script written for this audit: fetch of the dataset returns text ending `- Rapport annuel (PDF) — fetch `openculture:resource:11111111-2222-4333-8444-555555555555``; fetching that id returns `{"error":"unsupported_resource","message":"format `PDF` is not supported; allowed: XLSX, XLS, CSV, TSV","retryable":false,"suggestion":"Only XLSX, XLS, CSV and TSV can be read here. Check the dataset for another resource in one of those formats — PDF and GeoJSON resources cannot be parsed by this server."}`.

**Suggested fix.** In `fetch_resource`, look at the resource's format first: route PDF to `rows::read_pdf` and render its pages as the document text; for formats neither reader handles, either omit the 'fetch' invitation in `fetch_dataset` (print the download URL instead) or return a refusal whose remedy a fetch-only client can follow. Correct the tn-tabular suggestion so it names `read_pdf_resource` instead of saying PDFs cannot be parsed.

**Second reviewer.** fetch_dataset lists every resource as fetchable; fetch_resource routes to tabular reader which refuses PDF with a message saying PDFs cannot be parsed.

---

<a id="cr-029"></a>

### CR-029 — No test covers the failure paths of `search`, `fetch` and `get_resource_schema`; one test's name claims coverage it does not have

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1881-1898` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Failure paths of the search and fetch door and schema tool are tested by behaviour, not by reading source text) |

**What is wrong.** The tests in server.rs exercise the happy paths and the timing of `search` (`search_asks_every_portal_at_once_and_keeps_the_ones_that_answer`, `a_portal_that_never_answers_search_is_marked_unavailable`, both always with one answering portal). Nothing asserts what `search` returns when no portal answers or when a portal is skipped ([CR-005](code-review.md#cr-005)), nothing drives `get_resource_schema` with a failing `datastore_search` ([CR-025](code-review.md#cr-025)), and `fetch` of a resource id - the table rendering, the title fallback, the inherited caveats (server.rs:1356-1411) - is only reached by the conformance sanitisation sweep, which checks for leaked characters, not content (tests/conformance/tests/sanitisation_behaviour.rs:308-317). The `configured_portal` refusal ('this server does not front ...', server.rs:1267-1289), the non-CKAN kind refusal (server.rs:1250-1256) and the `Refused` caveat of `list_portals` (server.rs:706-717) have no assertion anywhere (`grep -rn` for their messages finds only the source). `list_portals_reports_downed_portals_as_partial_coverage` builds a registry with no portal and asserts an empty list, so its name describes behaviour it never checks (the real check is `list_portals_reports_when_each_portal_was_checked`). The only load-bearing test of `runtime::serve` is the binary-level first_response.rs; `capability_drift` and `check_pinned_certificate` (runtime.rs:166-226) have none.

**How it fails.** The three reproduced defects [CR-005](code-review.md#cr-005), [CR-027](code-review.md#cr-027) and [CR-025](code-review.md#cr-025) all pass the full suite (1,289 tests green at the audit commit). A future change that, for example, made `fetch_resource` return the wrong sheet title or drop the caveats, or broke the 'does not front' refusal so an id resolved against another portal, would also pass.

**Evidence.** `grep -rn "does not front\|refused by this deployment\|is not a kind of document" crates tests servers` -> only crates/tn-ckan-server/src/server.rs:709,1253,1283 and registry.rs (source, no test). server.rs:1886-1897: `let registry = Arc::new(PortalRegistry::connect(&[]).await); ... assert!(envelope.data.is_empty()); assert!(!envelope.is_provisional(), "nothing configured, nothing missing");`.

**Suggested fix.** Add offline tests using the existing `routing_portal`/`fake_portal` helpers: `search` with every portal down (expect a tool error), with one portal down (expect the miss to be reported), `get_resource_schema` with a 500 from `datastore_search`, `fetch` of a CSV resource and of a PDF resource, `fetch` with an id naming an unserved portal and a `cube` kind, and `list_portals` with `start_refusing(..., true)`. Rename or delete the misnamed test.

**Second reviewer.** grep finds the 'does not front', 'refused by this deployment' and 'not a kind of document' strings only in source; the misnamed test builds an empty registry and asserts an empty list; the pinned-routing test greps server.rs source with a hard-coded 9.

---

<a id="cr-030"></a>

### CR-030 — Division join has only a lower bound on rows: an extra row such as 'Total' becomes a 25th governorate and doubles the totals with no error

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/divisions.rs:625-646` |
| Category | correctness |
| Severity | medium |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Division join refuses an extra row such as a totals line instead of adding a 25th governorate) |

**What is wrong.** `counts`, `listed_delegations` and `capitals_of` keep every row whose count parses and whose name is non-empty; `enough` rejects fewer than 24 rows but never more. The spine is built from all rows of the first answering source, keys are only checked for empty/duplicate, so any additional well-formed row is accepted as a governorate. The portal does print `Total | n | n | n` rows (a separate one-row totals table on about a third of pages, interieur.rs:547-554 doc); if the ministry folds that row into the main table (a markup/content change of the kind this crate is built to notice) nothing here notices. Confidence: PLAUSIBLE, constructed from the code path, not reproduced against a live page.

**How it fails.** nombre-de-delegations-par-gouvernorat gains a row ['Total','274']. counts() returns 25 rows; the spine holds 25 keys including 'total'; delegations_counted_total = 548; total_governorates = 25; the answer carries a governorate named 'Total' with 274 delegations; imada/listed/capital sources do not join to it, so the caveat for 'unjoined' never fires because the source did join 24.

**Evidence.** divisions.rs:635-645 filter_map keeps any parsable row; :712-722 `if rows.len() < GOVERNORATES { Err }` (no upper bound); :339-376 spine insert only checks empty/duplicate keys; :474-491 totals sum all rows.

**Suggested fix.** Make `enough` exact (`!= GOVERNORATES` is a ShapeChanged), or restrict spine rows to names that resolve through tn_mcp_common::governorate/the 24 known keys and report unknown names in a caveat; add a test that appends a Total row to the recorded counted table.

**Second reviewer.** Code confirms only a lower bound: `enough` (divisions.rs:712-722) rejects rows.len() < GOVERNORATES, and counts() keeps every parsable row. A merged Total row is hypothetical (the page prints totals in a separate table); not reproduced. Reasoning is sound but depends on an unobserved markup change.

---

<a id="cr-031"></a>

### CR-031 — Environment `fetch` returns only the first 50 rows with no truncation or paging signal

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/environnement_server.rs:546-583` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation) |

**What is wrong.** fetch calls read_environment_inventory with limit None, so READ_ROWS' default of 50 applies, then renders only those rows into `text`. FetchedDocument has no next_offset/total, and the metadata caveats are copied from the envelope; the windowing itself adds no caveat (next_offset is a field of the structured result, which fetch drops). A workbook with more than 50 rows is presented as the whole document. Also only the first non-empty sheet is read.

**How it fails.** A deep-research client fetches environnement:sheet:ANGED for a sheet with 400 rows. It receives the header and 50 rows as the document text and no sign of the other 350 (`total_rows`/`next_offset` are discarded). Any counting, summing or 'does the inventory list X' answer built on it is wrong without warning.

**Evidence.** environnement_server.rs:100 `READ_ROWS: Window = Window::new(50, 500)`; :556-564 `limit: None, offset: None, sheet: None`; :566-570 renders `table.data.rows`; :577-581 metadata from `table.caveats` only. `InventoryTable.total_rows`/`next_offset` (:88-92) are not copied.

**Suggested fix.** Add a Caveat::Truncated (or PartialCoverage) to the fetch metadata when `returned < total_rows`, naming total_rows and pointing at read_environment_inventory with offset; or render up to the 500-row cap and say so.

**Second reviewer.** fetch calls read_environment_inventory with limit None (default window 50), renders only table.data.rows, and builds metadata from table.caveats; next_offset/total_rows in the envelope data are dropped and no truncation caveat is added in read_environment_inventory (:430-460 only adds tabular caveats, other_sheets, text caveats).

---

<a id="cr-032"></a>

### CR-032 — Row-spanned governorate cell is not expanded: 250 of 274 rows of the imada/delegation table lose their governorate and shift left

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur.rs:739-765` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior delegation tables keep their governorate column when the portal uses row-spanned cells) |

**What is wrong.** parse_detail_in turns each <tr> into the list of its own td/th cells and treats row 0 as the header. rowspan/colspan are not expanded. The Arabic page of secteurs-territoriaux-par-gouvernorat-et-delegation has a header of four columns (الولاية, المعتمدية, عدد المناطق, المنطقة الترابية (العمادة)) but the governorate cell has 24 rowspans, so 250 of its 275 <tr> have only three cells (counted from the fixture). get_interior_dataset returns those rows unchanged. The only signal is a generic UncertainHeader caveat saying 'columns after it may not line up', which understates what happens: the first column of 250 rows is the delegation, not the governorate, and the governorate is present only on the first row of each group.

**How it fails.** A caller asks which delegations belong to Sfax by reading the returned rows positionally against `columns`. Row ['المدينة','12','المدينة، الحفصية، ...'] is read as governorate=المدينة, delegation=12, count='المدينة، ...', imadas=absent. For 91% of this dataset's rows the governorate is not in the row at all, so any grouping by column 0 is wrong while `rectangular=false` is the only hint.

**Evidence.** Counted from fixtures/interieur-arabic-imadas-2026-08-17.html with a script: row cell counts {3: 250, 4: 25}; `rowspan` occurs 24 times (rowspan="21", "7", "8", "12"...). Code: interieur.rs:741-753 builds `grid` from per-row cells; :754 `rectangular = rows.iter().all(|r| r.len() == header.len())`; caveat text interieur_server.rs:1241-1250.

**Suggested fix.** Expand rowspan/colspan into a rectangular grid when building DataTable (repeat the spanning cell value), keeping a flag that cells were propagated; or at minimum fill the missing leading cells and say so in the caveat. Add a test on the existing Arabic fixture asserting row 2's governorate is 'تونس'.

**Second reviewer.** Reproduced from the fixture: row cell-count histogram {3:250, 4:25, 2:12} (12 are other tables) and 24 'rowspan' occurrences. parse_detail_in (interieur.rs:739-765) takes per-row td/th with no span expansion; rectangular=false is only a flag. Doc at 500-507 acknowledges 'reported rather than repaired', so it is a known limitation, but the finding's impact description is accurate.

---

<a id="cr-033"></a>

### CR-033 — Generic `search` on the interior server advertises Arabic but matches only French titles and silently returns nothing

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:326-331` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-18 (fixed for search_interior_datasets only) |
| GitHub issue | (issue pending: Interior generic search matches Arabic titles and a failed Arabic fallback is reported as a failure) |

**What is wrong.** DeepSearchArgs.query is documented as 'Words from a dataset's title, in French or Arabic: ... `السلامة المرورية`', and INSTRUCTIONS tell the model to search with an Arabic phrase. The `search` handler folds the query and matches only the French catalogue's title/category/producer (`catalogue()` = French). The Arabic index and the Arabic-title join exist only in search_interior_datasets. An Arabic query therefore matches no French row and returns `{results: []}` with no caveat. The prior audit's TOOL-18 fixed this for search_interior_datasets only.

**How it fails.** Deep-research client (can call only search/fetch) sends query 'النفاذ إلى المعلومة'. needle=fold(query) is Arabic; every French title/category/producer fails `contains`; the response is an empty results array. The client concludes the ministry has no dataset on access to information, although the French titles 'Rapport ... sur l'accès à l'information' exist.

**Evidence.** interieur_server.rs:328-331 doc `in French or Arabic`; :450 `let needle = tn_mcp_common::fold(&args.query);` :458-478 filter on `row.title`, `row.category`, `row.producer` of `self.catalogue()` (French); the Arabic path is only at :785-799 in search_interior_datasets. INSTRUCTIONS :72-74.

**Suggested fix.** In `search`, when is_arabic(query), also load catalogue_in(Arabic) and match Arabic titles by slug as search_interior_datasets does (or share the matching function); otherwise correct the argument doc and instructions. Add a test mirroring an_arabic_interior_query_finds_datasets_by_their_arabic_titles for `search`.

**Second reviewer.** search (interieur_server.rs:446-478) folds the query and matches only the French catalogue() rows; DeepSearchArgs doc (:328) and INSTRUCTIONS item 5 advertise Arabic. Arabic path exists only in search_interior_datasets (:785ff). Empty results with no caveat follow.

---

<a id="cr-034"></a>

### CR-034 — Interior server emits no drift signal or incomplete-refresh record when its markup changes; only the environment server does

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:652-696` |
| Category | maintainability |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter) |

**What is wrong.** lib.rs states the cardinal rule: a page that stops matching 'is a parsing warning and a drift signal'. The environment server emits DriftSignal::SelectorMatchedNothing and record_incomplete on ShapeChanged inside its refresh (environnement_server.rs:618-639). The interior server, whose parsing is far more fragile (listing selectors, icon-keyed strips, soft-404 marker, four division header lookups), emits nothing: not in catalogue_in, not in detail_in, not for division ShapeChanged/SoftNotFound. Operators of the interior server see no drift metric when the ministry redesigns the listing; they only see tool errors.

**How it fails.** The ministry changes `table.table tr` to a new class. parse_listing returns ShapeChanged on page 1; every search_interior_datasets call fails with UpstreamRejected 'drift signal'. metrics.snapshot() still shows no drift counter and cache_incomplete_refreshes stays 0, so a monitor built on those counters cannot tell drift from a quiet day.

**Evidence.** grep of crates/tn-html-crawl/src: DriftSignal appears only at environnement_server.rs:625; `record_incomplete` only at :634 (and tests). interieur_server.rs:652-696 maps errors with `.map_err(to_failure)` and returns.

**Suggested fix.** Factor the emit-on-ShapeChanged block used at environnement_server.rs:618-639 into a shared helper and call it from catalogue_in, detail_in and the division path (using the page URL as `page`).

**Second reviewer.** grep for DriftSignal/record_incomplete in crates/tn-html-crawl/src finds them only in environnement_server.rs (625, 634) plus test lines in interieur_server.rs (1601-1602); the interior catalogue/detail paths emit no drift signal.

---

<a id="cr-035"></a>

### CR-035 — Failed Arabic fallback is reported as 'Arabic page carries nothing either. Both were read.'

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:1210-1232` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior generic search matches Arabic titles and a failed Arabic fallback is reported as a failure) |

**What is wrong.** When a dataset's French page is the placeholder, get_interior_dataset fetches the Arabic page. Any error from that fetch (timeout, 5xx after retries, rate-limit, soft-404, NotParsed deadline) is discarded by `Err(_) => {}`, and the French result stays. The later caveat then asserts, as fact, that the Arabic page 'carries nothing either. Both were read.' The caveat is chosen only from `parsed.french_only_placeholder` and the empty tables/files of the French page, not from whether the Arabic read happened.

**How it fails.** secteurs-territoriaux-par-gouvernorat-et-delegation (French placeholder, 274 delegation rows in Arabic). The ministry site resets the connection on /ar/catalog/... (it is documented as intermittently flaky). detail_in(Arabic) returns Err, the match arm ignores it, tables and files are empty, and the tool answers success with PartialCoverage 'Arabic page ... carries nothing either. Both were read.' A model concludes the ministry holds no data for the one dataset that has per-delegation imada names: exactly the 'published data does not exist' failure the crate says it exists to prevent. Not retryable-looking, because it is a success result.

**Evidence.** interieur_server.rs:1219-1229 `Ok((arabic, ..)) if ... => {..} Ok(_) => {} Err(_) => {}`; :1315-1322 `if parsed.french_only_placeholder { PartialCoverage { detail: ..."carries nothing either. Both were read." } }`.

**Suggested fix.** Record the outcome of the Arabic attempt (Read-with-content / Read-empty / Failed(reason)). On Failed, return the error (or a caveat saying the Arabic page could not be read and may hold the data, with the failure kind); only say 'both were read' for Read-empty. Add a test with a local server that fails /ar/ requests.

**Second reviewer.** interieur_server.rs:1219-1232 has `Err(_) => {}` for the Arabic fetch; the later caveat (:1315-1322) is chosen only from parsed.french_only_placeholder with empty tables/files and asserts 'carries nothing either. Both were read.' The failure path is real. Severity high is a bit strong (needs a failed Arabic fetch for one of five datasets, after French succeeded) but the misleading 'no data exists' is the crate's stated anti-goal.

---

<a id="cr-036"></a>

### CR-036 — A tool call's worst-case latency is far above any client timeout and, for INS, above the tool deadline; there is no overall retry budget

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/client.rs:417-470` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Retries of one upstream request share an overall time budget shorter than the tool deadline) |

**What is wrong.** send_with_retry loops up to max_attempts (5, retry.rs:42) and every attempt can run to request_timeout: 60 s for the CKAN portals, 180 s for dataportal.ins.tn (rate.rs:241-244). Nothing bounds the sum. One CKAN request can take 5 x 60 s plus backoff and rate-limit waits, about 5 minutes; one INS request 5 x 180 s = 15 minutes, which already exceeds TOOL_DEADLINE (600 s, instrument.rs:139) and so is only ended by the dispatch backstop. Tools that make several sequential requests (get_ins_observations up to 6, a cold interieur crawl 21 GETs, transport stop queries at least 15 pages) multiply this. The registry's own check comment records the same shape: a portal that accepts and never answers takes about five minutes per check (registry.rs:25-30). The deadline's own doc calls itself a backstop, not a promise (instrument.rs:80). Answers U08 open question 4 (wall-clock bound per call): it is 600 s, imposed by dispatch, not by tn-http.

**How it fails.** An MCP client with a 60 s request timeout (typical SDK default; inference, not verified for every client) calls get_ins_observations while dataportal.ins.tn accepts connections and stalls. The client gives up at 60 s and cancels, which drops the call, but any cache refresh already spawned (cache.rs:587) keeps running its retries to completion holding the key gate, and a client that does not cancel waits up to 10 minutes for a portal_unavailable answer.

**Evidence.** retry.rs:42 max_attempts 5; rate.rs:244 request_timeout 180 s; client.rs:417-470 no elapsed-time check in the loop; instrument.rs:139 `TOOL_DEADLINE: Duration = Duration::from_secs(600)`. Arithmetic is from those constants; not run against a live portal (the .tn hosts are unreachable from this container).

**Suggested fix.** Give send_with_retry a total deadline (for example 2 x request_timeout) after which it stops retrying, and give each tool a latency budget that the sum of its sequential calls is checked against; surface the elapsed budget in the error.

**Second reviewer.** send_with_retry loop (client.rs:417-470) has no elapsed-time bound; default 5 attempts (retry.rs:42), INS request_timeout 180 s (rate.rs:244), TOOL_DEADLINE 600 s (instrument.rs:139). 5x180=900 s > 600 s is arithmetic from constants; assumes timeouts map to HttpError::Transport (retried), which is consistent with is_transient (error.rs:257) but the timeout mapping was not traced to the line. Client-timeout scenario is labelled inference by the author.

---

<a id="cr-037"></a>

### CR-037 — Redirect hop cap and non-redirect 3xx responses are returned as successful bodies

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/tls.rs:495-498` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: A redirect-hop limit or an unfollowed 3xx response is returned as an error, never as a resource body) |

**What is wrong.** The redirect policy calls attempt.stop() after 5 hops, which hands back the last 3xx response instead of an error. attempt() only maps 429 and 4xx/5xx to errors, so the 3xx falls through to read_capped and Ok. The same happens for any 3xx that is not followed (300, 304, 3xx without Location). The caller receives the redirect page as if it were the requested resource.

**How it fails.** A portal that redirects every URL to itself (catalog.industrie.gov.tn is recorded as doing so, docs/04-ops-reference/KNOWN-LIMITATIONS.md:79) is fetched with get_bytes for a resource download: after 5 hops the client returns Ok with the 301/302 body (often a short HTML page) and the downstream tabular/crawl code parses or reports it as the resource content, with no error or truncation flag. get_json would give MalformedJson, but get_bytes callers get wrong data as correct.

**Evidence.** Scratch repro (loopback server answering 302 Location:/next, Content-Length 11, PlaintextHttp client with allowlist of that address): get_bytes printed Ok("redirecting"). tests/redirect_allowlist.rs:154-180 asserts only that /next was requested, never the result at the cap.

**Suggested fix.** In attempt(), treat any 3xx status after send() as an error (new HttpError::TooManyRedirects / UnexpectedRedirect) or use attempt.error(...) at the cap; add a test asserting Err at the hop cap and for a 304/300.

**Second reviewer.** tls.rs:495-498 returns attempt.stop() at 5 hops; client.rs attempt() (533-575) only maps 429 and 4xx/5xx to errors, so a 3xx goes to read_capped and Ok. Real behaviour; severity medium is arguable (reachable only for a redirecting portal, get_json would fail as MalformedJson) but defensible given get_bytes callers.

---

<a id="cr-038"></a>

### CR-038 — Entity references in catalogue descriptions are silently dropped, gluing words together

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/catalogue.rs:271-278` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS catalogue descriptions keep characters written as XML entity or numeric references) |

**What is wrong.** With quick-xml 0.41 (Cargo.lock) character and entity references inside text arrive as separate Event::GeneralRef events, not inside Event::Text. parse_structure only handles Event::Text for Description (catalogue.rs:271-278), so &lt; &gt; &amp; &quot; &apos; and &#NNN; are discarded and their characters vanish. The comment claims xml10_content resolves the five predefined entities; that is not what reaches this code. The text is later shown as the cube description in list_ins_cubes, describe_ins_cube, search and fetch, under a claim that descriptions are 'as published, not repaired'.

**How it fails.** The recorded catalogue holds <Description>Projections ... sexe.&lt;br&gt;De 2016 à 2020, ...</Description> for OBJ6943049. The tools return 'Projections de la population 2014-2044 par tranches d'âges et sexe.brDe 2016 à 2020, la projection est disponible au niveau gouvernorat.' (words run together, the markup letters 'br' left in). A description such as 'Eau &amp; assainissement' becomes 'Eau  assainissement' and 'été' written as numeric references loses the letters.

**Evidence.** Reproduced with parse_structure on fixtures/ins/get_structure.xml: OBJ6943049 => Some("Projections de la population 2014-2044 par tranches d'âges et sexe.brDe 2016 à 2020, la projection est disponible au niveau gouvernorat."); and on 'A &amp; B &#233;t&#233; &lt;br&gt; fin' => Some("A  B t br fin"). The only description test (catalogue.rs::the_published_mojibake_survives_parsing) uses C_NSO, which has no entity.

**Suggested fix.** Handle Event::GeneralRef (and Event::CData) while in_description: resolve the five predefined entities and numeric character references (quick_xml::escape::resolve_predefined_entity / resolve_char_ref), refusing unknown named entities. Add a test using OBJ6943049's description and one with &amp; and &#233;. Decide whether the literal <br> should be turned into a newline for display.

**Second reviewer.** parse_structure handles only Event::Text for Description (catalogue.rs:271-278); entity refs vanish. Reproduced on the real fixture and on a synthetic string.

---

<a id="cr-039"></a>

### CR-039 — A requested indicator that returns nothing is silently absent when others return data

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/server.rs:898-934` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Multi-indicator INS answers name every requested indicator that returned no series) |

**What is wrong.** The empty-result diagnosis (borders call and Outcome) runs only when the whole series is empty (server.rs:901-911). With two or more keys in indicators, a key that is a grouping node, has no data in the window, or has no data for the chosen region simply contributes no series; the answer is outcome 'data', next_offset absent, no caveat. The attribution loop (server.rs:918-934) only checks that each key exists in the dictionary, not that it produced observations. The tool description promises 'An empty result is never ambiguous', but a partially empty result is.

**How it fails.** Call get_ins_observations with indicators ['27523489', '11920516'] where 27523489 is the SAU indicator (15 values) and 11920516 is the heading 'Agriculture'. Result: one series for 27523489, outcome 'data', no caveat. The model reports the answer as complete for both indicators; the missing one is indistinguishable from never having been asked.

**Evidence.** Code path: series.is_empty() gates the borders request (server.rs:901); attributions are built from args.indicators (server.rs:918-934) and AttributedSeries::build only groups what the portal returned (observations.rs:1142-1217). The portal's behaviour for grouping nodes (Success, 0 sets) is documented at observations.rs:32-38. Not run live (portal unreachable).

**Suggested fix.** After build, compare the set of indicator keys present in the series with args.indicators; for each missing key add a PartialCoverage caveat naming it, and when affordable issue GetDataBorders for that key to say whether it is outside the window or has no data. Add a loopback test in tests/conformance with two indicators, one answering empty.

**Second reviewer.** Borders call is gated on series.is_empty() (server.rs:898-911) and the attribution loop checks only dictionary membership (918-934); a missing indicator among several yields outcome Data with no caveat. Portal returning 0 sets for grouping nodes is documented at observations.rs:28-38. Not run live.

---

<a id="cr-040"></a>

### CR-040 — Label lookup does an O(tree) allocating walk per observation per dimension, on the async worker

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/server.rs:945-964` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Measure INS indicator search and key lookup time on the largest dimension and decide on an index) |

**What is wrong.** For every observation and every non-indicator dimension, the code calls DimensionElements::by_key (server.rs:957-962), which is flat_map(Element::walk).find (elements.rs:245-251). walk() eagerly materialises a Vec of (path clone, element) for the whole tree before find sees the first item (elements.rs:110-123), so each lookup allocates O(nodes x depth). The loop is synchronous inside the async tool handler, so it blocks a Tokio worker. The same walk is used by len() on every search_ins_indicators call.

**How it fails.** A cube answering 9,774 observations (the OBJ6943049 example in the code comments) with the 2,374-node region dimension costs 9,774 full-tree walks; a hostile or accidental 32 MiB answer (about 250k observations, the 29 MB whole-cube case) costs 25x that on one worker thread with no yield, stalling other sessions of a remote server.

**Evidence.** Measured in release with the repo's region fixture: 9774 by_key lookups: 632.728217ms (nodes 2374), for ONE dimension. A cube with three label dimensions multiplies it. Measured with a reproduction program written for this audit, mode `bykey`.

**Suggested fix.** Build a HashMap<&str,&Element> (or BTreeMap) once per dimension (cache it beside the DimensionElements), look up each distinct key once, not each observation; make walk lazy (iterator) so by_key/len do not allocate paths. Consider moving the whole post-processing into off_the_workers.

**Second reviewer.** by_key is flat_map(Element::walk).find (elements.rs:245-251), and walk materialises path-cloning Vecs for the whole tree; called per observation per dimension inside the async handler (server.rs:955-962).

---

<a id="cr-041"></a>

### CR-041 — fold() does not strip combining marks, so decomposed (NFD) accents never match

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/text.rs:138-176` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms) |

**What is wrong.** fold maps precomposed letters only. A base letter followed by U+0300-U+036F stays as two characters, so the 'unaccented query reaches accented data' guarantee fails when either side is in NFD form (common for text pasted from macOS/PDF sources). The CP850 repair also covers only two bytes (0x82, 0x8A).

**How it fails.** Query 'precipitation' vs portal title 'Pre\u0301cipitation' (e + combining acute): fold gives 'pre\u0301cipitation' != 'precipitation', so the match fails with no error and the dataset is reported as not found.

**Evidence.** Run of a test program written for this audit (the `fold` function copied verbatim): fold("Pre\u{301}cipitation") -> "pre\u{301}cipitation"; fold("Précipitation") -> "precipitation".

**Suggested fix.** Drop U+0300-U+036F in fold (and optionally NFKC-fold Arabic presentation forms U+FB50-FDFF/FE70-FEFF); add a proptest/idempotence case with decomposed input.

**Second reviewer.** fold() (text.rs:138-176) maps only precomposed letters and skips only Arabic marks U+064B-065F; U+0300-036F pass through. No NFC/NFD normalisation exists anywhere in tn-mcp-common, tn-mcp-security or tn-ckan-server (grep returned nothing). Scenario depends on portal data in NFD, which is plausible but not shown present in a portal.

---

<a id="cr-042"></a>

### CR-042 — The edge rate limiter is one global bucket charged for every authenticated /mcp request, so one caller (anyone, in public mode) can starve all others without touching a portal

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/serve.rs:467-474` |
| Category | security |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal) |

**What is wrong.** serve.rs documents the limiter as the thing protecting the ministry sites, but it is a single governor::RateLimiter::direct (serve.rs:222-226) consulted for every request that passes auth (serve.rs:467), including initialize, tools/list and notifications, none of which reach a portal, and including answers served from cache. The real portal protection is the per-host limiter in tn-http (rate.rs), so the edge bucket adds no upstream safety; its only effect is a shared denial-of-service lever. Defaults are 10 rps and burst 20 (config.rs:253-254).

**How it fails.** Public mode (TN_MCP_AUTH=public) or any holder of the shared token sends 11 tools/list requests per second. The bucket never refills for others: every legitimate client receives 429 with Retry-After for as long as the loop runs. Because tokens are shared and not per-client, the operator cannot tell or revoke one abuser, and in public mode the abuser is anonymous.

**Evidence.** serve.rs:222-226 `limiter: Arc::new(RateLimiter::direct(Quota::per_second(...).allow_burst(...)))`; serve.rs:467-474 `if let Err(denied) = edge.limiter.check() {... return retry_after(after);}` executed before any inspection of the JSON-RPC method; map U10 line 38 records 'Global (not per-client)'.

**Suggested fix.** Key the limiter per peer address (and per token when several are configured) with a bounded keyed limiter, and keep a separate, higher global ceiling; do not charge requests that cannot reach a portal (initialize, tools/list, cancelled notifications) against the portal-protection bucket.

**Second reviewer.** serve.rs:222-226 builds one RateLimiter::direct; serve.rs:467 calls edge.limiter.check() for every request reaching /mcp after auth, before any inspection of the JSON-RPC method, so initialize/tools/list are charged. DEFAULT_RPS=10, DEFAULT_BURST=20 (config.rs:245-254), and the config comment itself says it is global. A grep of crates/tn-mcp-remote/src for keyed limiters or ConnectInfo found none. In token mode an unauthenticated caller is rejected before the limiter, so only a token holder can starve others; in public mode anyone can. Matches the finding.

---

<a id="cr-043"></a>

### CR-043 — Request-body timeout limits idle gaps, not total time: a trickling client can hold a connection slot indefinitely

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/slow.rs:60-76` |
| Category | security |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Related to SEC-17 (half-open connections, fixed for idle/header cases); the trickle residual is not tracked |
| GitHub issue | (issue pending: Remote edge limits total request-body time so a trickling client cannot hold a connection slot) |

**What is wrong.** TimedBody resets its deadline on every frame (slow.rs:67-68). The module header states a body 'may take as long as it likes to arrive as long as a frame arrives within the limit' (slow.rs:9-10). The only other bounds are the 4 MiB body cap and the 512 connection cap. No total per-request deadline exists, and the rate limiter is charged once at request start (serve.rs:467), not per byte held.

**How it fails.** With a valid token (or in public mode, with none), a client opens 512 connections, each POSTs /mcp with Content-Length 4194304 and sends one byte every 9 s (limit is 10 s). Every request passes auth and the limiter at the first 51 s (10 rps), then each holds its permit for years (4 M frames x 9 s). All 512 permits are taken; later clients are closed at accept (serve.rs:324-332), so the server is down for everybody until restart. Not reproduced here.

**Evidence.** slow.rs:65-69 `Poll::Ready(frame) => { this.deadline.as_mut().reset(Instant::now() + this.limit); ...`; serve.rs:476-480 wraps the body in TimedBody with only `slow_client_timeout`; no other deadline in serve.rs.

**Suggested fix.** Add an absolute deadline for receiving a whole request body (e.g. 30-60 s or a minimum-rate rule such as bytes/second), checked in poll_frame alongside the idle gap; add an edge test that trickles one byte per 9 s and asserts the connection is cut.

**Second reviewer.** TimedBody::poll_frame resets the deadline on every Ready frame (slow.rs:65-69); serve.rs:476-480 passes only slow_client_timeout, and the only other timers (serve.rs:286-303, 336-360) cover headers, first request, h2 keepalive and writes. No total body deadline exists, so a trickle within the idle limit holds the permit. Requires a token (or public mode); the 4 MiB cap is the only size bound. Not run, but the logic is direct.

---

<a id="cr-044"></a>

### CR-044 — Drift baseline is shared by all CKAN binaries with only an in-process mutex and a fixed temp filename

| Field | Value |
|---|---|
| Location | `crates/tn-observability/src/drift.rs:297-313` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed) |

**What is wrong.** Baseline::default_path is the same for every process (drift.rs:230-253). Each of the CKAN binaries loads the whole file, updates its own portal keys and writes the whole file back via a fixed `drift-baseline.json.tmp` (drift.rs:310-312). The serialising mutex in tn-ckan-server is per process (crates/tn-ckan-server/src/runtime.rs:171-175), so concurrent processes can overwrite each other's fingerprints or race on the temp file. No fsync.

**How it fails.** A desktop client starts tn-opendata-mcp and tn-agridata-mcp together. A loads (empty), B loads (empty); A saves {datagovtn:X}; B saves {agridata:Y}, erasing datagovtn. Next start, datagovtn is a 'first observation' and a real removal of `scheming` is not reported. Alternatively both write drift-baseline.json.tmp and the second rename fails NotFound, logged only as a warn (runtime.rs:197-199). Not reproduced here.

**Evidence.** drift.rs:310-312 `let temporary = path.with_extension("json.tmp"); std::fs::write(&temporary, json)...; std::fs::rename(&temporary, path)`; runtime.rs:171-175 comment 'Serialised, so two cannot interleave' applies to one process only.

**Suggested fix.** Make the file per server/portal (or per process name), or write per-key files, or take an advisory file lock around load-modify-save and use a unique temp name (pid-suffixed); fsync before rename.

**Second reviewer.** default_path (drift.rs:225-253) is one file for all processes; load-modify-save of the whole map (runtime.rs:171-200, drift.rs:297-313) with a fixed .json.tmp name and a per-process Mutex only. Two stdio processes can lose each other's keys or hit rename NotFound. Real; impact limited to drift detection.

---

<a id="cr-045"></a>

### CR-045 — Drift is reported once, then absorbed into the baseline, so a missed log line makes the degraded state permanent and silent

| Field | Value |
|---|---|
| Location | `crates/tn-observability/src/drift.rs:321-329` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed) |

**What is wrong.** observe() overwrites the stored fingerprint in the same call that reports the change, and the caller saves unconditionally (tn-ckan-server runtime.rs:192-199). The signal exists only as a WARN on stderr and one count in an in-memory counter. Stdio servers launched by a desktop client typically have stderr discarded.

**How it fails.** data.gov.tn drops `scheming` between two starts. Start 2 emits capabilities-changed once to a stderr nobody reads and records the new fingerprint. Start 3 compares equal and reports nothing; drift_signals is 0 on /readyz; responses lack scheming-only fields for ever, the exact silent-wrong-answer case the crate exists to catch (drift.rs:9-16).

**Evidence.** drift.rs:322-328 `match self.fingerprints.insert(subject.to_owned(), fingerprint.to_owned()) { Some(previous) if previous != fingerprint => Some(previous), _ => None }`.

**Suggested fix.** Keep the previously accepted fingerprint until acknowledged (e.g. record `current` and `accepted` separately, re-emit each start while they differ), or surface a standing 'degraded since' state through list_portals/readyz.

**Second reviewer.** observe() inserts the new fingerprint and returns Some only when the old differed (drift.rs:322-329); runtime.rs:192-199 saves unconditionally, so the change is reported exactly once. The stderr-discarded premise is an assumption but the report-once mechanism is verified.

---

<a id="cr-046"></a>

### CR-046 — A hidden or very-hidden sheet is returned as the workbook's default sheet with no caveat

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:437-440` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows) |

**What is wrong.** With no sheet named, the first sheet in workbook order that has rows is read. Sheet visibility is never consulted, although calamine exposes it (sheets_metadata, calamine lib.rs:498; SheetVisible lib.rs:404). Ministry workbooks routinely keep calculation, draft or lookup sheets hidden. The mcp::other_sheets caveat (mcp.rs:185-203) lists the other sheets but calls the one read 'the first with rows' and does not say it is hidden.

**How it fails.** A workbook whose first sheet 'Calc' is state="hidden" and whose published table is 'Public': read_tabular_resource without `sheet` returns Calc's cells, header_confidence High, needs_caveat false for the table itself; the model reports internal working data as the dataset.

**Evidence.** Generated workbook `hidden_first.xlsx` (script written for this audit): `u06-probe xlsx in/hidden_first.xlsx` -> `OK rows=1 cols=1 truncated=false ... header=High sheet=Some("Hidden") sheets=["Hidden", "Public"] needs_caveat=false / col "secret" Float`.

**Suggested fix.** Skip non-visible sheets when choosing the default (still list them), or at least set a caveat when the sheet read is hidden; expose visibility in TabularTable.

**Second reviewer.** Hidden sheet state is never consulted; the hidden sheet is returned with needs_caveat false.

---

<a id="cr-047"></a>

### CR-047 — Impossible Excel date serials are rendered as plausible clamped dates (9999-12-31, 1899-12-31)

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:618-646` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats) |

**What is wrong.** render_excel_datetime defers to calamine's to_ymd_hms_milli, which is documented as valid only up to 9999-12-31 and silently clamps outside. A numeric cell carrying a date number format whose value is not a real serial (a typed 20230315, a 1e15, a negative) becomes a well-formed ISO string indistinguishable from a real date, and the column is typed Text. The original number is lost.

**How it fails.** A ministry sheet where a clerk typed 20230315 into a date-formatted cell: the tool returns '9999-12-31' for it; a negative value returns '1899-12-31'. A model answering 'when was this collected' states a fabricated date.

**Evidence.** Generated workbook `date_huge.xlsx` (script written for this audit) (style numFmtId 14): cells 1e15, -5, 45000.99999999 -> rows `Text("9999-12-31")`, `Text("1899-12-31")`, `Text("2023-03-15T23:59:59.999")`.

**Suggested fix.** Validate the serial before rendering (finite, within calamine's supported range, 1900 and 1904 bounds); outside it emit the raw number as a Float or a '#DATE?:<value>' text, and count the cells so a caveat can be raised.

**Second reviewer.** Out-of-range serials are rendered as clamped dates.

---

<a id="cr-048"></a>

### CR-048 — Cell values are cut at 32 KiB with no flag, so a CSV with one unbalanced quote loses every later row and still reports truncated=false

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:648-657` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit) |

**What is wrong.** truncate() silently shortens any cell to max_cell_bytes (parse.rs:573-575, 590-593, 690) and TabularTable has no field recording it (table.rs:122-155); mcp::caveats therefore cannot report it (mcp.rs:110-153). The PDF path marks the same cut in-band with '[… page truncated]' (pdf.rs:320-321); the tabular path marks nothing. With the csv crate's default quoting, a field that opens a quote and never closes it absorbs the rest of the file into one field, which is then cut to 32 KiB, so the loss of thousands of rows is invisible too.

**How it fails.** A 5,000-row CSV whose row 50 is `Sfax,"Sakiet Ezzit,50` (stray opening quote) parses to 50 rows; the last row's second cell holds 32,768 bytes of the following lines; truncated=false, header_confidence=High, needs_caveat()=false. read_tabular_resource reports total_rows 50 for a 5,000-row file. Separately, a 40,000-byte cell in a normal file is returned as its first 32,768 bytes with no marker.

**Evidence.** Probe program written for this audit: `u06-probe csv in/unbalanced_quote.csv` -> `OK rows=50 cols=3 truncated=false dropped_columns=false header=High ... needs_caveat=false ... last-row cell byte lengths: [4, 32768, 0]` (input 122,817 bytes, 5,000 data lines). `in/long_cell.csv` (one 40,000-byte cell) -> same flags, cell kept at 32,768 bytes.

**Suggested fix.** Add `truncated_cells: usize` (or a bool) to TabularTable, set it in truncate(), and emit a PartialCoverage caveat. For CSV, treat a quoted field that reaches end of input or exceeds max_cell_bytes as Malformed, or re-read with quoting disabled and say so.

**Second reviewer.** Silent 32 KiB cell cut and loss of the rest of the file after an unbalanced quote both reproduced.

---

<a id="cr-049"></a>

### CR-049 — Any non-UTF-8 CSV is decoded as Windows-1252 with no signal: Windows-1256 Arabic comes back as Latin mojibake under header confidence High

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:748-773` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit) |

**What is wrong.** decode_text has exactly two outcomes: UTF-8 (possibly with U+FFFD) or Windows-1252 (parse.rs:751-772). Legacy Arabic exports (Windows-1256, ISO-8859-6) and the CP850 bytes the recon found in portal headers (docs/07-reference/RECON-2026-08.md:519-521) are decoded as Windows-1252 too, producing plausible-looking Latin text. The table carries no record of the encoding chosen or that a fallback was used, so no caveat is possible.

**How it fails.** The bytes of `الولاية,عدد السكان\nتونس,1056247\n` encoded as Windows-1256 parse to columns [`ÇáæáÇíÉ`, `ÚÏÏ ÇáÓßÇä`] and row [`ÊæäÓ`, `1056247`], header_confidence High, needs_caveat false. The governorate names a caller would match on are unrecognisable and nothing says the encoding was guessed.

**Evidence.** Probe program written for this audit: `u06-probe csv in/cp1256.csv` -> `OK rows=2 cols=2 ... header=High ... needs_caveat=false / col "ÇáæáÇíÉ" Text / col "ÚÏÏ ÇáÓßÇä" Integer / row Text("ÊæäÓ") | Text("1056247")`. `grep -rn 1256 crates/` returns nothing.

**Suggested fix.** When the fallback is taken, score Windows-1256 against Windows-1252 (share of bytes in 0xC0-0xFF that map to Arabic letters; Arabic text is almost all high bytes, French almost all ASCII) and pick accordingly; record `encoding` and `encoding_guessed` on TabularTable and emit a caveat whenever the file was not valid UTF-8.

**Second reviewer.** Windows-1256 bytes are decoded as Windows-1252 with no flag.

---

<a id="cr-050"></a>

### CR-050 — A header row made of year labels is classed as data: column names are lost and the header comes back as a data row

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:874-890` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows) |

**What is wrong.** detect_header returns HeaderConfidence::None as soon as any first-row cell parses with Cell::as_f64 (which accepts '2019', '1,5', 'NaN', 'inf', '1e3'). Wide statistical tables (Gouvernorat,2019,2020,...) therefore lose every column name (column_1..), the header row is returned as data, and the year columns are typed Integer because the header text is part of the sample. Separately, numbers written with a space/NBSP thousands separator do not parse, so body_has_non_text is false and a perfectly good header is downgraded to Low.

**How it fails.** CSV 'Gouvernorat,2019,2020\nTunis,10,12\nSfax,5,6' -> conf=None, cols [column_1 Text, column_2 Integer, column_3 Integer], first data row = ['Gouvernorat','2019','2020']. CSV with 'Pop' values '1\u00a0234' -> conf=Low although the header is right.

**Evidence.** Scratch output: `== year header: conf=None cols=[("column_1", Text), ("column_2", Integer), ("column_3", Integer)]` / `["Gouvernorat", "2019", "2020"]`; `== nbsp thousands: conf=Low`.

**Suggested fix.** Treat a first row as header when it has a text first cell and the other cells are 4-digit years, or when the row is textual-or-year and the body differs in type; recognise NBSP/narrow NBSP/space grouping in the numeric test used for header detection and type inference.

**Second reviewer.** detect_header (parse.rs:874-890) returns None when any first-row cell has as_f64 Some, and Text '2019' parses. Reproduced with CSV 'Gouvernorat,2019,2020\nTunis,10,12\nSfax,5,6': conf=None, columns column_1/column_2/column_3 typed Text/Integer/Integer, first row is the header as data. The NBSP-thousands Low downgrade follows from as_f64/trim not handling NBSP by code reading (not separately run). Caller does see conf=None (needs_caveat), so it is flagged, but names are lost.

---

<a id="cr-051"></a>

### CR-051 — Page count makes PDF reading super-quadratic: a 1.2 MB, 8,000-page PDF takes 28 s, nearly the 30 s deadline, and ignores the requested window

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/pdf.rs:278-297` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Partly: CPU time unbounded for the process is listed as open (issue #70 'Still open', #68 item 13; pdf_guard.rs:83-87). The page-count amplification and the ignored window are not mentioned. |
| GitHub issue | (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing) |

**What is wrong.** read_pages calls pdf_extract::output_doc_page for every page from 1 until one fails, whatever window was asked for (the window is applied afterwards, pdf.rs:225-233). pdf-extract's output_doc_page calls doc.get_pages() on every call (pdf-extract 0.12.1 lib.rs:2394), which walks the whole page tree, so the loop costs O(pages^2) (measured worse than quadratic). pdf_guard::check_pages also walks every page. Nothing bounds the number of pages; max_input_bytes (64 MiB) allows hundreds of thousands of tiny pages.

**How it fails.** A structurally valid 1.2 MB PDF with a flat /Kids of 8,000 pages, each one tiny text stream, is passed to read_pdf_resource with pages=10. All 8,000 pages are processed: 28.3 s of CPU. At about 8,500 pages the 30 s PARSE_DEADLINE fires; the blocking thread keeps running and keeps its parse slot (2 slots per server process, tn-mcp-common blocking.rs:47,130-134), so two such requests starve every spreadsheet and PDF parse for the rest of the run. Genuine large compilations (official gazettes) are legitimate inputs of this shape.

**Evidence.** Generated N-page files with a script written for this audit and ran the probe program (`u06-probe pdf`): N=2000 (314,293 bytes) -> `OK total_pages=2000 ... elapsed=844ms VmHWM 11020 kB`; N=8000 (1,262,294 bytes) -> `OK total_pages=8000 pages=8000 truncated=false elapsed=28.326887471s VmHWM 32040 kB`. pdf-extract lib.rs:2394: `let pages = doc.get_pages();` inside output_doc_page.

**Suggested fix.** Refuse (or window) documents above a page-count ceiling before reading: take doc.get_pages() once in read_pages, and call pdf-extract's per-page entry only for first_page..first_page+cap (still judging scan-ness on a bounded sample), or process pages through output_doc with a page filter. Add a page-count term to the pdf_guard work allowance.

**Second reviewer.** read_pages loops every page regardless of window (pdf.rs:278-297); the window is applied after (pdf.rs:225-233). 8,000-page 1.26 MB PDF took 29.5 s here (concurrent run), consistent with the claimed 28 s. The slot-retention claim matches blocking.rs (PARSE_SLOTS=2, deadline 30 s, abandoned parse keeps its slot).

---

<a id="cr-052"></a>

### CR-052 — pdf_guard's own /Length resolution is quadratic and outside its work allowance: a 4 MB PDF spends 42 s in scan_raw before any parser runs

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/pdf_guard.rs:1551-1572` |
| Category | performance |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Partly: CPU time in general is listed as unbounded (issue #70 'Still open', #68 item 13), but this loop is in the guard itself, which claims its own work is capped. |
| GitHub issue | (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing) |

**What is wrong.** charge_loaded_objects calls resolve(target) for every stream whose /Length is a reference; resolve walks every cross-reference candidate of the target object (pdf_guard.rs:1541-1556). A classic xref table may list one object number any number of times with distinct offsets (read_xref_table, pdf_guard.rs:1222-1256), so K candidates for object 12 and M streams with `/Length 12 0 R` cost K x M hash lookups. None of it is charged to `work`, although the module documentation says the total work of the scan is capped (pdf_guard.rs:31-32). off_the_workers abandons the caller after 30 s but cannot stop the thread, which keeps one of the two parse slots (KNOWN-LIMITATIONS.md:240-246).

**How it fails.** A hand-written PDF with 40,000 one-byte streams `<< /Length 12 0 R >>` and a classic xref table holding 40,000 subsections `12 1` (4,151,360 bytes) takes 41.6 s inside extract_pdf_text before it is refused; halving both counts takes 6.7 s, so time grows with the product. At the 32 MiB download cap the same shape runs for roughly an hour; two such files hold both parse slots and every other spreadsheet or PDF read is refused for that long.

**Evidence.** Generator script and probe program written for this audit: K=M=5,000 -> 0.26 s; 10,000 -> 1.18 s; 20,000 -> 6.69 s; 40,000 -> `elapsed=41.626637323s input_bytes=4151360`. Controls: K=1, M=40,000 -> 82 ms; K=40,000, M=1 -> 15 ms.

**Suggested fix.** Resolve each target once: memoise `resolve` in a HashMap<u32, Option<i64>> (or precompute the maximum integer per object number while building at_offset), which makes the pass linear. Add a pdf_hostile.rs test with a time bound, and charge candidate iterations to `work` so the documented cap is true.

**Second reviewer.** Quadratic time before any parser runs is real. 1 MB takes 1.1 s, 2 MB takes 5.4 s and the 4.15 MB file takes 47 s here (run concurrently with another probe, so some contention; the author measured 41.6 s). It exceeds the 30 s deadline. The unaccounted resolve() candidate walk is visible at pdf_guard.rs:1541-1556.

---

<a id="cr-053"></a>

### CR-053 — Inferred column types and Cell::as_f64 misjudge numbers: '1,234' is Float 1.234, '01' Integer, '1E3' codes Float, 'NaN'/'inf' Float

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/table.rs:47-262` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | [CR-149](code-review.md#cr-149) (adjacent, Float for integers) |
| GitHub issue | (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats) |

**What is wrong.** infer_column_type and as_f64 turn every ',' into '.' and use Rust's f64 grammar. Consequences: (a) a thousands comma ('1,234', '12,500') is typed Float and read as 1.234 / 12.5 by as_f64 (decimal-comma vs thousands-comma is ambiguous and is decided silently); (b) space, NBSP and narrow-NBSP grouping, '%' and dot grouping ('1.234.567') leave the column typed Text, so the declared type changes with the formatting of a single cell; (c) Rust accepts 'NaN', 'inf', 'infinity', '1e3', '+5', so a column of identifier codes like 1E3, 2E5 is declared Float and a column of 'NaN'/'inf' strings is declared Float; (d) zero-padded codes ('01','02', governorate/postal codes) are declared Integer although the leading zero is meaningful. Values stay text, so nothing is destroyed, but the declared type is returned to the model as fact (rows.rs TabularColumn.inferred_type) and invites arithmetic on the wrong number.

**How it fails.** CSV column 'Pop' = '1,234' and '2,345' -> inferred type Float; as_f64 gives 1.234. Column 'Code' = '1E3','2E5' -> Float. Column 'Val' = 'NaN','inf' -> Float. Column 'Code' = '01','02' -> Integer.

**Evidence.** Scratch output: `Pop Float` for '1,234'; `("Code", Float)` for '1E3'; `("Val", Float)` for NaN/inf; `("Code", Integer)` for '01'; NBSP grouping -> Text.

**Suggested fix.** Define one numeric grammar in tn-tabular (optional sign, digits, single decimal separator, optional grouping with space/NBSP/NNBSP, optional %), reject NaN/inf/exponent unless the cell is natively numeric, type leading-zero strings as Text, and report ambiguous comma cells as Text with a caveat.

**Second reviewer.** as_f64 does replace(',','.') then f64::parse; infer_column_type does the same plus i64 parse. Reproduced via parse(): '1,234' column -> Float (as_f64 gives 1.234); '1E3','2E5' -> Float; 'NaN','inf' -> Float; '01','02' -> Integer. Values stay as Text, so no data is destroyed, but the declared type is wrong. Grouping with NBSP/space yields Text by code reading (not run).

---

<a id="cr-054"></a>

### CR-054 — Lockfile pins yanked serde 1.0.229; both cargo-deny and cargo-audit --deny warnings fail

| Field | Value |
|---|---|
| Location | `deny.toml:5` |
| Category | security |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish) |

**What is wrong.** serde, serde_core and serde_derive 1.0.229 are yanked on crates.io. deny.toml sets yanked = "deny", and security-scan.yml runs cargo audit --deny warnings, so both scan jobs fail on the audit commit. A fixed 1.0.230 is available. fuzz/Cargo.lock holds the same yanked 1.0.229 and is scanned by nothing.

**How it fails.** Once Actions runs again, the Security scan goes red on the first run and the report job opens a P0 'Security scan failing' issue; every Dependabot or feature PR also shows a red cargo-deny/cargo-audit check that has nothing to do with its diff.

**Evidence.** cargo deny check (0.21.0): 'error[yanked]: detected yanked crate ... Cargo.lock:209 serde 1.0.229' (also serde_core :210, serde_derive :211), 'advisories FAILED, bans ok, licenses ok, sources ok' (logs/cargo_deny.tail.log). Re-run by me: `cargo audit --deny warnings --no-fetch` -> 'error: 3 denied warnings found!' exit 1. logs/cargo_update_dryrun.log:17-19: serde/serde_core/serde_derive v1.0.229 -> v1.0.230.

**Suggested fix.** cargo update -p serde -p serde_core -p serde_derive in both Cargo.lock and fuzz/Cargo.lock; commit. Pin cargo-deny in the action so the scanner version is recorded.

**Second reviewer.** serde/serde_core/serde_derive 1.0.229 are in Cargo.lock and flagged yanked by both scanners; fuzz/Cargo.lock also holds serde 1.0.229. Lock line numbers in deny output (209-211) are the scanner's own lock-line numbering; grep shows the entries at 2179 in the file, immaterial.

---

<a id="cr-055"></a>

### CR-055 — Docs say INS dimension ids are never tool arguments; get_ins_observations takes a filters map

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/KNOWN-LIMITATIONS.md:157-169` |
| Category | doc-drift |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope) |

**What is wrong.** KNOWN-LIMITATIONS and DATA-MODEL-REFERENCE (lines 89-92) state dimension ids are never taken from a tool argument and callers supply element keys only. The tool schema and ObservationArgs accept filters as a dimension-id to element-key map, validated against the cube.

**How it fails.** A reviewer or integrator reading the security/limits docs concludes caller-supplied dimension ids cannot reach the INS request builder and skips testing that path, though the filters keys are caller-controlled.

**Evidence.** crates/tn-ins-client/src/server.rs:229-242 (filters field); golden tool-schemas/tn-ins-mcp.json keys: cube, filters, from_year, indicators, limit, offset, region, to_year; MCP-03 spec is consistent with code.

**Suggested fix.** Rewrite both passages to say dimension ids are accepted only as keys validated against the cube's own dimension list, and name the validating function.

**Second reviewer.** KNOWN-LIMITATIONS.md:157-169 and DATA-MODEL-REFERENCE.md:89-92 say dimension ids are never taken from a tool argument. ObservationArgs.filters (tn-ins-client/src/server.rs:229-242) is documented as 'dimension id to element key' and is a caller-supplied map. The ids are validated against the cube (validate_against, ~line 749), so the claim is wrong as worded, though the real exposure is limited by that validation.

---

<a id="cr-056"></a>

### CR-056 — Three of six documented drift signals are never emitted

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/OBSERVABILITY.md:139-146` |
| Category | doc-drift |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter) |

**What is wrong.** OBSERVABILITY.md lists six drift_kind values as operator signals. In production code only ckan_capabilities_changed, pinned_certificate_expiring and selector_matched_nothing are constructed; mapped_resource_missing, datastore_deactivated and pinned_certificate_no_longer_needed exist in drift.rs but are built only in tests. Same claim repeats in state-and-cache-policy.md, incident-response.md and startup.md.

**How it fails.** An operator relies on the runbook, sees no mapped_resource_missing in /readyz or logs after a portal deletes a mapped resource, and concludes the mapping is healthy while tools fail per call.

**Evidence.** grep of crates for the three kinds: constructors only in drift.rs definitions and tests (e.g. health.rs:383); emitters at tn-ckan-server/src/runtime.rs:195,213-223 and tn-html-crawl/src/environnement_server.rs:625.

**Suggested fix.** Either wire the three emitters or mark them 'defined, not yet emitted' in OBSERVABILITY.md, state-and-cache-policy.md, incident-response.md and startup.md; add a guard test that every documented kind has a non-test constructor.

**Second reviewer.** Non-test code constructs only CkanCapabilitiesChanged (tn-ckan-server/src/runtime.rs:193-196 via observe_capabilities), PinnedCertificateExpiring (runtime.rs:213,223) and SelectorMatchedNothing (tn-html-crawl/src/environnement_server.rs:625). MappedResourceMissing/DatastoreDeactivated/PinnedCertificateNoLongerNeeded appear only in drift.rs definitions/tests and a health.rs test (line 383 is inside #[cfg(test)] starting at 227). OBSERVABILITY.md:139-146 presents all six as live signals.

---

<a id="cr-057"></a>

### CR-057 — examples/hosted/env.example ships a placeholder TN_MCP_TOKEN that the server accepts as strong

| Field | Value |
|---|---|
| Location | `examples/hosted/env.example:43` |
| Category | security |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Hosted example configuration ships no token value the server would accept as strong) |

**What is wrong.** The placeholder 'replace-me-with-openssl-rand-hex-32' is 35 characters with 19 distinct, above the server's minimum length 32 and minimum distinct characters 8, so the weak-token check passes. A deployer who copies the file and edits only the hostname (the error they get first is a refused Host header) ends up with a public server whose token is written in the repository.

**How it fails.** cp env.example .env; set TN_MCP_ALLOWED_HOSTS to the real host; start behind a proxy. The server starts; anyone who knows the repository sends 'Authorization: Bearer replace-me-with-openssl-rand-hex-32' and is authenticated.

**Evidence.** examples/hosted/env.example:43; crates/tn-mcp-remote/src/config.rs:129 MINIMUM_TOKEN_LENGTH = 32, :136 MINIMUM_DISTINCT_TOKEN_CHARACTERS = 8; python3 len/len(set) of the placeholder = 35/19; no test or deny-list contains 'replace-me'.

**Suggested fix.** Ship the line commented out or empty so the server refuses to start; add a deny-list entry for the documented placeholder and a test that env.example fails config validation.

**Second reviewer.** Placeholder is 35 chars/19 distinct, passing the checks at config.rs:129-136; the weak-token check is length-based (lines 340-342) with no placeholder deny-list or env.example test.

---

<a id="cr-058"></a>

### CR-058 — fuzz/Cargo.lock resolves independently: fuzzing runs different dependency versions than the shipped lock and is not scanned or updated

| Field | Value |
|---|---|
| Location | `fuzz/Cargo.toml:24-26` |
| Category | correctness |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish) |

**What is wrong.** fuzz/ has its own [workspace] and committed Cargo.lock. Dependabot (directory '/'), cargo audit and cargo deny read only the root lock. The two locks have already diverged: fuzz resolves zip 9.9.0, root ships zip 9.7.3; both hold yanked serde 1.0.229. fuzz.yml runs cargo fuzz without --locked and without comparing against the root lock.

**How it fails.** A parser bug present in zip 9.7.3 (what ships) but fixed in 9.9.0, or the reverse, is invisible to the weekly fuzz run; a vulnerable crate that only exists in fuzz/Cargo.lock is never reported by Security scan.

**Evidence.** grep of lock files: fuzz/Cargo.lock 'name = "zip" version = "9.9.0"' versus Cargo.lock 'zip 9.7.3'; dependabot.yml:20-21 directory '/' only; deny.toml/security-scan.yml run at the root.

**Suggested fix.** Add a second Dependabot cargo entry for /fuzz, run cargo audit --file fuzz/Cargo.lock in security-scan.yml, or generate the fuzz lock from the root one in CI and fail on drift.

**Second reviewer.** fuzz/ is its own workspace with committed lock; zip is 9.9.0 there and 9.7.3 in root Cargo.lock; dependabot covers '/' only; security tools run on the root.

---

<a id="cr-059"></a>

### CR-059 — derived_docs_refusal creates a directory in the source tree with no cleanup guard

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/derived_docs_refusal.rs:46-72` |
| Category | maintainability |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Conformance test hygiene: cleanup guard for the temporary server directory and complete live-gate check) |

**What is wrong.** The test creates servers/tn-a-binary-with-no-tool-count/ inside the working tree, runs a script, and removes it only on the straight-line path. A panic or kill between :52 and :72 leaves it behind; the next run then fails at the `already exists` assert (:47-51) and other tests that enumerate servers/ see a phantom binary. In a parallel or nextest run, those tests can observe it mid-flight.

**How it fails.** cargo test is interrupted (Ctrl-C) while the script runs: servers/tn-a-binary-with-no-tool-count remains; the next `cargo test` fails at derived_docs_refusal, and documented_counts/one_implementation/derived_docs count 9 server directories instead of 8.

**Evidence.** `let ghost = root().join("servers/tn-a-binary-with-no-tool-count"); ... create_dir_all(&ghost)` (:46-52) ... `remove_dir_all(&ghost)` (:72)

**Suggested fix.** Run the generator against a copy of the tree in a temp dir (like stamp_resource_map.rs does), or use a Drop guard and a unique name.

**Second reviewer.** Test creates servers/tn-a-binary-with-no-tool-count (:46-52) and removes it at :72 only on straight path; no Drop guard; the assert at :47 fails on leftover.

---

<a id="cr-060"></a>

### CR-060 — `read_only.rs` write guard is a string-literal grep

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/read_only.rs:60-174` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Read-only behaviour enforced at the HTTP client and verified by a recording fake portal across every tool) |

**What is wrong.** The read-only property is enforced by banning nine quoted CKAN write action names and `ajax_rating` in .rs files. It cannot see names built at runtime, other portals' write endpoints, HTTP methods (a POST to a read action), or any file whose path ends `read_only.rs` (exempt at :134,:466,:696). Lines starting `//` or `* ` are exempt (:113-116).

**How it fails.** A new crawler issues `client.post(url)` to an interior-portal form endpoint, or builds `format!("{}_{}", "package", "create")`; no forbidden literal appears and the guard stays green although the server is no longer read-only.

**Evidence.** `FORBIDDEN` list (read_only.rs:60-104); `if file.ends_with("read_only.rs") { continue; }` (:134)

**Suggested fix.** Add a behavioural check: run every tool against a loopback portal that fails the test on any non-GET/HEAD request (and on any path outside an allowlist).

**Second reviewer.** read_only.rs skips files ending read_only.rs (:134), exempts lines starting // or '* ' (:113-116), and matches literals only; method/behavioural check absent.

---

<a id="cr-061"></a>

### CR-061 — Remote mode has no wrong-token, Origin/Host, rate-limit or concurrency test

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/remote_lifecycle.rs:194-223` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Remote-mode finding in AUDIT-2026-11-27 (summary at line 35); gap still present |
| GitHub issue | (issue pending: Remote edge tests cover wrong tokens, Origin and Host, rate limits, concurrency, drain and trickling bodies) |

**What is wrong.** The only authentication tests are no-token (refused) and correct token (accepted). Wrong token, malformed Authorization header, Origin/Host validation (DNS rebinding), request-size limits, concurrent sessions and rate limiting are not exercised anywhere in tn-conformance. AUDIT-2026-11-27 reports Origin checks off by default and half-open connections held forever.

**How it fails.** A change makes the token comparison accept any non-empty bearer value, or removes the Origin check; every test in this unit stays green because only the happy path and the missing-header path are covered.

**Evidence.** tests: discover/initialize with token (:129-191), `no token => both lifecycles fail to connect` (:194-223)

**Suggested fix.** Add negative tests: wrong token, prefix of the token, token of different length, hostile Origin, and N concurrent clients.

**Second reviewer.** No wrong-token, Origin, or concurrency tests exist in the conformance tests directory.

---

<a id="cr-062"></a>

### CR-062 — Behavioural sanitisation sweep covers only hidden characters and required arguments

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/sanitisation_behaviour.rs:329-434` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-25 (partly) |
| GitHub issue | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |

**What is wrong.** The hostile portal appends one string (invisible/bidi/tag characters + PAYLOAD) to string fields and calls each tool with required arguments plus `portal` only. Text injection that is visible (PAYLOAD passes through by design), prompt-injection phrasing, over-long fields, optional-argument code paths, and URL/resource fields (url is redirected to TEST-NET) are not asserted against. All 7 PortalIds hit one loopback and one fixture.

**How it fails.** A tool branch only reachable with an optional argument (for example a `format` filter) copies a `notes` field raw; the sweep never sets that argument, so the leak is not seen.

**Evidence.** arguments built from required properties + `portal` (sanitisation_behaviour.rs:329-376); leak detector looks only for hidden characters (:47-66,:423-434)

**Suggested fix.** Generate argument combinations from the schema (each optional property once), and add a visible-injection fixture asserting the caveat/label appears.

**Second reviewer.** arguments_for skips every non-required property except portal (sanitisation_behaviour.rs:329-376), so optional-arg branches are never exercised; leak detector is hidden-character based.

---

<a id="cr-063"></a>

### CR-063 — Single-portal binaries are tested for names only; protocol, schema, annotation and sanitisation suites cover four servers

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/single_portal.rs:65-167` |
| Category | test-gap |
| Severity | medium |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-06/MCP-07 context; coverage gap not tracked |
| GitHub issue | (issue pending: A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries) |

**What is wrong.** surfaces() builds only tn-opendata-mcp, tn-ins-mcp, tn-environnement-mcp and tn-interieur-mcp (src/lib.rs:140-188). The four single-portal binaries (agridata, datagovtn, transport, openculture) are covered by single_portal.rs for 'not served here' text, list_portals identity, instruction wording and the golden name list. They have no schema golden, annotation, paging, budget or sanitisation check, although they ship as separate binaries with 11-16 tools.

**How it fails.** A tool filter for the transport binary (`advertised_for`) leaves a tool whose schema lacks annotations or exceeds the byte budget; only the name list changes in the golden and passes review.

**Evidence.** BINARIES list and checks (single_portal.rs:32-167); `surfaces()` four servers (src/lib.rs:140-188)

**Suggested fix.** Run the protocol/portability/annotation suites over advertised_for(&[portal]) for each single-portal binary, or add schema goldens.

**Second reviewer.** surfaces() builds only four servers (src/lib.rs:~140-188); single-portal binaries are covered in single_portal.rs by names and wording only.

---

<a id="cr-064"></a>

### CR-064 — Dependabot proposes bumping the MSRV toolchain pin dtolnay/rust-toolchain@1.89 to @1.120

| Field | Value |
|---|---|
| Location | `.github/dependabot.yml:31-37` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | PR #87 (open, unmerged) |
| GitHub issue | (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin) |

**What is wrong.** The MSRV job pins dtolnay/rust-toolchain@1.89 where the ref is a Rust version, not an action release. The github-actions ecosystem entry has no ignore for it, so Dependabot opened PR #87 changing it to 1.120. The job's real selector is the separate 'cargo +1.89' command (ci.yml:250), so a merge would install a different (non-existent or unintended) toolchain while the check still names 1.89; ci_parity.rs only compares the +selector.

**How it fails.** Maintainer merges the green-looking action bump PR #87: the MSRV job installs the wrong toolchain, or fails on a missing ref, and the MSRV check stops meaning what its name says. Each future weekly run reopens the bump.

**Evidence.** PR #87 diff: '- uses: dtolnay/rust-toolchain@1.89 -> + uses: dtolnay/rust-toolchain@1.120' in .github/workflows/ci.yml; ci.yml:242,250; dependabot.yml:31-37 has no ignore block.

**Suggested fix.** Add 'ignore: - dependency-name: dtolnay/rust-toolchain versions: ["1.*"]' (or move the pin to a comment-free form Dependabot ignores), close #87.

**Second reviewer.** PR #87 really changes dtolnay/rust-toolchain@1.89 to @1.120 in ci.yml; dependabot.yml has no ignore block. Whether the 1.120 ref exists is not established, but the mismatch with +1.89 is real. Impact stays low.

---

<a id="cr-065"></a>

### CR-065 — The curl-without-verification guard misses combined short flags

| Field | Value |
|---|---|
| Location | `.github/workflows/ci.yml:72-76` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Release and CI workflows keep tag names and step outputs out of shell text; curl guard covers combined flags) |

**What is wrong.** The shell guard matches --insecure or a standalone ' -k '. 'curl -sk', '-fsSk' and '-ksS' do not match, and the check scans only *.sh outside .github, so inline workflow curl is never examined.

**How it fails.** A script adds 'curl -sk <https://catalog.data.gov.tn/>...'; the 'No TLS verification bypasses' step passes.

**Evidence.** ci.yml:72-73 grep -e 'curl[^|]*(--insecure|[[:space:]]-k[[:space:]])' --include='*.sh' --exclude-dir='.github'

**Suggested fix.** Match -[a-zA-Z]*k[a-zA-Z]* as a flag cluster and include workflow files; add a break-it test in read_only.rs.

**Second reviewer.** The grep pattern requires --insecure or ' -k ' with spaces and only includes *.sh; combined flags like -sk evade it.

---

<a id="cr-066"></a>

### CR-066 — Step outputs and tag names are spliced into run: scripts; the hygiene test checks only inputs.*

| Field | Value |
|---|---|
| Location | `.github/workflows/release.yml:126` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-23 / SEC-16 (AUDIT-2026-11-27); partly fixed (inputs.* now via env), residual present |
| GitHub issue | (issue pending: Release and CI workflows keep tag names and step outputs out of shell text; curl guard covers combined flags) |

**What is wrong.** On a tag push, version="${GITHUB_REF_NAME#v}" is written unvalidated to the step output and substituted textually into ./scripts/check-release-tag.sh "${{ steps.resolve.outputs.version }}" before that script can validate it. Git ref names may contain $, (, ), ; and double quotes. The same pattern recurs at lines 133, 204, 319, 336, 351-352, 433. workflow_hygiene.rs::no_input_is_spliced_into_a_script searches only '${{ inputs.' and '${{ github.event.inputs.'.

**How it fails.** A collaborator with write access pushes tag 'v1";id;"' ; the verify job (contents: read) runs the injected command. Bounded: needs write access and the verify job holds no write token.

**Evidence.** release.yml:93 version="${GITHUB_REF_NAME#v}"; :126 run: ./scripts/check-release-tag.sh "${{ steps.resolve.outputs.version }}" --already-tagged; workflow_hygiene.rs:141-158 markers list.

**Suggested fix.** Pass steps.resolve.outputs.* through env: and validate the semver pattern in the resolve step itself; widen the test to any ${{ ... }} inside run:.

**Second reviewer.** Tag trigger is 'v*', so a tag with quotes/semicolons matches; version is taken unvalidated from GITHUB_REF_NAME and spliced into run: at line 126 and 133. Git accepts such ref names. Needs write access; low severity right.

---

<a id="cr-067"></a>

### CR-067 — README claims every tool is exercised against live portals while transport is down

| Field | Value |
|---|---|
| Location | `README.md:88-89` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims) |

**What is wrong.** README says every tool is exercised against the live portals it reads; README:984 records transport portal unreachable since 2026-10-12 and INS refused requests on 2026-12-11.

**How it fails.** A user trusts coverage for find_transport_stops that has not been verified live for two months.

**Evidence.** README.md:88-89 vs README.md:984.

**Suggested fix.** Qualify with date of last live pass per portal.

**Second reviewer.** README.md:88-89 says every tool is exercised against the live portals; the next paragraph says catalogue-data.transport.tn has not answered since 2026-10-12. The statement is overbroad, though the README discloses the outage immediately after.

---

<a id="cr-068"></a>

### CR-068 — Docs promise 'portal fallback' and answering 'from a sibling'; the code only suggests another portal in an error message

| Field | Value |
|---|---|
| Location | `README.md:235-237` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected) |

**What is wrong.** README.md:235-237 ('When one portal is down, `tn-opendata-mcp` can often answer from a sibling'), README.md:810-811 ('`search_tunisian_open_data` knows DataStore coverage, format filters and portal fallback'), docs/01-program/ARCHITECTURE.md:84-85, servers/tn-opendata-mcp/src/main.rs:4-6 ('a bundled server can answer from a sibling when one portal is down') and the four single-portal mains ('can fall back between them') describe a fallback. No code path retries a call on another portal: `search_tunisian_open_data` queries exactly the portal named or defaulted (crates/tn-ckan-server/src/server.rs:861-872), and the only 'fallback' is the suggestion string `Try portal `data-gov-tn`...` added to a `portal_unavailable` error (crates/tn-ckan-server/src/registry.rs:1018-1040), which the nine pinned tools and `fetch` deliberately replace with 'there is no other portal to try' (registry.rs:964-1002).

**How it fails.** An integrator reads the README, relies on the bundled server to cover a sector-portal outage, and calls `search_tunisian_open_data {"portal":"transport", ...}` while transport is down: the call fails with `portal_unavailable`; nothing is answered from the national catalog unless the model issues a second call itself. A non-agentic caller gets no data.

**Evidence.** README.md:237 and :811; docs/01-program/ARCHITECTURE.md:85; servers/tn-opendata-mcp/src/main.rs:4-6; registry.rs:1023-1027 `return failure.suggesting("Try portal `data-gov-tn`: the national catalog harvests the sector portals, ...")`; server.rs:869-871 `let (client, profile) = self.portal(id).await?; ... catalog::search(client, profile, &args)`.

**Suggested fix.** Reword the five places to say what happens ('the error names the national catalog, which usually holds a copy; the model can repeat the call there'), or implement an opt-in fallback in `search_tunisian_open_data` that re-runs on `data-gov-tn` and labels the answer with a caveat.

**Second reviewer.** README 235-237 and 810-811, ARCHITECTURE 84-85 and the binary docs describe fallback; the only mechanism is a suggestion string in a portal_unavailable error (registry.rs:1018-1040).

---

<a id="cr-069"></a>

### CR-069 — README says every tool returns the envelope, but search and fetch deliberately do not

| Field | Value |
|---|---|
| Location | `README.md:663-664` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Docs about the result envelope, remote authentication messages and metrics scope match the code) |

**What is wrong.** README states that every tool returns the same envelope 'so caveats can never be silently dropped'. discovery.rs:19-32 explains that search returns {results} and fetch returns the document with a metadata field, with caveats rendered as strings.

**How it fails.** A client author codes against `data`/`source` for all tools and gets no `data` key from `search`.

**Evidence.** README.md:663 `Every tool in this family returns the same envelope`; discovery.rs:21-25 `Everything else ... returns a ResultEnvelope ... These two cannot.`

**Suggested fix.** Qualify the sentence with 'except search and fetch, see below'.

**Second reviewer.** README.md:663 says every tool returns the same envelope; discovery.rs:17-32 states search/fetch deliberately do not.

---

<a id="cr-070"></a>

### CR-070 — README omits the filters argument of get_ins_observations

| Field | Value |
|---|---|
| Location | `README.md:915` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope) |

**What is wrong.** The README tool table, the public API reference for users, lists get_ins_observations arguments without filters although the golden schema has it.

**How it fails.** An LLM client or user cannot discover dimension filtering from the README and requests unfiltered cubes, hitting the large-response hazard the docs warn about.

**Evidence.** README.md:915 vs golden tool-schemas/tn-ins-mcp.json properties list.

**Suggested fix.** Add filters to the row and add a docs test comparing README argument names with golden schemas.

**Second reviewer.** README.md:915 lists indicators, cube, region, from_year, to_year, limit, offset and omits filters, which exists in the args struct (server.rs:229-242).

---

<a id="cr-071"></a>

### CR-071 — Data licence statement is unsupported by fixtures

| Field | Value |
|---|---|
| Location | `README.md:1341-1343` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: README licence section names the licences actually observed per source instead of 'Licence Ouverte') |

**What is wrong.** README says data is under agencies' own licences, most commonly Licence Ouverte. No document records evidence; fixtures show Licence Nationale de Donnees Publiques Ouvertes, other-open, other-at and Autre (Ouvert).

**How it fails.** A downstream user redistributes data believing Licence Ouverte terms apply.

**Evidence.** fixture licence values under tests/fixtures; README.md:1341-1343.

**Suggested fix.** Replace with per-portal observed licence values (see debt item on licence inventory).

**Second reviewer.** README.md:1341-1343 says 'most commonly Licence Ouverte'. No other doc says so, and fixtures show license_title values 'Licence Nationale de Donnees Publiques Ouvertes', 'other-open', 'Other (Attribution)', 'Autre (Ouvert)'. That the claim is unsupported in-repo is true; whether it is false against live portals is unknown (portals unreachable).

---

<a id="cr-072"></a>

### CR-072 — SECURITY.md describes only the Sectigo pin and promises fixes for a release that does not exist

| Field | Value |
|---|---|
| Location | `SECURITY.md:40-48` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Security policy and runbooks cover every pinned-certificate profile and fetch trust anchors safely) |

**What is wrong.** SECURITY.md covers the Sectigo pin for data.gov.tn only. It omits the TunTrust profile where the directoryName name constraint is deliberately dropped (agridata, transport) and that interieur/registre share the Sectigo pin (covered in KNOWN-LIMITATIONS and SECURITY-MODEL). Lines 79-81 say the latest release gets fixes while no release is tagged (RELEASE.md:77-86).

**How it fails.** A reporter reading the public policy does not learn about the relaxed name-constraint trust decision; support expectations are unclear.

**Evidence.** tn-http tls.rs profile names; SECURITY.md:40-48,79-81.

**Suggested fix.** Add TunTrust relaxation and supported-version wording matching reality.

**Second reviewer.** SECURITY.md:38-50 describes only the Sectigo pin; grep for TunTrust in SECURITY.md returns nothing. SECURITY.md:79-81 'only the latest release receives security fixes' while RELEASE.md:78 says the remote has no tags. Low severity is right.

---

<a id="cr-073"></a>

### CR-073 — Expired entries are skipped at open but their files are never deleted

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/cache.rs:316-337` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache removes expired entry files and treats a clock at or before the epoch as an error) |

**What is wrong.** open_with_clock counts expired entries and drops them from memory, but only keys returned by evict() (over-bound or newly unservable in memory) have their files removed. An expired file whose key is never written again stays on disk and is read and JSON-decoded on every start.

**How it fails.** A persisted cache directory used with caller-chosen keys: after the grace period every entry file for a key that is not requested again remains forever and is fully read (no size limit, disk.rs:199-207) at each startup. Today only the INS catalogue persists, so the key space is tiny; with any additional persisted cache the directory and startup time grow without bound.

**Evidence.** cache.rs:320-328 `} else { expired += 1; }` with no forget_on_disk for it; test cache.rs:203-227 asserts only that get() is None, not that the file is gone.

**Suggested fix.** Collect expired keys during load and pass them to forget_on_disk; extend the test to assert the file is removed.

**Second reviewer.** open_with_clock only increments `expired` for entries failing freshness and never adds them to a removal list; evict() works on the in-memory map, which does not contain them. forget_on_disk gets only evict() output. load_all has no size cap. Impact limited today because the key space is small (INS catalogue).

---

<a id="cr-074"></a>

### CR-074 — get_or_refresh has no deadline: a hung refresh blocks every caller of that key, including ones that could be served stale

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/cache.rs:565-613` |
| Category | performance |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |

**What is wrong.** The refresh runs in a detached task holding the per-key lock; callers queue on that lock before checking for a stale fallback. Nothing bounds the refresh itself, and a caller that is abandoned stops waiting but the refresh continues and keeps the lock. A refresh that stalls (a download plus parse with no overall deadline) blocks all later callers of that key until the task ends, even when a stale-but-complete value is available.

**How it fails.** Parsed-file cache key for a resource whose download stalls: first caller spawns the refresh; the next 50 callers for that resource each wait on the lock rather than receiving the stale table that is inside the grace period; their own tool calls then hit client deadlines with no data.

**Evidence.** cache.rs:567-569 lock_owned().await before any stale check; cache.rs:587-604 spawned task holds `_guard`; fall_back (cache.rs:626) is reached only after the lock is obtained. Bounded in practice only by tn-http timeouts, which this crate does not know.

**Suggested fix.** Let callers that already hold a Stale value race the lock against a short timeout (or try_lock) and return the stale value; optionally accept an overall refresh deadline in the policy.

**Second reviewer.** cache.rs:565-569 takes the per-key lock before any stale fallback, and the spawned task holds the guard until the refresh future ends, so callers queue behind a slow refresh even when a stale value exists. Refresh futures are caller-supplied and in practice bounded by tn-http timeouts; a true hang was not demonstrated and no test run. Severity low is fine.

---

<a id="cr-075"></a>

### CR-075 — A clock at or before the epoch makes cache entries never expire, contrary to the code comment and docs

| Field | Value |
|---|---|
| Location | `crates/tn-cache/src/clock.rs:27-36` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Disk cache removes expired entry files and treats a clock at or before the epoch as an error) |

**What is wrong.** SystemClock::now_unix returns 0 for a pre-epoch clock and its comment (and docs/05-architecture/state-and-cache-policy.md:161-165) says zero makes every entry look maximally old so the cache refetches. StoredEntry::freshness computes age as now.saturating_sub(cached_at) (entry.rs:121-123), so now=0 gives age 0 = Fresh. An entry written while the clock reads 0 has cached_at 0 and stays Fresh until the clock advances past ttl, and persisted entries from 2026 are all Fresh with no stale caveat. The same applies to a clock stepped back to 1970 on a VM or board with no RTC.

**How it fails.** INS server restarts on a machine whose clock reads 1970-01-01 (no RTC, NTP not yet synced) with a persisted catalogue written in 2026: open() keeps it as Fresh (age saturates to 0) and serves 78-cube metadata as current with no Stale caveat for as long as the clock stays wrong; the portal is never asked, which is the opposite of what the docs promise and of MCP-03's 'fail clearly'.

**Evidence.** clock.rs:27-31 'Zero makes every entry look maximally old'; entry.rs:121-123 `Duration::from_secs(now_unix.saturating_sub(self.cached_at_unix))`; entry.rs:183-190 test pins saturating behaviour only for a backwards move. No test for now=0.

**Suggested fix.** Treat now==0 (or now < cached_at by more than a tolerance) as 'age unknown': return None from freshness so the entry is not served; fix the comment and the doc accordingly; add a test with ManualClock(0).

**Second reviewer.** clock.rs:27-36 comment says zero makes entries look maximally old, but entry.rs:120-123 computes age = now.saturating_sub(cached_at), so now=0 gives age 0 which is Fresh. cache.rs:312 (open) and 257/440 use the same path. No now==0 guard exists (grep of now_unix usages). Persisted entries from 2026 would load as Fresh under a 0 clock. Practical likelihood is low (pre-epoch clock), and in-memory entries aged normally once clock advances; doc/code contradiction is real.

---

<a id="cr-076"></a>

### CR-076 — Capability and model tests rely on a stale openculture 2.5.3 fixture; the 2.11.7 shape is untested

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-client/src/capabilities.rs:159-168` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN and INS client crates have offline HTTP-level tests of their call paths and current portal shapes) |

**What is wrong.** openculture was upgraded to CKAN 2.11.7 between 2026-08 and 2026-12-11 per the code's own docs (client.rs:78, lib.rs:5-6), but the only offline openculture fixtures are the 2.5.3 status_show and a package_search from that era, and the tests assert version 2.5.3 and no scheming. A change in extension names or result shapes on the upgraded portal (e.g. gaining scheming_datasets, different Package fields) would not be caught offline, and the fixture-driven claim 'deserialises on all four portals' is no longer true of the current portal.

**How it fails.** openculture 2.11.7 reports extensions the code does not know or omits 'datastore'; capabilities.datastore=false and datastore_query returns Unsupported for every openculture resource, while all offline tests still pass against the 2016-era status_show.

**Evidence.** capabilities.rs:160-168 asserts `Some("2.5.3")` from fixtures/ckan/openculture/status_show.json (contains "ckan_version": "2.5.3"); fixtures/ckan/openculture holds only package_search_rows1.json and status_show.json; client.rs:78-80 says 2.11.7.

**Suggested fix.** Record a 2026-12 status_show and package_search for openculture, keep the 2.5.3 ones as a legacy case, and assert both.

**Second reviewer.** client.rs:78-79, lib.rs:5, models.rs:6 state openculture is 2.11.7; fixtures/ckan/openculture contains only package_search_rows1.json and status_show.json and capabilities.rs:159-168 asserts 2.5.3 (test named openculture_is_the_2016_release). So current-version shape is untested offline. The failure scenario is speculative, but the gap itself is factual and minor.

---

<a id="cr-077"></a>

### CR-077 — Unsupported errors always tell the model to fall back to package_search, and the distinct message is garbled

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-client/src/mcp.rs:83-88` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals) |

**What is wrong.** Every CkanError::Unsupported gets the fixed suggestion 'This portal does not have {capability}. Fall back to paginated `package_search`'. That is right for dcat_json_interface but wrong for datastore_search (package_search returns metadata, not rows) and nonsensical for the distinct-over-comma-column refusal, whose capability string is a sentence. That sentence also contains a run of about thirty literal spaces from a broken line continuation.

**How it fails.** datastore_query(distinct=true, fields=['musees,sites et monuments']) -> Unsupported{capability: "`distinct` over a column ... CKAN                              cannot be asked ..."} -> model sees 'This portal does not have `distinct` over a column whose name contains a comma — CKAN [30 spaces] cannot be asked ... Fall back to paginated `package_search`' and may loop on metadata searches instead of dropping distinct or reading the file.

**Evidence.** client.rs:426 (cat -A shows 'CKAN' + 30 spaces + 'cannot'); mcp.rs:83-88 suggestion text; client.rs:327-332 uses capability 'datastore_search'.

**Suggested fix.** Give Unsupported an optional per-case suggestion (or match on capability): datastore_search -> 'download the file and read it with read_tabular_resource'; distinct -> 'drop distinct or project columns without commas'. Rewrite the literal on one line with proper string continuation.

**Second reviewer.** mcp.rs:83-88 appends the same package_search fallback for every Unsupported. For datastore_search that advice is wrong, and for the distinct refusal it is nonsensical. client.rs:426 contains two runs of 30 literal spaces (measured with grep -o) in the capability sentence, so the message shown to the model is garbled. Existing test only covers dcat_json_interface.

---

<a id="cr-078"></a>

### CR-078 — One null in a non-Option field fails the whole package_search / package_show / resource_show response

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-client/src/models.rs:103-240` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter) |

**What is wrong.** Package.id/name/title (String), Package.num_resources (u32), Resource.id/url (String), Resource.datastore_active (bool) and Tag.name (String) carry #[serde(default)], which covers a missing key but not an explicit JSON null. The module's own rule is 'tolerate variance', and the real portals emit nulls widely (fixtures show last_modified, size, cache_url, version null). A single dataset with a null in one of these fields makes serde reject the entire envelope, so the model gets a MalformedJson transport-style error for the whole page of up to rows datasets, and cannot see the other 99.

**How it fails.** package_search rows=100 where dataset #57 has "title": null (title is nullable in CKAN) or a resource with "url": null: serde_json::from_slice fails in tn_http::get_json, the call returns an error and zero datasets, as if the portal were broken. Reproduced with a scratch crate against the real types: title null, resource url null, datastore_active null, num_resources null, tag name null each gave 'invalid type: null, expected a string/bool/u32'.

**Evidence.** Run of a test crate written for this audit, built against the real types: 'title null: ERR invalid type: null, expected a string at line 1 column 80' (same for res url, datastore_active, num_resources, tags name). models.rs:112-113 `#[serde(default)] pub title: String`, models.rs:233-234 `pub url: String`, models.rs:239-240 `pub datastore_active: bool`.

**Suggested fix.** Use a deserialize_with helper (null -> Default) for String/bool/u32 fields, or make them Option; add a fixture test with nulls in each field and one bad dataset among several.

**Second reviewer.** Mechanism is real: #[serde(default)] does not cover explicit null for String/bool/u32. I re-ran the scratch program against the real types and every case failed. No fixture or measured portal is shown to emit null in these particular fields (only Package.url, an Option, is null in fixtures), so the trigger is unmeasured. That lowers severity from medium to low. Side observation: an empty-array search_facets also fails (the field is a Map), also unmeasured.

---

<a id="cr-079"></a>

### CR-079 — Agri tools fetch 25 schemas per call whatever `limit` is, and re-pull up to 1,000 datasets on every page

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/agri.rs:417-432` |
| Category | performance |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped) |

**What is wrong.** The window of up to INSPECT_LIMIT=25 candidates is fetched with join_all regardless of `limit` (default 10), and the loop then discards the surplus (`filled` break at agri.rs:443). The catalogue search (up to 5 pages of 200 datasets with all their resources) is repeated on each offset page, and the `query` filter is applied only after the whole subject has been pulled.

**How it fails.** find_crop_production_data{query:'olive', limit:1}: 403 datasets are downloaded, then 25 `datastore_search limit=0` requests are issued although at most a few are needed; paging with the returned offset repeats all of it.

**Evidence.** agri.rs:357-383 search paging; agri.rs:417-432 `.take(INSPECT_LIMIT)` then `join_all`; agri.rs:443 `if tables.len() == limit { filled = true; break; }`.

**Suggested fix.** Fetch schemas in batches of `limit` until filled, push `query` into the Solr query (title:), and cache the catalogue listing briefly.

**Second reviewer.** agri.rs:417-432 takes INSPECT_LIMIT=25 candidates and join_alls all schema fetches before the loop that breaks at limit (agri.rs:443 area); the catalogue is re-paged on every call (agri.rs:357-383) and query filtering is applied after the whole subject is downloaded. Cost inefficiency, not a correctness bug.

---

<a id="cr-080"></a>

### CR-080 — title_ar/notes_ar are surfaced as 'Arabic' although portals fill them with French

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/catalog.rs:180-186` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: title_ar and notes_ar are no longer presented as Arabic when portals fill them with French) |

**What is wrong.** DatasetSummary documents title_ar as the Arabic title, and the search description says the query matches Arabic titles, but the national catalogue's recorded package copies the French title into title_ar (and notes into notes_ar). Nothing checks the script of the value.

**How it fails.** A model asked for the Arabic name of the dataset 'Statistiques des revenus des visites des musées en 2018' returns title_ar (identical French text) as the Arabic title; an Arabic reader gets French labelled as Arabic.

**Evidence.** fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json: "title": "Statistiques des revenus des visites  des musées en 2018", "title_ar": (same string), "notes_ar" equals French "notes"; catalog.rs:180-183 `/// Arabic title, when present.`

**Suggested fix.** Omit title_ar when it contains no Arabic-script characters or equals title, or rename the field's documentation to 'the portal's title_ar field'.

**Second reviewer.** Recorded fixture package_show_harvested_2026-12-11.json:44-45 has title and title_ar identical French text; notes_ar (line 19) is French. catalog.rs:181-183 documents it as 'Arabic title'. Real but cosmetic.

---

<a id="cr-081"></a>

### CR-081 — Coverage caveat depends on args.portal, not the profile passed to search()

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/catalog.rs:323-338` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Search hits identify their portal and retrieval time and carry caveat fields like other tool results) |

**What is wrong.** catalog::search receives both a PortalProfile and SearchArgs, but build_filters decides which portal's coverage figures to quote from args.portal (default data-gov-tn). server.rs writes args.portal back before calling, which is an undocumented requirement of a public function (re-exported as search_datasets). This re-creates the defect the comment at catalog.rs:72-83 describes.

**How it fails.** A library or test caller invokes tn_ckan_server::search_datasets(client, &PortalProfile::of(Transport), &SearchArgs{spatial_name: Some("Sfax"), ..}) with portal None: the caveat states '53 of 2897 ... of the national catalog' for a search on transport (136 datasets).

**Evidence.** catalog.rs:323 `let searching = portal_or_default(args.portal);` inside build_filters(args) which has no profile; server.rs:866-871 writes `args.portal = Some(id)` with a comment explaining why.

**Suggested fix.** Pass profile.id into build_filters (or set args.portal inside search) so the function cannot disagree with the client it is given.

**Second reviewer.** build_filters reads portal_or_default(args.portal) (catalog.rs:323); search is given a profile separately; server.rs:862-871 writes args.portal back with a comment explaining why. Library-level inconsistency as described; low is right.

---

<a id="cr-082"></a>

### CR-082 — Climate station index reads at most 100 datasets and never says if it was cut

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/climate.rs:399-415` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Climate tools state the true UTC bound, the stations left unread and the correct unparseable-value counts) |

**What is wrong.** station_index sends one package_search with rows:100 and ignores `found.count`. It is correct for the 17 stations measured in 2026-08, but if the portal lists more than 100 station datasets the extra ones are invisible to both climate tools, and neither tool emits a truncation caveat. agri.rs pages the catalogue and reports considered-vs-matched; climate does not.

**How it fails.** The agriculture portal adds 90 more stations (107 total). list_climate_stations returns 100 with `matched: 100` and no caveat; get_climate_observations for one of the missing stations returns NotFound 'no climate station matches', 'There are 100 stations'.

**Evidence.** climate.rs:403-409 `rows: 100` and no comparison with `found.count`.

**Suggested fix.** Compare found.count with results.len() and add a PartialCoverage caveat, or page like agri.rs:357-383.

**Second reviewer.** station_index (climate.rs:399-415) requests rows:100 and never compares found.count (client SearchResult has a count field, models.rs:69); no truncation caveat anywhere in climate.rs. Currently 17 stations, so latent rather than live.

---

<a id="cr-083"></a>

### CR-083 — Trailing 'Z' on from/to is accepted and discarded, so a UTC bound is compared as portal-local time

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/climate.rs:581-597` |
| Category | correctness |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Climate tools state the true UTC bound, the stations left unread and the correct unparseable-value counts) |

**What is wrong.** as_bound strips a trailing Z and converts T to a space. The schema pattern advertises `Z?`, which a model reads as UTC. Station `Date` values carry no timezone, and nothing in the module establishes what zone they are in. The bound is compared as text with no conversion.

**How it fails.** from='2026-08-02T00:00:00Z' is compared to portal timestamps as '2026-08-02 00:00:00'. If the stations record in Africa/Tunis (UTC+1) the caller's UTC window is shifted by one hour and the first hour of readings is wrongly included or excluded, without a caveat.

**Evidence.** climate.rs:589-592 `.strip_suffix('Z').unwrap_or(value).replacen('T', " ", 1)`; climate.rs:159 pattern `...Z?`; test climate.rs:920 expects `2019-01-01T13:05:00Z` -> `2019-01-01 13:05:00`.

**Suggested fix.** Either refuse Z/offset-suffixed bounds, or state in the tool description and a caveat that all bounds and observed_at are the portal's naive local timestamps. Establish the actual zone first (map section 13, item 1).

**Second reviewer.** as_bound (climate.rs:581-597) does strip a trailing Z and compare naively; the doc comment states this is deliberate. The timezone of portal 'Date' values is not established anywhere, so the one-hour shift is possible but unproven.

---

<a id="cr-084"></a>

### CR-084 — unparseable_values counts rows outside the requested window and the caveat's denominator is the unfiltered page

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/climate.rs:778-791` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Climate tools state the true UTC bound, the stations left unread and the correct unparseable-value counts) |

**What is wrong.** Rows that fail observation_from_row are counted before the from/to window is applied, so a bad reading from a date the caller excluded raises `unparseable_values` and triggers the 'were left out' caveat. The denominator printed is page.records.len() (up to 2,000), not the matched rows.

**How it fails.** A station emits 'N/A' on 2026-07-01 only. get_climate_observations{from:'2026-08-01'} returns unparseable_values: 1 and a caveat '1 of 2000 rows ... not a number and were left out', implying the caller's window lost a reading when none in its window was lost.

**Evidence.** climate.rs:780-791 `None => unparseable += 1` precedes the `within` check only on the Some branch; climate.rs:865-873 uses `page.records.len()`.

**Suggested fix.** Parse the date first and only count unparseable values for rows inside the window, or document the field as 'in the 2,000 rows read'.

**Second reviewer.** climate.rs:777-791 increments unparseable for a row before the within() window check, and the caveat at 865-873 prints page.records.len() as denominator. A bad row outside the window triggers the caveat.

---

<a id="cr-085"></a>

### CR-085 — Name resolver can pick a count column spelled `Nonbre_`, and a file-name column

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/columns.rs:141-254` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tabular row tools resolve column names and formats correctly: control characters, count columns) |

**What is wrong.** The count guard only recognises the prefixes nombre/nombres/nbr/nb, while the name prefix match also accepts `non*` to absorb the portal's Nom/Non typo. A count column with the same typo (`Nonbre_lacs`) passes both tests; `Nom_fichier` (a file name) is also accepted. The property test only forbids `nombre`/`nbr` prefixes, so it cannot catch this.

**How it fails.** Columns of agridata resource 2358dc86-1ea8-479c-9430-7a86330d6c76 are [Annee, Delegation_fr, Delegation_ar, Nonbre_lacs, ...]; resolve(Field::Name, ..) returns Some("Nonbre_lacs"), a lake count presented as the row name (via the public resolve/resolve_all and as the `likely_now` drift hint). Production tools use pinned names or Year/Place only, so the impact is limited to library callers and drift messages.

**Evidence.** columns.rs:141 `COUNT_PREFIXES = ["nombre","nombres","nbr","nb"]`; columns.rs:252-254 `starts_with("nom") || starts_with("non")`; tests/column_properties.rs:340-341 only checks `nombre`/`nbr`; fixtures/ckan/agridata_domain_schemas.json les-lacs-collinaires-gouvernorat-de-ben-arous.

**Suggested fix.** Add `nonbre` (and `nonb`) to COUNT_PREFIXES, exclude `nom_fichier`, and extend the property test to every count spelling in the corpus.

**Second reviewer.** COUNT_PREFIXES lacks 'nonbre' (columns.rs:141); the prefix filter accepts starts_with('non') (columns.rs:252). Fixture agridata_domain_schemas.json:3322-3331 lists [Annee, Delegation_fr, Delegation_ar, Nonbre_lacs, ...] with no other nom*/non* column, no exact candidate matches, so Nonbre_lacs is returned. Impact limited as the finding says. Did not execute the resolver.

---

<a id="cr-086"></a>

### CR-086 — parse_dms silently shifts components when a degree/minute/second part is empty or unparseable

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/places.rs:274-308` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Place and taxi tools stop silently dropping resources or ignoring location arguments) |

**What is wrong.** parse_dms splits on the DMS symbols, drops empty or non-numeric parts with filter_map, and then reads degrees, minutes and seconds by position. A missing or garbled middle component moves the later ones up a slot. The comment (places.rs:275-277) claims an empty field 'parses as zero', which the filter makes false. A hemisphere letter placed before the degrees ('E 10°9'27"') is also dropped, so minutes become degrees. Results land inside the Tunisia box, so the bounds check does not catch them.

**How it fails.** Longitude cell `10°'27.93"E` (minutes omitted) parses to digits [10, 27.93] giving 10.4655 instead of 10.0077. A Python replica of the algorithm gives 36.065 for `36°'3.90"N` (true 36.0011) and 9.4655 for `E 10°9'27.93"`. The row is returned at a wrong location with no warning, and appears in radius results.

**Evidence.** places.rs:283-293 `.filter(|part| !part.is_empty()).filter_map(|part| part.parse::<f64>().ok())`; Python replica of the algorithm run by the analyst printed 36.065, 9.4655, 36.065 for: dms("36°'3.90\"N") = 36.065; unit test places.rs:836-840 covers only trailing omissions.

**Suggested fix.** Parse with explicit positions: split keeping empty fields, require each present field to parse (else None), reject minutes or seconds >= 60 and any prefix/suffix other than one trailing hemisphere letter. Add tests for `36°'3.9"N`, `E 10°9'27"`, and `36°5x'`.

**Second reviewer.** parse_dms (places.rs:283-293) splits on symbols and filter(!empty).filter_map(parse) so an empty or garbled middle part shifts later components up; the comment 'empty field parses as zero' is false. '36°'3.90"N' gives parts [36,3.90] -> 36.065. Mechanism is certain; whether the portal actually contains such strings is not established (the pinned monuments data parsed to 1,210 rows with the valid form), so severity is overstated.

---

<a id="cr-087"></a>

### CR-087 — near_latitude/near_longitude/within_km ranges exist only in the JSON schema; within_km without a point is silently ignored

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/places.rs:391-401` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-12 (schema ranges added; runtime check still absent) |
| GitHub issue | (issue pending: Place and taxi tools stop silently dropping resources or ignoring location arguments) |

**What is wrong.** origin() checks only that both coordinates are present. The schemars range attributes (places.rs:137-146) are advisory and are not re-checked on the server. within_km is read only when a point is given. A model that sends an out-of-range value, or a radius with no point, gets a normal-looking answer.

**How it fails.** find_transport_stops{near_latitude:100, near_longitude:10.18, within_km:25}: haversine on latitude 100 gives distances of thousands of km (7,027 km to Tunis by replica), so the result is an empty list with no error, read as 'no stops nearby'. find_cultural_sites{query:'musee', within_km:5} ignores the radius and returns the whole country.

**Evidence.** places.rs:391-401 origin() only matches presence; places.rs:465 `let within_km = args.within_km.unwrap_or(25.0).max(0.0);` used only inside `if let Some(origin) = near`.

**Suggested fix.** Return InvalidArguments when latitude is outside [-90,90] (ideally the Tunisia box), longitude outside [-180,180], or within_km is given without a point. Add unit tests beside half_a_coordinate_is_refused_rather_than_ignored.

**Second reviewer.** origin() (places.rs:391-401) checks only presence; within_km is used only inside the near branch (places.rs:465, 556); a grep shows no other runtime validation in the crate (only schemars ranges at places.rs:137-146). Out-of-range latitude gives empty result without error; within_km without a point is ignored. Matches TOOL-12 residue.

---

<a id="cr-088"></a>

### CR-088 — Places tools re-read every pinned resource, sequentially and uncached, on every call and every page

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/places.rs:480-590` |
| Category | performance |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window) |

**What is wrong.** find_in_on loops resources and pages with an awaited datastore_search per page and no cache, and paging via next_offset re-runs the entire read each time. The transport stops collection alone needs at least 15 requests (8,148 + 2,617 rows at 1,000 per page, plus three small resources). The ResourceMap TOML is also reparsed per call. tn-ckan-client has no cache.

**How it fails.** A model pages through all 10,902 stops at limit 200: 55 calls x at least 15 sequential requests = more than 800 portal requests, at the client's 5 rps about 2.7 minutes of cumulative waiting, each call slow (>3 s) and each exposed to partial-read caveats on a flaky portal.

**Evidence.** places.rs:480-590 sequential `client.datastore_search(...).await` inside `loop`; resource_map.rs:146-165 parse per call; transport_live.rs:87-99 row counts.

**Suggested fix.** Cache the mapped rows per (portal, resource) with a TTL via tn-cache (the crate already depends on it), or fetch resources concurrently; at least cache the parsed ResourceMap in a OnceLock.

**Second reviewer.** find_in_on pages sequentially with awaited datastore_search per page (places.rs:483-590) and no caching; grep finds no Cache use in tn-http or tn-ckan-client and ResourceMap::openculture()/transport() reparse the TOML on each call (resource_map.rs:146-165). The request/time arithmetic is an estimate, not measured.

---

<a id="cr-089"></a>

### CR-089 — No offline test for the row query, file read, PDF read or format resolution paths

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:202-794` |
| Category | test-gap |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Offline tests cover the partial-failure, caveat and row-reading branches of list, find and row tools) |

**What is wrong.** query_rows (rows path, total/next_offset, UncertainHeader), read_tabular (cache, windowing, sheet selection), read_pdf and catalog::resolve_format are exercised only by feature-gated live tests or by unit tests of their helpers. fixtures/ckan holds no datastore_search, facet or file fixture, so a regression in paging maths, sanitising of rows or format resolution would pass the offline suite.

**How it fails.** A change to the `next_offset` expression at rows.rs:261-264 or the facet matching at catalog.rs:460-463 would pass cargo test offline and fail only when someone runs the live suites against a reachable portal (currently none of the .tn portals is reachable from CI-like environments).

**Evidence.** grep for `query_rows(`, `read_tabular(`, `read_pdf(` outside server.rs finds only tests/transport_caveat_live.rs:42 and tests/transport_live.rs:350,382 (live); resolve_format has no test in catalog.rs:1188-1971 names.

**Suggested fix.** Add a fake-portal test (as server.rs:2255 does for search) with recorded datastore_search, facet and a small CSV/XLSX/PDF served locally.

**Second reviewer.** Partly wrong: the claim that query_rows is only exercised live is false, server.rs:2470-2525 drives query_tabular_dataset through a loopback routing_portal with a datastore_search body (rows outcome and source URL asserted). But it asserts neither total/next_offset nor sanitising. No offline test found for read_tabular (cache/window/sheet), read_pdf end-to-end or resolve_format (no test in rows.rs test names list; catalog.rs tests only assert no res_format without a client). Core of the gap holds, evidence overstated.

---

<a id="cr-090"></a>

### CR-090 — Offset past the end returns an empty page with no error or caveat

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:254-264` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation) |

**What is wrong.** tn_mcp_common::check_offset exists so that an offset beyond the answer is refused rather than read as 'no data' (window.rs:188-203, used in agri.rs:416 and the INS tools), but query_rows and read_tabular do not call it.

**How it fails.** query_tabular_dataset offset=10000 on a 300-row resource returns outcome rows with rows [], returned 0 and no next_offset; read_tabular_resource offset=5000 on a 300-row sheet returns rows [] with total_rows_parsed 300 and no caveat. A model that cached a next_offset from a longer earlier result reads this as an empty table.

**Evidence.** No `check_offset` in rows.rs (grep: only agri.rs:416 and tn-ins-client); rows.rs:496-497 computes returned/next_offset without a bounds check.

**Suggested fix.** Call check_offset(offset, total) in read_tabular, and in query_rows when the portal reports a total.

**Second reviewer.** No check_offset in rows.rs (grep shows only agri.rs:416); check_offset (window.rs:234-240) would refuse offset>=total. rows.rs:496-497 computes next_offset with no bounds check; the PDF path has its own past-the-end refusal (test rows.rs:1160) so the gap is specific to the two row tools.

---

<a id="cr-091"></a>

### CR-091 — query_tabular_dataset points at read_tabular_resource for files on hosts known to be dead

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:336-342` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals) |

**What is wrong.** catalog::access_hint checks ORPHANED_HOSTS before recommending read_tabular_resource ('This file is not retrievable'), but rows::not_queryable builds its next_step from the format alone and never consults the host list, so the two entry points give opposite advice for the same resource.

**How it fails.** A CSV resource on openbaladiati.tn (900 national-catalog resources): get_dataset_metadata says not retrievable; query_tabular_dataset returns 'Call `read_tabular_resource` with resource_id ...', and the follow-up call fails with a 404/host error after a wasted download attempt.

**Evidence.** rows.rs:336-342 matches only on format; catalog.rs:872-878 `if let Some((host, why)) = orphaned_host(&resource.url)` returns the not-retrievable hint.

**Suggested fix.** Call catalog::access_hint (or orphaned_host) from not_queryable.

**Second reviewer.** not_queryable (rows.rs:317-350) matches on format only; no orphaned_host call, whereas catalog::access_hint checks orphaned_host first (catalog.rs:872-878).

---

<a id="cr-092"></a>

### CR-092 — An empty-string format hides a usable mimetype, so readable files are refused

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/rows.rs:402-407` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tabular row tools resolve column names and formats correctly: control characters, count columns) |

**What is wrong.** The format hint is `resource.format.as_deref().or(resource.mimetype)`. An empty `format` is Some(""), so the mimetype fallback is never consulted. catalog.rs:879-880 states that empty-string formats occur upstream and trims them for hints, but read_tabular and read_pdf do not. tn-tabular's TabularFormat::parse("") returns UnsupportedFormat.

**How it fails.** A resource with format "" and mimetype "text/csv" (or a .xlsx URL): access_hint says 'no format declared, treat the URL as a plain download', and read_tabular_resource fails with Unsupported format `` although the file is a CSV that the tool could read. Same for read_pdf_resource with mimetype application/pdf.

**Evidence.** rows.rs:402-406 `.format.as_deref().or(resource.mimetype.as_deref()).unwrap_or("")`; rows.rs:724-728 same pattern; catalog.rs:879 'Empty-string formats occur upstream'; tn-tabular/src/format.rs:46-66 returns Err for "".

**Suggested fix.** Filter out blank/whitespace formats before the `or`, and as a last resort infer from the URL extension.

**Second reviewer.** rows.rs:402-406 uses as_deref().or(mimetype): Some("") wins. TabularFormat::parse("") falls to UnsupportedFormat (format.rs:46-66). read_pdf uses the same pattern (rows.rs:724-728); there an empty format makes `declared` empty so the pdf check fails. catalog.rs:879 comment confirms empty formats occur upstream. Not run, but the control flow is unambiguous.

---

<a id="cr-093"></a>

### CR-093 — Pinned-intermediate expiry signal exists only on the CKAN binaries, though tn-interieur-mcp also depends on the pinned certificate

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/runtime.rs:58-70` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter) |

**What is wrong.** check_pinned_certificate (the PinnedCertificateExpiring drift signal) is called from tn_ckan_server::runtime::serve only. TlsProfile::for_host maps *.interieur.gov.tn to Pinned (crates/tn-http/src/tls.rs:193-198), so tn-interieur-mcp depends on the same vendored Sectigo intermediate, but its main.rs (servers/tn-interieur-mcp/src/main.rs) never calls tn_http::pinned_certificate_remaining_life or emits the signal. The shared run path tn_mcp_remote::run does not call it either. The same asymmetry applies to the clean-shutdown fix: run_binary builds a runtime and calls shutdown_timeout(1s) (runtime.rs:116-123) because #[tokio::main] joins the blocking pool, but the INS, interior and environment binaries all use #[tokio::main] (servers/tn-ins-mcp/src/main.rs:16, tn-interieur-mcp/src/main.rs:23, tn-environnement-mcp/src/main.rs:18).

**How it fails.** The vendored intermediate nears expiry. tn-opendata-mcp logs and counts pinned_certificate_expiring at startup; tn-interieur-mcp, which fails with the same UnknownIssuer/expired-chain errors, emits nothing, so its operator sees only a TLS failure that looks like the ministry's fault. Separately, on a network that drops DNS, the three non-CKAN binaries can keep the process alive after their session ends for the resolver timeout, the defect run_binary was written to fix (documented as found 2026-12-08).

**Evidence.** grep -rn pinned_certificate crates servers --include=*.rs shows callers only in crates/tn-ckan-server/src/runtime.rs:66,210-226; grep -n 'tokio::main\|run_binary' servers/*/src/main.rs shows tokio::main on ins/interieur/environnement and run_binary on the five CKAN binaries. Whether the shutdown hang reproduces on the other three was not measured (the doc itself says no test can make a resolver hang).

**Suggested fix.** Move the certificate check and the runtime-shutdown policy into tn_mcp_remote::run (or a shared run_binary) so every binary gets them; call check_pinned_certificate for any family whose hosts resolve to TlsProfile::Pinned.

**Second reviewer.** tls.rs:185-198 maps *.interieur.gov.tn to Pinned; check_pinned_certificate is called only from tn-ckan-server runtime.rs:66; interieur/ins/environnement mains use #[tokio::main]. The in-repo rationale at tn-mcp-remote/src/runtime.rs:35-41 ('exactly one host, catalog.data.gov.tn') is stale against tls.rs, which itself supports the finding. Shutdown-hang on the non-CKAN binaries is unmeasured (doc admits no test can reproduce it); cert expires 2036 so low severity holds.

---

<a id="cr-094"></a>

### CR-094 — A portal refused by TN_REFUSE_PLAINTEXT is reported with fields whose documented meaning is 'will be re-checked' and 'first check still running'

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:57-67` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: CKAN status and schema tools report the true cause: limiter queueing, failed datastore search, refusal) |

**What is wrong.** `PortalReport::build` maps `PortalStatus::Refused` to `Reachability::Unavailable` (server.rs:124-126) and leaves `checked_at` as `None`, because a refused portal is never checked (registry.rs:716-730). The output schema documents `reachability: unavailable` as 'A portal that is unavailable is checked again every five minutes, and by the first call that needs it after that' (server.rs:57-60) and `checked_at` as 'Absent while the first check is running' (server.rs:61-62). The same closure feeds `/readyz` (runtime.rs:74-87), whose `PortalHealth.checked_at` is documented the same way (crates/tn-mcp-remote/src/health.rs:43-46). So for a refused portal the structured fields say 'still on its first check / will come back', while only the free-text reason and one caveat say it never will. `report_when_settled` likewise logs 'checking again every five minutes' when every configured portal is refused (registry.rs:558-562).

**How it fails.** Deployment with TN_REFUSE_PLAINTEXT=1: `list_portals` returns for openculture `available:false, reachability:"unavailable"`, no `checked_at`. A client or dashboard that follows the schema treats it as a portal still connecting or due a re-check and keeps polling; `tn-openculture-mcp` started this way logs 'no portal answered its first check; ... checking again every five minutes' although nothing will ever be checked.

**Evidence.** Reproduced offline with a script written for this audit: `{"id": "openculture", "available": false, "reachability": "unavailable", "checked_at": "<absent>", "unavailable_reason": "this portal serves no HTTPS, and this deployment refuses plaintext HTTP (TN_REFUSE_PLAINTEXT=1)"}`. Schema text: server.rs:57-62.

**Suggested fix.** Add a `refused` variant to `Reachability` (and a matching state in `PortalHealth`), or at least amend both field descriptions; make `report_when_settled` count refused portals separately.

**Second reviewer.** PortalStatus::Refused maps to Reachability::Unavailable with no checked_at, while field docs say unavailable portals are rechecked every five minutes and checked_at absent means first check running.

---

<a id="cr-095"></a>

### CR-095 — Docs and tool descriptions give taxi and culture figures that the code does not deliver

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:363-368` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | Related to AUDIT-2026-11-27 undated-figure item (partly fixed: dated in the map, not in descriptions) |
| GitHub issue | (issue pending: Hand-typed statistics in tool text and caveats are bound to dated measurements or removed) |

**What is wrong.** find_cultural_sites says it 'Reads five pinned resources — 1,452 rows', and README.md:850/858 repeat 1,452 rows and '1,251 lines across 19 governorates'. The tool returns about 1,210 mapped rows (culture_live.rs:108-111), and the 19 includes governorates with zero rows or no DataStore (Sousse is not DataStore-active; Beja, Medenine, Manouba, Mahdia, Jendouba hold 0 rows per the fixture). Dated figures are partly undated in the descriptions (AUDIT ISS-undated figures, AUDIT-2026-11-27.md:1000).

**How it fails.** A caller or maintainer trusts '1,452 rows' and treats a result of about 1,210 places as a failure, or trusts '19 governorates' and expects lines for all of them.

**Evidence.** server.rs:363-367; README.md:850,858; fixtures/ckan/transport_taxi_schemas.json zero-row resources; tests/culture_live.rs:108-115.

**Suggested fix.** State 'rows surveyed' versus 'rows mapped', date the figure, and say how many governorates have non-empty files.

**Second reviewer.** server.rs:363-367 says '1,452 rows on 2026-08-03' which is dated and refers to rows read, not mapped. The taxi tool description in server.rs carries no figures; the README (850,858) does say '1,251 lines across 19 governorates', while the fixture shows only 13 governorate resources with rows (1,251 is the sum of rows). So drift exists in the README but the cited file/lines mostly do not show it.

---

<a id="cr-096"></a>

### CR-096 — Arguments are validated after the portal lookup, so a malformed id waits ten seconds and is reported as a portal outage

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:893-896` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Identifiers are validated inside each client, so malformed ids fail before any portal request) |

**What is wrong.** `get_dataset_metadata` and `get_resource_schema` call `self.portal(id).await?` (which may wait `WAIT_FOR_CHECK` = 10 s, registry.rs:82 and :881-890) before `catalog::checked_dataset_id` / `checked_resource_id` (server.rs:893-896 and 988-991). A call whose identifier can never be valid is therefore answered with a retryable `portal_unavailable` after a wait, and the model is told to try again in a minute with the same bad argument. `get_climate_observations` does it the other way round on purpose (server.rs:631-633: 'Before the portal: a malformed date is the model's to fix, now and offline').

**How it fails.** `get_dataset_metadata {"dataset": "NOT A VALID ID !!"}` while `data-gov-tn` is still on its first check or is down: the answer after 10.0 s is `portal_unavailable ... Try again in a minute`, `retryable: true`. The model retries the same invalid call instead of fixing the argument.

**Evidence.** Reproduced offline with a script written for this audit: `{"tool": "get_dataset_metadata", "args": {"dataset": "NOT A VALID ID !!"}, "seconds": 10.0, "isError": true ... "error":"portal_unavailable" ... "retryable":true}`. Code: server.rs:894 `let (client, profile) = self.portal(id).await?;` precedes :896 `let dataset_id = catalog::checked_dataset_id(&args.dataset)?;`.

**Suggested fix.** Validate the identifier first in both tools (move the `checked_*` call above `self.portal(id)`), as `get_climate_observations` already does, and add a test that an invalid id on a down portal is `invalid_arguments`.

**Second reviewer.** get_dataset_metadata and get_resource_schema call self.portal(id).await? before checked_dataset_id/checked_resource_id (server.rs:894-896, 988-991).

---

<a id="cr-097"></a>

### CR-097 — `fetch` presents a harvested copy as the dataset itself: the harvest caveat exists only on `get_dataset_metadata`

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1292-1353` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | Same class as the harvested-copy fix made for get_dataset_metadata (cited in code as TOOL-25, server.rs:956-959) and TOOL-23 (AUDIT-2026-11-27.md:1955-1961, duplicates in deep search, open); the fetch path is not mentioned in either and is still present. |
| GitHub issue | (issue pending: Search hits identify their portal and retrieval time and carry caveat fields like other tool results) |

**What is wrong.** `get_dataset_metadata` attaches `catalog::harvest_caveat` when the national catalog's record is a copy of a sector-portal dataset (server.rs:956-964; the caveat says the original 'can differ - other resources, another DataStore status, downloads that answer', crates/tn-ckan-server/src/catalog.rs:1099-1103). `fetch_dataset`, the same lookup for search-and-fetch clients, builds its metadata from `provenance()` only (server.rs:1346-1352 and 1414-1426): portal-sourced-text, the sanitiser note and plaintext transport. `DocumentMetadata.caveats` is the field the contract leaves free for exactly this (crates/tn-mcp-common/src/discovery.rs:115-120), and it is not used for it. The deep `search` also returns the copy and the original as two unrelated hits (prior TOOL-23).

**How it fails.** On `tn-opendata-mcp`, `search` returns a `data-gov-tn:dataset:<uuid>` hit for a dataset harvested from openculture; `fetch` of that id returns the copy's text and resource list with no word that it is a copy. The model follows a copied resource whose download host is dead (the case the caveat was written for) and concludes the data is unavailable, although the original on `openculture` works.

**Evidence.** server.rs:960-963 `if id == PortalId::DataGovTn && let Some(caveat) = catalog::harvest_caveat(&package, &self.registry.ids()) { envelope = envelope.with_caveat(caveat); }` has no counterpart in `fetch_dataset` (server.rs:1292-1353); `grep -n harvest_caveat crates/tn-ckan-server/src/server.rs` matches only line 961. The existing test `a_harvested_copy_says_where_its_original_is` (server.rs:2214-2252) exercises `get_dataset_metadata` only.

**Suggested fix.** In `fetch_dataset`, when `profile.id == PortalId::DataGovTn`, push `catalog::harvest_caveat(&package, &self.registry.ids())` into the caveats passed to `DocumentMetadata::new`, and extend the harvested-fixture test to `fetch`.

**Second reviewer.** harvest_caveat is referenced only at server.rs:961 (get_dataset_metadata); fetch_dataset builds metadata from provenance only.

---

<a id="cr-098"></a>

### CR-098 — On the single-portal binaries the advertised `portal` argument still says 'Defaults to `data-gov-tn`' and lists four portals

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1543-1569` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | TOOL-06 / MCP-07 (AUDIT-2026-11-27.md:969-986) fixed the behaviour (default portal, tool filtering); the schema text was not updated and is still present. |
| GitHub issue | (issue pending: Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals) |

**What is wrong.** The argument docs that become the JSON-schema descriptions say 'Portal to query. Defaults to `data-gov-tn`' (server.rs:1545, :1553, :1564; the same sentence in catalog.rs:97 and rows.rs:50, :85, :570). Since TOOL-06 the default is `default_portal`: the national catalog when served, otherwise the first portal the binary has (server.rs:342-351), which README.md:238-239 states correctly. The schema is not specialised per binary (`router_for` only removes routes, server.rs:315-325), so `tn-agridata-mcp`, `tn-transport-mcp` and `tn-openculture-mcp` advertise a default they do not have and an enum of four portals of which three are always refused with 'is not served here'. Only the bundle's schemas are pinned in a golden file (tests/conformance/golden/tool-schemas/tn-opendata-mcp.json); the single-portal golden pins names only.

**How it fails.** A model connected to `tn-agridata-mcp` wants the national catalog, reads 'Defaults to `data-gov-tn`' and omits `portal`: it silently receives agridata's results (the envelope's `source.portal` says so, the schema did not). Or it passes `portal: "data-gov-tn"` because the enum offers it and gets `invalid_arguments: portal `data-gov-tn` is not served here`.

**Evidence.** server.rs:1545 `/// Portal to query. Defaults to `data-gov-tn`.` vs server.rs:345-349 `if configured.is_empty() || configured.contains(&PortalId::DataGovTn) { PortalId::DataGovTn } else { configured.first().copied()... }`; README.md:238-239 'every tool that takes `portal` defaults to the one it serves'.

**Suggested fix.** Word the argument neutrally ('Defaults to the national catalog when this server fronts it, otherwise to the portal it serves') or post-process the advertised schema in `router_for`/`advertised_for` to restrict the enum and state the real default; pin the single-portal schemas in golden files too.

**Second reviewer.** Argument docs say 'Defaults to `data-gov-tn`' (server.rs:1545,1553) while default_portal (336-352) picks the first configured portal when the national catalog is not served.

---

<a id="cr-099"></a>

### CR-099 — `title_ar` is documented and described as the Arabic title, but real portal records carry the French title there

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/server.rs:1636-1647` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: title_ar and notes_ar are no longer presented as Arabic when portals fill them with French) |

**What is wrong.** `DatasetDetail.title_ar` is documented as 'Arabic title' (server.rs:1637-1640) and the instructions say 'Dataset titles exist as both `title` and `title_ar`' (server.rs:40). Both recorded fixtures have `title_ar` identical to the French `title` (fixtures/ckan/data-gov-tn/package_search_rows1.json first result; package_show_harvested_2026-12-11.json). The value is passed through unchanged (server.rs:924), which is source-faithful, but nothing tells the model the field may not be Arabic, and `fetch_dataset` prints it as a second title line (server.rs:1308-1311), duplicating the French title.

**How it fails.** `fetch` of the harvested museum dataset returns text starting 'Statistiques des revenus des visites  des musées en 2018\nStatistiques des revenus des visites  des musées en 2018'. A model told that `title_ar` is Arabic concludes the dataset has an Arabic title, may offer it to an Arabic-speaking user as a translation, or skips an Arabic-only search because it believes the Arabic title was shown.

**Evidence.** python3 on fixtures/ckan/data-gov-tn/package_show_harvested_2026-12-11.json: title and title_ar both 'Statistiques des revenus des visites  des musées en 2018'; server.rs:1308-1311 pushes `arabic` after `title` unconditionally.

**Suggested fix.** Skip the second line in fetch_dataset when title_ar equals title, and reword the field and instruction text to 'the portal's second-language title field, often a copy of the French title'.

**Second reviewer.** DatasetDetail.title_ar is documented as Arabic title; fetch_dataset pushes it unconditionally (server.rs:1308-1311); the harvested fixture has title == title_ar (French).

---

<a id="cr-100"></a>

### CR-100 — find_taxi_lines governorate filter silently drops resources whose title names no governorate (Djerba, Ben Guerdane)

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/taxi.rs:240-258` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Place and taxi tools stop silently dropping resources or ignoring location arguments) |

**What is wrong.** With `governorate` set, resources are pre-filtered by `governorate.as_ref().is_some_and(same_place)`. `governorate_of` returns None for titles lacking the word 'gouvernorat'. The recorded survey has two such DataStore-active resources, 'LIGNES DES TAXIS COLLECTIFS - Djerba' (1 row) and '- Ben Guerdane' (0 rows), both in the Medenine governorate. They are excluded from every governorate-filtered call, and nothing in the result says a resource was skipped for lack of attribution. An unmatched governorate also returns an empty answer with no explanation.

**How it fails.** find_taxi_lines{governorate:'Médenine'} or {'مدنين'}: only the 'gouvernorat de Medenine' resource (0 rows) is read, so the result is an empty list plus the header line, while the Djerba line exists in the dataset. The caller concludes Medenine has no taxi lines. The same happens for a typo like 'Sfaks', which matches no resource and returns an empty result with no caveat.

**Evidence.** fixtures/ckan/transport_taxi_schemas.json resources: `True None | LIGNES DES TAXIS COLLECTIFS - Djerba | 1` and `True None | ... - Ben Guerdane | 0`; taxi.rs:251-257 `.is_some_and(|g| tn_mcp_common::same_place(g, needle))`; test taxi.rs:691 asserts only 19 of 21 titles parse.

**Suggested fix.** When a governorate filter is given, report the DataStore-active resources with no parsed governorate in a PartialCoverage caveat (name them), or read them and mark `governorate: null`. Add a hand-maintained title-to-governorate override for Djerba/Ben Guerdane (Medenine). Emit a caveat when the filter matches no resource.

**Second reviewer.** taxi.rs:240-258 keeps only resources whose governorate_of() parsed and matches the filter. Fixture shows 'LIGNES DES TAXIS COLLECTIFS - Djerba' (datastore_active, 1 row) and '- Ben Guerdane' with governorate None; they are dropped for every filtered call, and no caveat is added when wanted is empty or when unattributed resources are skipped. Real but affects about 1 line, so medium is high.

---

<a id="cr-101"></a>

### CR-101 — taxi resources_read counts attempted resources and column-less resources are skipped without a trace

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/src/taxi.rs:273-330` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs) |

**What is wrong.** `resources_read` is set to wanted.len(), which includes resources whose request failed and resources with no non-_id column (skipped with `continue`, no caveat). The field name and the README description imply the opposite.

**How it fails.** If three of twenty resources return no usable schema, the result reports resources_read: 20 with the unreadable count in a caveat only for request failures; the column-less ones appear nowhere.

**Evidence.** taxi.rs:278-285 `else { continue; }`; taxi.rs:327 `let resources_read = wanted.len();`.

**Suggested fix.** Count resources that produced rows or a header line and report skipped ones in a caveat; rename or document the field.

**Second reviewer.** taxi.rs:327 resources_read = wanted.len() (attempted, including failed); column-less resources hit `else { continue; }` at taxi.rs:278-285 with no caveat. Field name is misleading.

---

<a id="cr-102"></a>

### CR-102 — All twelve live suites are cfg-gated, #[ignore]d and return green when the portal is unreachable

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/tests/common/mod.rs:16-47` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-11 / #66 (still present) |
| GitHub issue | (issue pending: Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate) |

**What is wrong.** Only column_properties.rs runs under ci.yml's `cargo test --workspace --all-targets`. The other twelve need `--features live-tests -- --ignored`, which only portal-drift.yml runs weekly, and connect() prints and returns None so a test is green with no assertion executed. Several assertions are tolerant (e.g. `matched > 1_100`, `>= 95%`).

**How it fails.** The transport portal has been dark since 2026-10-12; every transport_live test returns early and is reported as passed, so a break in find_transport_stops wiring would not be seen by anyone reading a green run.

**Evidence.** tests/common/mod.rs:38-47 `Err(e) => { println!(...); None }`; `#![cfg(feature = "live-tests")]` and `#[ignore = ...]` at the top of each live file; AUDIT-2026-11-27.md:1738-1741.

**Suggested fix.** Make the drift workflow fail (not skip) when a portal that was answering at the previous run is unreachable, or record a skip count in the summary; keep offline loopback equivalents for each live scenario.

**Second reviewer.** tests/common/mod.rs:14-47 documents and implements skip-as-green; every tests/*.rs except column_properties.rs is live-gated; workflows run them only under portal-drift.yml with --ignored. Matches prior CODE-11.

---

<a id="cr-103"></a>

### CR-103 — resource_liveness_live probes arbitrary portal-listed URLs with a default-redirect reqwest client and no allowlist

| Field | Value |
|---|---|
| Location | `crates/tn-ckan-server/tests/resource_liveness_live.rs:447-456` |
| Category | security |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Live test suites fail loudly when a portal is unreachable, probe only allowlisted hosts, sit in their crate) |

**What is wrong.** The deliberate bare probe client follows up to 10 redirects and sends a GET to every sampled resource URL from the national catalog, including bare-IP hosts. A hostile or compromised catalog entry could point it at an internal address from a CI runner. It is live-gated and ignored, and it reads no body, but it is the one place in the crate that bypasses the family's allowlist and redirect policy.

**How it fails.** A catalog resource URL `http://169.254.169.254/latest/meta-data/` or a redirector to it is sampled by the weekly drift run; the runner makes the request (status only is recorded).

**Evidence.** resource_liveness_live.rs:447-456 `reqwest::Client::builder().timeout(...)` with no redirect policy; 564-570 `client.get(parsed.clone()).send()`.

**Suggested fix.** Set `redirect(Policy::none())`, refuse private/link-local/loopback hosts before sending, and keep the 25-s timeout.

**Second reviewer.** probe_client (resource_liveness_live.rs:447-456) builds a plain reqwest client with default redirect policy and no host filter, and sends GET to sampled catalog URLs (564-570). Code is as described, but it is a live-gated ignored test, requires a hostile catalog entry, and the family client in the same test is allowlisted. Real hardening gap in test code only.

---

<a id="cr-104"></a>

### CR-104 — Discovery accepts .xls links but every workbook is parsed as XLSX

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/environnement.rs:136-141` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Environment workbook discovery lists only parseable formats and the header-uncertainty doc matches behaviour) |

**What is wrong.** discover() harvests extensions ["xlsx","xls"], but read_environment_inventory always calls tn_tabular::parse_sheet with TabularFormat::Xlsx. tn-tabular does no sniffing (the format argument selects calamine::Xlsx or Xls). A legacy .xls workbook is listed as readable and then fails as 'malformed'. Latent today: all seven published links are .xlsx.

**How it fails.** The ministry replaces inventaire_ONAS.xlsx with inventaire_ONAS.xls. list_environment_inventories lists it; read_environment_inventory(agency=ONAS) returns an unsupported/malformed failure that blames the file.

**Evidence.** environnement.rs:136-141 `&["xlsx", "xls"]`; environnement_server.rs:375-381 `TabularFormat::Xlsx`; tn-tabular/src/parse.rs:64-67 and :263-290 dispatch on the passed format only.

**Suggested fix.** Derive the format from the link's extension (store it on Workbook) or restrict discovery to xlsx.

**Second reviewer.** discover passes ["xlsx","xls"] (environnement.rs:136-141) while the parse closure hard-codes TabularFormat::Xlsx (environnement_server.rs:375-381). Latent as claimed.

---

<a id="cr-105"></a>

### CR-105 — Workbook URLs scraped from the page are returned to the model unsanitised under a comment claiming they are allowlist-validated; they are not

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/environnement_server.rs:268-279` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |

**What is wrong.** list_environment_inventories returns `url: w.url.to_string()` with the comment 'a parsed Url, already validated against the host allowlist'. Nothing at discovery validates the host: harvest_files resolves any <a href> ending in .xlsx/.xls against the page, so an absolute href to another host is kept as written (harvest.rs:86-87). The allowlist (the whole portal family, not the single host) is applied only when download() runs. The URL field is therefore attacker-influenced portal text that is passed through raw, while the search tool uses redact_url for the same field. read_environment_inventory would refuse a non-family host, but a client can follow the listed URL with any other tool.

**How it fails.** The page (or a compromised CMS editor) adds <a href="https://evil.example/inventaire_X.xlsx">Inventaire X</a>. discover() returns 8 workbooks (plus a PartialCoverage caveat), and list_environment_inventories returns that URL as 'Download URL'. A model with a browsing/fetch tool is steered to a third-party host; the tn-http allowlist never sees it. Limit: needs control of the ministry page; the family allowlist then still blocks this server's own download.

**Evidence.** environnement_server.rs:273-277 comment and `url: w.url.to_string()`; harvest.rs:86-87 `match base.join(href) { Ok(url) => ...` with no host check; environnement.rs:99-103 allowlist is `HostAllowlist::portal_family()`; environnement_server.rs:523 `url: Some(tn_mcp_security::redact_url(&w.url))` in `search`.

**Suggested fix.** In discover(), keep only links whose host equals HOST (and scheme https) and count the rest as a ShapeChanged or caveat; correct the comment; pass the URL through the same redaction used in `search`.

**Second reviewer.** harvest_files filters links by extension of path only (harvest.rs:131-139) after base.join(href), so an absolute off-host href is kept; Workbook::from_link (environnement.rs:51-66) does no host check; list tool returns w.url.to_string() with a comment claiming allowlist validation (environnement_server.rs:273-277) while search uses redact_url (:523). Requires control of the ministry page and the family allowlist still blocks this server's download, so impact is low.

---

<a id="cr-106"></a>

### CR-106 — is_soft_404 is a bare substring test for '/pages/' over the whole document

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur.rs:214-216` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior soft-404 check no longer misfires on pages mentioning /pages/ and refused pages are not cached) |

**What is wrong.** Any real listing or detail page whose text, link or cell contains the string '/pages/' (a description quoting a Facebook /pages/ URL, a link in a data cell) is classified as the portal home page and refused as SoftNotFound ('the dataset does not exist'). On a listing page the refusal aborts the whole 21-page crawl, taking down search_interior_datasets until the page changes. The measurement behind it (0 on every recorded real page) covers 12 fixtures, not the 210 pages' free text.

**How it fails.** A dataset description reads 'Voir <https://www.facebook.com/pages/Ministere-de-l-Interieur>'. get_interior_dataset on that slug returns NotFound with the advice that the slug is wrong, though the slug came from search. If the same string appears in any listing title/anchor, parse_listing fails and the index never builds.

**Evidence.** interieur.rs:214-216 `html.contains("/pages/")`; used at :356 and :608. Fixtures: only interieur-soft-404-2026-08-15.html contains the marker (79 occurrences), the other 11 have 0 (grep -o).

**Suggested fix.** Restrict the test to structure (for example the presence of href="/fr/pages/" or '/pages/' inside nav anchors, or absence of table.table/#infodata plus the marker) and add a fixture-based test with the marker inside body text.

**Second reviewer.** is_soft_404 is literally html.contains("/pages/") (interieur.rs:214-216), used in both parse_listing and parse_detail_in. A real page quoting '/pages/' would be refused. The scenario is hypothetical for real content, fixture counts consistent (soft-404 fixture 79 matches). Low is right.

---

<a id="cr-107"></a>

### CR-107 — DataTable::header_is_uncertain is documented as 'row zero looks like data' but only means 'no rows remain'

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur.rs:503-515` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Environment workbook discovery lists only parseable formats and the header-uncertainty doc matches behaviour) |

**What is wrong.** The field doc says it is true 'when row zero looks like data rather than column names'. The code sets it only when the table has a single row (`rows.is_empty()`). The caveat shown to models ('a single row, so what is reported as its column names may be its data') matches the code, not the doc. A multi-row table whose row zero is data (no header row at all) is reported as certain.

**How it fails.** A two-row table ['Total','8924','1208'] / ['Reste','12','3'] is returned with columns = ['Total','8924','1208'] and header_is_uncertain=false; the model reads 8924 as a column name.

**Evidence.** interieur.rs:508-514 doc; :750-758 `let header_is_uncertain = rows.is_empty();` interieur_server.rs:1251-1259.

**Suggested fix.** Either rename/document the field accurately or implement the heuristic (mostly numeric row zero) as documented.

**Second reviewer.** Field doc says 'row zero looks like data' (interieur.rs:508-515) but the code sets header_is_uncertain = rows.is_empty() (interieur.rs:750-758).

---

<a id="cr-108"></a>

### CR-108 — Crawled index is neither de-duplicated nor reconciled with the stated total; a 60-page cap truncates unreported; total_in_catalogue is not 'as the portal states it'

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:652-696` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior catalogue index is de-duplicated, checked against the stated total and flags a capped crawl) |

**What is wrong.** catalogue_in appends every parsed row of every page. There is no slug de-duplication (the live census test de-duplicates, interieur_live.rs:565-571), no check that the row count equals stated_total, and the only completeness caveat compares against the constant 210 (:878-885). If the stated total exceeds 600 the loop stops at MAX_LISTING_PAGES with no caveat. The sibling doc on DatasetSearch.total_in_catalogue says 'as the portal states it' but the code assigns rows.len() (:780).

**How it fails.** The listing is paged by sort order and the crawl takes 21 requests over about 5 s while readers tick view counters; a row moves between page 7 and 8. The index then holds a dataset twice and misses another, 210 rows total, so no caveat fires; `matched` double counts and the missing dataset is unsearchable until the 12 h TTL ends. Likewise a portal that states 700 datasets is read to 600 and reported as the full catalogue.

**Evidence.** interieur_server.rs:658-693 loop with `all.extend(...)`; :780 `let total_in_catalogue = rows.len();`; :246-247 doc; :878-885 caveat only when `< EXPECTED_DATASETS`; tests/interieur_live.rs:565-571 `if !slugs.contains(&row.slug)`. Whether the portal's sort is stable is not established (map section 13).

**Suggested fix.** De-duplicate by slug, compare rows with the stated total (caveat PartialCoverage with both figures), and flag when the page cap was hit.

**Second reviewer.** catalogue_in loop does all.extend(parse_listing) with no slug dedup or reconciliation with stated_total, cap MAX_LISTING_PAGES via .min; total_in_catalogue = rows.len() while doc says 'as the portal states it' (interieur_server.rs:246-247, 780). Row-shift mid-crawl scenario is speculative (portal sort stability unknown), but the missing checks are real.

---

<a id="cr-109"></a>

### CR-109 — A soft-404 page is cached for 24 h although the error docs say it is never cached

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:723-752` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Interior soft-404 check no longer misfires on pages mentioning /pages/ and refused pages are not cached) |

**What is wrong.** detail_in caches the raw HTML returned by dataset_page_in under the slug key and only afterwards runs parse_detail_in, whose is_soft_404 check refuses it. So a wrong or not-yet-published slug stores the ministry home page (about 52 KB) for the page-cache TTL (24 h + 24 h grace) and every later call re-parses it into SoftNotFound. CrawlError::SoftNotFound documents 'the response is never cached'. Any caller can fill the 256-entry/256 MiB cache with arbitrary [a-z0-9-] slugs, evicting real pages.

**How it fails.** A model guesses slug 'accidents-2023', gets NotFound, the ministry publishes it next day: calls for 24 h still hit the cached home page and answer NotFound. Or a client loops over 300 invented slugs: each costs one upstream GET (rate-limited) and one cached home page, pushing legitimate division pages out.

**Evidence.** error.rs:108-111 `so this is a hard failure and the response is never cached`; interieur_server.rs:737-743 `get_or_refresh(... client.dataset_page_in(locale, &wanted).await.map_err(to_failure))` returns Ok(String) unchecked; interieur.rs:925-930 `text()` only checks UTF-8; soft check at interieur.rs:608 runs after caching (interieur_server.rs:747-750).

**Suggested fix.** Run is_soft_404 inside the refresh closure and return SoftNotFound from it so the cache stores nothing; keep parsing separate.

**Second reviewer.** detail_in's get_or_refresh closure returns the raw page String from dataset_page_in (text() only checks UTF-8) and caches it; is_soft_404 runs only later inside parse_detail_in. So the home page is cached under the slug key, contradicting the 'never cached' wording in error.rs. Cache TTL value not re-measured.

---

<a id="cr-110"></a>

### CR-110 — Offset beyond the end returns an empty page instead of being refused, unlike the shared paging convention

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/src/interieur_server.rs:819-851` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Paged tools apply one rule for an offset past the end and the Environment fetch reports truncation) |

**What is wrong.** tn_mcp_common::check_offset exists so that an offset at/after the end is refused ('an empty page reads as this selection has no data'), and is used by INS and agridata tools. search_interior_datasets and read_environment_inventory do not call it: skip(offset) yields zero rows and the tool answers success with returned: 0.

**How it fails.** read_environment_inventory(agency=ANPE, offset=5000) on a 120-row sheet returns rows: [] and returned: 0 (total_rows 120 is present, but a caller that checks only `rows` reads an empty inventory). Same for search_interior_datasets(offset=300).

**Evidence.** interieur_server.rs:819-851 `.skip(offset).take(limit)`; environnement_server.rs:411-426; tn-mcp-common/src/window.rs:188-232 (`check_offset`) and its callers `tn-ins-client/src/observations.rs:1262`, `tn-ckan-server/src/agri.rs:416`.

**Suggested fix.** Call tn_mcp_common::check_offset(offset, matched/total) in both tools.

**Second reviewer.** Both tools use skip(offset).take(limit) with no check_offset call (interieur_server.rs:819-851, environnement_server.rs:411-426); check_offset is used in tn-ins-client observations.rs:1262 and tn-ckan-server agri.rs:416.

---

<a id="cr-111"></a>

### CR-111 — All of crates/tn-html-crawl/tests/ is live-gated and ignored, and the offline suite leaves the highest-risk branches untested

| Field | Value |
|---|---|
| Location | `crates/tn-html-crawl/tests/interieur_live.rs:12` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Offline tests cover the interior crawler's Arabic fallback failure, rowspan tables and Arabic generic search) |

**What is wrong.** reachability.rs, interieur_live.rs and environnement_live.rs each start with #![cfg(feature = "live-tests")] and #[ignore]; no file in tests/ runs in the default suite. Offline coverage of server behaviour rests on unit tests with recorded HTML and on the conformance suite. Not covered anywhere that was found: the Arabic-fallback failure path ([CR-035](code-review.md#cr-035)), rowspan tables ([CR-032](code-review.md#cr-032)), the generic `search` with Arabic ([CR-033](code-review.md#cr-033)), fetch truncation ([CR-031](code-review.md#cr-031)), an extra row in a division source ([CR-030](code-review.md#cr-030)), soft-404 caching ([CR-109](code-review.md#cr-109)), a page whose text contains '/pages/' ([CR-106](code-review.md#cr-106)), duplicate slugs across pages ([CR-108](code-review.md#cr-108)), a .xls link ([CR-104](code-review.md#cr-104)), offset past the end ([CR-110](code-review.md#cr-110)).

**How it fails.** Each of the defects above can be introduced or fixed without any default test turning red.

**Evidence.** tests/interieur_live.rs:12, tests/environnement_live.rs:32, tests/reachability.rs:35 `#![cfg(feature = "live-tests")]`; grep of tests/conformance for InterieurClient::over shows five tests (sanitisation_behaviour_others.rs:775-1045) covering sanitisation, totals, citation and an Arabic search.

**Suggested fix.** Add loopback-server tests (the `over(...)` constructors already exist) for the cases listed.

**Second reviewer.** All three files in crates/tn-html-crawl/tests/ start with #![cfg(feature = "live-tests")] (grep). The specific untested-branch list was not exhaustively verified, but F01-F12 each correspond to code I read with no mention of such tests in the inspected areas.

---

<a id="cr-112"></a>

### CR-112 — Vendored TunTrust asset header cites a nonexistent test and misstates scope

| Field | Value |
|---|---|
| Location | `crates/tn-http/assets/tuntrust-services-ca.pem:57-68` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Source comments and vendored asset headers cite tests and measurements that exist in the repository) |

**What is wrong.** The header says the anchor serves two hosts 'and nothing else', cites `tuntrust_live.rs` as the guard (file does not exist; the live test is tests/live_tls.rs::agridata_verifies_through_the_vendored_tuntrust_anchor), and says tests/tuntrust_chain.rs checks this file against the fixture, but that test reads the fixture's own intermediate (chain()[1]) and never opens the asset. tls.rs:199-222 also routes marchespublics.gov.tn to this anchor.

**How it fails.** A maintainer replacing the asset with a wrong certificate would not be caught by the test the header promises; a reader trusts a guard that does not exist.

**Evidence.** grep for tuntrust_live in crates/tn-http returns only the asset header; tuntrust_chain.rs:208-272 uses the fixture chain.

**Suggested fix.** Fix the header and add a test asserting the asset's SHA-256 equals the fixture intermediate's.

**Second reviewer.** Asset header cites tuntrust_live.rs, which exists nowhere (grep only hits the asset). tests/tuntrust_chain.rs reads only the fixtures/tls chain and never the asset (the only include_bytes of the asset are in tls.rs 40 and its unit test 837). tls.rs:199-222 also routes marchespublics.gov.tn to TunTrust, so 'two hosts and nothing else' is wrong. Doc drift, low.

---

<a id="cr-113"></a>

### CR-113 — Third-party-controlled and dead domains stay on the HTTPS allowlist with the public-CA trust profile, so a portal-listed https URL to them is fetched and parsed

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/allowlist.rs:81-90` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #59 (closed) chose to keep the entries; the TLS reachability consequence was not recorded. Still present at the audit commit. |
| GitHub issue | (issue pending: Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist) |

**What is wrong.** RESOURCE_HOSTS keeps openbaladiati.tn and app.openbaladiati.tn (and other municipal CMS hosts) on the allowlist 'as a record'. catalog.rs:791-797 states the openbaladiati.tn domain 'now serves an unrelated blog' and app.openbaladiati.tn is NXDOMAIN, i.e. the name is held by a third party or free to be re-pointed. tls.rs:707-720 gives both the Standard profile (ordinary public CA trust), so https to them is not refused; only plaintext is, and the existing mitigation is 'every URL on all four is http://'. That is a property of today's catalogue data, not of the code. Allowlist membership is the sole control on what a portal-supplied resource URL may fetch, and these entries make the family trust whoever controls those names. The bytes then go to the in-process XLSX/XLS/PDF parsers (see [TD-094](tech-debt-register.md#td-094)), which have open memory-exhaustion findings ([CR-010](code-review.md#cr-010), [CR-007](code-review.md#cr-007)).

**How it fails.** Anyone able to add or edit a resource on the national catalogue (a harvest source or a publisher account) sets a resource url to <https://openbaladiati.tn/x.xls>, or the owner of the lapsed domain obtains a certificate for it. A caller runs read_tabular_resource on that resource id: HostAllowlist::portal_family() permits the host, the Standard TLS profile verifies the chain, 32 MiB of attacker bytes are downloaded and parsed by calamine, and the crafted XLS from [CR-007](code-review.md#cr-007) (1.2 MB, 7.7 GB resident) kills the process. Equally, attacker-chosen content is returned to the model as portal data.

**Evidence.** allowlist.rs:81-90 RESOURCE_HOSTS includes "openbaladiati.tn", "app.openbaladiati.tn"; allowlist.rs:329-330 test asserts portal_family().permits("openbaladiati.tn"); tls.rs:707-720 ("openbaladiati.tn", TlsProfile::Standard, "ordinary chain, not yet exercised"); catalog.rs:791-797 'the domain now serves an unrelated blog'; tn-http/tests/live_resource_host_tls.rs:52 probes <https://openbaladiati.tn/>.

**Suggested fix.** Remove hosts proven dead or not government-controlled from RESOURCE_HOSTS (keep the record in ORPHANED_HOSTS, which already produces the 'not retrievable' hint before any request) and add a test that every RESOURCE_HOSTS entry is either on a gov.tn/transport.tn/agridata.tn suffix or carries a documented ownership justification.

**Second reviewer.** allowlist.rs:81-90 RESOURCE_HOSTS does contain openbaladiati.tn and app.openbaladiati.tn; test at allowlist.rs:326-331 asserts portal_family permits it; tls.rs:707-720 gives both Standard profile; catalog.rs:791-802 ORPHANED_HOSTS says the domain 'now serves an unrelated blog' / NXDOMAIN. would_downgrade (tls.rs:325-342) refuses only http for non-plaintext hosts, so https to these hosts passes. The module doc (allowlist.rs:47-50) itself states protection rests on the catalogue URLs being http://, i.e. data not code. Correction to the finding's wording: plaintext is not generally refused for these hosts by the code beyond would_downgrade (http to a Standard-profile host is refused as PlaintextNotPermitted, so the statement holds). The downstream crash claim depends on [CR-007](code-review.md#cr-007), which is CONFIRMED in U06.verified. The exploit needs both catalogue-edit ability and control of a lapsed or third-party domain (or a CA-valid cert), so severity medium is somewhat high.

---

<a id="cr-114"></a>

### CR-114 — Retry and request-timeout passed by callers are silently replaced by for_host

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/client.rs:215-241` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client honours or rejects caller retry and timeout settings; retry, jitter and host-table rules tested) |

**What is wrong.** PortalClient::for_host overwrites config.retry and request_timeout (and rps/burst) from per-host tables, so callers passing RetryPolicy::none() or a custom timeout do not get them. tests/live_resource_host_tls.rs builds its config with RetryPolicy::none() and 30 s and passes it to for_host, so the test's stated 'no retries' does not hold; live_tls.rs sets 45 s that is also replaced.

**How it fails.** A caller/test that wants a single attempt with a 30 s ceiling calls for_host(host, ..., config{retry: none, request_timeout: 30s}) and actually gets 5 attempts and 60 s (180 s for INS), so a failing live probe takes minutes and the attempt count in errors differs from expectation.

**Evidence.** tests/live_resource_host_tls.rs:76-92 passes RetryPolicy::none() into PortalClient::for_host; client.rs:224-233 replaces retry and request_timeout.

**Suggested fix.** Document the override on for_host or let explicit non-default config values win; use with_profile in the live tests.

**Second reviewer.** client.rs:224-233 replaces retry via RetryPolicy::for_host and rate.rs apply() (370-377) overwrites request_timeout, rps, burst. live_resource_host_tls.rs:76-85 passes RetryPolicy::none() and 30 s into for_host, which are discarded. Low impact test/API-surprise issue.

---

<a id="cr-115"></a>

### CR-115 — JSON response bodies up to 32 MiB are deserialised on the async worker, outside the blocking helper

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/client.rs:304-311` |
| Category | performance |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once) |

**What is wrong.** blocking.rs documents that every parser this family runs on portal bytes is synchronous and must leave the workers, and wraps calamine, csv, lopdf, scraper and quick-xml. get_json calls serde_json::from_slice(&body) inline on whatever task awaits it, for bodies up to DEFAULT_MAX_RESPONSE_BYTES (32 MiB), and the CKAN models then convert the tree. Typical bodies are small (largest recorded fixture is 246 KB), so the exposure is a portal that returns a very large package_search or datastore page. The stall is inference: serde_json at a few hundred MB/s puts 32 MiB in the order of 100 ms plus the allocation of the value tree; it was not measured here.

**How it fails.** A portal answers datastore_search with a 30 MiB JSON page; the parse and tree construction hold one worker for a fraction of a second per call, repeated by concurrent calls on a runtime with one worker per core; other sessions' heartbeats are delayed. Bounded, so low.

**Evidence.** client.rs:306 `serde_json::from_slice(&body)` in an async fn; blocking.rs:1-12 header listing the parsers it covers; no other caller of off_the_workers in crates/tn-ckan-client.

**Suggested fix.** Run get_json's from_slice through off_the_workers (or spawn_blocking) when body.len() exceeds a threshold such as 256 KiB.

**Second reviewer.** get_json calls serde_json::from_slice inline in an async fn (client.rs:306) for bodies up to 32 MiB; no off_the_workers in tn-ckan-client. Real stall duration is unmeasured inference; low severity is right.

---

<a id="cr-116"></a>

### CR-116 — Rate-profile comments cite a run-1 environnement measurement that is not in the repository

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/rate.rs:255-260` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Source comments and vendored asset headers cite tests and measurements that exist in the repository) |

**What is wrong.** rate.rs and portal_characterisation.rs:343-349 justify environnement's conservative stance by 'Run 1 halted on a latency knee at concurrency 16 - p95 2,603ms against 656ms'. The committed fixtures show environnement with highest_good_concurrency 24 and no knee (characterisation-2026-08-06.json). The evidence ledger test cannot check a run that is not stored.

**How it fails.** Someone raising environnement's rate on the committed fixtures finds no counter-evidence and the guard passes, while the code comment says the portal bends at 16.

**Evidence.** rate.rs:255-260 vs fixtures/portals/characterisation-2026-08-06.json environnement entry.

**Suggested fix.** Commit the run-1 fixture or reword the comment as unrecorded.

**Second reviewer.** rate.rs:255-260 and portal_characterisation.rs:346 cite a run-1 knee at 16 (p95 2,603ms); only two fixtures exist and the 08-06 environnement entry has highest_good_concurrency 24; the 2,603 figure appears in no fixture. Comment cites unrecorded evidence. Low.

---

<a id="cr-117"></a>

### CR-117 — HTTP proxy environment variables bypass the DNS public-address guard

| Field | Value |
|---|---|
| Location | `crates/tn-http/src/tls.rs:540-549` |
| Category | security |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Determine whether HTTP proxy environment variables bypass the public-address DNS guard) |

**What is wrong.** The client builder never calls no_proxy(), so reqwest honours HTTP(S)_PROXY/ALL_PROXY. With a proxy, name resolution is the proxy's and PublicOnly (SEC-22 control) is never consulted. resolve.rs:17-27 and SECURITY-MODEL.md:27 document this for proxies, but nothing checks it or surfaces it at start-up. The allowlist and redirect checks still apply, so exposure is limited to a family name resolving to a private address, set via DNS control.

**How it fails.** Process started with HTTPS_PROXY=<http://proxy:3128> and a poisoned DNS record for catalog.data.gov.tn resolved to 10.0.0.5 by the proxy: the request goes to the internal address, the guard never runs.

**Evidence.** tls.rs:540-549 has no .no_proxy(); resolve.rs:17-27 documents the gap (inference from reqwest default, not executed).

**Suggested fix.** Log a warning when a proxy env var is present, or make proxy use an explicit config option.

**Second reviewer.** No no_proxy() in the client builder (grep for proxy in src shows only comments), so reqwest's default system-proxy handling applies; resolve.rs:23-24 documents that the proxy then resolves names. The failure needs an operator-set proxy plus poisoned DNS on the proxy side, and allowlist/redirect checks still apply; reqwest default is inferred, not executed. Low severity is right.

---

<a id="cr-118"></a>

### CR-118 — Characterisation 'concurrency 24' rung never has more than 20 requests in flight

| Field | Value |
|---|---|
| Location | `crates/tn-http/tests/portal_characterisation.rs:851-867` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client tests assert what their names claim: concurrency rung, rate evidence and trust-anchor contents) |

**What is wrong.** The rung runner issues REQUESTS_PER_RUNG=20 requests in batches of min(concurrency, 20 - issued). For the rung labelled 24 the batch is 20, so the recorded 'tolerated up to 24' (agridata, transport, and 24 for four portals in 2026-08-06) was measured at 20 concurrent requests. The numbers in the fixtures and the rate profiles derived from them overstate what was tested.

**How it fails.** fixtures/portals/characterisation-2026-08-06.json reports highest_good_concurrency 24 for four portals; a reader treating that as 'portal survives 24 parallel requests' is wrong, it survived 20.

**Evidence.** portal_characterisation.rs:393-400 (LADDER top 24, REQUESTS_PER_RUNG 20) and 851-867 (batching).

**Suggested fix.** Raise REQUESTS_PER_RUNG to at least the top rung, or record the effective concurrency in the fixture.

**Second reviewer.** portal_characterisation.rs: LADDER top 24, REQUESTS_PER_RUNG 20, batch = min(concurrency, 20 - issued), so rung 24 issues 20 at once. Fixture 2026-08-06 records highest_good_concurrency 24 for four portals, which therefore were not tested at 24 in flight.

---

<a id="cr-119"></a>

### CR-119 — rate_evidence guard compares requests-per-second with a concurrency figure

| Field | Value |
|---|---|
| Location | `crates/tn-http/tests/rate_evidence.rs:181-207` |
| Category | test-gap |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client tests assert what their names claim: concurrency rung, rate evidence and trust-anchor contents) |

**What is wrong.** no_configured_rate_exceeds_what_any_portal_was_observed_to_tolerate asserts rate_is_within_evidence(rps, highest_good_concurrency): different units. The ladder measured concurrent in-flight requests, not sustained rps, so the test cannot show that 10 rps on catalog.data.gov.tn is safe; with highest_good_concurrency 16 or 24 it would pass for almost any rps.

**How it fails.** Raising catalog.data.gov.tn from 10 to 20 rps (burst 40) still passes the guard (20 > 16 would fail only above the concurrency number), giving false assurance that the rate is evidence-backed.

**Evidence.** rate_evidence.rs:195-198 assert on profile.requests_per_second vs concurrency; fixtures/portals/characterisation-2026-08-15.json records data-gov-tn highest_good_concurrency 16 with a latency knee at 24.

**Suggested fix.** State the conversion (rps ~ concurrency / latency) in the test or record sustained rps in the fixture.

**Second reviewer.** rate_evidence.rs:181-207 and rate_is_within_evidence (u64::from(rps) <= tolerated) do compare rps to a concurrency figure; fixture 2026-08-15 data-gov-tn is 16. The unit mismatch is real. The 'false assurance' impact is inference: the module's header treats concurrency as the ceiling deliberately, so it is a design weakness rather than a bug; the guard does still catch rps above the concurrency which is a loose bound.

---

<a id="cr-120"></a>

### CR-120 — tuntrust_chain 'holds no middlebox certificate' test checks only two strings

| Field | Value |
|---|---|
| Location | `crates/tn-http/tests/tuntrust_chain.rs:74-95` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: HTTP client tests assert what their names claim: concurrency rung, rate evidence and trust-anchor contents) |

**What is wrong.** the_recorded_chain_is_the_portals_own_and_holds_no_middlebox_certificate asserts the PEM text lacks 'Anthropic' and 'Egress' and that adjacent certs differ. It does not check subjects, issuers or signatures, though its header and comment claim it does. A different intercepting CA with other names would pass.

**How it fails.** The recorded fixture is replaced by a chain captured through another proxy (name 'Corp Proxy CA'); the test still passes and the verifier tests then prove things about a middlebox chain.

**Evidence.** tuntrust_chain.rs:74-95; header 23-24 claims more than the assertions.

**Suggested fix.** Verify each cert's issuer equals the next cert's subject and that the root is TunTrust Root CA.

**Second reviewer.** The test at tuntrust_chain.rs:74-95 checks only two substrings and that adjacent certs differ; no subject/issuer comparison anywhere in the file (grep subject only at line 147 for anchor extraction), while the module header (line 23) says subjects and issuers are checked. Low.

---

<a id="cr-121"></a>

### CR-121 — Attribution line prints the dictionary timestamp as 'updated dd/mm/yyyy' next to figures with no format or meaning

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/elements.rs:74-76` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Data-bearing results carry the producer, the licence as published and the source's last-update date) |

**What is wrong.** Attribution::describe appends 'updated {TIMESTAMP}' (elements.rs:74-76). TIMESTAMP is the dictionary entry's 'Dernière mise à jour' in dd/mm/yyyy hh:mm:ss (elements.rs:52, fixture '03/07/2015 12:29:14'), i.e. when the indicator metadata was edited, not the data vintage or the date of the last observation. The line is copied unchanged beside every series (server.rs:930).

**How it fails.** A series line reads 'Source: Ministère de l'Agriculture; unit: Hectar; updated 03/07/2015 12:29:14'. A model or user reads 03/07 as 7 March (US order) or reads 2015 as the data's vintage while the series runs to 2014 or later.

**Evidence.** fixtures/ins/dimension_indicators_sample.xml: TIMESTAMP="03/07/2015 12:29:14"; elements.rs:52 documents the format only in a doc comment, not in the output.

**Suggested fix.** Emit the timestamp as ISO 8601 and label it ('indicator metadata last edited 2015-07-03'), or drop it from the attribution line.

**Second reviewer.** Attribution::describe emits raw 'updated {TIMESTAMP}' (elements.rs:74-76); the fixture value is dd/mm/yyyy metadata edit time, not data vintage. Low severity, mislabel risk only.

---

<a id="cr-122"></a>

### CR-122 — `measurable` and 'Source: not stated by the portal' are indicator concepts applied to region search hits

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/elements.rs:105-107` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS region search hits are not labelled as unmeasurable indicators with an unstated source) |

**What is wrong.** search_ins_indicators accepts any dimension id (server.rs:621-623) and returns the same IndicatorMatch shape. measurable is children.is_empty() (elements.rs:105-107), which is false for Tunisie, regions, governorates and delegations (levels 0-3, 296 of 2,374 nodes in the fixture), although the recorded series uses region key 0 (a node with children) and gets data. Region hits also carry 'Source: not stated by the portal' because the dimension has no SOURCES attribute.

**How it fails.** A model searches the region dimension for 'Gouvernorat de Tunis', sees measurable:false and attribution 'Source: not stated by the portal', concludes the key is a non-selectable heading and falls back to a different region or refuses.

**Evidence.** dimension_regions.xml: KEY="0" NAME="Tunisie" has child Elements; fixtures/ins/getdata_series.request.xml selects <Element>0</Element> and getdata_series.xml returns 15 values for it.

**Suggested fix.** Only emit measurable/attribution for the indicator dimension; for other dimensions return key, name, path and ISO code.

**Second reviewer.** is_measurable = children.is_empty() (elements.rs:105-107) is applied to any dimension search; the region root KEY=0 'Tunisie' has children yet the recorded request selects it and returns data; the dimension has no SOURCES so 'Source: not stated by the portal' is printed.

---

<a id="cr-123"></a>

### CR-123 — Crate docs claim the observation type is unconstructable without attribution and that there are four tools

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/lib.rs:68-69` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope) |

**What is wrong.** lib.rs:68-69 states 'the observation type is unconstructable without an attribution'. Observation and Point have public fields (observations.rs:144-161, 1040-1049) and can be built by hand; the enforcement is on AttributedSeries and a schema test, as observations.rs:967-971 admits. server.rs:3 says 'Four tools' while six are registered.

**How it fails.** A contributor adds a tool that returns Vec<Observation> or Point directly, trusting lib.rs; only the schema test no_tool_can_emit_an_observation_without_attribution (server.rs:1755) would catch it, and only for get_ins_observations' schema.

**Evidence.** lib.rs:68-69 vs observations.rs:967-971; server.rs:3 vs server.rs::the_observation_tool_is_advertised which asserts six tools.

**Suggested fix.** Reword lib.rs to say attribution is enforced at AttributedSeries::build and by the schema test; make Observation/Point constructors crate-private if they need not be public.

**Second reviewer.** lib.rs:68-69 claims the observation type is unconstructable without attribution; Observation/Point are public structs (observations.rs:144-161) and the enforcement is on AttributedSeries. server.rs:3 says 'Four tools' while more are registered.

---

<a id="cr-124"></a>

### CR-124 — Monthly data path is unverified end to end: no fixture, borders parsed as integers, tool accepts year bounds only

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/observations.rs:375-433` |
| Category | test-gap |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Monthly INS observations verified end to end with a recorded fixture and month-aware borders) |

**What is wrong.** Monthly frequency is declared in the request mask (Frequency='Y|M', observations.rs:522) and in period_key (observations.rs:1007-1023), but the code itself says MONTHS has 'not yet [been] observed' (observations.rs:78-81). parse_borders reads Start/Finish with parse::<i64>() (observations.rs:400), DataBorders holds i64 (observations.rs:244-249), and the tool only takes yyyy bounds (server.rs:1452-1464). No fixture or test contains a monthly series or monthly borders. Several Tunisian indicators (index series such as prices, 10 'Indice' units in the sample) are plausibly monthly.

**How it fails.** Monthly indicator, from_year='2020' only: the tool calls GetDataBorders (server.rs:806-815); if the portal returns borders in m.yyyy form ('1.2000'), parse::<i64> fails, start/finish stay None and the call fails with 'response carried no <Start>/<Finish> pair'. If it returns years, the window silently covers all months of those years with no way to ask for a month range, and monthly points sorted by (year, month) rely on a label format that was never seen.

**Evidence.** observations.rs:78-81 ('Documented by the portal; not yet observed here'); fixtures/ins contains only YEARS: periods (getdata_series.xml); every tests/*.rs live test uses annual data.

**Suggested fix.** Record a monthly GetData and GetDataBorders pair (live, deliberately) as fixtures; make DataBorders carry the raw Start/Finish text plus parsed year; add tests for the monthly path; document that month ranges are unsupported if they are.

**Second reviewer.** Real gap: Frequency::Monthly is 'not yet observed' (observations.rs:80-87), no monthly fixture exists (fixtures/ins list), tool takes yyyy only (server.rs:1452-1464), borders parsed as integers (observations.rs:395-402). The concrete failure (borders in m.yyyy form) is speculation; period_key does handle m.yyyy.

---

<a id="cr-125"></a>

### CR-125 — TN_INS_CACHE_DIR is documented as persisting the 2.3 MB indicator dictionary; only the catalogue is persisted

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/server.rs:474-486` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope) |

**What is wrong.** The dimension cache is built with Cache::in_memory_within (server.rs:474-486); only the 67 KB catalogue goes through Cache::open (server.rs:407). Five documents state otherwise, so an operator who sets TN_INS_CACHE_DIR to avoid the 40-second dictionary download gets it on every start anyway.

**How it fails.** Operator follows README.md:459-461 ('it saves the 2.3 MB indicator dictionary to disk so it is not re-downloaded on every start'), sets TN_INS_CACHE_DIR, restarts the stdio server, and the first search_ins_indicators call still downloads the dictionary from a portal that needs about 40 s (main.rs:22-26), possibly hitting the client timeout.

**Evidence.** README.md:459-461 and :1059 ('Persists the 67 KB catalogue and 2.3 MB indicator dictionary to disk'); docs/01-program/ARCHITECTURE.md:66; docs/05-architecture/repo-architecture.md:176; docs/06-runbooks/startup.md:90 ('Persists the catalogue and indicator dictionary'). Contradicted by server.rs:407 and 474-486; docs/02-server-specs/MCP-03-ins-dataportal-3.md:176-178 and DEPLOYMENT.md:70 are correct.

**Suggested fix.** Either persist the dimension cache (Cache::open with a second directory or key prefix, noting the 128 MiB budget) or correct the five documents to say only the catalogue is persisted.

**Second reviewer.** Dimension cache is Cache::in_memory_within (server.rs:474-486), only the catalogue uses Cache::open (server.rs:400-410). README.md:460 and :1059, ARCHITECTURE.md:66, repo-architecture.md:176, startup.md:90 all say the dictionary is persisted. README:1141 repeats the claim as a troubleshooting tip. Severity arguably low (doc drift).

---

<a id="cr-126"></a>

### CR-126 — search_ins_indicators sends any dimension id upstream and an empty answer may be cached

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/server.rs:621-642` |
| Category | maintainability |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS requests are checked against what was asked: dimension ids, returned coordinates and cached empty answers) |

**What is wrong.** The `dimension` argument is not checked against the cube's declared dimensions (unlike get_ins_observations, which uses the cube's list). Each distinct string becomes a cache key and a GetDimensionElements request; the portal answers Success with an empty Dimension for an unknown id, and the emptiness check runs after get_or_refresh returns (server.rs:1264-1285), so the empty value has already been inserted unless the cache refuses it (not established). The dimension cache holds at most 256 entries.

**How it fails.** A model (or prompt-injected text) calls search_ins_indicators with 300 different invented dimension ids: 300 portal requests at 2 rps against a fragile portal, and the 24 h cache fills with empty entries that can displace the 2.3 MB indicator dictionary, forcing a 40-second refetch.

**Evidence.** server.rs:621-623 takes args.dimension as-is; server.rs:1264-1285 shows the order of insert and emptiness check; tn-cache policy comment 'up to 256 entries' (policy.rs:170).

**Suggested fix.** Validate dimension against cube.dimensions before any request; do not cache empty dimension results (or cache them with a short TTL).

**Second reviewer.** args.dimension is used unvalidated (server.rs:621-642) and the emptiness check runs after get_or_refresh (server.rs:1264-1285), so an empty result is probably cached (not tested). Impact is bounded by the 2 rps limit and the 128 MiB byte budget; displacement of the big dictionary by empty entries is only possible through the 256-entry count limit and was not shown. Tag 'maintainability' is a misfit.

---

<a id="cr-127"></a>

### CR-127 — Response is never checked against the constraints sent, and stratification detection exempts exactly the constrained dimensions

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/server.rs:872-896` |
| Category | correctness |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS requests are checked against what was asked: dimension ids, returned coordinates and cached empty answers) |

**What is wrong.** The portal is documented to drop constraints it does not understand (an unknown dimension id returns the whole cube). The code guards against the dimension-id case only. The stratification detector explicitly skips dimensions in `constrained` (server.rs:884), and nothing verifies that each observation's region/indicator/filter coordinate equals what was requested, or that its period lies inside the requested window. If the portal ignores or widens a constraint on a known dimension (for example an unrecognised element key, or a filter on a dimension it treats differently per cube, which the region argument docs already admit at server.rs:216-226), extra regions/strata are returned with no caveat.

**How it fails.** region='11' is requested on a cube where the portal expands the dimension anyway: the answer holds 31 region series, stratified_by is empty (region is in `constrained`), no caveat is attached, and the outcome is 'data'. A model that trusts the request echo reads the first series as Gouvernorat de Tunis.

**Evidence.** server.rs:884: `elements.len() > 1 && !constrained.contains(<&str>::clone(id))`. The README/arg docs record that omitted region on OBJ6943049 returned all 31 regions (server.rs:216-224), proving per-cube expansion exists; whether it also occurs for a constrained key is not established (Open unknown 3 in the map).

**Suggested fix.** Validate each observation: for every constrained dimension the coordinate must be one of the requested keys, and the period must fall within the requested window; otherwise add a PartialCoverage caveat (or fail). Drop the `constrained` exemption and instead report 'requested' vs 'returned' elements per dimension.

**Second reviewer.** The code gap is real (server.rs:884 exempts constrained dimensions; no coordinate/period check). But the finding itself admits it is not established that the portal widens a constrained known key, so the failure scenario is speculative; hardening item rather than a demonstrated defect.

---

<a id="cr-128"></a>

### CR-128 — DTD refusal only inspects the first max(prolog, 256) bytes, so a DOCTYPE after a long comment is accepted

| Field | Value |
|---|---|
| Location | `crates/tn-ins-client/src/xml.rs:33-42` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: INS XML DOCTYPE refusal scans the whole document prolog, not only its first bytes) |

**What is wrong.** reject_dtd scans xml[..max(index of first '>' + 1, 256)] for '<!DOCTYPE' (xml.rs:36-37). A document that places more than 256 bytes of comment or whitespace before the DOCTYPE is parsed. The module claims 'refuses any document declaring a DTD at all' and relies on this as the defence if quick-xml ever starts resolving entities. Today quick-xml does not expand the entity (attribute value stays '&e;'), so there is no exposure now, only a false guarantee.

**How it fails.** Response '<?xml version="1.0"?><!-- (300 spaces) --><!DOCTYPE x [<!ENTITY e "HELLO">]><Series State="Success"><Set Period="YEARS:2000" D="&e;">1</Set></Series>' is accepted by parse_series with coordinate D = "&e;" instead of DtdRefused.

**Evidence.** Reproduced: parse_series(long-comment doc) => Ok([Observation { ..., coordinates: {"D": "&e;"}, value: Some(1.0) ...}]); the same doctype without padding => Err(DtdRefused { operation: "GetData" }).

**Suggested fix.** Refuse on quick-xml's own Event::DocType during parsing (all four parsers already iterate events), keeping the prefix scan only as a cheap early exit.

**Second reviewer.** reject_dtd scans only max(prolog_end,256) bytes (xml.rs:33-42); a DOCTYPE after >256 bytes of comment is accepted. No current exposure, as the finding states, so low is right.

---

<a id="cr-129"></a>

### CR-129 — Caveats rendered into fetch metadata bypass the hidden-character scrub

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/discovery.rs:129-166` |
| Category | security |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |

**What is wrong.** ResultEnvelope::with_caveat passes every caveat through Caveat::scrubbed (SEC-10), but DocumentMetadata::new and from_cache call Caveat::describe directly on the raw caveats. The fetch path therefore does not get the cleaning the envelope path got.

**How it fails.** A fetched national-catalogue resource whose header cell contains U+202E or Unicode tag characters (e.g. E0049) makes tn-tabular raise Caveat::UncertainHeader{detail quoting the header}. The server passes it to DocumentMetadata::new; metadata.caveats[0] carries the hidden text to the model, while the same caveat on an envelope would have been cleaned.

**Evidence.** discovery.rs:133 `caveats.iter().map(crate::Caveat::describe).collect()` vs envelope.rs:426-431 `let caveat = caveat.scrubbed(); self.warnings.push(caveat.describe());`. Callers: environnement_server.rs:577, tn-ins-client/src/server.rs:1216, tn-ckan-server/src/server.rs:1425.

**Suggested fix.** Map `caveat.clone().scrubbed().describe()` in DocumentMetadata::new, and add a test mirroring a_caveat_is_cleaned_on_the_way_in for fetch metadata.

**Second reviewer.** The asymmetry is real: DocumentMetadata::new (discovery.rs:129-135) maps Caveat::describe without scrubbed(), unlike ResultEnvelope::with_caveat (envelope.rs:424-431). But the stated scenario is wrong: tn-tabular's UncertainHeader details are static strings (tn-tabular/src/mcp.rs:140-149), and every fetch-path caveat I traced (text_caveats, PlaintextTransport host from profile config, ins/environnement table caveats) carries no portal-sourced text. No current caller can put a hidden character into fetch metadata, so this is defence-in-depth, not an active bypass.

---

<a id="cr-130"></a>

### CR-130 — page() returns a non-advancing next_offset when limit is 0

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/envelope.rs:231-241` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared paging and size-budget helpers report truthfully: zero limit, true size, clamp notes) |

**What is wrong.** page is public and takes a raw usize limit. With limit 0 every item is truncated away and next_offset(offset, 0, total) equals offset, so a caller that follows next_offset loops forever. Unreachable through Window (minimum 1) today.

**How it fails.** A future tool calls page(&mut items, 0, 0) with 10 items: returns empty page and next_offset Some(0); the client re-requests offset 0 indefinitely.

**Evidence.** Scratch run: next_offset(0, 0, 10) -> Some(0) (test program written for this audit). envelope.rs:240 `crate::next_offset(offset, items.len(), total)`.

**Suggested fix.** Reject limit 0 in page (invalid_arguments) or take a Window.

**Second reviewer.** envelope.rs:231-241 page() is public with raw usize limit; with limit 0 truncate empties items and next_offset(offset,0,total) = Some(offset) (window.rs:183-186). Reproduced in scratch (limit0 -> Some(0)). Three callers (climate.rs:807, places.rs:621, taxi.rs:340) pass a Window-derived limit (min 1), so latent only.

---

<a id="cr-131"></a>

### CR-131 — Failure messages are silently truncated at 4000 characters with no marker

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/error.rs:245-248` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tool errors carry machine-readable recovery fields and truncated error messages end with a marker) |

**What is wrong.** into_tool_response sanitises message and suggestion with Budget::default() and discards the `changed` flag, so anything longer than max_text_chars (4000) is cut mid-sentence with no ellipsis. Caveats were given an unlimited budget for exactly this reason (envelope.rs:91-99), errors were not.

**How it fails.** A failure quoting a long portal error body (e.g. a 6 KB CKAN HTML error) reaches the model cut at 4000 chars, possibly mid-word, with nothing saying it was cut.

**Evidence.** error.rs:245 `let clean = |text: &str| tn_mcp_security::Budget::default().sanitize_text(text).0;` ; budget.rs:150-153 `if kept >= self.max_text_chars { changed = true; break; }`.

**Suggested fix.** Append an ellipsis when the second tuple element is true, or bound at the construction site.

**Second reviewer.** error.rs:245 uses Budget::default().sanitize_text(text).0, dropping the changed flag; budget.rs:32 default max_text_chars 4000, and sanitize_text (budget.rs:144-153) breaks silently at that length. Failure messages and suggestions longer than 4000 chars are cut with no marker.

---

<a id="cr-132"></a>

### CR-132 — governorates.rs comment about official codes does not match the table

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/governorates.rs:59-60` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results) |

**What is wrong.** The comment says the table is in order of official codes '11 Tunis to 83 Tataouine', but the last entry is Kébili, no code is stored, and the table order (Sousse, Monastir, Mahdia, Sfax, Kairouan ...) is not the ISO 3166-2:TN order.

**How it fails.** A maintainer relies on the comment to add a code field or to sort by code and mislabels two governorates.

**Evidence.** governorates.rs:59 `(11 Tunis to 83 Tataouine)` vs :85 Tataouine and :88 `governorate_entry("Kébili"...)` as the last row.

**Suggested fix.** State which coding is meant (INS) with its source, or remove the claim.

**Second reviewer.** governorates.rs:59 comment says '11 Tunis to 83 Tataouine' but the table ends with Kébili (:88) and stores no codes. The order matches INS codes (Kébili 83, Tataouine 73), so the comment mixes INS and ISO numbering; the finding's 'not ISO order' is right, and the actual defect is a wrong comment. Cosmetic.

---

<a id="cr-133"></a>

### CR-133 — Shared governorate table does not know the interior ministry's published spelling 'Tatouine'

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/governorates.rs:64-89` |
| Category | correctness |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results) |

**What is wrong.** tn-html-crawl documents that the interior ministry's capitals dataset spells Tataouine 'Tatouine' and carries a private MISSPELLINGS workaround (divisions.rs:545), but the shared table used by same_place and by the catalogue spatial_geoName filter has no such entry. The same divergence-between-copies pattern the text.rs header describes.

**How it fails.** taxi tool called with governorate 'Tatouine': governorate() returns None, same_place falls back to fold-contains, 'tatouine' is not contained in 'tataouine', so lines in Tataouine are not matched; catalog spatial_names (catalog.rs:381) returns None and the caller's raw value is used as an exact match.

**Evidence.** governorates.rs:85 `governorate_entry("Tataouine", "تطاوين", &["Tatawin"], &[])`; crates/tn-html-crawl/src/divisions.rs:545 `pub const MISSPELLINGS: [(&str, &str); 1] = [("tatouine", "tataouine")]`.

**Suggested fix.** Add 'Tatouine' to Tataouine's `also` (recognition) and, if the catalogue files datasets under it, to `published`; make divisions.rs use the shared table.

**Second reviewer.** Table has no 'Tatouine' (governorates.rs:85) and tn-html-crawl keeps a private MISSPELLINGS entry (divisions.rs:535). Code claim is true. But the scenario requires a user to type the interior ministry's misspelling into the taxi/catalogue tools; whether any portal behind those tools publishes 'Tatouine' is not shown. Minor.

---

<a id="cr-134"></a>

### CR-134 — DocumentId::new accepts any portal string, so a server can emit an id its own fetch cannot read; failures are swallowed

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/id.rs:144-151` |
| Category | correctness |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Establish whether any portal slug yields a document id fetch cannot read or a search hit silently dropped) |

**What is wrong.** new validates only the key. parse validates only that the portal is non-empty. An empty portal or one containing ':' yields an id that does not round-trip, contradicting the test claim 'anything `new` accepts, `parse` must accept'. Separately, the callers drop a hit when new fails (`.ok()?` / `continue`), so a dataset whose slug is outside [A-Za-z0-9_-] disappears from search results with no caveat.

**How it fails.** tn-interieur `search` meets a dataset slug containing '.' or an accented letter: DocumentId::new returns Err and filter_map removes the row; the model sees a shorter list described as complete.

**Evidence.** id.rs:144-151 `check_key(key)?; Ok(Self { portal: portal.to_owned(), ...})`; interieur_server.rs:480-485 `DocumentId::new(PORTAL, Dataset, &row.slug).ok()?`; tn-ckan-server/src/server.rs:1184-1190 `else { continue; }`.

**Suggested fix.** Validate the portal segment in new/parse; make callers count dropped hits and attach a partial_coverage caveat.

**Second reviewer.** id.rs: new (:144-151) checks only the key and parse (:174-196) only that the portal is non-empty, as stated. But every caller passes a compile-time portal constant or profile id, so a bad portal cannot occur today. The silent drop on key failure is real code (interieur_server.rs:478-485 .ok()?, tn-ckan-server server.rs:1184-1190 continue) but CKAN ids are UUIDs and I did not establish that an interieur slug can leave [A-Za-z0-9_-].

---

<a id="cr-135"></a>

### CR-135 — Dispatch internals have no in-crate test for the heartbeat, deadline, panic and cancellation arms

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/instrument.rs:126-325` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: In-crate tests cover dispatch heartbeat, deadline, panic and cancellation behaviour) |

**What is wrong.** The behaviours that decide whether the model can read an answer live in tests/conformance, outside this crate; a change here is not caught by `cargo test -p tn-mcp-common`. The 104 in-crate tests cover helpers (into_range, budget sink) only.

**How it fails.** A refactor of the select! loop that drops the cancellation arm passes every tn-mcp-common test and fails only in the conformance crate.

**Evidence.** grep: dispatch_paced/dispatch_within referenced only in instrument.rs, lib.rs and tests/conformance/tests/instrumentation.rs.

**Suggested fix.** Add a minimal in-crate dispatch test using an in-memory router and rmcp duplex transport, or document the dependency in the crate README.

**Second reviewer.** dispatch_paced/dispatch_within appear only in instrument.rs, lib.rs and tests/conformance/tests/instrumentation.rs:258; instrument.rs has no in-crate test of the select loop. Coverage exists in the conformance crate, so it is a locality gap rather than a missing test.

---

<a id="cr-136"></a>

### CR-136 — Progress heartbeat write is awaited inside the select arm with no bound

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/instrument.rs:269-273` |
| Category | performance |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: A client that stops reading progress notifications cannot hold a tool call past its deadline) |

**What is wrong.** While Heartbeat::send awaits the transport write, the select loop does not poll the call, the deadline or the cancellation token. rmcp's send_notification waits for the transport to accept the message, so a client that stops reading can stall the call and delay both deadline and cancellation handling beyond TOOL_DEADLINE.

**How it fails.** A client sends a progress token, then stops draining stdout/HTTP while a 10-minute parse runs: the first heartbeat write blocks, the tool future is not polled, the 600 s deadline cannot fire until the write completes.

**Evidence.** instrument.rs:269-273 `() = progress::Heartbeat::due(&mut heartbeat) => { if let Some(beat) = heartbeat.as_mut() { beat.send().await; } }`; rmcp-3.12.1/src/service.rs:897-907 awaits `receiver`.

**Suggested fix.** Wrap the send in tokio::time::timeout (e.g. 1 s) or send it from a detached task with a bounded queue.

**Second reviewer.** The heartbeat send is awaited inside the select arm (instrument.rs:269-273, progress.rs:148) with no timeout, and rmcp's send_notification awaits the responder (service.rs:897-907), so the call/deadline/cancel arms are not polled meanwhile. Whether a stalled client really blocks that oneshot (versus the service loop returning once queued) was not reproduced; a transport that cannot write would also block the result, limiting the extra harm.

---

<a id="cr-137"></a>

### CR-137 — Clamped-limit notes are lost for results that are not envelopes

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/instrument.rs:558-575` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared paging and size-budget helpers report truthfully: zero limit, true size, clamp notes) |

**What is wrong.** into_range reports a clamped count only by adding a partial_coverage caveat to an envelope; for any other successful shape (e.g. FetchedDocument) the note is dropped, so the argument was changed and nobody is told. Also the note is labelled 'partial coverage', a different condition.

**How it fails.** A future search/fetch-style tool gets a window and is called with limit=9999: the result is capped at max with no indication.

**Evidence.** instrument.rs:568-575 `if complete.is_error == Some(true) || !is_envelope { return Ok(...complete) }`.

**Suggested fix.** Return the note via `_meta` for non-envelope results, or add a dedicated caveat kind.

**Second reviewer.** noting() (instrument.rs:558-575) returns the result unchanged when it is not an envelope (checks data+source keys), so clamp notes are dropped; the note text is a PartialCoverage caveat. Latent for current search/fetch because no clamped argument is known there.

---

<a id="cr-138"></a>

### CR-138 — Budget-exceeded message reports the counting stop point as the result size

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/instrument.rs:692-791` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Shared paging and size-budget helpers report truthfully: zero limit, true size, clamp notes) |

**What is wrong.** serialized_len stops the sink as soon as the ceiling is crossed and returns the bytes written so far. within_budget then states `produced {bytes} bytes`, which is a lower bound within one write of the 1 MiB limit, not the real size. The model uses this figure to decide how much to narrow the request.

**How it fails.** A tool returns a 6 MB envelope: the model is told it 'produced 1048600 bytes, over the 1048576 byte limit' and may narrow by a few percent, calling again and being refused repeatedly instead of cutting `limit` by a factor of six.

**Evidence.** instrument.rs:777-786 CountingSink::write returns Err once written > ceiling; :726-731 format!("`{tool}` produced {bytes} bytes, over the {} byte limit ...").

**Suggested fix.** Say 'more than {limit} bytes' or keep counting (without allocating) to report the true size.

**Second reviewer.** serialized_len returns sink.written at the point the sink refused (instrument.rs:757-769, 777-786), and within_budget formats that as 'produced {bytes} bytes' (:726-731). The doc comment at :749-751 admits the count stops early. The message therefore understates the size; a one-line wording defect.

---

<a id="cr-139"></a>

### CR-139 — portable::simplify has no cycle guard for recursive $ref

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-common/src/portable.rs:261-298` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Tool schema simplifier leaves a recursive $ref in place instead of overflowing the stack at server start) |

**What is wrong.** simplify resolves `#/$defs/Name` and recurses into the definition body; if that body refers to itself (a recursive argument or output type) there is no visited set, and the recursion overflows the stack, which aborts the process rather than failing a test.

**How it fails.** A tool output type with `children: Vec<Self>` yields `$defs.Node.properties.children.items.$ref = #/$defs/Node`; building tools/list overflows the stack at server start.

**Evidence.** portable.rs:265-271 `let resolved = resolve_ref(object, defs); let source = resolved.unwrap_or(object); for (key, inner) in source { out.insert(key.clone(), simplify(inner, defs)); }` (read, not executed).

**Suggested fix.** Track the set of refs being expanded and leave a repeated $ref in place (the guard test then names it); add a unit test.

**Second reviewer.** simplify (portable.rs:261-284) re-resolves $ref and recurses with no visited set, so a self-referencing $defs entry recurses without bound. Verified by reading; not executed. Latent: no current tool type is shown to be recursive.

---

<a id="cr-140"></a>

### CR-140 — Several messages and docs contradict the code (no way to disable auth; Public only constructible via public(); stdio-only metrics; README log default)

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/config.rs:15-20` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-09 (TN_LOG_FORMAT default) - still present at README.md:1055; others not tracked |
| GitHub issue | (issue pending: Docs about the result envelope, remote authentication messages and metrics scope match the code) |

**What is wrong.** (a) ConfigError::NoToken says 'There is no way to disable authentication' (config.rs:15-19) but TN_MCP_AUTH=public disables it (config.rs:67-76). (b) auth.rs:48-53 says Public is 'Only constructible through Authenticator::public', but the enum and variant are pub. (c) crates/tn-observability/src/metrics.rs:3-9 and Cargo.toml:12-14 say every binary speaks stdio and there is no socket, while remote mode serves /readyz with the counters (health.rs:179-215). (d) README.md:1055 says TN_LOG_FORMAT defaults to 'human-readable'; logging.rs:85-93 picks JSON when stderr is not a terminal. (e) README.md:1067 documents only `1` for TN_MCP_READYZ_DETAIL; config.rs:389-390 accepts 1/true/yes. (f) budget.rs:111-117 lists four removed classes though the code removes the full default-ignorable set.

**How it fails.** An operator who sees 'no way to disable authentication' in the startup error and then finds public mode distrusts the other messages; an operator relying on README for TN_LOG_FORMAT parses human text in a JSON pipeline (or the reverse) because stderr is redirected.

**Evidence.** config.rs:15-19 vs 67-76; auth.rs:48-53 vs `pub enum Authenticator` at auth.rs:42; README.md:1055 vs logging.rs:91-92.

**Suggested fix.** Reword NoToken to 'unless public mode is explicitly acknowledged'; make the variant doc accurate or make it non-pub; update metrics.rs/Cargo.toml/OBSERVABILITY.md:125 and README rows.

**Second reviewer.** (a) NoToken text says no way to disable auth (config.rs:15-19) yet public mode exists. (b) auth.rs:48-53 says only constructible via public() but the enum is pub with pub Public variant (auth.rs:42-54). (c) metrics.rs:3-9 and Cargo.toml:12-14 say stdio-only/no socket though /readyz serves counters (health.rs:179-215). (d) README.md:1055 says human-readable default; logging.rs:80-93 picks JSON when stderr is not a terminal. (e) README says only `1`, config.rs:389-390 accepts 1/true/yes. (f) budget.rs:111-117 lists four classes while is_neutralised uses the full hidden-format set plus controls. All verified.

---

<a id="cr-141"></a>

### CR-141 — Zero or nonsensical numeric settings are silently coerced or accepted while the error text promises positive integers

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/config.rs:506-522` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge refuses zero or stray-space settings and backs off after accept failures) |

**What is wrong.** number() accepts 0 for TN_MCP_RPS, TN_MCP_BURST and TN_MCP_MAX_BODY_BYTES; positive() then turns 0 rps/burst into 1 (serve.rs:539-541) while max_body_bytes=0 is passed to rmcp. The error text says 'is not a positive integer' (config.rs:39) and the module's stated policy is to refuse rather than ignore (config.rs:48-51, 59-61).

**How it fails.** An operator sets TN_MCP_RPS=0 meaning 'unlimited' or 'off'. The server starts, logs rps=0 (serve.rs:242) but enforces 1 request/second globally with burst 20; clients see 429s with no explanation. TN_MCP_MAX_BODY_BYTES=0 makes every POST fail with 413.

**Evidence.** serve.rs:539-541 `NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)`; config.rs:514-521 parses any u32/usize incl. 0; test serve.rs:581-584 only asserts the coercion.

**Suggested fix.** Reject 0 (and absurdly large values) in RemoteConfig::resolve_with with ConfigError::BadNumber; log the effective value after coercion if any remains.

**Second reviewer.** number() parses any u32/usize including 0 (config.rs:506-522); serve.rs:539-541 positive() coerces 0 to 1, with a test asserting it (serve.rs:581-584); error text says 'positive integer' (config.rs:39). The coercion is deliberate and documented in positive(), but silent to the operator. The 413 for MAX_BODY_BYTES=0 was not verified against rmcp.

---

<a id="cr-142"></a>

### CR-142 — TN_MCP_TRANSPORT is not trimmed, so a stray space silently selects stdio in a container

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/config.rs:930-936` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge refuses zero or stray-space settings and backs off after accept failures) |

**What is wrong.** Transport::decide matches eq_ignore_ascii_case("http") on the raw value, whereas TN_MCP_AUTH, token lists and numbers are trimmed (config.rs:420,451,516). Unrecognised values silently fall back to stdio.

**How it fails.** A compose file has `TN_MCP_TRANSPORT: "http "` or `' http'`. The process starts in stdio mode, finds EOF on stdin, logs 'stopped' and exits 0 (runtime.rs:184-191); an orchestrator sees a clean exit and a restart loop with no error naming the variable.

**Evidence.** config.rs:933 `Some(value) if value.eq_ignore_ascii_case("http") => Self::Http`; test list at config.rs:965 includes `""` and `"stdio"` but no whitespace case.

**Suggested fix.** Trim before matching and log a WARN naming the variable when the value is set but unrecognised.

**Second reviewer.** Transport::decide matches eq_ignore_ascii_case on the untrimmed value (config.rs:930-936), while number() and other variables are trimmed. 'http ' falls back to stdio. README documents the fallback for unrecognised values, but not the whitespace trap.

---

<a id="cr-143"></a>

### CR-143 — Accept loop retries failed accepts immediately with no back-off

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/serve.rs:309-318` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge refuses zero or stray-space settings and backs off after accept failures) |

**What is wrong.** On any accept error the loop logs a WARN and continues at once. For persistent errors such as EMFILE/ENFILE the listener stays readable, so accept returns the same error in a tight loop.

**How it fails.** The process reaches its file-descriptor limit (512 connections plus upstream sockets and cache files exceed a low ulimit). accept() returns EMFILE repeatedly; the task spins at 100% CPU and writes unbounded WARN lines until a connection closes. Not reproduced.

**Evidence.** serve.rs:312-317 `Err(e) => { tracing::warn!(error = %e, "accept failed; continuing"); continue; }`

**Suggested fix.** Sleep briefly (e.g. 50-100 ms, as hyper examples do) after an accept error, and rate-limit the log line.

**Second reviewer.** serve.rs:310-318 on accept Err only warns and continues with no sleep. Persistent errors like EMFILE make tokio's accept return immediately in a loop. Not reproduced; well-known pattern. Low severity right.

---

<a id="cr-144"></a>

### CR-144 — Authentication failures are unthrottled and logged at WARN without the peer address

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/src/serve.rs:455-474` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer) |

**What is wrong.** By design auth runs before the limiter (serve.rs:21-32), so token guessing is not rate limited at the edge, and each failure writes a WARN line (`reason` only) with no peer address, because route() is not passed one (serve.rs:405,463).

**How it fails.** An attacker sends thousands of requests per second with wrong tokens: each produces a WARN log line and a constant-time scan; the operator cannot tell which client or proxy hop to block from the log, and the log volume can fill a disk. The 32-byte/8-distinct minimum limits guessability but not log flooding.

**Evidence.** serve.rs:460-465 `tracing::warn!(reason = failure.as_str(), "request refused"); return unauthorized();`

**Suggested fix.** Pass the peer SocketAddr into route(), include it in the log field, and sample or rate-limit auth-failure logging.

**Second reviewer.** Auth runs before the limiter by documented design (serve.rs:15-35); the failure is logged at WARN with only reason (serve.rs:460-465); route() takes no peer (serve.rs:405). Unthrottled log lines per failed request is real; the design defers flooding to a front layer, so low is right.

---

<a id="cr-145"></a>

### CR-145 — Graceful drain, accept errors, body trickling and config edge cases have no test

| Field | Value |
|---|---|
| Location | `crates/tn-mcp-remote/tests/edge.rs:1-30` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Remote edge tests cover wrong tokens, Origin and Host, rate limits, concurrency, drain and trickling bodies) |

**What is wrong.** edge.rs covers auth, probes, rate limit, public mode, Host/Origin and silent/header/body-stall clients, but nothing exercises SIGTERM/graceful drain with an in-flight request, the drain timeout, accept failure handling, a body that keeps trickling inside the idle limit, TN_MCP_RPS=0, or token-file oddities. A grep for drain/SIGTERM in crates/tn-mcp-remote/tests and tests/conformance/tests finds only a comment (edge.rs:312).

**How it fails.** A change that breaks cancellation.cancel() ordering (serve.rs:383-398) would make every rolling restart wait the full 20 s drain, or drop in-flight calls, and no test would fail.

**Evidence.** grep -rn 'drain\|SIGTERM\|shutdown' crates/tn-mcp-remote/tests tests/conformance/tests -> only comments and socket.shutdown() calls.

**Suggested fix.** Add a serve_on test that triggers shutdown via a seam (inject the shutdown future), starts a slow request, and asserts it completes and that drain timeout is honoured.

**Second reviewer.** grep for drain/SIGTERM/graceful in crates/tn-mcp-remote/tests, tests/conformance/tests and remote src finds only config fields and comments; edge.rs test list has no drain, accept-error, trickle or RPS=0 test (serve.rs unit test only covers positive(0)).

---

<a id="cr-146"></a>

### CR-146 — TSV, XLSM, a workbook with hidden/unreadable sheets and any non-UTF-8-non-1252 CSV have no test or fuzz coverage

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/format.rs:55-62` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows) |

**What is wrong.** grep for Tsv/tsv in crates/tn-tabular/tests finds nothing; the fuzz targets run only Csv, Xls and Xlsx (fuzz/fuzz_targets/*.rs) with a single default sheet and never call parse_sheet with a name or extract_pdf_pages with first_page != 1. TSV is advertised in the allowlist, error text and README. The tests in sheets.rs cover sheet choice but not visibility or open failures.

**How it fails.** A regression in the tab delimiter (format.rs:76-82) or in TSV handling of quotes would ship green; the CSV default delimiter bug ([CR-009](code-review.md#cr-009)) shows the delimiter path is where the data-correctness risk sits.

**Evidence.** `grep -rn 'Tsv\|tsv' crates/tn-tabular/tests` -> no output; fuzz targets: tabular_csv.rs uses TabularFormat::Csv only.

**Suggested fix.** Add a TSV ingest test with quoted tabs and Arabic text, a tabular_tsv fuzz target, a parse_sheet fuzz variant, and tests for hidden and unopenable sheets.

**Second reviewer.** No TSV references in tests; fuzz targets are only ins_xml, interieur_html, pdf_text, tabular_csv, tabular_xls, tabular_xlsx.

---

<a id="cr-147"></a>

### CR-147 — Model-facing error and crate docs say PDFs cannot be read by this server, but read_pdf_resource reads them

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/mcp.rs:63-67` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Model-facing hints and argument text are accurate about PDFs, dead hosts, unsupported features and portals) |

**What is wrong.** The suggestion attached to TabularError::UnsupportedFormat tells the model 'PDF and GeoJSON resources cannot be parsed by this server'. The same crate exports PDF extraction (lib.rs:83-87) and README.md:849 documents read_pdf_resource. lib.rs:16 ('Nothing else - notably not PDF'), format.rs:43-45 and error.rs:11-12 repeat the claim. The message is what the model reads when read_tabular_resource is pointed at a PDF.

**How it fails.** A model calls read_tabular_resource on a PDF resource; the failure tells it the server cannot parse PDFs and to look for another resource, so it never tries read_pdf_resource and reports the content as unreachable.

**Evidence.** mcp.rs:63-67: "PDF and GeoJSON resources cannot be parsed by this server."; lib.rs:83-87 re-exports extract_pdf_pages; README.md:849 lists `read_pdf_resource`.

**Suggested fix.** Special-case a PDF hint in the suggestion: 'use read_pdf_resource for PDFs'; update the three doc comments to say the tabular allowlist excludes PDF but PDF has its own entry point.

**Second reviewer.** mcp.rs:63-67 says PDF resources cannot be parsed by this server; lib.rs:16, error.rs:11-12 and format.rs:43-45 repeat it, while the crate exports PDF extraction. Severity low is fair, since the mismatch is only for the tabular tool.

---

<a id="cr-148"></a>

### CR-148 — A sheet that fails to open is skipped silently: the next sheet is presented as 'the first with rows', and a named sheet is reported as empty

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:354-357` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows) |

**What is wrong.** Both workbook readers do `let Ok(..) = workbook.worksheet_range(&name) else { continue }` / `worksheet_cells_reader(&name) else { continue }` (parse.rs:355-357, 438-440). The open error is discarded. Errors raised while reading cells propagate (so the behaviour is inconsistent), but a missing or unreadable worksheet part is treated as 'no rows'.

**How it fails.** An XLSX whose first sheet's part is absent from the zip (workbook.xml still lists it): without `sheet`, the second sheet is returned with header High and needs_caveat false, and the other-sheets caveat says 'this is `S2`, the first with rows'. With sheet=S1 the error says 'sheet `S1` holds no rows', blaming the data rather than the corrupt file.

**Evidence.** Generated workbook `missing_first.xlsx`: `u06-probe xlsx ... ` -> `OK rows=1 ... sheet=Some("S2")`; with sheet S1 -> `ERR could not read XLSX input: sheet `S1` holds no rows`.

**Suggested fix.** Keep the open error: return Malformed with it for a named sheet, and for the default read record the skipped sheet so a caveat can say it could not be read.

**Second reviewer.** Open errors are swallowed with `continue` and the next sheet is presented as the default.

---

<a id="cr-149"></a>

### CR-149 — Integer-valued XLSX numbers are returned as Float, so years and counts serialise as 2011.0 and the column is typed float

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:565-571` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats) |

**What is wrong.** convert_ref maps DataRef::Float(f) to Cell::Float(f) with no check for whole numbers. Excel stores every number as a double and calamine hands back Float, so a column of years (ANGED: 'Année de la première collecte/production des données') is typed Float and cell_to_json emits 2011.0 (serde_json prints floats with a point). CSV and XLSX therefore disagree for the same data (CSV text '2011' -> integer).

**How it fails.** The ANGED inventory's year columns come back as 2011.0 / 2023.0 with inferred_type 'float'; a downstream caller treating the type as truth formats years with decimals or refuses to use them as integer keys.

**Evidence.** `u06-probe xlsx fixtures/xlsx/inventaire_ANGED.xlsx` -> `col "Année de la première collecte/production des données " Float`; cell_to_json (mcp.rs:166-175) uses Number::from_f64.

**Suggested fix.** Convert whole, safely representable doubles (|f| < 2^53, fract == 0) to Cell::Integer in convert_ref/convert_cell, unless the cell carries a decimal number format.

**Second reviewer.** convert_ref/convert_cell map Float straight to Cell::Float (parse.rs:570,588), so whole numbers stay floats; the real fixture shows Float(2005.0).

---

<a id="cr-150"></a>

### CR-150 — The CP850 repair in fold() is unreachable through the CSV decoder: a DOS-codepage export decodes to symbols, not to U+0082/U+008A

| Field | Value |
|---|---|
| Location | `crates/tn-tabular/src/parse.rs:748-776` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | [CR-049](code-review.md#cr-049) (extended) |
| GitHub issue | (issue pending: CSV reading detects Arabic encodings and decimal-comma files and flags cells cut at the size limit) |

**What is wrong.** fold() repairs CP850 mojibake by mapping U+0082 and U+008A to 'e' (text.rs:150-152). The only non-UTF-8 fallback in decode_text is Windows-1252 (parse.rs:772-775), which decodes byte 0x82 as U+201A (single low quote), 0x8A as U+0160 (S caron), 0x85 as an ellipsis, 0x87 as a dagger. So a CP850/DOS CSV with accents (the exact case the fold comment describes) comes back with 'Pr\u201acipitation', no caveat is raised, and fold() cannot reconcile it with a user's 'precipitation'. The repair only helps strings that already contain C1 controls (e.g. JSON from CKAN), which the sanitiser strips elsewhere ([CR-021](code-review.md#cr-021)).

**How it fails.** CSV bytes 'Pr\x82cipitation,Gab\x8as' (CP850, not valid UTF-8) -> decode_text gives 'Pr\u{201A}cipitation', 'Gab\u{160}s'; fold('Pr\u{201A}cipitation') != 'precipitation'; a column filter for 'precipitation' finds nothing.

**Evidence.** Windows-1252 table: 0x82 -> U+201A, 0x8A -> U+0160 (encoding_rs WINDOWS_1252). parse.rs:772 `encoding_rs::WINDOWS_1252.decode(data)`; text.rs:150 `'\u{82}' | '\u{8a}' => 'e'`.

**Suggested fix.** Detect CP850 (many bytes in 0x80-0x9F that map to letters in CP850 but to punctuation in 1252) or at least flag every non-UTF-8 decode with a caveat naming the guess; update the fold comment so it states which inputs actually reach it.

**Second reviewer.** decode_text falls back to encoding_rs WINDOWS_1252 only; 0x82 -> U+201A, 0x8A -> U+0160. fold() maps U+0082/U+008A which are never produced by this decoder. Reproduced: CSV bytes 'Pr\x82cipitation,Gab\x8as' -> header 'Pr‚cipitation' / 'GabŠs' (CP850 is also guessed with no caveat), fold gives 'pr‚cipitation'. Low severity is right; the exact input (DOS-codepage CSV) is hypothetical for the portals.

---

<a id="cr-151"></a>

### CR-151 — deny.toml says 'no copyleft' but allows MPL-2.0, which four dependencies use

| Field | Value |
|---|---|
| Location | `deny.toml:56-67` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |

**What is wrong.** The licence comment says 'Permissive licences only - no copyleft in a distributed static binary' while the allow list includes MPL-2.0 (file-level copyleft). cssparser, cssparser-macros, dtoa-short and selectors are MPL-2.0 and ship in the HTML-crawl binaries.

**How it fails.** A reviewer trusting the comment concludes no copyleft obligations exist; MPL-2.0 requires source availability of modified MPL files, relevant if anyone patches a vendored copy.

**Evidence.** deny.toml:56-57 comment vs :67 "MPL-2.0"; cargo metadata --locked licence scan lists cssparser, cssparser-macros, dtoa-short, selectors.

**Suggested fix.** Reword the comment to 'permissive and file-level copyleft (MPL-2.0) only' and record which crates use it.

**Second reviewer.** deny.toml comment says no copyleft yet allows MPL-2.0; four MPL crates in Cargo.lock context (cssparser, cssparser-macros, dtoa-short, selectors) present in lock.

---

<a id="cr-152"></a>

### CR-152 — ARCHITECTURE.md states properties of the layering that the code no longer matches (rmcp reference count, 'never a branch copied into a server')

| Field | Value |
|---|---|
| Location | `docs/01-program/ARCHITECTURE.md:78-92` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible) |

**What is wrong.** The doc says 'all fifteen' rmcp references in tn-ckan-server are in server.rs and that everything portal-specific is 'a value looked up by host or by PortalId, never a branch copied into a server'. Measured: 19 lines mention rmcp in server.rs and 1 in registry.rs. Portal branches exist in code: PORTAL_TOOLS (server.rs:236-246) removes routes per portal, catalog.rs:338 branches on PortalId::DataGovTn, catalog.rs:1027-1028 maps hostnames to PortalId, and agri.rs/climate.rs hard-code PortalId::Agridata. The 'domain does not depend on rmcp' property itself still holds (0 rmcp references in agri, climate, places, taxi, catalog, rows, columns, resource_map).

**How it fails.** A contributor adding a fifth CKAN portal follows the doc ('only a profile value changes') and misses the PORTAL_TOOLS table, the host-to-portal map in catalog.rs and the per-portal tools, so a new portal's tools are advertised on every binary or its URLs are not recognised.

**Evidence.** grep -c rmcp crates/tn-ckan-server/src/server.rs -> 19; registry.rs -> 1; grep -n 'PortalId::' crates/tn-ckan-server/src/catalog.rs shows lines 338, 1027, 1028, 1127.

**Suggested fix.** Update the numbers or drop them (this repo's own rule is that hand-written counts go stale), and state the real extension points of a new CKAN portal.

**Second reviewer.** ARCHITECTURE.md says 'all fifteen' rmcp references are in server.rs; grep -c rmcp gives 19 in server.rs and 1 in registry.rs (some are comments/doc lines). Portal branches exist (catalog.rs:338, 1027-1028, PORTAL_TOOLS server.rs:236-246). The 'never a branch' sentence is at ARCHITECTURE.md:43, outside cited range 78-92. Trivial drift, low/nit severity.

---

<a id="cr-153"></a>

### CR-153 — COMPATIBILITY claims only tn-ins-mcp caches across calls

| Field | Value |
|---|---|
| Location | `docs/01-program/COMPATIBILITY.md:332` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements) |

**What is wrong.** Line 332 says only tn-ins-mcp caches. state-and-cache-policy.md:103-131 and ARCHITECTURE.md:65-68 document parsed-file caches in tn-ckan-server and tn-html-crawl and crawl indices. Line 565 says three of six portals while other docs list seven or more; ARCHITECTURE.md:18-21 says three CKAN and three no-API against four CKAN portals.

**How it fails.** A reviewer assessing cache-ownership or multi-instance impact (DEPLOYMENT single-owner lock) believes other servers are stateless and misses the 256 MiB caches.

**Evidence.** COMPATIBILITY.md:332,565 vs state-and-cache-policy.md:103-131.

**Suggested fix.** Correct the three statements and cite the cache policy table.

**Second reviewer.** COMPATIBILITY.md:332 does say only tn-ins-mcp caches across calls, while state-and-cache-policy.md:103-112 lists parsed tabular file caches (24h) and HTML crawl indices (12h). That core claim is real. The sub-claims are weaker: COMPATIBILITY:565 (three of six flaky) is not obviously contradicted, and ARCHITECTURE.md:18-21 counts seven sources with three CKAN, which depends on how the sources are grouped, so I could not establish a contradiction there.

---

<a id="cr-154"></a>

### CR-154 — TESTING-STRATEGY says remote mode has per-client rate caps; the edge limiter is a single global bucket that counts HTTP requests

| Field | Value |
|---|---|
| Location | `docs/01-program/TESTING-STRATEGY.md:17-21` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | #57 (per-client limits deferred); the doc claim itself not previously recorded |
| GitHub issue | (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps) |

**What is wrong.** The load-testing paragraph justifies having no load tests because the bounds are 'enforced instead of measured: ... per-client RPS and burst caps in remote mode'. serve.rs builds one direct governor limiter for the whole listener (serve.rs:222-225) and calls edge.limiter.check() once per HTTP request (serve.rs:467), not per token, session or tool call. Any holder of a valid bearer token (or any caller in public mode) can drain the bucket for everyone, and a tool call that lasts 10 minutes counts as one request. The earlier audit already records that per-client limits are not implemented (#57 is the OAuth/per-client item).

**How it fails.** One misbehaving client sends 20 requests then 10 per second; every other client receives 429 rate_limited from the shared bucket while the portals themselves (separately bucketed) are idle. Conversely the bucket does not bound in-flight tool calls: 10 rps for 60 s opens 600 calls that each may live 10 minutes, limited only by the 512 connection cap.

**Evidence.** serve.rs:222-225 `limiter: Arc::new(RateLimiter::direct(...))`; serve.rs:467 `edge.limiter.check()`; TESTING-STRATEGY.md:20 'per-client RPS and burst caps in remote mode'.

**Suggested fix.** Either key the limiter by token or peer address (governor keyed limiter), or reword the doc to say the cap is global and request-counted; add an in-flight tool-call cap.

**Second reviewer.** TESTING-STRATEGY.md:20 claims per-client RPS and burst caps in remote mode; serve.rs:222-225 builds one direct governor limiter and :467 checks it per HTTP request; tn-mcp-remote/src/lib.rs:58-64 says per-client limiting is deliberately absent and the limit is global. Doc contradicts code.

---

<a id="cr-155"></a>

### CR-155 — Specs and setup guide say 'fourteen' env variables; code and README have 18

| Field | Value |
|---|---|
| Location | `docs/02-server-specs/MCP-01-data-gov-tn.md:255` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-30 |
| GitHub issue | (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims) |

**What is wrong.** MCP-01:255, MCP-02:279, MCP-04:195, MCP-05:198 and archive setup guide say 'the fourteen in README section 10'. README documents 18 TN_ variables and code reads 18; the guard test checks documented-ness but not the count. MCP-03:155 still lists unimplemented TN_INS_BASE_URL.

**How it fails.** Operator searching the specs for the full configuration list misses four variables.

**Evidence.** README.md:1050-1084; documented_tree.rs every_environment_variable_the_code_reads_is_documented.

**Suggested fix.** Replace the number with a link; delete TN_INS_BASE_URL.

**Second reviewer.** 'the fourteen in README section 10' appears in MCP-01:255, MCP-02:279, MCP-04:195, MCP-05:198. README has 18 '| `TN_' rows. MCP-03:155 lists TN_INS_BASE_URL which no .rs file in crates or servers reads. Tracked as DOC-30 (INS part only).

---

<a id="cr-156"></a>

### CR-156 — Server specs describe caches and guards that do not exist

| Field | Value |
|---|---|
| Location | `docs/02-server-specs/MCP-02-agridata-tn-2.md:244-245` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements) |

**What is wrong.** MCP-02 says cache metadata 1 hour and cache row results briefly; MCP-04:158-159 says cache metadata 1 hour and a stop index; MCP-01:261 lists SQL guard negative tests; the implemented policy is that CKAN metadata and rows are never cached and no SQL guard exists (datastore_search_sql is refused).

**How it fails.** A contributor implementing from the spec adds a metadata cache that breaks the never-cache-wrong-data rule, or hunts for a nonexistent SQL guard.

**Evidence.** state-and-cache-policy.md:109; ENDPOINT-REFERENCE.md:41-47.

**Suggested fix.** Mark spec sections as historical or fix them; spec status blocks already exist and should flag superseded sections.

**Second reviewer.** The spec lines exist (MCP-02:244-245, MCP-04:158-159, MCP-01:261) and conflict with the never-cache policy (state-and-cache-policy.md:109). MCP-02 has an '0.1 Implementation status' block, and the specs are design-time documents, so this is stale design text rather than a claim about current behaviour; I did not verify that the status block fails to flag these sections.

---

<a id="cr-157"></a>

### CR-157 — DEPLOYMENT states 2-4 rps per portal; rate profile is 5/10/2

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/DEPLOYMENT.md:154-157` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements) |

**What is wrong.** DEPLOYMENT says tn-http governs each portal at 2-4 requests per second. rate.rs sets default 5 rps burst 10, data.gov.tn 10, dataportal.ins.tn 2.

**How it fails.** An operator sizing upstream load or a firewall allowance from DEPLOYMENT underestimates data.gov.tn traffic by 2.5x.

**Evidence.** crates/tn-http/src/rate.rs profile table (5/10, 10, 2).

**Suggested fix.** Quote the real table or link to rate.rs; add the figures to documented_counts guard.

**Second reviewer.** DEPLOYMENT.md:154-157 says 2-4 rps per portal. rate.rs has data.gov.tn 10 rps (burst 20), INS 2 rps (burst 3), others CONSERVATIVE_RPS (5). The finding's burst figures (10) are slightly off but the 2-4 claim is wrong.

---

<a id="cr-158"></a>

### CR-158 — ENDPOINT-REFERENCE says search is one request; a format filter makes two

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/ENDPOINT-REFERENCE.md:77` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Operations runbook and endpoint reference state only the checks and request counts the code performs) |

**What is wrong.** search_tunisian_open_data with `format` first issues a rows=0 facet query (resolve_format) and then the search, uncached, so it costs 2 requests per call against a portal with a rate budget.

**How it fails.** A client budgeting requests from the table plans 1 request per formatted search and under-counts by half; every formatted search also pays the extra latency.

**Evidence.** ENDPOINT-REFERENCE.md:77 `| search_tunisian_open_data | package_search | 1 |`; catalog.rs:439-440 `let probe = SearchQuery::default().rows(0).faceting("res_format", 1_000); client.package_search(&probe)`.

**Suggested fix.** Update the table to 1-2 and consider caching the facet list for the portal for a short TTL.

**Second reviewer.** catalog.rs:575 calls resolve_format only when format is set, and it issues a rows=0 package_search facet probe (catalog.rs:439-440), then the real search. ENDPOINT-REFERENCE.md:77 says 1 request.

---

<a id="cr-159"></a>

### CR-159 — ENDPOINT-REFERENCE says agridata and transport rate limits are unmeasured

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/ENDPOINT-REFERENCE.md:108-126` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements) |

**What is wrong.** The reference says four of six portals are measured and agridata/transport are unmeasured; rate.rs and KNOWN-LIMITATIONS record all six measured on 2026-08-15 and left at 5 rps.

**How it fails.** A maintainer re-runs a measurement campaign that is already done, or distrusts the rate profile.

**Evidence.** ENDPOINT-REFERENCE.md:108-126 vs rate.rs rate comments and KNOWN-LIMITATIONS.md rate section.

**Suggested fix.** Update the section with the 2026-08-15 results.

**Second reviewer.** ENDPOINT-REFERENCE.md:108-126 labels agridata and transport rps 'unmeasured'. rate.rs:281-300 records agridata measured on 2026-08-15 up to concurrency 24 and left at 5; the finding's claim that all six are measured matches that comment. I did not independently confirm the transport measurement beyond the same comment block.

---

<a id="cr-160"></a>

### CR-160 — OPERATIONS.md contradicts CONTRIBUTING on fix scope

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/OPERATIONS.md:28` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-29 |
| GitHub issue | (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims) |

**What is wrong.** OPERATIONS.md says prefer small reviewable fixes; CONTRIBUTING.md:149-168 sets the opposite rule on fix scope. OPERATIONS is a 30-line generic stub.

**How it fails.** An operator follows OPERATIONS and submits narrow patches that CONTRIBUTING rejects.

**Evidence.** OPERATIONS.md:28 vs CONTRIBUTING.md:149-168.

**Suggested fix.** Delete the line or link to CONTRIBUTING.

**Second reviewer.** OPERATIONS.md:28 says 'Prefer small, reviewable fixes' and CONTRIBUTING.md:149-168 explicitly says the 'keep diffs small' instruction was untrue and that size is bounded by the unit. 'The opposite rule' overstates it, since CONTRIBUTING does not prefer large patches. Already tracked as DOC-29, which makes the same point.

---

<a id="cr-161"></a>

### CR-161 — RELEASE runbook uses the weaker verification commands CONTRIBUTING says were fixed

| Field | Value |
|---|---|
| Location | `docs/04-ops-reference/RELEASE.md:236-240` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-06 |
| GitHub issue | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |

**What is wrong.** RELEASE.md uses cargo test --workspace and clippy without RUSTFLAGS or --all-targets, and a v0.4.0 example tag, while CONTRIBUTING.md:115-122 describes the stricter gauntlet.

**How it fails.** A release cut by RELEASE.md passes checks that CI-equivalent gauntlet would fail (warnings in tests/benches).

**Evidence.** RELEASE.md:14,236-240 vs CONTRIBUTING.md:115-122.

**Suggested fix.** Reference one scripted gauntlet from both documents.

**Second reviewer.** RELEASE.md:14 and 236-240 use cargo test --workspace without RUSTFLAGS, which CONTRIBUTING.md:115-122 says was the broken form. But the finding's claim that clippy lacks --all-targets is false: both RELEASE.md:14 and :238 pass --all-targets --all-features, and line 237 runs doc tests. The v0.4.0 tag example is real (RELEASE.md:18). Only the missing RUSTFLAGS and ci-local gauntlet parity is established.

---

<a id="cr-162"></a>

### CR-162 — dependency-matrix still claims tn-mcp-common is the only crate that names rmcp

| Field | Value |
|---|---|
| Location | `docs/05-architecture/dependency-matrix.md:97-98` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | CODE-24 (AUDIT-2026-11-27.md:1413; still present) |
| GitHub issue | (issue pending: ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible) |

**What is wrong.** Four crates depend on rmcp directly (tn-ckan-server, tn-html-crawl, tn-ins-client, tn-mcp-remote) because the #[tool] macros expand there.

**How it fails.** A contributor trusts rule 1 and concludes that adding `use rmcp::...` in a tool crate is a violation, or that the SDK is replaceable by editing only tn-mcp-common.

**Evidence.** docs/05-architecture/dependency-matrix.md:97 `It is the only crate that names rmcp`; crates/tn-ckan-server/Cargo.toml:13 `rmcp = { workspace = true, ...}`.

**Suggested fix.** Reword to 're-exports rmcp; macro-expanding crates depend on it directly'.

**Second reviewer.** docs/05-architecture/dependency-matrix.md:97 says tn-mcp-common is 'the only crate that names rmcp' while tn-ckan-server, tn-html-crawl, tn-ins-client and tn-mcp-remote depend on rmcp directly (Cargo.toml lines) and tn-ckan-server/src/server.rs:5 does 'use rmcp::...'. Line 57/79 of the same file say 'owns and re-exports', so the doc is internally inconsistent. CODE-24 exists in the prior audit (AUDIT:1409).

---

<a id="cr-163"></a>

### CR-163 — Binary line counts and image base are wrong in architecture docs

| Field | Value |
|---|---|
| Location | `docs/05-architecture/repo-architecture.md:116-120` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims) |

**What is wrong.** repo-architecture says five binaries are 26-29 lines and three are 59-63; wc -l gives 19-22 and 39-44 (dependency-matrix.md:33 says 19-44). Line 31 says distroless but Dockerfile:9 is FROM scratch. RUST-SHARED-CRATES.md:41 repeats 26-29.

**How it fails.** Reader sizing the thin-binary claim or the image attack surface is misled; contradictory numbers inside the same doc set erode trust in the derived stamp.

**Evidence.** wc -l servers/*/src/main.rs; Dockerfile:9; RELEASE.md:181 says scratch.

**Suggested fix.** Move these counts into a derived region checked by regenerate-inventories.sh.

**Second reviewer.** wc -l of servers/*/src/main.rs gives 19,19,19,20,22 and 39,40,44; repo-architecture.md:116 says 26-29 and 59-63. repo-architecture.md:31 says distroless but Dockerfile:9 is FROM scratch. dependency-matrix.md:33 says 19-44. docs/03-build-playbook/RUST-SHARED-CRATES.md:41 repeats 26-29 (finding gave a wrong directory, docs/05-architecture, but the repeat is real).

---

<a id="cr-164"></a>

### CR-164 — Runbooks tell operators to fetch a CA intermediate over plain HTTP into /tmp with no hash check

| Field | Value |
|---|---|
| Location | `docs/06-runbooks/smoke-tests.md:16-18` |
| Category | security |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Security policy and runbooks cover every pinned-certificate profile and fetch trust anchors safely) |

**What is wrong.** smoke-tests.md (and troubleshooting.md:24) instruct fetching the Sectigo intermediate from <http://crt.sectigo.com> and appending to a bundle at a predictable /tmp path, unverified. The repo already vendors the PEM under crates/tn-http/assets, which REVERIFY-2026-12-11 uses.

**How it fails.** A network attacker or a local user pre-creating /tmp/bundle-fixed.pem substitutes a CA, so the smoke test (and any copied habit) trusts an attacker certificate.

**Evidence.** smoke-tests.md:16-18; troubleshooting.md:24.

**Suggested fix.** Point to the vendored PEM, use mktemp, and show its SHA-256.

**Second reviewer.** smoke-tests.md:16-18 and troubleshooting.md:24 fetch the Sectigo intermediate over http:// and write to fixed /tmp paths (/tmp/inter.crt, /tmp/bundle-fixed.pem) with no hash check. crates/tn-http/assets/sectigo-public-server-auth-ca-dv-r36.pem exists. Impact is limited to a developer smoke-test bundle, so low is right, arguably nit.

---

<a id="cr-165"></a>

### CR-165 — The startup runbook lists checks the CKAN servers do not perform: resource maps 'validated at startup' and a local smoke query

| Field | Value |
|---|---|
| Location | `docs/06-runbooks/startup.md:24-26` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 3 |
| Already tracked before this review | DOC-11 (AUDIT-2026-11-27.md:1292-1298) corrected other statements in startup.md (lines 28-39 then); checks 5 and 6 were not listed and are still present. |
| GitHub issue | (issue pending: Operations runbook and endpoint reference state only the checks and request counts the code performs) |

**What is wrong.** startup.md's 'Startup checks (in order)' says every server verifies at start that '**Resource maps validated.** Every `resource_id` in `resources.toml` must still resolve. A missing mapped resource is a loud failure, not a silent skip' and runs a '**Local smoke query.** One `tools/list` and one trivial tool call'. docs/05-architecture/state-and-cache-policy.md:214 repeats 'Committed to git and validated at startup'. The CKAN startup path (`runtime::serve`, crates/tn-ckan-server/src/runtime.rs:57-97) does neither: it runs `preflight`, the pinned-certificate check, starts the registry and serves. The maps (`resources/openculture.toml`, `resources/transport.toml` - there is no `resources.toml`) are parsed lazily and compared with the portal per call (crates/tn-ckan-server/src/places.rs:502 and :527), and the 'still resolves' check is the live test `resource_map_live`, as docs/05-architecture/repo-architecture.md:178 says ('Committed, not cached - revalidated by a live test'), contradicting the two documents above.

**How it fails.** An operator reading the runbook assumes a server that started cleanly has verified its pinned culture and transport resources; a resource deleted upstream produces no startup failure at all and is discovered only when `find_cultural_sites`/`find_transport_stops` is called (as a caveat or error) or when the weekly live suite runs.

**Evidence.** docs/06-runbooks/startup.md:24-26; docs/05-architecture/state-and-cache-policy.md:214; runtime.rs:63-95 contains no call into `resource_map`; `grep -rn 'validate(' crates/tn-ckan-server/src` finds call sites only in places.rs:502, :527 (request time) and in resource_map.rs tests.

**Suggested fix.** Rewrite checks 5 and 6 in startup.md as what happens (maps are compiled in, validated per call and by `resource_map_live`; the smoke query is an operator step), fix state-and-cache-policy.md:214 and the file name, or implement a background map validation after a portal's first successful check and report it in `list_portals`.

**Also noted.** A merged report also noted a separate small defect: the `MapError::UnknownField` message (`crates/tn-ckan-server/src/resource_map.rs:124-127`) lists five known fields (name, latitude, longitude, venue, category) while the `Field` enum (`crates/tn-ckan-server/src/columns.rs:46-81`) has eight variants, so the message under-reports what a resource map may name. It needs its own small fix.

**Second reviewer.** startup.md items 5 and 6 and state-and-cache-policy.md:214 claim startup validation; runtime.rs has no resource-map call and validate( is only called at request time in places.rs.

---

<a id="cr-166"></a>

### CR-166 — Stale UNKNOWN and portal count in the declared source of truth

| Field | Value |
|---|---|
| Location | `docs/07-reference/RECON-2026-08.md:571` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | DOC-23 |
| GitHub issue | (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims) |

**What is wrong.** RECON still says UNKNOWN for the dataset detail-page URL pattern though KNOWN-LIMITATIONS says it was settled in M5; line 3 says all nine portals while the table lists ten. RECON is declared the first source for portal facts.

**How it fails.** Following the documented precedence, a contributor trusts a stale UNKNOWN over later resolved facts.

**Evidence.** RECON-2026-08.md:571 vs KNOWN-LIMITATIONS.md M5 note.

**Suggested fix.** Append dated resolution notes in RECON or demote it to archive.

**Second reviewer.** RECON line 571 does carry a stale UNKNOWN for the detail-page pattern and KNOWN-LIMITATIONS.md:420 records it settled in M5 (#33). RECON line 5 says 'all nine portals' (finding said line 3; the 'ten in the table' part not checked). The already_tracked id DOC-23 is wrong: AUDIT DOC-23 is about handbook cite markers, not RECON.

---

<a id="cr-167"></a>

### CR-167 — Release archives ship examples/README.md saying no release has been published

| Field | Value |
|---|---|
| Location | `examples/README.md:13-16` |
| Category | doc-drift |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |

**What is wrong.** package-release.sh copies examples/ verbatim into every archive while readme-for-archive.sh rewrites only README.md for exactly this reason. The shipped examples/README.md still says the Releases page is empty because nothing is published.

**How it fails.** A user unpacks tn-gov-data-mcp-0.7.0-*.tar.gz, opens examples/README.md and is told no release has been published.

**Evidence.** examples/README.md:13-16; scripts/package-release.sh:93 'cp -r examples "$STAGE/examples"'; scripts/readme-for-archive.sh handles README.md only.

**Suggested fix.** Apply the same marker substitution to examples/README.md or reword it release-neutrally.

**Second reviewer.** package-release.sh:93 copies examples verbatim; examples/README.md says the Releases page is empty; readme-for-archive.sh handles README.md only.

---

<a id="cr-168"></a>

### CR-168 — Fuzz target covers two of the four INS parsers

| Field | Value |
|---|---|
| Location | `fuzz/fuzz_targets/ins_xml.rs:1-8` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Fuzz targets cover every INS parser including series and borders, with a depth-aware corpus) |

**What is wrong.** fuzz/fuzz_targets/ins_xml.rs fuzzes parse_structure and parse_dimension_elements only. parse_series and parse_borders, which read the largest, least trusted response (up to 32 MiB of GetData over plaintext HTTP), are not fuzzed. The stack-depth defect in [CR-006](code-review.md#cr-006) would also have been found by a depth-aware corpus.

**How it fails.** A malformed or hostile GetData body triggering a panic or pathological slowness in parse_series would not be found by the existing fuzz job.

**Evidence.** fuzz/fuzz_targets/ins_xml.rs:4-7 lists only parse_structure and parse_dimension_elements.

**Suggested fix.** Add tn_fuzz::contained(|| tn_ins_client::parse_series(&text)) and parse_borders, and a nesting-biased seed corpus.

**Second reviewer.** fuzz/fuzz_targets/ins_xml.rs calls only parse_structure and parse_dimension_elements.

---

<a id="cr-169"></a>

### CR-169 — survey-portal.sh hard-codes the survey date, so regenerated fixtures carry a false date

| Field | Value |
|---|---|
| Location | `scripts/survey-portal.sh:131` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Release runbook, shipped examples, survey script and licence comment state nothing false) |

**What is wrong.** The fixture header is written with "surveyed": "2026-08-03" as a literal. Re-running the script produces a fixture claiming it was surveyed on 2026-08-03 whatever the day, in a repository whose evidence rule is dated provenance.

**How it fails.** Re-survey agridata on 2026-12-12 and commit the output: the file says 2026-08-03; readers and tests that gate on survey age treat stale data as current.

**Evidence.** scripts/survey-portal.sh:131 '"surveyed": "2026-08-03",'

**Suggested fix.** Use datetime.date.today().isoformat() (UTC) in the Python block.

**Second reviewer.** Literal date in survey-portal.sh:131.

---

<a id="cr-170"></a>

### CR-170 — Prose-policing tests make documentation edits fail the build

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/documented_counts.rs:274-356` |
| Category | maintainability |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | TEST-* items (prose guards) — not individually tracked |
| GitHub issue | (issue pending: Assess flake risk of time-based instrumentation tests and the maintenance cost of prose-policing tests) |

**What is wrong.** Tool-count prose is accepted when it equals any subset-sum of the four servers' counts (so wrong numbers can pass), and the same machinery needs a markers/historical exemption system. dated_figures.rs requires a date in the same sentence as any served measurement; revisit_triggers.rs requires a live-test name or a dated manual check in every trigger phrase (date shape only, not freshness). Together they are ~4,000 lines of heuristic text matching that every doc author must satisfy.

**How it fails.** A doc says 'the servers expose 26 tools' (subset-sum of 20+6) and passes; the opposite error: a correct sentence 'about 30 minutes' in a tool description fails dated_figures because it lacks a date.

**Evidence.** `legitimate` subset-sum (documented_counts.rs:274-356); EXPECTED figure list (dated_figures.rs:97-131); date shape only (revisit_triggers.rs:139-162)

**Suggested fix.** Keep the guards whose input is data (EXPECTED lists derived from the code); replace sentence heuristics with a lint script run in docs-check only.

**Second reviewer.** Large heuristic prose guards exist (documented_counts.rs 1789 lines, dated_figures 491, revisit_triggers 242, about 2.5k not 4k for these three); cost claim reasonable, subset-sum claim not re-verified.

---

<a id="cr-171"></a>

### CR-171 — Superseded-figure bans apply to the whole tree by file basename

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/documented_counts.rs:1424-1544` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Documentation guard tests derive counts from code, cover rate and cache figures, and expire revisit triggers) |

**What is wrong.** Strings like `92%`, `39 datasets`, and the number 2,898 are banned in all .md/.rs files except files NAMED CHANGELOG.md, REVERIFY-2026-08-17.md, AUDIT-2026-11-27.md or documented_counts.rs (matched by basename). An unrelated '92%' in new docs breaks the build; a file named CHANGELOG.md anywhere escapes. The `<!-- historical-count -->` marker disables whole files (:49,:75-80).

**How it fails.** A runbook reports '92% of requests under 1 s'; cargo test fails with a message about a superseded dataset figure. Conversely a new docs/x/CHANGELOG.md quoting `2,898` passes.

**Evidence.** exemption by basename list (documented_counts.rs:1424-1544)

**Suggested fix.** Scope bans to the documents that made the claim (path-qualified) or require the figure plus its subject noun in the same sentence.

**Second reviewer.** RECORDS_THE_CORRECTION list matches by basename (documented_counts.rs:1424+) as described.

---

<a id="cr-172"></a>

### CR-172 — Time-based assertions in instrumentation.rs can flake under load

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/instrumentation.rs:361-480` |
| Category | test-gap |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Assess flake risk of time-based instrumentation tests and the maintenance cost of prose-policing tests) |

**What is wrong.** Tests assert wall-clock limits (elapsed < 2500 ms for a 1 s deadline, >= 3 progress notifications in 1.5 s at 200 ms, a 500 ms wait) and depend on global tracing state (rebuild_interest_cache, :727-729). On a loaded CI runner (macOS/Windows legs) the margins can be missed.

**How it fails.** A busy runner schedules the progress task late: only 2 notifications arrive within 1.5 s and the test fails with no code change.

**Evidence.** progress `>=3` in 1.5 s with 200 ms heartbeat (instrumentation.rs:440); `<2500ms` (:361)

**Suggested fix.** Use tokio::time::pause or inject a clock into dispatch_paced; drive progress by count not wall time.

**Second reviewer.** Wall-clock asserts exist (instrumentation.rs:361 <2500ms, :440 >=3 progress in 1.5s at 200ms), margins are real but flake not demonstrated.

---

<a id="cr-173"></a>

### CR-173 — live_gating guard matches only the bare `#[test]` and `#[tokio::test]` lines

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/live_gating.rs:155-170` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Conformance test hygiene: cleanup guard for the temporary server directory and complete live-gate check) |

**What is wrong.** The check that every test in a live-gated file is #[ignore]d only inspects lines that are exactly `#[test]` or `#[tokio::test]`. `#[tokio::test(flavor = "multi_thread")]`, the form used elsewhere in this suite, is skipped. No gated file uses it today (grep), so the hole is latent.

**How it fails.** A contributor adds `#[tokio::test(flavor = "multi_thread")] async fn x()` to a *_live.rs file without #[ignore]; `cargo test --features live-tests` hits the real portals in CI and live_gating stays green.

**Evidence.** `if trimmed != "#[test]" && trimmed != "#[tokio::test]" { continue; }` (live_gating.rs:162)

**Suggested fix.** Match `trimmed.starts_with("#[test")||starts_with("#[tokio::test")`.

**Second reviewer.** live_gating.rs:162 matches only exact bare attribute lines; latent as claimed (no tokio::test( form found in *_live.rs by grep).

---

<a id="cr-174"></a>

### CR-174 — Hard-coded counts make every tool addition a multi-file edit and some assertions contradict their comments

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/paging.rs:85-95` |
| Category | maintainability |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Documentation guard tests derive counts from code, cover rate and cache figures, and expire revisit triggers) |

**What is wrong.** Counts are literals scattered across tests: `capped >= 13` while its comment says 16 (paging.rs:89), tool counts 6/4/5 (sanitisation_behaviour_others.rs:665,791,881), 7 portal tokens (client_simulation.rs:488), 11 crates (documented_tree.rs:232-238), `>=15` windows and `>=8` workflows. A floor that is below the real number lets a regression of 3 go unnoticed; an exact count forces edits in unrelated files.

**How it fails.** Three paged tools lose `next_page` from their output schema; capped stays at 13 or more (real value 16) and the paging test passes.

**Evidence.** `capped >= 13` vs comment `16` (paging.rs:89)

**Suggested fix.** Derive expected numbers from the golden/tool list, or assert exact equality where the number is a contract.

**Second reviewer.** paging.rs:88-89 comment says sixteen but asserts capped >= 13, a floor three below.

---

<a id="cr-175"></a>

### CR-175 — revisit_triggers accepts any well-formed `manual, checked YYYY-MM-DD` date, however old

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/revisit_triggers.rs:139-162` |
| Category | correctness |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | no |
| GitHub issue | (issue pending: Documentation guard tests derive counts from code, cover rate and cache figures, and expire revisit triggers) |

**What is wrong.** The date on a manual revisit check is only shape-checked, so a trigger checked in 2026-01 satisfies the guard forever. The live suites that back the other triggers skip green when a host is unreachable (parked_live.rs module doc), so 'a skipped run is not evidence'.

**How it fails.** MCP-09 registre trigger is marked 'manual, checked 2026-03-01'; in 2027 the portal changes; the guard is still green.

**Evidence.** `manual, checked YYYY-MM-DD` shape match (revisit_triggers.rs:139-162)

**Suggested fix.** Fail when a manual date is older than a configured age (for example 120 days) relative to a build date, or move to the drift job.

**Second reviewer.** backed() only checks date shape (revisit_triggers.rs:139-162), no age limit.

---

<a id="cr-176"></a>

### CR-176 — Sanitisation ledger passes a tool if any listed module mentions `Sanitiser`

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/sanitisation.rs:444-500` |
| Category | test-gap |
| Severity | low |
| Second reviewer | CONFIRMED |
| Independent reports merged here | 1 |
| Already tracked before this review | SEC-10 (docs/07-reference/AUDIT-2026-11-27.md:675) / CODE-25; still present |
| GitHub issue | (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) |

**What is wrong.** The per-tool sanitisation guard is a substring search over include_str! source text. A tool passes when ANY of its listed modules contains the word `Sanitiser` or `text_caveats`; `search` and `fetch` list all four modules, so one satisfied module covers both. A comment, `use` line or #[cfg(test)] block satisfies it. The author concedes this (sanitisation_behaviour.rs:5-10).

**How it fails.** A developer adds a new portal-text field to `fetch` in interieur_server.rs and forgets to sanitise it. The module still contains `Sanitiser` elsewhere (a use line), so every_tool_that_returns_portal_text_cleans_it stays green and unsanitised portal text reaches the model.

**Evidence.** `if assembler.portal_text && !assembler.any_module_contains("Sanitiser")` (sanitisation.rs:452); `assembler.any_module_contains("text_caveats")` (:485)

**Suggested fix.** Treat the behavioural sweeps as the guard and extend them to optional arguments and every field class; demote the ledger to a hint or require per-function evidence (a call-site check).

**Second reviewer.** Guard is a substring check over module text via any_module_contains("Sanitiser"); satisfied by any occurrence in any listed module. Real but behavioural sweeps in sanitisation_behaviour*.rs mitigate, so medium is a bit high.

---

<a id="cr-177"></a>

### CR-177 — No test guards several release-engineering contracts

| Field | Value |
|---|---|
| Location | `tests/conformance/tests/workflow_hygiene.rs:176-188` |
| Category | test-gap |
| Severity | low |
| Second reviewer | PLAUSIBLE |
| Independent reports merged here | 1 |
| Already tracked before this review | CI-08, CI-10, CI-21 done-when clauses (AUDIT-2026-11-27) |
| GitHub issue | (issue pending: Workflow tests guard locked builds, release checkout refs, Dependabot messages and the image TLS capability) |

**What is wrong.** Tests exist for many workflow properties, but not for: SHA pinning, --locked outside ci.yml, every release checkout using the resolved ref, Dependabot commit messages vs the reference check, the image's ability to build a TLS client, fuzz lock drift. These are exactly the open defects F02-F10.

**How it fails.** A regression of any of these (for example removing ref: from another job) passes the 1,289-test suite.

**Evidence.** workflow_hygiene.rs:176-188 reads only ci.yml; no test name mentions pinned, sbom ref, Dockerfile or fuzz lock (function list of workflow_hygiene.rs, ci_parity.rs, release_tag.rs).

**Suggested fix.** Add the tests listed with break-it checks, as the prior audit's work items already specify.

**Second reviewer.** Test function list shows no tests for SHA pinning, release checkout refs, or Dockerfile/fuzz lock; ci_builds_from_the_lockfile reads only ci.yml. The claim about ci_parity.rs/release_tag.rs names was not fully enumerated; also 'exactly the open defects' is rhetorical.

---

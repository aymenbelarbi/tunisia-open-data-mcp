# Architecture risk register

<!-- historical-count: a dated audit record. Its counts are quoted as they were measured on 2026-12-11 at commit ce34489, so checking them against a later tree would report the record, not a defect. -->
<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

Audit of 2026-12-11 at commit `ce34489`. One record per material risk. Ratings are qualitative and are given only where the evidence supports one; an unknown is recorded as unknown, never as low. Index: [README](README.md).

Risks were derived by grouping the verified answer records, their gaps, the verified code-review findings and the technical-debt items by shared cause and consequence, so a risk is a condition with a cause and an effect rather than a single gap. Each risk is rated Critical, High, Medium or Low from its likelihood and impact; the rating is a proposal for the accountable owner to confirm, and no risk is rated Critical because no condition found has been shown to cause irreversible harm. Unknown means the likelihood or impact cannot responsibly be judged from the evidence, usually because it depends on an undecided offering or a legal reading, and Unknown is not Low: each such risk states what would settle it.

## Summary

| Risk | Title | Rating | Likelihood | Impact | Confidence | Owner (role) | Issues |
|---|---|---|---|---|---|---|---|
| [R-01](#r-01) | Silent alteration of tabular content: spreadsheet and CSV files can be read wrongly with no caveat | High | High | High | Medium | Technical Lead | (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows), (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |
| [R-02](#r-02) | Silent omission and partial failure presented as complete results in search and multi-indicator tools | High | High | High | High | Technical Lead | (issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results), (issue pending: Decide the supported result-delivery patterns and a per-tool response-size budget), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests), (issue pending: Climate date windows older than the latest 2,000 rows return rows or state the oldest date read), (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails), (issue pending: Search hits identify their portal and retrieval time and carry caveat fields like other tool results), (issue pending: Multi-indicator INS answers name every requested indicator that returned no series) |
| [R-03](#r-03) | Reuse, attribution and commercial-use terms of the data are not established, and results do not carry them | Unknown | High | Unknown | Medium | Legal Counsel | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: A machine-readable reuse-conditions register covers every served source and allowlisted resource host), (issue pending: Data-bearing results carry the producer, the licence as published and the source's last-update date), (issue pending: README licence section names the licences actually observed per source instead of 'Licence Ouverte'), (issue pending: Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous), (issue pending: Documentation carries a reviewed table of governing instruments and a not-legal-advice notice), (issue pending: Joined, cached and reshaped results list every contributing source-terms reference and a derived flag) |
| [R-04](#r-04) | Supply-chain and CI verdict is missing: yanked serde releases fail the dependency scan and GitHub Actions starts no job | High | High | High | High | Technical Lead | (issue pending: Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases), (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish), (issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test), (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors) |
| [R-05](#r-05) | Hostile or corrupted portal files can exhaust memory or time, or abort the process that serves every caller | High | Medium | High | Medium | Security Owner | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot), (issue pending: Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call), (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing), (issue pending: Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted) |
| [R-06](#r-06) | Cached answers are reported as freshly retrieved, and source period and update time are not separated from retrieval time | Medium | High | Medium | High | Technical Lead | (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel), (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time), (issue pending: Row-returning results state the covered period, declared update cadence and the source's own update indicator) |
| [R-07](#r-07) | Untrusted portal text reaches the model without a uniform success-path sanitisation backstop | Medium | Medium | Medium | Medium | Security Owner | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict), (issue pending: Read-only behaviour enforced at the HTTP client and verified by a recording fake portal across every tool), (issue pending: Every free-text and list tool argument has an enforced size limit, and clients clamp page arguments), (issue pending: DataStore sort and field arguments are checked against a grammar and known columns before reaching CKAN), (issue pending: Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability), (issue pending: Every successful tool result passes through one dispatch-level sanitisation backstop, not per-tool opt-in), (issue pending: Identifiers are validated inside each client, so malformed ids fail before any portal request) |
| [R-08](#r-08) | Remote edge offers only a shared anonymous bearer, one global rate bucket and no audit trail or revocation | Medium | Medium | Medium | Medium | Security Owner | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide which identity classes the product needs and whether OAuth-only clients are v1 targets), (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply), (issue pending: Decide the abuse-prevention model for remote deployments and whether public mode is acceptable), (issue pending: Decide the security audit-event model for remote mode: events, fields, retention and access), (issue pending: Security governance documented: threat model, data-handling statement and security incident runbook), (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps), (issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once), (issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail), (issue pending: Client-supplied tool and argument names cannot forge or corrupt log lines in the human log format), (issue pending: Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability), (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide), (issue pending: Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases), (issue pending: Hosted example configuration ships no token value the server would accept as strong), (issue pending: Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal) |
| [R-09](#r-09) | Source fragility: portal shapes, hosts and markup can change without a signal, and live evidence is manual | Medium | High | Medium | Medium | Technical Lead | (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed), (issue pending: Machine-checked source register: owner, access method, format, cadence, limits, last verification), (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter), (issue pending: Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table) |
| [R-10](#r-10) | Place identity is inconsistent: governorates are matched by three non-agreeing implementations and by substring | Medium | Medium | Medium | Medium | Data Steward | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results), (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms), (issue pending: Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places) |
| [R-11](#r-11) | Numbers, dates, units and missing-value markers can be misread across sources | Medium | Medium | Medium | Medium | Technical Lead | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats), (issue pending: Periods, units, currency and language tags returned as normalised companions beside verbatim source values), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Results declare which returned fields are source, normalised, calculated or inferred values) |
| [R-12](#r-12) | Arabic and French handling gaps cause silent non-matches and mislabelled language | Medium | High | Medium | Medium | Product Owner | (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers), (issue pending: French and Arabic user guides, a FR/AR/EN glossary and a scripted, dated prompt-to-answer gallery), (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms), (issue pending: Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates) |
| [R-13](#r-13) | Performance is unmeasured and worst-case latency is unbounded by any overall budget | Medium | Medium | Medium | Medium | Technical Lead | (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply), (issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results), (issue pending: Decide the supported result-delivery patterns and a per-tool response-size budget), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks), (issue pending: Retries of one upstream request share an overall time budget shorter than the tool deadline), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window), (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped), (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot), (issue pending: Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call), (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers), (issue pending: Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task), (issue pending: CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests), (issue pending: A client that stops reading progress notifications cannot hold a tool call past its deadline), (issue pending: Measure INS indicator search and key lookup time on the largest dimension and decide on an index), (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page), (issue pending: Evaluate resource ids in search summaries and sample rows in schema output against call counts), (issue pending: Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted), (issue pending: Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once) |
| [R-14](#r-14) | Release process has never been exercised and its documented behaviour contradicts the workflows | Medium | High | Medium | High | Technical Lead | (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed), (issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note), (issue pending: Release SBOM is generated from the tag being released, not the default branch), (issue pending: Creating a release tag starts the release workflow, or the runbook states the manual step), (issue pending: Release container image contains a CA trust store so TLS clients can be built in it), (issue pending: Investigate whether image and latest tags can ship while the GitHub Release fails), (issue pending: Release and CI workflows keep tag names and step outputs out of shell text; curl guard covers combined flags), (issue pending: Workflow tests guard locked builds, release checkout refs, Dependabot messages and the image TLS capability), (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish), (issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test) |
| [R-15](#r-15) | Product boundary is undecided: value unit, analytical scope, orchestration and extension model | Medium | High | Medium | High | Product Owner | (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions) |
| [R-16](#r-16) | Documentation and decision drift: documents state behaviour, guarantees or test status the code does not support | Medium | High | Medium | High | Technical Lead | (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test), (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard), (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps), (issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule), (issue pending: CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields), (issue pending: README tool-reference argument tables are generated from or checked against the advertised tool schemas), (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements), (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims), (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope), (issue pending: Security policy and runbooks cover every pinned-certificate profile and fetch trust anchors safely), (issue pending: ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible), (issue pending: Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected), (issue pending: DatastoreQuery documentation states the injection surface, not a stale HTTP 500, as the reason SQL is refused) |
| [R-17](#r-17) | Single-maintainer and review process risk: no enforced review or required checks | Medium | Medium | Medium | Low | Technical Lead | (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes) |
| [R-18](#r-18) | Test evidence is thin where harm is highest: source-text ledgers, ignored live suites and four-server contract coverage | Medium | Medium | Medium | Medium | Technical Lead | (issue pending: A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail) |
| [R-19](#r-19) | Dead and third-party-controlled hosts remain on the HTTPS download allowlist, and redirect failures can pass as bodies | Medium | Low | High | Medium | Security Owner | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist), (issue pending: A redirect-hop limit or an unfollowed 3xx response is returned as an error, never as a resource body), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release) |
| [R-20](#r-20) | Cache correctness and durability: weak keys, unchecked disk entries and soft-404 caching | Low | Medium | Low | Medium | Technical Lead | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |
| [R-21](#r-21) | Client interoperability and protocol evolution are asserted rather than evidenced | Low | Medium | Low | Medium | Product Owner | (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: MCP wire behaviour and client interoperability are proven by tests and dated client runs, not asserted), (issue pending: Users and contributors can install, connect, learn and extend the servers without guesswork), (issue pending: Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions), (issue pending: A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries), (issue pending: COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test), (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard), (issue pending: Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task), (issue pending: fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs), (issue pending: Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed), (issue pending: Ready-made, test-parsed client configurations exist for every client named as a v1 target), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail) |
| [R-22](#r-22) | Personal data in portal rows may be relayed to AI clients with no classification or handling posture | Unknown | Unknown | Unknown | Low | Legal Counsel | (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: One register-driven hook omits or masks designated person-level columns in every row-returning tool) |
| [R-23](#r-23) | No tenant, entitlement, quota or metering concept exists if the product is to be sold or hosted for multiple customers | Unknown | Unknown | Unknown | High | Commercial Owner | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide which identity classes the product needs and whether OAuth-only clients are v1 targets), (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply), (issue pending: Decide the abuse-prevention model for remote deployments and whether public mode is acceptable), (issue pending: Decide the security audit-event model for remote mode: events, fields, retention and access) |

## Records

<a id="r-01"></a>

### R-01 — Silent alteration of tabular content: spreadsheet and CSV files can be read wrongly with no caveat

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — The review reproduced each case on constructed inputs: merged-cell labels dropped, decimal-comma CSV garbled, year-label headers classed as data, non-UTF-8 CSV decoded as Windows-1252. One case is shown on a recorded portal table: on the interior delegation table, 250 of 274 rows lose their governorate because a row-spanned cell is not expanded ([CR-032](code-review.md#cr-032)). Real Tunisian portal workbooks are otherwise not available offline, so how often other files hit these paths is not established, but the code paths are the default ones for every spreadsheet. |
| Impact | High — Answers are consumed by AI clients and then by people who cannot see the source file. A wrong number or a lost row label presented with header confidence High is a wrong answer that looks correct, which is the core harm for a data-access product. |
| Confidence in the assessment | Medium — Behaviour is confirmed by code reading and reproduction on synthetic inputs. No fixture of a real Tunisian workbook layout exists, and the portals were unreachable from the audit container, so prevalence is unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045), [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048), [Q155](11-security-architecture.md#q155), [Q063](06-data-representation-query-model-and-analytical-execution.md#q063), [Q068](06-data-representation-query-model-and-analytical-execution.md#q068) |
| GitHub issues | (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows), (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source) |
| Milestone | Truthful, complete and faithful results (milestone pending), Architecture baseline and owner decisions (milestone pending), Shared semantics and Tunisian reference data (milestone pending) |

**Cause and contributing conditions.** The tabular reader in `tn-tabular` guesses header rows, delimiters, encodings and column types from content and does not report when a guess drops, shifts or clamps data. Merged cells, hidden sheets, year-label headers, cell-length cuts and Excel date serials are each handled by a default that discards information rather than raising a caveat. Rows dropped by validation are logged, not returned to the caller.

**Potential consequence.** A model or a person receives rows with null labels, shifted columns, mojibake instead of Arabic, clamped dates or missing later rows, and nothing in the result says so. Decisions or published statements built on the answer inherit the error, and the product's credibility as a faithful relay of government data is damaged.

**Evidence.**

- `crates/tn-tabular/src/parse.rs:421` - XLSX merged cells are not expanded, so rows under a merged label cell carry a null label ([CR-008](code-review.md#cr-008)).
- `crates/tn-tabular/src/parse.rs:664` - a semicolon-delimited CSV with decimal commas comes back garbled with header confidence High and no caveat ([CR-009](code-review.md#cr-009)).
- `crates/tn-tabular/src/parse.rs:437` - a hidden sheet is returned as the default sheet with no caveat; `crates/tn-tabular/src/parse.rs:618` - impossible date serials become plausible clamped dates.
- `crates/tn-html-crawl/src/interieur.rs:739` - a row-spanned governorate cell is not expanded, so most rows of the delegation table lose their governorate.
- [Q045](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q045) and [Q048](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q048) records: decision and implementation of loss reporting are not in place; rows dropped by validation are reported only to logs.

**Existing controls and their evidence.** Size and row bounds exist, and the result type has a caveat mechanism and a truncated flag (`TabularTable::needs_caveat`), but it ignores dropped columns and none of the cases above sets it. No fixture of a real Tunisian workbook layout exists to catch regressions (debt [TD-021](tech-debt-register.md#td-021)).

**Proposed treatment.** PROPOSED: the Technical Lead approves a rule that any transformation that discards or reinterprets source content must raise a caveat or a flag, then implements the fixes tracked by (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows), (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows), (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs), (issue pending: Rows dropped by validation are counted and explained in the tool result, not only in logs) and (issue pending: Workbook reading flags merged label cells, hidden or unreadable sheets and year-label header rows), and documents the semantics under (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source). The Data Steward is asked to supply a small corpus of real workbook layouts (see (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers)) so the fixes can be tested against real shapes.

---

<a id="r-02"></a>

### R-02 — Silent omission and partial failure presented as complete results in search and multi-indicator tools

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — Deep-research `search` returns an empty successful result when every portal fails and omits failed portals without naming them; multi-indicator INS answers omit an indicator that returned nothing. Portal outages and rate-limit queueing are expected conditions for the government portals this product depends on; the transport portal has not answered since 2026-10-12 ([#66](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/66)), so a deep search across portals already runs with one portal missing. |
| Impact | High — An empty or partial answer is read by an AI client as 'nothing exists' or 'this is everything'. The harm is a confident wrong negative or an incomplete comparison, and the caller has no field from which to detect it. |
| Confidence in the assessment | High — Confirmed in code by several independent reviewers and recorded in answer records for six questions. Not established: the frequency of portal outages in production, because live evidence was not collectable. |
| Accountable role | Technical Lead |
| Affected questions | [Q019](02-capability-architecture-and-mcp-surface.md#q019), [Q020](02-capability-architecture-and-mcp-surface.md#q020), [Q031](03-source-integration-and-data-acquisition.md#q031), [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081), [Q085](07-workflow-orchestration-results-and-failure-semantics.md#q085), [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086), [Q209](12-performance-architecture.md#q209) |
| GitHub issues | (issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results), (issue pending: Decide the supported result-delivery patterns and a per-tool response-size budget), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests), (issue pending: Climate date windows older than the latest 2,000 rows return rows or state the oldest date read), (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails), (issue pending: Search hits identify their portal and retrieval time and carry caveat fields like other tool results), (issue pending: Multi-indicator INS answers name every requested indicator that returned no series) |
| Milestone | Truthful, complete and faithful results (milestone pending), Measured performance and efficient upstream use (milestone pending) |

**Cause and contributing conditions.** The shared result contract has no field for 'a source was left out' or 'this list was cut'; the deep `search` door logs omissions instead of returning them. A request that queues behind this process's own rate limiter is reported as a portal outage. Failure paths of `search`, `fetch` and `get_resource_schema` have no behavioural test.

**Potential consequence.** Users and agents conclude that a topic has no open data, or compare incomplete series, without a signal to retry or to try another source. The README promise of answering from a sibling portal is not what the code does.

**Evidence.**

- `crates/tn-ckan-server/src/server.rs:1161-1202` - failed portals are logged, not returned, and an all-portals failure yields an empty success ([CR-005](code-review.md#cr-005)).
- `crates/tn-ins-client/src/server.rs:898-934` - a requested indicator that returns nothing is silently absent when others return data ([CR-039](code-review.md#cr-039)).
- `crates/tn-html-crawl/src/environnement_server.rs:546-583` - Environment `fetch` returns the first 50 rows with no truncation or paging signal.
- [Q081](07-workflow-orchestration-results-and-failure-semantics.md#q081) and [Q086](07-workflow-orchestration-results-and-failure-semantics.md#q086) records: the completeness vocabulary (complete, partial, truncated) is undecided and unimplemented.

**Existing controls and their evidence.** Several tools do return caveats and a truncated flag, and generic errors are classified. None of these cover the deep `search` door or multi-indicator INS answers, and no test exercises the failure paths (debt [TD-012](tech-debt-register.md#td-012)).

**Proposed treatment.** PROPOSED: define the response-completeness vocabulary ((issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results), (issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results)) and the failure-semantics policy ((issue pending: Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected)), then fix the silent omissions through (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails), (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails), (issue pending: Multi-indicator INS answers name every requested indicator that returned no series), (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails) and (issue pending: Generic search names failed or timed-out portals, signals truncation and errors when every portal fails) with behavioural tests. The Technical Lead owns the work; the Product Owner approves the vocabulary.

---

<a id="r-03"></a>

### R-03 — Reuse, attribution and commercial-use terms of the data are not established, and results do not carry them

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | High — The condition exists today as fact: only one tool returns a licence string, the portals publish differing or placeholder terms, and the README states a licence that the fixtures do not support. Whether any particular reuse is a problem is a legal question and is not judged here. |
| Impact | Unknown — The impact rests on a legal reading that this audit does not make. If a source condition such as mandatory attribution applies, results that omit it could breach it for every downstream user, and any paid offer built on the data would be exposed. Because the size of that exposure depends on a legal reading, impact and rating are recorded as Unknown, not Low; the qualified legal review requested in (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source) would settle it. The related gaps are marked P1. Nothing here is a finding of breach. |
| Confidence in the assessment | Medium — Per-source terms were collected from fixtures and public pages by the research notes; several portals were unreachable, and one fixture record per portal is a thin sample. No legal interpretation was performed. |
| Accountable role | Legal Counsel |
| Affected questions | [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q247](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247), [Q249](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q250](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q250) |
| GitHub issues | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: A machine-readable reuse-conditions register covers every served source and allowlisted resource host), (issue pending: Data-bearing results carry the producer, the licence as published and the source's last-update date), (issue pending: README licence section names the licences actually observed per source instead of 'Licence Ouverte'), (issue pending: Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous), (issue pending: Documentation carries a reviewed table of governing instruments and a not-legal-advice notice), (issue pending: Joined, cached and reshaped results list every contributing source-terms reference and a derived flag) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Truthful, complete and faithful results (milestone pending) |

**Cause and contributing conditions.** The code models only the licence identifier and title and surfaces them in one tool. There is no per-source terms register, no attribution or last-update field in data-bearing results, no rule for derived or combined data, and no recorded legal review of Tunisian reuse terms.

**Potential consequence.** Downstream users receive data with no stated conditions, and the maintainers cannot answer whether commercial redistribution, combination or paid access is permitted for any source. A future commercial decision would be blocked or taken blind.

**Evidence.**

- `README.md:1341-1343` - states that data is most commonly under a Licence Ouverte; the fixtures carry the national licence, `other-open` and `other-at` and no such string ([CR-071](code-review.md#cr-071)).
- [Q057](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057) record: operative terms are clear only for national-portal records; placeholders and all-rights-reserved statements leave reuse rights unestablished.
- The audit's external research on source licences: per-source terms differ and several state no licence URL; flagged as requiring qualified legal review.

**Existing controls and their evidence.** `get_dataset_metadata` returns the licence string where the portal provides one, and some tools return a source line. There is no register and no guard that a data-bearing result carries terms.

**Proposed treatment.** PROPOSED: Legal Counsel performs the code review requested in (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source) (the same request appears as (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source) and (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source)); the Data Steward builds the register ((issue pending: A machine-readable reuse-conditions register covers every served source and allowlisted resource host)) and requests written terms where missing ((issue pending: Written reuse terms requested from publishers whose terms are missing, placeholder or ambiguous)); the Technical Lead carries licence, attribution and date in results ((issue pending: Data-bearing results carry the producer, the licence as published and the source's last-update date), (issue pending: Data-bearing results carry the producer, the licence as published and the source's last-update date)). The README sentence is corrected under (issue pending: README licence section names the licences actually observed per source instead of 'Licence Ouverte'). Any commercial rule is the Commercial Owner's decision ((issue pending: Decide the rule for combining sources and for any paid capability before one is built)).

---

<a id="r-04"></a>

### R-04 — Supply-chain and CI verdict is missing: yanked serde releases fail the dependency scan and GitHub Actions starts no job

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | High — Both conditions are observed at the audit commit: the dependency scan fails locally and every workflow job is refused before it starts because of the account billing condition. |
| Impact | High — With no CI verdict, formatting, lint, tests, the conformance suite and the scan are not enforced on any change, and eight dependency pull requests sit unreviewed. A release cut now would ship with no automated gate. The impact is bounded by the fact that the same checks pass locally. |
| Confidence in the assessment | High — Local runs of the test suite, formatting, lint and documentation guard passed; `cargo deny check` failed on three yanked crates; [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) records the billing annotation on every run. Not established: whether the billing block is resolved after the audit date. |
| Accountable role | Technical Lead |
| Affected questions | [Q157](11-security-architecture.md#q157), [Q156](11-security-architecture.md#q156), [Q174](11-security-architecture.md#q174) |
| GitHub issues | (issue pending: Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases), (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish), (issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test), (issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors) |
| Milestone | Security, privacy and abuse resistance (milestone pending), Verified build, supply chain and first release (milestone pending) |

**Cause and contributing conditions.** Account billing blocks hosted runners; the lockfile pins serde, serde_core and serde_derive 1.0.229, which the registry has yanked while `deny.toml` denies yanked crates; release verification has no scan gate and runs without the lockfile; Actions are referenced by mutable tag; the fuzz lockfile resolves independently.

**Potential consequence.** Regressions and vulnerable or withdrawn dependencies can reach `main` and a release without any automated signal; a compromised mutable Action tag would run with write and attestation permissions; users cannot rely on the claimed supply-chain controls.

**Evidence.**

- `deny.toml:4-5` - `yanked = "deny"`; the local `cargo deny check` run failed with three yanked-crate errors.
- `.github/workflows/release.yml:135-138` - release verification runs fmt, clippy and tests without `--locked` and with no cargo-audit or cargo-deny step ([CR-001](code-review.md#cr-001)).
- `.github/workflows/fuzz.yml:42` - Actions referenced by mutable tag ([CR-012](code-review.md#cr-012)).
- [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) records that no job has started on `main` since commit `5e9ca31`: every job is refused with an account-payments or spending-limit annotation ([TD-001](tech-debt-register.md#td-001)).

**Existing controls and their evidence.** Local verification passes; `security_floors.rs` hand-maintains version floors; the scan tools exist in configuration. None of these run automatically while Actions is blocked.

**Proposed treatment.** PROPOSED: the Technical Lead updates the lockfile and gates releases on the scan ((issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish)), pins Actions to commit SHAs ((issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test)) and fixes Dependabot handling ((issue pending: Dependabot pull requests pass the commit-reference check and never bump the MSRV toolchain pin)); the owner of the GitHub account resolves billing, tracked in [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93) and [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68). Change review for security-sensitive files is a decision under (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors).

---

<a id="r-05"></a>

### R-05 — Hostile or corrupted portal files can exhaust memory or time, or abort the process that serves every caller

| Field | Value |
|---|---|
| Rating | High |
| Likelihood | Medium — Inputs must come from a portal-listed file or response, which is normally government-controlled, so a hostile file requires a compromised or abused source or a pathological legitimate file. Constructed inputs of a few kilobytes to megabytes trigger the failures, so the barrier is low once such a file is listed. |
| Impact | High — Parsing runs in the same process that serves all remote callers. A crash or multi-gigabyte allocation takes the whole server down; for INS, deeply nested XML aborts the process rather than returning an error. |
| Confidence in the assessment | Medium — Reproduced on synthetic inputs by the code review; real exposure depends on what portals serve and on the host's memory limits, which are out of scope for this audit. |
| Accountable role | Security Owner |
| Affected questions | [Q155](11-security-architecture.md#q155), [Q146](11-security-architecture.md#q146), [Q221](12-performance-architecture.md#q221), [Q224](12-performance-architecture.md#q224) |
| GitHub issues | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot), (issue pending: Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call), (issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing), (issue pending: Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted) |
| Milestone | Security, privacy and abuse resistance (milestone pending), Measured performance and efficient upstream use (milestone pending) |

**Cause and contributing conditions.** Memory and time bounds for XLS shared strings, PDF text output and XML nesting are hand-maintained models of third-party library behaviour that the code review showed can be exceeded. Downloaded bytes are held before a parse slot is granted, and there is no cap on in-flight calls.

**Potential consequence.** A single crafted or corrupted file makes the server fail for every caller, or degrades it for minutes. In public remote mode any caller who can make the server open such a file can repeat it.

**Evidence.**

- `crates/tn-ins-client/src/elements.rs:110` - unbounded element nesting aborts the whole process ([CR-006](code-review.md#cr-006)).
- `crates/tn-tabular/src/parse.rs:264` - a 1.2 MB XLS takes 7.7 GB of memory ([CR-007](code-review.md#cr-007)).
- `crates/tn-tabular/src/pdf.rs:278` - a 1 KB PDF passes the guard and makes the extractor write gigabytes of text ([CR-010](code-review.md#cr-010)).
- [Q155](11-security-architecture.md#q155) record: documented bounds are still exceeded by hostile inputs.

**Existing controls and their evidence.** `pdf_guard`, size caps, a two-slot parse semaphore, a request deadline and fuzz targets exist. The code review showed that the guards and bounds can be exceeded by the inputs above; fuzzing has not run in CI during the billing block.

**Proposed treatment.** PROPOSED: the Security Owner decides parser isolation ((issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process)); the Technical Lead fixes the bound violations ((issue pending: Hostile spreadsheet and PDF files stay within the documented memory and time bounds before and during parsing)) and adds admission control ((issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot)). Memory limits of the host are an infrastructure matter and out of scope here; the application-level requirement is that no input can abort the process.

---

<a id="r-06"></a>

### R-06 — Cached answers are reported as freshly retrieved, and source period and update time are not separated from retrieval time

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — A cache hit inside the freshness window is stamped with the call time in the interior, environment and INS servers and for CKAN file reads, so every such hit is mislabelled; this is the normal path. |
| Impact | Medium — Entries are up to 12 to 24 hours old per the code review, so the practical error is bounded for slowly changing statistics. It matters when a user cites 'retrieved now' as evidence of currency, and it hides source-side staleness altogether. |
| Confidence in the assessment | High — Confirmed in code; no end-to-end test checks that cached answers carry their true age (debt [TD-004](tech-debt-register.md#td-004)). Source update cadence per portal is not measured. |
| Accountable role | Technical Lead |
| Affected questions | [Q026](03-source-integration-and-data-acquisition.md#q026), [Q029](03-source-integration-and-data-acquisition.md#q029), [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q049](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q053](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056) |
| GitHub issues | (issue pending: Decide the quality signals every result envelope commits to and what is explicitly not measured), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Obtain qualified legal review of reuse, redistribution, commercial and attribution terms for every source), (issue pending: Decide the rule for combining sources and for any paid capability before one is built), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel), (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time), (issue pending: Row-returning results state the covered period, declared update cadence and the source's own update indicator) |
| Milestone | Truthful, complete and faithful results (milestone pending), Architecture baseline and owner decisions (milestone pending), Measured performance and efficient upstream use (milestone pending) |

**Cause and contributing conditions.** The cache entry keeps its stored time, but several callers stamp `retrieved_at` as now and do not record source-side update time. There is no shared vocabulary that separates source-stated period, source update time and retrieval time.

**Potential consequence.** Provenance asserts a fetch that did not happen, so users and auditors cannot tell how old an answer is. A stale portal state can persist unnoticed.

**Evidence.**

- `crates/tn-cache/src/entry.rs:46-51` - `stale_age` exists and returns an age only for stale values, so fresh hits carry no age ([CR-016](code-review.md#cr-016)).
- [Q044](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044) record: cache age is not reported on fresh hits.
- [Q056](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056) record: period and update cadence are not exposed on row-returning results.

**Existing controls and their evidence.** Stale values served after a failed refresh do carry an age caveat; the envelope has a cache-aware constructor. Fresh hits are not covered.

**Proposed treatment.** PROPOSED: report cache age on fresh hits ((issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time), (issue pending: Cache hits report the original retrieval time or a cache-age caveat instead of stamping the call time), (issue pending: Row-returning results state the covered period, declared update cadence and the source's own update indicator)), record source update time ((issue pending: Row-returning results state the covered period, declared update cadence and the source's own update indicator)), and have the Data Steward and Product Owner agree the date vocabulary ((issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time), (issue pending: Decide a date vocabulary that separates source period, source update time and retrieval time)). The staleness requirement per information type is a Product Owner decision ((issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it)).

---

<a id="r-07"></a>

### R-07 — Untrusted portal text reaches the model without a uniform success-path sanitisation backstop

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Portal-supplied titles, descriptions, column names, cell text and scraped URLs are relayed to models. Sanitisation is applied per tool and covered by a test only for hidden characters, so a missed path is plausible; exploitation requires an attacker who can edit portal content. |
| Impact | Medium — A hidden instruction in a dataset description could steer a connected agent. The server is read-only, which limits direct harm, but the agent's other tools are outside this repository's control. |
| Confidence in the assessment | Medium — Two bypass paths were confirmed in code (caveats in fetch metadata; scraped workbook URLs). The behavioural test sweep is narrow, so other paths are neither confirmed nor excluded. |
| Accountable role | Security Owner |
| Affected questions | [Q158](11-security-architecture.md#q158), [Q161](11-security-architecture.md#q161), [Q154](11-security-architecture.md#q154), [Q162](11-security-architecture.md#q162) |
| GitHub issues | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict), (issue pending: Read-only behaviour enforced at the HTTP client and verified by a recording fake portal across every tool), (issue pending: Every free-text and list tool argument has an enforced size limit, and clients clamp page arguments), (issue pending: DataStore sort and field arguments are checked against a grammar and known columns before reaching CKAN), (issue pending: Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability), (issue pending: Every successful tool result passes through one dispatch-level sanitisation backstop, not per-tool opt-in), (issue pending: Identifiers are validated inside each client, so malformed ids fail before any portal request) |
| Milestone | Security, privacy and abuse resistance (milestone pending) |

**Cause and contributing conditions.** Sanitisation is opt-in per tool rather than applied where dispatch sees every result, provenance URL redaction is a caller convention, and the integrity position for content beyond transport security is undecided.

**Potential consequence.** A future tool or an edge case can pass portal text unsanitised; a compromised or malicious portal record can carry instructions or misleading text to the model.

**Evidence.**

- `crates/tn-mcp-common/src/discovery.rs:129` - caveats rendered into fetch metadata bypass the hidden-character scrub ([CR-129](code-review.md#cr-129)).
- `crates/tn-html-crawl/src/environnement_server.rs:268` - scraped workbook URLs are returned unsanitised ([CR-105](code-review.md#cr-105)).
- `tests/conformance/tests/sanitisation_behaviour.rs:329` - the behavioural sweep covers only hidden characters and required arguments ([CR-062](code-review.md#cr-062)).

**Existing controls and their evidence.** A shared sanitiser, redaction of provenance URLs by convention, a read-only tool surface and a golden-pinned tool list exist.

**Proposed treatment.** PROPOSED: add a success-path backstop in dispatch ([TD-009](tech-debt-register.md#td-009) describes it) and close the two bypass paths under (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict) and (issue pending: Untrusted-content gaps closed: metadata caveats scrubbed, scraped URLs checked, sanitisation tests strict); the Security Owner records the content-integrity position under (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope).

---

<a id="r-08"></a>

### R-08 — Remote edge offers only a shared anonymous bearer, one global rate bucket and no audit trail or revocation

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Whether the remote mode is exposed to untrusted callers depends on a deployment decision not made in the repository, and the product owner has not decided the identity model. If exposed, the weaknesses are active by construction. |
| Impact | Medium — Data is public and tools are read-only, so confidentiality impact is limited. One caller can starve all others, a leaked token cannot be revoked individually without a restart, and no attributable record exists to investigate abuse. |
| Confidence in the assessment | Medium — Code facts are confirmed. Not established: any real deployment's exposure, which is out of scope. The documented per-client limits are contradicted by the code. |
| Accountable role | Security Owner |
| Affected questions | [Q117](11-security-architecture.md#q117), [Q121](11-security-architecture.md#q121), [Q123](11-security-architecture.md#q123), [Q128](11-security-architecture.md#q128), [Q163](11-security-architecture.md#q163), [Q168](11-security-architecture.md#q168), [Q171](11-security-architecture.md#q171) |
| GitHub issues | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide which identity classes the product needs and whether OAuth-only clients are v1 targets), (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply), (issue pending: Decide the abuse-prevention model for remote deployments and whether public mode is acceptable), (issue pending: Decide the security audit-event model for remote mode: events, fields, retention and access), (issue pending: Security governance documented: threat model, data-handling statement and security incident runbook), (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps), (issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once), (issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail), (issue pending: Client-supplied tool and argument names cannot forge or corrupt log lines in the human log format), (issue pending: Signed-off threat model lists assets, threat actors, trust boundaries and abuse cases for each MCP capability), (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide), (issue pending: Security incident runbook covers credential compromise, public-mode abuse and vulnerable releases), (issue pending: Hosted example configuration ships no token value the server would accept as strong), (issue pending: Remote edge rate limit is kept per caller and is not charged for requests that never reach a portal) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Security, privacy and abuse resistance (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending) |

**Cause and contributing conditions.** Authentication is a shared opaque token (or none in public mode); the limiter is one global bucket; failures are not throttled or counted as security events; the token cannot be reloaded; a placeholder token from an example file is accepted as strong; request-body timeouts bound idle gaps, not total time.

**Potential consequence.** A single anonymous caller can deny service to others, abuse cannot be attributed, a leaked token needs a restart to remove, and documentation tells operators that per-client caps exist when they do not.

**Evidence.**

- `crates/tn-mcp-remote/src/serve.rs:467` - a single limiter is charged for every authenticated request ([CR-042](code-review.md#cr-042)).
- `crates/tn-mcp-remote/src/slow.rs:60` - body timeout limits idle gaps only ([CR-043](code-review.md#cr-043)).
- `examples/hosted/env.example:43` - placeholder `TN_MCP_TOKEN` accepted as strong ([CR-057](code-review.md#cr-057)).
- [Q117](11-security-architecture.md#q117) record: shared bearer only; OAuth 2.1 validation tracked in [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57).

**Existing controls and their evidence.** A token check that logs the failure reason without returning it, a global rate limit, Origin and Host checks, request-size limits and body timeouts exist; remote-mode abuse tests are absent ([CR-061](code-review.md#cr-061)).

**Proposed treatment.** PROPOSED: the Product Owner and Security Owner decide the identity and authorisation model ((issue pending: Decide which identity classes the product needs and whether OAuth-only clients are v1 targets), (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply)) with [#57](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/57); then add credential lifecycle ((issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once), (issue pending: Remote edge reloads its token file without restart, so a removed or rotated bearer token is refused at once)), authentication throttling ((issue pending: Remote edge throttles failed authentication and counts auth failures and rate-limit refusals per peer)), audit events ((issue pending: Decide the security audit-event model for remote mode: events, fields, retention and access)) and protocol-abuse tests ((issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail)). Correct the per-client claim under (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps).

---

<a id="r-09"></a>

### R-09 — Source fragility: portal shapes, hosts and markup can change without a signal, and live evidence is manual

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — The product depends on eight portals run by different institutions, some parked or already dead, one scraped from HTML. Drift is expected over time; three of six documented drift signals are never emitted, and the interior server emits none. |
| Impact | Medium — Drift tends to produce errors or empty results; combined with silent-omission paths this can turn into wrong answers. Impact is limited by per-portal isolation. |
| Confidence in the assessment | Medium — Offline evidence only; portals were unreachable from the audit container, live suites are ignored by default and pass when the portal is unreachable, and fixtures are schema-only recordings. |
| Accountable role | Technical Lead |
| Affected questions | [Q022](03-source-integration-and-data-acquisition.md#q022), [Q024](03-source-integration-and-data-acquisition.md#q024), [Q028](03-source-integration-and-data-acquisition.md#q028), [Q030](03-source-integration-and-data-acquisition.md#q030) |
| GitHub issues | (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Adding a portal, tool or source follows one documented path, with portal lists derived from one place), (issue pending: Survey per source the validators, range and modified-since support and observed update cadence), (issue pending: Drift baseline writes are race-free across processes and a reported drift is not silently absorbed), (issue pending: Machine-checked source register: owner, access method, format, cadence, limits, last verification), (issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter), (issue pending: Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table) |
| Milestone | Measured performance and efficient upstream use (milestone pending), Architecture baseline and owner decisions (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending), Truthful, complete and faithful results (milestone pending) |

**Cause and contributing conditions.** No source register or adapter contract exists; each family is wired by hand; drift detection is non-uniform and reports once then absorbs the change; live checks are manual.

**Potential consequence.** A portal change is found by users rather than by the project; adding a portal touches many files; parked portals keep consuming maintenance attention.

**Evidence.**

- `docs/04-ops-reference/OBSERVABILITY.md:139-146` - three of six documented drift signals are never emitted ([CR-056](code-review.md#cr-056)).
- `crates/tn-observability/src/drift.rs:321` - drift is reported once, then absorbed into the baseline ([CR-045](code-review.md#cr-045)).
- `crates/tn-ckan-server/tests/common/mod.rs:17-47` - live suites return green when the portal is unreachable ([CR-102](code-review.md#cr-102)).

**Existing controls and their evidence.** Per-portal drift signals for some servers, recorded fixtures, a manual live characterisation process and a refusal of plaintext portals by option.

**Proposed treatment.** PROPOSED: create a machine-checked source register ((issue pending: Machine-checked source register: owner, access method, format, cadence, limits, last verification)), a source-adapter contract ((issue pending: Written source-adapter contract with per-family capability descriptors and a per-source lifecycle table)) and uniform drift detection ((issue pending: Uniform drift detection: the interior server emits drift signals and every signal kind has an emitter)); measure update cadence ((issue pending: Survey per source the validators, range and modified-since support and observed update cadence)). Parked-portal retention is a Product Owner decision ([TD-078](tech-debt-register.md#td-078)).

---

<a id="r-10"></a>

### R-10 — Place identity is inconsistent: governorates are matched by three non-agreeing implementations and by substring

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Matching differs by crate, the shared table lacks at least one published spelling, there are no stable codes, and a substring fallback runs silently. Cross-source joins are a likely user workflow. |
| Impact | Medium — A false merge or missed match gives wrong regional figures, and a spurious extra row can double totals with no error. |
| Confidence in the assessment | Medium — Divergence is confirmed in code; real-world frequency is not measured, and no authoritative geography source has been chosen. |
| Accountable role | Data Steward |
| Affected questions | [Q034](04-canonical-data-model-and-semantic-interoperability.md#q034), [Q040](04-canonical-data-model-and-semantic-interoperability.md#q040), [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043), [Q241](04-canonical-data-model-and-semantic-interoperability.md#q241), [Q243](04-canonical-data-model-and-semantic-interoperability.md#q243) |
| GitHub issues | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results), (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms), (issue pending: Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Shared semantics and Tunisian reference data (milestone pending) |

**Cause and contributing conditions.** Governorate and delegation names are free text joined by ad hoc keys, with accent folding that omits combining marks and letters such as the Tunisian gaf.

**Potential consequence.** Wrong or lost regions in joins across INS, Interior and Environment results.

**Evidence.**

- `crates/tn-html-crawl/src/divisions.rs:625-646` - the join has only a lower bound on rows, so an extra row becomes a governorate and doubles totals ([CR-030](code-review.md#cr-030)).
- `crates/tn-mcp-common/src/governorates.rs:64-89` - the shared table does not know a published spelling ([CR-133](code-review.md#cr-133)).
- [Q043](04-canonical-data-model-and-semantic-interoperability.md#q043) record: no shared entity identity.

**Existing controls and their evidence.** A shared governorate table and a fold function exist and are used by some tools.

**Proposed treatment.** PROPOSED: the Data Steward selects the authoritative source ((issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries)); the Technical Lead builds a versioned gazetteer ((issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results), (issue pending: Versioned gazetteer of governorates and delegations with INS and ISO 3166-2 codes used in results)) and replaces substring matching ((issue pending: Place filters resolve by code into typed match, ambiguous or none results and never merge distinct places)).

---

<a id="r-11"></a>

### R-11 — Numbers, dates, units and missing-value markers can be misread across sources

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Number and date parsing is re-implemented in five crates with different rules, and locale formats, scale words and unit strings are not specified. |
| Impact | Medium — Misread values such as '1,234' read as 1.234 produce wrong magnitudes in calculations that agents may perform. |
| Confidence in the assessment | Medium — Confirmed on constructed inputs; the proportion of real values affected is unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q246](04-canonical-data-model-and-semantic-interoperability.md#q246), [Q034](04-canonical-data-model-and-semantic-interoperability.md#q034), [Q047](05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q047), [Q063](06-data-representation-query-model-and-analytical-execution.md#q063), [Q068](06-data-representation-query-model-and-analytical-execution.md#q068) |
| GitHub issues | (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources), (issue pending: Decide how cross-dataset relationships are represented: fields on results or a persisted link index), (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats), (issue pending: Periods, units, currency and language tags returned as normalised companions beside verbatim source values), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Results declare which returned fields are source, normalised, calculated or inferred values) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Shared semantics and Tunisian reference data (milestone pending), Truthful, complete and faithful results (milestone pending) |

**Cause and contributing conditions.** No shared parsing and semantics contract; unit and scale information is carried in free text; missing, suppressed and not-applicable values are not distinguished.

**Potential consequence.** Wrong magnitudes or dates reach users, and values cannot be compared across sources.

**Evidence.**

- `crates/tn-tabular/src/table.rs:47` - inferred types treat '1,234' as 1.234 and 'NaN' as a number ([CR-053](code-review.md#cr-053)).
- `crates/tn-ins-client/src/elements.rs:74` - an update timestamp is printed next to figures without a stated meaning ([CR-121](code-review.md#cr-121)).

**Existing controls and their evidence.** Verbatim cell text is preserved in most results and type inference is advisory.

**Proposed treatment.** PROPOSED: write the data-semantics contract ((issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source), (issue pending: Data-semantics reference: types, null rules, numeric handling, precision, dates and units per source)), a shared parser ((issue pending: Numbers and dates in spreadsheets are never silently misread: digit grouping, date serials, integer floats)) and a value-class annotation ((issue pending: Results declare which returned fields are source, normalised, calculated or inferred values)); the Data Steward defines missing-value semantics ((issue pending: Decide the terminology crosswalk, cross-dataset semantics and missing-value vocabulary across sources)).

---

<a id="r-12"></a>

### R-12 — Arabic and French handling gaps cause silent non-matches and mislabelled language

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — Users query in Arabic and French; the interior server advertises Arabic search but matches only French titles, `title_ar` holds French on real portal records, and decomposed accents do not match. |
| Impact | Medium — Empty results for valid queries and wrong language labels degrade recall and trust, mainly for Arabic users, without failing visibly. |
| Confidence in the assessment | Medium — Confirmed in code and against recorded portal records; no Arabic or French benchmark exists to measure recall. |
| Accountable role | Product Owner |
| Affected questions | [Q239](04-canonical-data-model-and-semantic-interoperability.md#q239), [Q240](04-canonical-data-model-and-semantic-interoperability.md#q240), [Q242](04-canonical-data-model-and-semantic-interoperability.md#q242), [Q251](04-canonical-data-model-and-semantic-interoperability.md#q251), [Q252](12-performance-architecture.md#q252) |
| GitHub issues | (issue pending: Decide the authoritative, versioned source for Tunisian administrative geography and reference registries), (issue pending: Decide language and script labelling of returned text and the cross-language query policy), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers), (issue pending: French and Arabic user guides, a FR/AR/EN glossary and a scripted, dated prompt-to-answer gallery), (issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms), (issue pending: Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Shared semantics and Tunisian reference data (milestone pending), Measured performance and efficient upstream use (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending) |

**Cause and contributing conditions.** The shared fold function does not remove combining marks; language fields are taken from portal field names rather than detected; no fixture corpus exists for Arabic and French text.

**Potential consequence.** Arabic-speaking users receive empty or French results presented as Arabic; cross-language search is unreliable.

**Evidence.**

- `crates/tn-mcp-common/src/text.rs:138` - `fold` does not strip combining marks ([CR-041](code-review.md#cr-041)).
- `crates/tn-html-crawl/src/interieur_server.rs:326` - generic search advertises Arabic and matches only French ([CR-033](code-review.md#cr-033)).

**Existing controls and their evidence.** Arabic-aware normalisation exists in part, and some Arabic fallback logic is implemented.

**Proposed treatment.** PROPOSED: close normalisation gaps ((issue pending: Shared fold function handles Unicode normalisation, NBSP, full-width and Arabic presentation forms)), label language and script ((issue pending: Decide language and script labelling of returned text and the cross-language query policy)) and add a localised fixture corpus ((issue pending: Localized Arabic and French fixture corpus with table-driven tests for names, places, numbers and dates), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers)); the Product Owner decides the cross-language query policy ((issue pending: Decide language and script labelling of returned text and the cross-language query policy)).

---

<a id="r-13"></a>

### R-13 — Performance is unmeasured and worst-case latency is unbounded by any overall budget

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — No benchmark, load test, latency budget or service objective exists; retries are bounded per request but not per call, and fan-out tools issue uncached unbounded requests. |
| Impact | Medium — A degraded portal makes every post-expiry read wait out the retry window, abandoned parses hold the two slots, and identical concurrent calls multiply upstream load. No numbers are claimed here; none were measured. |
| Confidence in the assessment | Medium — Mechanisms are confirmed in code; magnitudes are not measured because no harness exists and the portals were unreachable. |
| Accountable role | Technical Lead |
| Affected questions | [Q175](12-performance-architecture.md#q175), [Q178](12-performance-architecture.md#q178), [Q199](12-performance-architecture.md#q199), [Q206](12-performance-architecture.md#q206), [Q208](12-performance-architecture.md#q208), [Q221](12-performance-architecture.md#q221) |
| GitHub issues | (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply), (issue pending: Decide the completeness vocabulary, failure-semantics policy, continuation model and error kinds for results), (issue pending: Decide the supported result-delivery patterns and a per-tool response-size budget), (issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows), (issue pending: Decide the per-call deadline clients can rely on and the retry, fan-out and partial-result budgets it implies), (issue pending: Decide whether to amend the no-load-testing decision to allow offline application-level stress and soak tests), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Benchmark crate with committed baselines for parsing, sanitising, serialising and size checks), (issue pending: Retries of one upstream request share an overall time budget shorter than the tool deadline), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: Paging find_* listings, places tools, PDF pages and INS observations reads the portal once per window), (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped), (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot), (issue pending: Oversize, too-slow and unsupported file failures are remembered briefly instead of retried per call), (issue pending: Tool calls emit per-stage spans and metrics for response bytes, in-flight calls and latency percentiles), (issue pending: Curated Tunisian benchmark corpus and Arabic, French and English query suite with expected answers), (issue pending: Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task), (issue pending: CI fails when a golden tool response exceeds its byte ceiling and reports benchmark changes on pull requests), (issue pending: A client that stops reading progress notifications cannot hold a tool call past its deadline), (issue pending: Measure INS indicator search and key lookup time on the largest dimension and decide on an index), (issue pending: Selectors, parsed coordinates and folded names are prepared once, not on every call and page), (issue pending: Evaluate resource ids in search summaries and sample rows in schema output against call counts), (issue pending: Worst-case CPU time and peak memory of the heaviest legal call per tool are measured and budgeted), (issue pending: Large JSON bodies are parsed off the async workers and each workbook is decompressed and copied once) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Measured performance and efficient upstream use (milestone pending), Truthful, complete and faithful results (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending) |

**Cause and contributing conditions.** Retry, deadline and cache refresh are separate mechanisms with no overall budget; a stale value is served only after a refresh fails; expensive failures are not remembered; there is no admission control.

**Potential consequence.** Slow or unavailable answers for clients, and load multiplied onto government portals, which could provoke blocking.

**Evidence.**

- `crates/tn-http/src/client.rs:426-475` - the retry loop has no elapsed-time bound, so worst-case latency is far above any client timeout ([CR-036](code-review.md#cr-036)).
- `crates/tn-cache/src/cache.rs:540-650` - a stale complete value is served only after the refresh failed ([CR-014](code-review.md#cr-014)).
- `crates/tn-ckan-server/src/climate.rs:530-539` - unbounded fan-out without single-flight ([CR-018](code-review.md#cr-018)).

**Existing controls and their evidence.** A per-host rate limiter, a per-call deadline, retry with backoff and a two-slot parse semaphore exist; no measurement validates them.

**Proposed treatment.** PROPOSED: the Product Owner decides workload classes and objectives ((issue pending: Decide workload classes, provisional performance objectives, overload priority and representative workflows)); the Technical Lead adds a measurement harness ((issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures), (issue pending: Offline performance harness measures per-tool latency, upstream requests, bytes and memory on fixtures)) and then budgets and bounds ((issue pending: Retries of one upstream request share an overall time budget shorter than the tool deadline), (issue pending: Climate station, agridata schema and taxi line fan-outs are cached, single-flighted and capped), (issue pending: Admission control caps in-flight tool calls and the download bytes held while waiting for a parse slot)).

---

<a id="r-14"></a>

### R-14 — Release process has never been exercised and its documented behaviour contradicts the workflows

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — No tag or release exists; the tag workflow pushes with a token that does not start the release workflow; the SBOM job can describe the default branch rather than the tag. |
| Impact | Medium — The first release attempt is likely to fail or produce an attestation that describes the wrong source; users could not verify provenance of released artifacts. |
| Confidence in the assessment | High — Confirmed by reading the workflows; behaviour cannot be run while Actions is blocked. |
| Accountable role | Technical Lead |
| Affected questions | [Q157](11-security-architecture.md#q157), [Q174](11-security-architecture.md#q174), [Q156](11-security-architecture.md#q156) |
| GitHub issues | (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed), (issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note), (issue pending: Release SBOM is generated from the tag being released, not the default branch), (issue pending: Creating a release tag starts the release workflow, or the runbook states the manual step), (issue pending: Release container image contains a CA trust store so TLS clients can be built in it), (issue pending: Investigate whether image and latest tags can ship while the GitHub Release fails), (issue pending: Release and CI workflows keep tag names and step outputs out of shell text; curl guard covers combined flags), (issue pending: Workflow tests guard locked builds, release checkout refs, Dependabot messages and the image TLS capability), (issue pending: Dependency scan is green and gates every release: yanked serde replaced, audit and deny run before publish), (issue pending: Every GitHub Action is pinned to a full commit SHA, enforced by a workflow-hygiene test) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending), Security, privacy and abuse resistance (milestone pending), Verified build, supply chain and first release (milestone pending) |

**Cause and contributing conditions.** Release workflows were written without a first run, and documentation drifted from them.

**Potential consequence.** Delayed or incorrect first release; misleading supply-chain attestations.

**Evidence.**

- `.github/workflows/tag.yml:81-83` - push with the default token does not start `release.yml` ([CR-003](code-review.md#cr-003)).
- `.github/workflows/release.yml:218-221` - SBOM job checks out the default branch on a publishing dispatch ([CR-002](code-review.md#cr-002)).

**Existing controls and their evidence.** A dry-run path and a tag check script exist; neither has run on a hosted runner.

**Proposed treatment.** PROPOSED: after CI is restored, run the dry run and fix the defects through the findings listed; define the pre-release security review under (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes).

---

<a id="r-15"></a>

### R-15 — Product boundary is undecided: value unit, analytical scope, orchestration and extension model

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — The audit found no recorded decision on the product abstraction, analytical scope, server-side orchestration or extension model; roadmap items are open under [#76](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/76) to [#83](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/83). |
| Impact | Medium — Undecided scope makes prioritisation arbitrary and risks building a local engine, commercial tiers or aggregated server that later has to be reversed. No direct user harm. |
| Confidence in the assessment | High — The absence of decisions is verified; the consequences are inference. |
| Accountable role | Product Owner |
| Affected questions | [Q001](01-product-boundary-and-value-proposition.md#q001), [Q033](04-canonical-data-model-and-semantic-interoperability.md#q033), [Q060](06-data-representation-query-model-and-analytical-execution.md#q060), [Q074](07-workflow-orchestration-results-and-failure-semantics.md#q074), [Q101](09-evolution-versioning-and-extensibility.md#q101), [Q089](08-mcp-protocol-client-interoperability-and-developer-experience.md#q089) |
| GitHub issues | (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools), (issue pending: Decide which operations accept several identifiers per call and the per-call caps that apply), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the canonical-model strategy and which entity types receive shared identity first), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Measured performance and efficient upstream use (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending) |

**Cause and contributing conditions.** Decisions are scattered in prose and the changelog; there is no ADR set.

**Potential consequence.** Inconsistent capabilities across servers, rework, and unclear answers to which workflows are in scope.

**Evidence.**

- [Q001](01-product-boundary-and-value-proposition.md#q001) record: decision UNDECIDED.
- [Q060](06-data-representation-query-model-and-analytical-execution.md#q060) record: analytical scope undecided.
- [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) lists unticked owner decisions.

**Existing controls and their evidence.** README and ARCHITECTURE describe what exists; no decision log.

**Proposed treatment.** PROPOSED: the Product Owner records the decisions as ADRs, starting with (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the analytical scope: pass-through retrieval, structured predicates, summary tools or a local engine), (issue pending: Decide the orchestration boundary between client-driven tool calls and server-side composite tools) and (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model).

---

<a id="r-16"></a>

### R-16 — Documentation and decision drift: documents state behaviour, guarantees or test status the code does not support

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | High — Numerous confirmed instances: per-client rate limits, portal fallback, 'Tested' client matrix without evidence, SQL endpoint status, drift signals, hand-maintained statistics. |
| Impact | Medium — Operators and clients make decisions on false statements; maintainers cannot trust docs as evidence. |
| Confidence in the assessment | High — Each instance is verified against code. |
| Accountable role | Technical Lead |
| Affected questions | [Q012](02-capability-architecture-and-mcp-surface.md#q012), [Q071](06-data-representation-query-model-and-analytical-execution.md#q071), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090), [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q215](12-performance-architecture.md#q215) |
| GitHub issues | (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test), (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard), (issue pending: TESTING-STRATEGY describes the remote edge's single global request limiter instead of per-client rate caps), (issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule), (issue pending: CONTRIBUTING.md has an 'Adding or renaming a tool' checklist with naming and schema authoring rules), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields), (issue pending: README tool-reference argument tables are generated from or checked against the advertised tool schemas), (issue pending: Operations and spec documents state the rate limits, caches and measurements the code implements), (issue pending: Reference documents agree on line and variable counts, portal status, fix scope and live-testing claims), (issue pending: INS documentation matches behaviour: the filters argument, tool count, observation guarantee and cache scope), (issue pending: Security policy and runbooks cover every pinned-certificate profile and fetch trust anchors safely), (issue pending: ARCHITECTURE.md lists every place a new portal must be added and its stated counts are reproducible), (issue pending: Failure-semantics policy written in COMPATIBILITY.md and sibling-portal fallback claims corrected), (issue pending: DatastoreQuery documentation states the injection surface, not a stale HTTP 500, as the reason SQL is refused) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending), Security, privacy and abuse resistance (milestone pending), Measured performance and efficient upstream use (milestone pending), Truthful, complete and faithful results (milestone pending) |

**Cause and contributing conditions.** Hand-maintained counts and claims, and no ADR or documentation drift guards beyond a partial documentation check.

**Potential consequence.** Operators and clients form wrong expectations from documents, such as per-client rate limits or portal fallback, and maintainers lose a trustworthy reference.

**Evidence.**

- `README.md:88` - claims every tool is exercised against live portals while transport is down ([CR-067](code-review.md#cr-067)).
- `docs/04-ops-reference/KNOWN-LIMITATIONS.md:163-166` - says INS dimension ids are never taken from a tool argument, although `get_ins_observations` takes a filters map ([CR-055](code-review.md#cr-055)).

**Existing controls and their evidence.** `scripts/check-docs.sh` passes; it checks structure, not these claims.

**Proposed treatment.** PROPOSED: correct the instances through the listed gaps, add guards ((issue pending: README tool-reference argument tables are generated from or checked against the advertised tool schemas)) and keep decisions in ADRs.

---

<a id="r-17"></a>

### R-17 — Single-maintainer and review process risk: no enforced review or required checks

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — CODEOWNERS names a single owner, rulesets and required checks are unavailable on the current plan according to [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) item 1, and CI is blocked, so no gate stands between a change and `main`. |
| Impact | Medium — Mistakes and sensitive-file changes (golden contract files, workflows, allowlist) are not independently reviewed; knowledge is concentrated. |
| Confidence in the assessment | Low — Only repository evidence was examined; team size and out-of-band practices are unknown. |
| Accountable role | Technical Lead |
| Affected questions | [Q156](11-security-architecture.md#q156), [Q174](11-security-architecture.md#q174), [Q159](11-security-architecture.md#q159) |
| GitHub issues | (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes) |
| Milestone | Security, privacy and abuse resistance (milestone pending) |

**Cause and contributing conditions.** Governance settings and tooling are limited; CI tooling is thousands of lines of shell.

**Potential consequence.** Defects or unsafe changes to security-sensitive files can reach `main` without independent review, and project knowledge sits with one person.

**Evidence.**

- `CODEOWNERS:6` names a single owner, and nothing makes review or checks mandatory ([TD-018](tech-debt-register.md#td-018); rated plausible, not confirmed, by the code review).

**Existing controls and their evidence.** Conformance tests pin tool lists and some workflow properties; local checks.

**Proposed treatment.** PROPOSED: the Security Owner decides how changes to security-sensitive files are reviewed ((issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors)); requiring code-owner review needs repository settings that [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) (items 1, 2 and 5) leaves to the repository owner.

---

<a id="r-18"></a>

### R-18 — Test evidence is thin where harm is highest: source-text ledgers, ignored live suites and four-server contract coverage

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Medium — Failure paths, single-portal binaries and remote-mode abuse have little or no behavioural test, and several guards grep source text. |
| Impact | Medium — Regressions in the places the other risks sit would not be caught. |
| Confidence in the assessment | Medium — Coverage gaps are confirmed; their effect is inference. |
| Accountable role | Technical Lead |
| Affected questions | [Q099](09-evolution-versioning-and-extensibility.md#q099), [Q159](11-security-architecture.md#q159), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090), [Q139](11-security-architecture.md#q139) |
| GitHub issues | (issue pending: A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail) |
| Milestone | Stable contracts, client compatibility and developer readiness (milestone pending), Security, privacy and abuse resistance (milestone pending) |

**Cause and contributing conditions.** Tests grew around source-text ledgers; the frozen contract covers four servers.

**Potential consequence.** Silent regressions in single-portal binaries and failure paths.

**Evidence.**

- `tests/conformance/tests/single_portal.rs:65` - single-portal binaries tested for names only ([CR-063](code-review.md#cr-063)).
- `tests/conformance/tests/read_only.rs:60` - write guard is a string grep ([CR-060](code-review.md#cr-060)).

**Existing controls and their evidence.** The workspace test suite passed locally at the audit commit and a conformance suite exists, but see the gaps above.

**Proposed treatment.** PROPOSED: extend contract goldens ((issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries)), add protocol-abuse tests ((issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail)) and behavioural checks replacing ledgers.

---

<a id="r-19"></a>

### R-19 — Dead and third-party-controlled hosts remain on the HTTPS download allowlist, and redirect failures can pass as bodies

| Field | Value |
|---|---|
| Rating | Medium |
| Likelihood | Low — Exploitation needs a portal record with an HTTPS URL on such a host. One listed domain already serves an unrelated site and another does not resolve, so control by a third party is not hypothetical; today every portal URL on these hosts is plain HTTP, which is refused, and no exploit was observed. |
| Impact | High — A portal-listed HTTPS URL on such a host would be fetched with the public-CA trust profile and parsed, so third-party bytes would reach the parsers that [R-05](architecture-risk-register.md#r-05) shows can abort the shared process, and third-party text would reach the model as data. The related gap is marked P1. |
| Confidence in the assessment | Medium — Allowlist contents confirmed; no exploit was attempted. |
| Accountable role | Security Owner |
| Affected questions | [Q142](11-security-architecture.md#q142), [Q143](11-security-architecture.md#q143) |
| GitHub issues | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist), (issue pending: A redirect-hop limit or an unfollowed 3xx response is returned as an error, never as a resource body), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release) |
| Milestone | Security, privacy and abuse resistance (milestone pending), Measured performance and efficient upstream use (milestone pending) |

**Cause and contributing conditions.** Hosts discovered during recon were kept after the portal died; hop cap and unfollowed 3xx are returned as successes.

**Potential consequence.** Wider fetch surface than needed; wrong content treated as data.

**Evidence.**

- `crates/tn-http/src/allowlist.rs:81-90` - dead and third-party domains stay on the allowlist ([CR-113](code-review.md#cr-113)).
- `crates/tn-http/src/tls.rs:495-498` - redirect cap returned as a success ([CR-037](code-review.md#cr-037)).

**Existing controls and their evidence.** A host allowlist, redirect allowlist test, DNS public-address guard.

**Proposed treatment.** PROPOSED: remove the hosts ((issue pending: Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist), (issue pending: Dead and third-party-controlled hosts removed from the HTTPS resource-download allowlist)) and treat redirect failures as errors ((issue pending: A redirect-hop limit or an unfollowed 3xx response is returned as an error, never as a resource body)).

---

<a id="r-20"></a>

### R-20 — Cache correctness and durability: weak keys, unchecked disk entries and soft-404 caching

| Field | Value |
|---|---|
| Rating | Low |
| Likelihood | Medium — The parsed-file key lacks portal and URL, disk entries have no version or integrity check, expired entries linger, and a soft-404 page can be cached. |
| Impact | Low — Mostly stale or wrong-file reads for bounded periods; tampering requires write access to the cache directory. |
| Confidence in the assessment | Medium — Confirmed in code; no incident evidence. |
| Accountable role | Technical Lead |
| Affected questions | [Q027](03-source-integration-and-data-acquisition.md#q027), [Q156](11-security-architecture.md#q156), [Q214](12-performance-architecture.md#q214), [Q215](12-performance-architecture.md#q215) |
| GitHub issues | (issue pending: Decide parser isolation for portal files: in-process guards only or a resource-limited child process), (issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope), (issue pending: Decide how changes to security-sensitive files are reviewed: goldens, workflows, allowlist and trust anchors), (issue pending: Decide how outbound tool arguments are bounded as a possible exfiltration channel), (issue pending: Decide and record the retrieval mode of every source, including use of CKAN bulk catalogue export), (issue pending: Decide the acceptable staleness of each information type so cache windows can be aligned to it), (issue pending: Decide whether local snapshots, an ingestion store, history or as-known-at queries are in scope), (issue pending: Decide whether operators need a way to withdraw a dataset or resource without a release), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: state-and-cache-policy.md matches the code: TTL-only refresh triggers and a stated per-key single-flight rule), (issue pending: Cache refresh has a deadline, serves stale values while refreshing and stops when all callers cancel) |
| Milestone | Security, privacy and abuse resistance (milestone pending), Measured performance and efficient upstream use (milestone pending), Architecture baseline and owner decisions (milestone pending) |

**Cause and contributing conditions.** The cache was built per server without a shared key and integrity design: keys omit portal and file URL, disk entries carry no version or hash, and expiry is only checked at read.

**Potential consequence.** A stale or wrong-file parse can be served until the entry expires, and a tampered cache directory would be trusted without any check.

**Evidence.**

- `crates/tn-cache/src/cache.rs:316-337` - expired entries are skipped at open but never deleted ([CR-073](code-review.md#cr-073)).
- `crates/tn-html-crawl/src/interieur_server.rs:723-752` - soft-404 cached for 24 h ([CR-109](code-review.md#cr-109)).

**Existing controls and their evidence.** TTL, size caps, memory-first reads.

**Proposed treatment.** PROPOSED: re-key parsed-file cache ((issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version), (issue pending: Cached file reads skip the uncached resource_show, and the parse cache key includes portal and version)) and decide the tamper control ((issue pending: Decide the portal content-integrity limit, the on-disk cache tamper control and malware-scanning scope)).

---

<a id="r-21"></a>

### R-21 — Client interoperability and protocol evolution are asserted rather than evidenced

| Field | Value |
|---|---|
| Rating | Low |
| Likelihood | Medium — The client matrix claims 'Tested' without a dated log; wire behaviour is owned by the SDK and not pinned over raw HTTP; no non-SDK client was run. |
| Impact | Low — Failures would show as client incompatibility, not data errors. |
| Confidence in the assessment | Medium — The audit's external research on the MCP specification establishes the standard; compatibility of real clients was not tested here. |
| Accountable role | Product Owner |
| Affected questions | [Q087](08-mcp-protocol-client-interoperability-and-developer-experience.md#q087), [Q088](08-mcp-protocol-client-interoperability-and-developer-experience.md#q088), [Q089](08-mcp-protocol-client-interoperability-and-developer-experience.md#q089), [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090) |
| GitHub issues | (issue pending: Decide the product definition, derived-value boundary rule, source scope and extension model), (issue pending: Decide the v1 client and transport targets and how search and fetch behave across installed servers), (issue pending: Decide the capability-surface principle, catalogue-growth policy and versioning scope beyond tool schemas), (issue pending: Decide the v1 boundary of optional MCP features: tools only, or resources, prompts and completions), (issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions), (issue pending: Decide the security rule and pre-release review required for new MCP capabilities and material changes), (issue pending: MCP wire behaviour and client interoperability are proven by tests and dated client runs, not asserted), (issue pending: Users and contributors can install, connect, learn and extend the servers without guesswork), (issue pending: Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions), (issue pending: A non-rmcp MCP client exercises every server, and protocol suites cover the single-portal binaries), (issue pending: COMPATIBILITY.md documents protocol-feature support and client-capability behaviour, checked by a test), (issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard), (issue pending: Opt-in model evaluation measures tool selection, answer quality, calls, tokens and time per task), (issue pending: fetch resolves or correctly refuses every resource id a fetched dataset advertises, including PDFs), (issue pending: Release produces validated MCP Registry server.json and MCPB bundles so the servers can be found and installed), (issue pending: Ready-made, test-parsed client configurations exist for every client named as a v1 target), (issue pending: Golden contract record pins tool objects, schemas and server instructions of all eight binaries), (issue pending: Deprecation convention written; CI fails when contract changes since the last release lack a migration note), (issue pending: Each tool's documentation separates interface-owned output fields from pass-through source fields), (issue pending: Protocol-abuse tests prove the HTTP edge answers malformed requests safely and without internal detail) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Stable contracts, client compatibility and developer readiness (milestone pending), Security, privacy and abuse resistance (milestone pending), Measured performance and efficient upstream use (milestone pending) |

**Cause and contributing conditions.** Compatibility claims were written without recording which client, version and date were tried, and SDK-owned wire behaviour is not pinned by raw-HTTP tests.

**Potential consequence.** Users may adopt a client the project has never tried, and an SDK upgrade could change wire behaviour without any test failing.

**Evidence.**

- [Q090](08-mcp-protocol-client-interoperability-and-developer-experience.md#q090) record: matrix claims lack evidence.

**Existing controls and their evidence.** Protocol conformance suite for four servers.

**Proposed treatment.** PROPOSED: add a dated client-verification log ((issue pending: Client support claims in COMPATIBILITY.md are backed by a dated client-verification log and a guard)) and wire tests ((issue pending: Raw-HTTP conformance tests pin the MCP wire behaviour inherited from the SDK, including stateless sessions)); the owner decides the protocol-floor policy ((issue pending: Decide the MCP protocol-version floor and the rule for retiring old protocol revisions)).

---

<a id="r-22"></a>

### R-22 — Personal data in portal rows may be relayed to AI clients with no classification or handling posture

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | Unknown — No classification of portal datasets for person-level columns exists, so how many datasets carry personal data is unknown. A survey ((issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage)) would settle it. |
| Impact | Unknown — Impact depends on what the datasets hold and on a Tunisian data-protection reading that requires qualified legal review; none was made here. |
| Confidence in the assessment | Low — The absence of classification and filtering is verified; nothing is established about the actual content of portal data. |
| Accountable role | Legal Counsel |
| Affected questions | [Q147](11-security-architecture.md#q147), [Q148](11-security-architecture.md#q148), [Q149](11-security-architecture.md#q149), [Q150](11-security-architecture.md#q150), [Q248](11-security-architecture.md#q248), [Q151](11-security-architecture.md#q151) |
| GitHub issues | (issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients), (issue pending: Data-handling statement says what the servers keep, log and cache, and which controls operators must provide), (issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage), (issue pending: One register-driven hook omits or masks designated person-level columns in every row-returning tool) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Security, privacy and abuse resistance (milestone pending) |

**Cause and contributing conditions.** The servers relay rows verbatim and have no column omit or redact hook.

**Potential consequence.** Possible relay of person-level data to third-party models; obligations not assessed.

**Evidence.**

- [Q147](11-security-architecture.md#q147) record: no classification mechanism.
- The audit's external research on Tunisian law: applying the data-protection law to this product needs qualified legal review.

**Existing controls and their evidence.** None specific; the data is public on the portals.

**Proposed treatment.** PROPOSED: Legal Counsel decides the posture ((issue pending: Decide the personal-data handling posture for portal rows relayed to AI clients)); the Data Steward surveys datasets ((issue pending: Dated register of portal datasets and columns that may hold person-level data, with method and coverage)); then add a register-driven hook ((issue pending: One register-driven hook omits or masks designated person-level columns in every row-returning tool)).

---

<a id="r-23"></a>

### R-23 — No tenant, entitlement, quota or metering concept exists if the product is to be sold or hosted for multiple customers

| Field | Value |
|---|---|
| Rating | Unknown |
| Likelihood | Unknown — Depends on whether a commercial or multi-tenant offer is decided; no decision is recorded. The Commercial Owner's decision under (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering) would settle it. |
| Impact | Unknown — If no hosted offer is made, impact is nil; if one is, absence of isolation, identities and metering blocks it. |
| Confidence in the assessment | High — The absence is verified in code and documentation (no tenant, plan or usage concept anywhere in the tree); consequences depend on an undecided strategy. |
| Accountable role | Commercial Owner |
| Affected questions | [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103), [Q104](10-commercial-access-entitlements-and-usage-accounting.md#q104), [Q105](10-commercial-access-entitlements-and-usage-accounting.md#q105), [Q106](10-commercial-access-entitlements-and-usage-accounting.md#q106), [Q107](10-commercial-access-entitlements-and-usage-accounting.md#q107), [Q108](10-commercial-access-entitlements-and-usage-accounting.md#q108), [Q109](10-commercial-access-entitlements-and-usage-accounting.md#q109), [Q110](10-commercial-access-entitlements-and-usage-accounting.md#q110), [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111), [Q129](11-security-architecture.md#q129), [Q130](11-security-architecture.md#q130), [Q131](11-security-architecture.md#q131), [Q132](11-security-architecture.md#q132), [Q133](11-security-architecture.md#q133), [Q008](01-product-boundary-and-value-proposition.md#q008), [Q167](11-security-architecture.md#q167) |
| GitHub issues | (issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model), (issue pending: Decide which identity classes the product needs and whether OAuth-only clients are v1 targets), (issue pending: Decide the remote-mode authorization model and when credential revocation and external token validation apply), (issue pending: Decide the abuse-prevention model for remote deployments and whether public mode is acceptable), (issue pending: Decide the security audit-event model for remote mode: events, fields, retention and access) |
| Milestone | Architecture baseline and owner decisions (milestone pending), Security, privacy and abuse resistance (milestone pending) |

**Cause and contributing conditions.** The design targets a single-operator, public-data tool; shared bearer tokens have no identity.

**Potential consequence.** Any paid or multi-customer offer would need design from scratch.

**Evidence.**

- [Q103](10-commercial-access-entitlements-and-usage-accounting.md#q103) to [Q111](10-commercial-access-entitlements-and-usage-accounting.md#q111) records: no commercial access model.
- `crates/tn-mcp-remote/src/serve.rs:467` - one global limiter.

**Existing controls and their evidence.** None; none required while the product is not offered commercially.

**Proposed treatment.** PROPOSED: the Commercial Owner and Product Owner record the decisions first ((issue pending: Decide whether the product has any commercial access model, and if so its entitlements and metering), (issue pending: Decide whether multi-tenant hosting is in scope and, if so, the tenant isolation model)); the proposal is that no tenant, entitlement or metering design starts before then.

---

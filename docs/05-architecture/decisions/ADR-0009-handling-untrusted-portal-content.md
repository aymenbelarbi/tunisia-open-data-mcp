# ADR-0009: Handling of untrusted portal content

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Security Owner |
| Questions | [Q146](../audit-2026-12/11-security-architecture.md#q146), [Q154](../audit-2026-12/11-security-architecture.md#q154), [Q155](../audit-2026-12/11-security-architecture.md#q155), [Q156](../audit-2026-12/11-security-architecture.md#q156), [Q158](../audit-2026-12/11-security-architecture.md#q158), [Q159](../audit-2026-12/11-security-architecture.md#q159), [Q161](../audit-2026-12/11-security-architecture.md#q161), [Q162](../audit-2026-12/11-security-architecture.md#q162), [Q165](../audit-2026-12/11-security-architecture.md#q165) |
| Decision issue | [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131) Decide parser isolation for portal files: in-process guards only or a resource-limited child process |

## Context and problem

Everything the servers return originates on government portals the project does not control: catalogue text, spreadsheet and PDF files, XML from the statistics institute, and HTML from the Interior ministry. That content is untrusted in two senses: it can attack the parser (memory, time, process abort), and it can attack the model that reads the answer (hidden characters, instructions embedded in titles).

What exists today:

- Transport and destination. TLS verification is never bypassed (`tests/conformance/tests/read_only.rs::no_code_in_this_family_bypasses_tls_verification`). Each HTTP client carries a host allowlist (`crates/tn-http/src/allowlist.rs:59-90`), applied to every redirect hop with a cap on hops (`crates/tn-http/src/tls.rs:495-538`). No tool takes a URL from the caller.
- Parser bounds. Size, ratio, cell and PDF-cost limits exist; spreadsheet and PDF parsing runs on the blocking pool behind two process-wide slots with a 30-second wait and a 30-second run limit (`crates/tn-mcp-common/src/blocking.rs:47-53`). Fuzz targets exist under `fuzz/`.
- Model-facing text. Portal text passes `Sanitiser`, which strips hidden, bidirectional-control and tag characters and caps length (`crates/tn-mcp-security/src/sanitise.rs:46-83`); results keep data, provenance and caveats in separate envelope fields, and a `portal_sourced_text` caveat is attached ([Q158](../audit-2026-12/11-security-architecture.md#q158), [Q161](../audit-2026-12/11-security-architecture.md#q161)). Visible injected text passes through by documented decision. The tool surface is pinned by golden files, so portal content cannot change tool descriptions ([Q159](../audit-2026-12/11-security-architecture.md#q159)).
- Content integrity. Channel and destination are verified; content is not: no checksum, signature or fingerprint is checked for any portal file ([Q154](../audit-2026-12/11-security-architecture.md#q154)). On-disk cache entries carry no hash or version ([Q156](../audit-2026-12/11-security-architecture.md#q156)).

Weaknesses from the code review (confirmed unless marked otherwise):

- Parser bounds can still be exceeded: a 1.2 MB XLS file used 7.7 GB of memory ([CR-007](../audit-2026-12/code-review.md#cr-007)); a small PDF passes the guard and makes the extractor produce gigabytes of text ([CR-010](../audit-2026-12/code-review.md#cr-010)); the PDF guard has a quadratic scan ([CR-052](../audit-2026-12/code-review.md#cr-052)); deep XML nesting from the statistics portal aborts the whole process ([CR-006](../audit-2026-12/code-review.md#cr-006)) ([R-05](../audit-2026-12/architecture-risk-register.md#r-05)).
- Sanitisation is applied per tool, not where dispatch sees every result: caveats rendered into `fetch` metadata appear to bypass the hidden-character scrub (a plausible finding that the review did not reproduce, [CR-129](../audit-2026-12/code-review.md#cr-129)); scraped workbook URLs are returned unsanitised ([CR-105](../audit-2026-12/code-review.md#cr-105)); the behavioural sanitisation sweep covers less than its name suggests ([CR-062](../audit-2026-12/code-review.md#cr-062)) ([R-07](../audit-2026-12/architecture-risk-register.md#r-07)).
- Dead and third-party-controlled hosts remain on the download allowlist ([CR-113](../audit-2026-12/code-review.md#cr-113)), and a redirect cap is returned as a success ([CR-037](../audit-2026-12/code-review.md#cr-037)) ([R-19](../audit-2026-12/architecture-risk-register.md#r-19)).
- Free-text tool arguments are forwarded to portals, two of them over plaintext, with no length limit ([Q162](../audit-2026-12/11-security-architecture.md#q162)).

Item 13 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) asks the owner to choose between in-process guards and a resource-limited child process for parsers; item 14 asks whether the legacy XLS format and the PDF reader stay on by default. Neither is ticked. The answer records mark four positions as decided: prompt-injection containment ([Q158](../audit-2026-12/11-security-architecture.md#q158)), protection of tool metadata ([Q159](../audit-2026-12/11-security-architecture.md#q159)), separation of data from instructions ([Q161](../audit-2026-12/11-security-architecture.md#q161)) and the bounds on resource exhaustion ([Q165](../audit-2026-12/11-security-architecture.md#q165)), each with implementation still partial. Parser isolation, content integrity, anomaly detection, cache tamper control and the argument channel are undecided ([Q146](../audit-2026-12/11-security-architecture.md#q146), [Q154](../audit-2026-12/11-security-architecture.md#q154), [Q155](../audit-2026-12/11-security-architecture.md#q155), [Q156](../audit-2026-12/11-security-architecture.md#q156), [Q162](../audit-2026-12/11-security-architecture.md#q162)), as is the residual-risk decision on review of security-sensitive files that the [Q159](../audit-2026-12/11-security-architecture.md#q159) record asks for.

## Decision drivers

- One hostile file must not take down a process that serves every caller.
- Text from portals must reach the model labelled as data, never as instructions, on every path.
- Proportionality: the data is public and read-only, so integrity controls beyond transport must be weighed against their cost.
- Controls should sit where they cannot be forgotten (one enforcement point rather than per-tool calls).

## Constraints and requirements

- Parsers come from third-party libraries whose memory behaviour the project models by hand; bounds are estimates until tested against hostile inputs.
- Only a separate process can contain an allocation abort; in-process guards cannot.
- The read-only and no-caller-URL rules stay in force.
- Infrastructure-level sandboxing is out of scope; this record states application-level requirements only.

## Options considered

**Parser isolation ([Q146](../audit-2026-12/11-security-architecture.md#q146), [Q155](../audit-2026-12/11-security-architecture.md#q155), [Q165](../audit-2026-12/11-security-architecture.md#q165)).**

- Option P1: in-process guards only (bounds, slots, deadlines), with the confirmed bound violations fixed and regression-tested. Gains: no new process model; lower latency. Costs: an allocation abort or stack overflow still takes the process down.
- Option P2: parse in a re-executed child process under operating-system resource limits. Gains: contains aborts and memory exhaustion. Costs: process start-up per parse or a worker pool, data transfer between processes, platform differences (the Windows platform question is item 10 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68)).
- Option P3: disable the riskiest formats by default (legacy XLS, PDF) until containment lands. Gains: removes the worst paths quickly. Costs: loses coverage of resources only published in those formats.
- The answer records ask the Security Owner to choose; P1 fixes are needed under every option.

**Sanitisation placement ([Q158](../audit-2026-12/11-security-architecture.md#q158), [Q161](../audit-2026-12/11-security-architecture.md#q161)).**

- Option S1: keep per-tool sanitisation and close the known gaps. Cheaper; the next new tool can forget again.
- Option S2: add a success-path backstop at dispatch that scrubs every outgoing text field, keeping per-tool sanitisation for field-specific rules. Proposed by the risk analysis for [R-07](../audit-2026-12/architecture-risk-register.md#r-07).

**Content integrity ([Q154](../audit-2026-12/11-security-architecture.md#q154), [Q156](../audit-2026-12/11-security-architecture.md#q156)).**

- Option I1: record the accepted limit: transport and destination are verified, content is not, and well-formed false data cannot be detected. Optionally fingerprint pinned resources and compare on read.
- Option I2: require publisher signatures or checksums. Not available from the sources as far as the records show.
- Cache tamper control: document a private cache directory, or verify a content hash on read ([#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132)).

**Anomaly and malware detection ([Q155](../audit-2026-12/11-security-architecture.md#q155)).** In scope or explicitly out of scope; the records leave this to the Security Owner.

**Outbound arguments ([Q162](../audit-2026-12/11-security-architecture.md#q162)).** Add length limits and refuse plaintext portals by default for hosted use, or record the channel as an accepted risk.

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Security Owner:

1. Decide parser isolation between P1 and P2, and whether P3 applies in the meantime; this closes item 13 and informs item 14 of [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68) ([#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131)). Whatever the choice, fix the confirmed bound violations with regression tests first ([#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208)).
2. Adopt S2: a success-path sanitisation backstop at the dispatch layer in addition to per-tool rules, and close the known gaps ([#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211), [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211)).
3. Record the content-integrity position (option I1) as an explicit, owner-accepted limit, and decide whether pinned-resource fingerprints are worth adding ([#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132)). Accepting the residual risk is the Security Owner's decision, not this record's.
4. Decide the on-disk cache tamper control ([#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132)) and whether content anomaly or malware detection is in scope ([#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132)).
5. Decide how changes to security-sensitive files are reviewed: golden tool files, workflows, the allowlist and the trust anchors ([#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133)).
6. Decide how outbound tool arguments are treated: length limits and plaintext refusal for hosted use, or a recorded accepted risk ([#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134)).
7. Remove dead and third-party-controlled hosts from the allowlist and treat a redirect cap as a failure ([#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209), [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209)).

Rationale: the containment of hostile text is already well designed and tested; the gaps are placement (per tool rather than central) and confirmed bound violations. Parser isolation is the only item with a real architectural cost, which is why it is framed as an owner choice with interim options.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Bound violations first (P1, under every option).** Fixed and regression-tested first: the XLS copies (CR-007), the PDF text output with no budget (CR-010), the quadratic PDF guard scan (CR-052), the unbounded XML nesting (CR-006). Deep XML stays in-process with a depth and node cap (the change in progress for #258 uses 32 levels and 100,000 elements, `crates/tn-ins-client/src/elements.rs:41` and `:48`). Tracked in #208 and #258.
2. **Parser isolation: Option P2, limited to legacy XLS and PDF.** In-process guards cannot stop an allocation inside calamine, lopdf or pdf-extract, and a thread cannot be killed (`crates/tn-mcp-common/src/blocking.rs:129-147`). The same executable runs again in a hidden worker mode. It reads the file on standard input, returns the table as JSON on standard output (the table type already serialises, `crates/tn-tabular/src/table.rs:121-122`), and is killed by the parent at the existing 30-second run limit or when its memory passes a ceiling. The ceiling comes from measurement, never above the parsed-bytes budget (`crates/tn-tabular/src/limits.rs:71`). A kill fails that call with `budget_exceeded` and frees the slot. It needs no `unsafe` code (`Cargo.toml:123`) and no platform-specific code for the time limit on Linux, macOS and Windows. XLSX, CSV, HTML and the statistics XML stay in-process.
3. **No interim switch (P3 not applied).** No release has been published, so no user is exposed while the worker is built. P3 is the fallback if the worker cannot bound memory on all three systems; it would remove 492 XLS and 419 PDF resources of the 5,157 on the national portal (`docs/04-ops-reference/KNOWN-LIMITATIONS.md:250`).
4. **Sanitisation placement: Option S2.** Every successful tool result passes through one scrub at dispatch, next to the response-size check (`crates/tn-mcp-common/src/instrument.rs:283-286`, `:692-736`), using the single hidden-character rule `is_hidden_format` (`crates/tn-mcp-security/src/hidden.rs:77`). It removes only characters never legitimate in displayed data; the five Arabic joining and direction marks stay. Per-tool rules stay. Tracked in #335 and #211.
5. **Content integrity: Option I1, an accepted limit.** The channel and the destination are verified; the content is not. Well-formed false data cannot be detected. No fingerprints of pinned resources are built.
6. **On-disk cache: a private directory is the control.** The directory must belong to the server user; the server checks ownership and permissions at open (#320). No hash is stored: a writer can rewrite it, and a keyed MAC needs a stored key.
7. **Detection: out of scope.** No malware scan, no value-anomaly detection; caps, format checks and the weekly drift run remain.
8. **Review of security-sensitive files: accepted residual risk.** One maintainer. The golden files catch drift and accident, not a commit that edits them too. `CODEOWNERS` lists the sensitive paths for a future ruleset.
9. **Outbound arguments.** Every free-text argument advertises a `maxLength` and every list or map a maximum count, enforced before any outbound request. Starting values, chosen here and not measured: 256 characters, 16 entries, never above 1,000 characters. #213 sets each final value against the longest legitimate argument in the recorded fixtures. A limit bounds volume; it does not stop a short secret.
10. **Plaintext portals.** Stdio mode keeps reaching the two plaintext-only portals, with the `plaintext_transport` caveat. Remote mode refuses plaintext unless the operator sets `TN_REFUSE_PLAINTEXT=0`.
11. **Allowlist.** Dead and third-party hosts are removed (#209); a redirect cap is an error (#210).

**What stays open.**

- The worker's memory ceiling and start-up cost: measured on 2026-12-19 (#370) and set to 512 MiB, with about 15 ms to start a worker; see [`parser-worker.md`](../parser-worker.md). The worker is built without `unsafe` code (#369). Its memory reader is exercised on Linux only; the macOS (`ps`) and Windows (`tasklist`) readers follow the tools' documented output and are unverified in the repository's checks.
- Whether the portals publish checksums or plan a secure connection: only the publishers can say. Repository settings were not read.

Status: ACCEPTED IN PART. Everything is decided, including a worker process for legacy XLS and PDF. The worker's memory ceiling waits for a measurement. The fallback, both formats off by default, applies only if the worker cannot bound memory on Linux, macOS and Windows.

## Consequences and trade-offs

Positive:

- A hostile file degrades one call instead of the process (under P2), or the known paths are closed (under P1).
- New tools inherit sanitisation without remembering to call it.
- The integrity limit is stated rather than implied.

Negative:

- P2 adds latency and complexity to every parse and platform-specific code.
- A dispatch-level scrub may alter text a tool intended to return verbatim; it must be limited to characters that are never legitimate in displayed data.
- Disabling formats under P3 reduces coverage.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-tabular` (XLS, XLSX, CSV, PDF), `crates/tn-ins-client` (XML), `crates/tn-html-crawl` (HTML), `crates/tn-mcp-security` (sanitiser), `crates/tn-mcp-common` (dispatch, blocking pool), `crates/tn-http` (allowlist, redirects), `crates/tn-cache` (disk entries).
- Contracts: caveat `portal_sourced_text`; error kinds for refused files; configuration for format enablement.
- Data domains: every downloaded file and every portal text field.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Security: this is the core of the record; see options above.
- Performance: P2 and a dispatch-level scrub add cost per call; no figures exist, and [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md) governs measurement.
- Compatibility: refusing a file that was previously parsed is a behaviour change; new error or caveat tags are minor changes.
- Tunisia-specific: several sources publish only spreadsheets or PDFs, and some are served over plaintext HTTP; the plaintext case is disclosed by a caveat today.

## Validation

- Regression tests with the hostile inputs from the code review prove memory and time stay within the documented bounds, or that the child process is killed and the call fails cleanly.
- A conformance test injects hidden characters into every text field of every tool, including `fetch` metadata, and proves none reaches the output.
- A test proves the allowlist contains no host recorded as dead.
- A dated red-team run against named clients with injected titles is recorded ([Q158](../audit-2026-12/11-security-architecture.md#q158)).

## Review this decision when

- A new parser, file format or source protocol is added.
- A parser library is upgraded in a way that changes memory behaviour.
- A source begins publishing checksums or signatures.
- A process abort or out-of-memory event is observed in any deployment.

## Related work

- Gaps: [#131](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/131), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#132](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/132), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#133](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/133), [#134](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/134), [#208](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/208), [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211), [#211](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/211), [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209), [#209](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/209).
- Risks: [R-05](../audit-2026-12/architecture-risk-register.md#r-05), [R-07](../audit-2026-12/architecture-risk-register.md#r-07), [R-19](../audit-2026-12/architecture-risk-register.md#r-19), [R-20](../audit-2026-12/architecture-risk-register.md#r-20).
- Code review and debt: [CR-010](../audit-2026-12/code-review.md#cr-010), [CR-007](../audit-2026-12/code-review.md#cr-007), [CR-052](../audit-2026-12/code-review.md#cr-052), [CR-006](../audit-2026-12/code-review.md#cr-006), [CR-129](../audit-2026-12/code-review.md#cr-129), [CR-105](../audit-2026-12/code-review.md#cr-105), [CR-062](../audit-2026-12/code-review.md#cr-062), [CR-113](../audit-2026-12/code-review.md#cr-113), [CR-037](../audit-2026-12/code-review.md#cr-037), [TD-009](../audit-2026-12/tech-debt-register.md#td-009), [TD-094](../audit-2026-12/tech-debt-register.md#td-094).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68), [#93](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/93).
- Related records: [ADR-0010](ADR-0010-caching-persistence-and-history.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md).

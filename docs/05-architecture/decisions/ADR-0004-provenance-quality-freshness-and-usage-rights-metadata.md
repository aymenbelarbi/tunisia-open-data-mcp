# ADR-0004: Provenance, quality, freshness and usage-rights metadata in the response envelope

<!-- refuted-endpoint-documented: this record cites the transport portal API host, which the unanchored pattern in check-docs.sh also matches, and quotes refuted endpoints only as evidence. -->

| Field | Value |
|---|---|
| Status | ACCEPTED IN PART |
| Date | 2026-12-12 |
| Decided | 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day; the owner can reverse it |
| Decision owner | Product Owner |
| Questions | [Q044](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q046](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q046), [Q049](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q049), [Q050](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q050), [Q052](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052), [Q053](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [Q056](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056), [Q057](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q082](../audit-2026-12/07-workflow-orchestration-results-and-failure-semantics.md#q082), [Q247](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247), [Q249](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q250](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q250) |
| Decision issue | [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116) Decide the quality signals every result envelope commits to and what is explicitly not measured |

## Context and problem

Every structured result is wrapped in one envelope with `data`, `source`, `caveats` and `warnings` (`crates/tn-mcp-common/src/envelope.rs:300-318`). The `source` block, `Provenance`, holds the portal name, an optional URL with query string and credentials removed, and `retrieved_at` (`crates/tn-mcp-common/src/envelope.rs:264-277`). A conformance test checks that no server builds its own provenance (`tests/conformance/tests/provenance.rs::no_server_builds_its_own_provenance`). The caveat vocabulary has six tags, among them stale, truncated, uncertain header, partial coverage, plaintext transport and portal-sourced text (`crates/tn-mcp-common/src/envelope.rs:16-79`). Statistics values cannot leave the server without the indicator's attribution ([Q052](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)). Adding a caveat tag is a documented minor version change (`docs/01-program/COMPATIBILITY.md:149-185`).

Three weaknesses are confirmed:

- Freshness. A stale value served after a failed refresh is back-dated and caveated, but a cache hit inside its freshness window carries no age, so it is stamped as retrieved at call time (`crates/tn-cache/src/entry.rs:46-51` returns no age for a fresh value, and `crates/tn-mcp-common/src/envelope.rs:389-406` then uses the call time; [CR-016](../audit-2026-12/code-review.md#cr-016)). Callers cannot separate the source's own update date, the data period and the retrieval time; CKAN `last_modified` is a metadata edit date, and the data period fields appear only in dataset detail ([Q053](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [Q056](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056); [R-06](../audit-2026-12/architecture-risk-register.md#r-06)).
- Quality. Signals exist only where an author attached them; the same defect is rejected, counted or silently dropped depending on the tool ([Q044](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q046](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q046)). Confirmed spreadsheet and CSV defects alter data without any caveat ([R-01](../audit-2026-12/architecture-risk-register.md#r-01)).
- Usage rights. The only licence statement is the README sentence that data is "most commonly" under an open licence (`README.md:1341-1343`), which the recorded fixtures do not support ([CR-071](../audit-2026-12/code-review.md#cr-071)). Only `get_dataset_metadata` returns a licence string. The sources state their terms differently: the national licence for open public data on a captured national catalogue record (`fixtures/ckan/data-gov-tn/package_search_rows1.json`), placeholder licence values such as `other-open` on harvested records, a Creative Commons Attribution 3.0 footer on the captured Interior ministry pages (`crates/tn-html-crawl/fixtures/interieur-listing-2026-08-15.html:913`), separate terms on the statistics institute's website (<https://www.ins.tn/conditions-utilisation>, found by external research for this audit), and "Tous droits réservés" on the captured Environment ministry page that links the workbooks (`fixtures/html/environnement_open_data.html:1241`). What any of these terms permits is not assessed here and needs qualified legal review. No register of terms exists, and results from most tools carry no terms ([Q057](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q059](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [R-03](../audit-2026-12/architecture-risk-register.md#r-03)).

The problem: the envelope is the right place for this metadata, but which signals it commits to, how dates are named, and what rights information every result carries have not been decided. The rights part depends on legal interpretation that this record does not make.

## Decision drivers

- A model must be able to tell fresh from cached, complete from partial, and source-stated from server-derived, without reading prose.
- Public accessibility is not permission to redistribute; callers must not be led to assume it is ([Q059](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059)).
- No invented confidence numbers; signals must be observable facts.
- Additive changes only, under the tools-as-API policy.

## Constraints and requirements

- Legal readings of Tunisian instruments and source terms require qualified legal review ([Q247](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247)); the code must not encode rules before Legal Counsel answers.
- Sources whose terms could not be reached during the audit (two portals were unreachable from the audit network) are "not established", not "open".
- The envelope code is copied across several server families ([TD-022](../audit-2026-12/tech-debt-register.md#td-022)), so any change must be applied consistently and tested per family.

## Options considered

**Quality signals ([Q044](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q044), [Q046](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q046), [Q052](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q052)).**

- Option Q1: a small, explicit list of signals the envelope commits to (timeliness, completeness of the returned window, parse validity, cross-source consistency), plus a statement that accuracy and referential integrity are not measured because nothing is stored. Proposed in the records.
- Option Q2: caveats only, with the absence documented. Cheaper; leaves model trust uncalibrated.
- Option Q3: a numeric confidence score. Not proposed: it would be an invented number.

**Dates ([Q053](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q053), [Q056](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q056)).**

- Option D1: a defined date vocabulary separating source-stated period, source update time and retrieval time, with an explicit "not stated" marker; real cache age on every cache hit. Proposed.
- Option D2: keep `retrieved_at` only. Not proposed: it is misleading for cache hits today.

**Usage rights ([Q057](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q057), [Q058](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q058), [Q059](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q059), [Q247](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247), [Q249](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q249), [Q250](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q250)).** These options are for Legal Counsel and the Commercial Owner; this record does not choose between them.

- Option U1: a reviewed per-source and per-dataset terms register that code reads, with every data-bearing result carrying licence, producer and last-update date, and propagation rules through joins and caches. Gains: traceable terms on every answer. Costs: upkeep when portals change terms; must wait for counsel's answers.
- Option U2: a standing notice that access is not a grant of rights, plus the licence string where the portal provides it, and no register. Gains: cheap and quick. Costs: leaves per-source differences (for example the Environment ministry's statement) invisible in results.
- Option U3: restrict the product to sources whose terms counsel has cleared. Gains: lowest exposure. Costs: may remove sources from scope; a product decision under [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md).
- Rule for combining sources and for any paid capability: options range from "combine freely and attach all notices" to "combine only sources with compatible terms" to "no paid capability over a source until cleared". Owned by the Commercial Owner ([#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119)).

## Proposed decision and rationale

The decision taken is in the next section. This section is the proposal the audit made, kept as written.

Proposed for the Product Owner, with the named owners deciding their parts:

1. The Product Owner adopts option Q1: a short, named list of quality signals in the envelope, each an observable fact, and an explicit statement of what is not measured ([#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116)).
2. The Data Steward decides the date vocabulary of option D1 and records per source which dates are available ([#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117)). The Technical Lead then reports real cache age on every cache hit and adds the source update time to provenance ([#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159)).
3. For usage rights, this record recommends that Legal Counsel answer the interpretation questions listed in the answer records for [Q247](../audit-2026-12/05-data-quality-provenance-temporal-semantics-and-usage-rights.md#q247) before any rights rule is encoded ([#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)), and decide the languages in which notices must be rendered ([#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118)). Counsel needs: an inventory of each source's stated terms with the evidence for each (the context above lists what the audit found), the list of sources that could not be reached, and the product definition from [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md). The choice among options U1, U2 and U3 is counsel's and the Product Owner's.
4. The Commercial Owner decides the rule for combining sources and for any paid capability before one is built ([#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119)).
5. Independently of those decisions, the README licence sentence is corrected so it says only what the fixtures support ([#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182)).

Rationale: the envelope already exists and is enforced by test; the work is to commit to its meaning. Splitting the decision lets the freshness and quality parts proceed now while the rights part waits for qualified review, so wrong rules are not built into code.

## Decision

Decided on 2026-12-13 by the AI agent working on this repository, under the owner's delegation of the same day. The owner can reverse it.

1. **Quality signals: Option Q1, carried by the existing caveats.** The envelope commits to four named signals, each an observable fact. Timeliness: `retrieved_at` and the `stale` caveat. Completeness of the returned window: the `truncated` and `partial_coverage` caveats. Validity of the parse: the `uncertain_header` caveat and per-tool counts of values that could not be parsed. Consistency across sources, only where a tool joins sources: disagreements are listed, never resolved. The origin caveats stay as they are. There is no quality object and no numeric score (Option Q3 is refused). A new caveat variant is added only for a condition a tool can observe, and it is a minor change.
2. **Levels.** Result level (caveats and warnings), file level (parse flags) and source level (portal health). Field level is limited to the declared-type warning. There is no record-level flag. Any measure computed on demand describes the returned window, and its wording says so.
3. **Not measured.** Accuracy, referential integrity, uniqueness, validity of single records, any confidence figure, completeness of a whole dataset, and whether models act on caveats. An empty caveat list means none of the listed conditions was detected. It does not mean the data is correct. `docs/01-program/COMPATIBILITY.md` and `README.md` state this list.
4. **Date vocabulary: Option D1.** Five terms and no others. `retrieved_at`: when the data was fetched from the portal, RFC 3339 in UTC. `period_start` and `period_end`: the period the source says the data covers. `update_frequency`: the source's declared cadence. `source_updated_at`: when the source says the data itself was last updated. `last_modified` and `created` keep their names and mean the portal's metadata record dates, never a data date. Publication date, collection date, effective date and last-synchronisation date are not provided, because the sources do not separate them and the product has no ingestion layer.
5. **Cache hits.** On every cache hit `retrieved_at` is the original fetch time, not the call time. The `stale` caveat stays for values served past their freshness window.
6. **Absent dates.** A date the source does not state is serialised as `null`, never omitted. An empty string from a portal is also `null`. Source dates are relayed verbatim, in the source's own format, and no time zone is assumed.
7. **Where dates appear.** Metadata calls carry all five dates. Row-returning results carry `retrieved_at`, `period_start`, `period_end` and `source_updated_at`.
8. **Usage rights: no legal conclusion.** The record takes the register structure of Option U1 only to record what each publisher states, with the place and date it was read, every entry marked unreviewed, plus the standing notice of Option U2. The notice says the software makes no claim about permitted use and the source's own terms apply. No code decides what is permitted. Option U3 is not taken.
9. **Combining sources and paid capability.** None is built. A result that joins or reshapes several sources lists the stated terms of each. There is no most-restrictive rule.
10. **README.** The licence sentence is corrected now (#182).

**What stays open.**

- What any source's terms permit, the attribution wording, and the notice languages. These need the qualified review tracked in #118.
- Terms of sources whose pages could not be reached; #168 and #169 record them as not established.
- Date availability cells marked unknown, including any resource-level update date on CKAN portals. #200 produces the evidence.
- Reconsider if counsel returns a review, a source changes its terms, or a paid offering is proposed under ADR-0008.

Status: ACCEPTED IN PART. Quality signals, the date vocabulary and the cache-age rule are decided; what any source's terms permit stays open because it needs qualified legal review (#118), so only the engineering posture of relaying stated terms is decided.

## Transformations list in the envelope (#185)

Question: does the result envelope carry a list of the transformations applied between the source and the result?

Options, with what each costs the owner:

- **No list (taken).** Each transformation is named in the tool's description and in the per-tool table of [the tool reference](../../04-ops-reference/TOOL-REFERENCE.md#what-each-tool-does-to-the-data), and a value this product calculated, merged or transformed is marked in `field_classes` (ADR-0001, issue #184). No new field, no schema change, no cost per answer. A caller learns what a tool does from its description and the page, not from the answer.
- **A list of named identifiers** (for example `["haversine_distance", "period_dates"]` on every answer). Each answer says what touched it. The cost is a vocabulary to maintain beside the code, a field on every answer (bytes against the token budget of ADR-0006) and a second place that must agree with `field_classes`.
- **Step-level lineage objects** (source, step, input, output). The strongest record and the largest: it repeats the inputs, needs a store to be useful across calls, and has no consumer today, because the product keeps no history and joins sources in one place only (the Interior division join, which already lists its disagreements and the dataset behind each figure).

Decision: no list in v1, decided 2026-12-13 by the AI agent working on this repository under the owner's delegation of the same day; the owner can reverse it. The transformations are few and fixed per tool, the tool description and the reference page name them, and `field_classes` marks the values that are not the source's own. The envelope contents stay as set by the quality-signals decision above.

Reconsider if a tool that aggregates, or one that links records across sources, is proposed: it would apply steps chosen per call, which the description cannot name, and the list of identifiers is then the smallest addition that works (a minor, additive change under [ADR-0011](ADR-0011-contract-versioning-capability-surface-and-mcp-features.md)).

## Consequences and trade-offs

Positive:

- Callers can see when an answer came from cache and how old it is.
- "No caveat" moves closer to meaning "nothing known to be wrong".
- Rights questions are answered once, by the right owner, and then carried by code.

Negative:

- More metadata per result increases response size ([ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0012](ADR-0012-performance-objectives-and-benchmarking.md)).
- Truthful cache ages make some answers look older than they do today.
- A terms register is a maintained data asset; terms that are not established must be shown as such, which may discourage some uses.

## Affected components, contracts, questions and data domains

- Components: `crates/tn-mcp-common` (envelope, provenance), `crates/tn-cache` (age reporting), `crates/tn-ckan-server` (licence fields, search hits), `crates/tn-ins-client` (attribution), `crates/tn-html-crawl` (Interior and Environment results).
- Contracts: the `source` block and caveat vocabulary; search and fetch result metadata.
- Data domains: every source; terms per source and per dataset.

## Security, privacy, performance, migration, compatibility and Tunisia-specific implications

- Compatibility: new optional provenance fields and caveat tags are minor changes; renaming or removing a tag is major.
- Tunisia-specific: terms differ by publisher (national licence, Creative Commons, institute terms, all rights reserved); notices may need Arabic and French renderings, which counsel decides.
- Legal: nothing here is a legal conclusion; every rights statement in results must come from the counsel-reviewed register.

## Validation

- A behavioural test proves that a fresh cache hit reports its original retrieval time or an age caveat.
- A conformance test proves every data-bearing result carries the agreed provenance fields, including "not stated" markers.
- After counsel's review, a test proves every result carries a terms reference from the register, and that joins carry the terms of every contributing source.

## Review this decision when

- Legal Counsel returns the review of source terms.
- A source changes its published terms or licence.
- A paid or redistributed offering is proposed ([ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md)).
- A client evaluation shows models ignoring or misreading caveats.

## Related work

- Gaps: [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#116](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/116), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#117](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/117), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#118](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/118), [#119](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/119), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#159](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/159), [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168), [#178](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/178), [#182](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/182), [#168](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/168), [#185](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/185).
- Risks: [R-03](../audit-2026-12/architecture-risk-register.md#r-03), [R-06](../audit-2026-12/architecture-risk-register.md#r-06), [R-01](../audit-2026-12/architecture-risk-register.md#r-01).
- Code review and debt: [CR-016](../audit-2026-12/code-review.md#cr-016), [CR-071](../audit-2026-12/code-review.md#cr-071), [TD-002](../audit-2026-12/tech-debt-register.md#td-002), [TD-004](../audit-2026-12/tech-debt-register.md#td-004).
- Existing issues: [#68](https://github.com/aymenbelarbi/tn-gov-data-mcp/issues/68).
- Related records: [ADR-0001](ADR-0001-product-boundary-and-operating-modes.md), [ADR-0006](ADR-0006-result-paging-completeness-and-failure-semantics.md), [ADR-0008](ADR-0008-tenancy-entitlements-and-metering.md), [ADR-0010](ADR-0010-caching-persistence-and-history.md).
